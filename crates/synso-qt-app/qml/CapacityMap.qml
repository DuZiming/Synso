import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// CapacityMap: full-page sunburst chart + top bar (title, volume
// picker, breadcrumb) + left path card + right children card (both
// floating overlays, B2 §6). The sunburst is a Canvas-drawn 8-ring
// FULL circle centered in the page; the selected chain is highlighted
// in celadon. Wheel zooms (0.6–4.0, throttled — feedback: zoom lag);
// double-click drills (re-roots the tree); an unindexed gray segment
// rings a volume root (B2 §6). Segment geometry is precomputed into a
// flat list on data change so paint/hit-test never re-walk the tree.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.3)  // very light (sunburst is the background)
    clip: true

    // ── Data ──
    property var treeData: null     // JSON tree from synso_capacity_tree
    property var selectedChain: []  // array of selected node indices per ring
    property string rootPath: ""
    property var volumes: []        // fixed volumes (Task 1 volume_list)
    property var rootVolume: null   // the volume object behind rootPath, if any
    property real scaleFactor: 1.0  // wheel zoom, clamped 0.6–4.0 (反馈轮18#4)
    property real panX: 0           // 中键拖动平移(反馈轮4#5)
    property real panY: 0
    // 反馈轮16#3:滚轮缩放从"一格一格跳"改动画逼近(260ms OutCubic,
    // 每帧重画);锚点跟随光标——缩放时保持在鼠标下的那块内容不动,
    // 地图才有"贴着指针放大"的手感。
    property real zoomTarget: 1.0   // 动画要到达的目标倍率
    property bool zoomAnchored: false       // 已捕获锚点(捕获后 pan 跟随)
    property point zoomVec: Qt.point(0, 0)  // 锚点内容向量(屏幕偏移 = vec × s)
    property point zoomAnchorScreen: Qt.point(0, 0)  // 锚点的屏幕坐标
    onScaleFactorChanged: {
        if (zoomAnchored) {
            // pan 补偿:锚点内容点保持在捕获时的光标位置
            panX = zoomAnchorScreen.x - canvas.width / 2 - zoomVec.x * scaleFactor;
            panY = zoomAnchorScreen.y - canvas.height / 2 - zoomVec.y * scaleFactor;
        }
        canvas.requestPaint();   // 动画每帧都重画(替代旧的 30ms 定时器)
    }
    property bool showUnindexedHint: false
    // 反馈轮9#4/#8:重活(组合根 2×100k 节点树)不再堵在点击/启动的
    // 调用栈里——reload 先调度再干,页面立刻可见,数据后到。
    property bool mapLoading: false
    property bool pageActive: false       // Main 绑定:当前是否在本页
    property string pendingPath: "\u0000none"
    Timer {
        id: heavyLoadTimer
        // 反馈轮12#4:0ms 只让出事件循环一拍,加载圈的绑定可能还没同
        // 步到渲染线程,重活一开跑圈就"没出现"。60ms 保证先画出一帧
        // 带圈圈的界面,再进同步拉取。
        interval: 60
        onTriggered: loadTree(pendingPath === "\u0000none" ? rootPath : pendingPath)
    }
    function scheduleLoad(path) {
        pendingPath = path;
        mapLoading = true;
        heavyLoadTimer.restart();
    }

    function loadTree(path) {
        rootPath = path;
        if (!bridge) { mapLoading = false; return; }
        if (path === "") {
            loadCompositeRoot();
            return;
        }
        // Q_INVOKABLE QString wrapper — an owned copy, nothing to free.
        var json = bridge.capacityTreeJson(path, 8);
        if (json) {
            treeData = JSON.parse(json);
            rebuildSegments();
            selectedChain = [];
            drillFetched = {};   // 新树:补拉缓存作废(反馈轮14#4)
            showUnindexedHint = false;
            rootVolume = null;
            for (var i = 0; i < volumes.length; i++) {
                if (volumes[i].path === path) { rootVolume = volumes[i]; break; }
            }
            panX = 0; panY = 0;
            canvas.requestPaint();
        }
        mapLoading = false;
    }

    // 反馈轮6#5:总览根 = 第一环物理硬盘(Get-Disk 容量规格),第二环
    // 该盘的分区(按已用容量,第三环起为盘内已索引内容)。硬盘节点名
    // 不是路径(isDisk 标记,双击不下钻)。引擎刚开时热索引未载完,盘内
    // 子树会落空 —— 重试至多 3 次(每次 2s),仍空则按现状显示。
    // 反馈轮13#4:diskMap 采集是异步 PowerShell(首次 ~1-2s)——旧实现
    // 等不到就先画"按卷平铺"再跳硬盘环,看着像"先 C 盘又跳全部"。
    // 现在等待期间保持加载圈,3 次(每次 2s)仍拿不到才回退平铺。
    property int compositeRetries: 0
    property int diskMapWait: 0
    Timer {
        id: compositeRetryTimer
        interval: 2000
        onTriggered: if (rootPath === "") loadCompositeRoot()
    }
    function volumeUsed(v) {
        return Math.max(0, (v.total_bytes || 0) - (v.available_bytes || 0));
    }
    function volumeSubTree(v) {
        try { return JSON.parse(bridge.capacityTreeJson(v.path, 6)); }
        catch (e) { return null; }
    }
    function loadCompositeRoot() {
        // 反馈轮16(冒烟发现):进页早于引擎 open 时 volumes 拿到空表,
        // 组合根会退化成"只有硬盘环"且不再自愈(reload 只在进页时跑)。
        // 这里兜底:组合根每次构建前发现 volumes 空,就重拉一次卷表。
        if (volumes.length === 0) {
            try { volumes = JSON.parse(bridge.volumeListJson()); } catch (e) { volumes = []; }
        }
        var root2 = { name: "", bytes: 0, children: [] };
        var missing = false;

        var diskMap = [];
        try { diskMap = JSON.parse(bridge.diskMapJson() || "[]"); } catch (e) { diskMap = []; }

        if (diskMap.length === 0 && diskMapWait < 3) {
            // 硬盘映射还在采集:转着圈等,不先画按卷视图(反馈轮13#4)
            diskMapWait++;
            mapLoading = true;
            compositeRetryTimer.restart();
            return;
        }

        if (diskMap.length > 0) {
            // 硬盘 → 分区两层(反馈轮6#5)
            for (var d = 0; d < diskMap.length; d++) {
                var disk = diskMap[d];
                var diskNode = { name: disk.name || ("硬盘 " + (d + 1)),
                                 isDisk: true, bytes: disk.size || 0, children: [] };
                var parts = disk.partitions || [];
                for (var p = 0; p < parts.length; p++) {
                    var letter = String(parts[p] || "").toUpperCase().slice(0, 2);  // "C:"
                    var vol = null;
                    for (var vi = 0; vi < volumes.length; vi++) {
                        if (String(volumes[vi].path || "").toUpperCase().slice(0, 2) === letter) {
                            vol = volumes[vi]; break;
                        }
                    }
                    if (!vol) continue;  // 无卷信息(未入册/无盘符)不画
                    var sub = volumeSubTree(vol);
                    if (!sub) missing = true;
                    diskNode.children.push({
                        name: vol.path,
                        bytes: volumeUsed(vol),
                        children: sub ? (sub.children || []) : [],
                    });
                }
                diskNode.children.sort(function(a, b) { return b.bytes - a.bytes; });
                root2.children.push(diskNode);
                root2.bytes += diskNode.bytes;
            }
            root2.children.sort(function(a, b) { return b.bytes - a.bytes; });
        } else {
            // 回退:逐卷平铺(第一环 = 卷)
            for (var i = 0; i < volumes.length; i++) {
                var v = volumes[i];
                var sub2 = volumeSubTree(v);
                if (!sub2) missing = true;
                root2.children.push({
                    name: v.path,
                    bytes: volumeUsed(v),
                    children: sub2 ? (sub2.children || []) : [],
                });
                root2.bytes += volumeUsed(v);
            }
        }
        // Engine not open yet (creation-time load raced the deferred
        // open): volumes came back empty. Leave treeData NULL so the
        // statsChanged guard's `if (!treeData) reload()` still heals.
        if (root2.children.length === 0) { mapLoading = false; return; }
        if (missing && compositeRetries < 3) {
            compositeRetries++;
            compositeRetryTimer.restart();
            return;
        }
        treeData = root2;
        rebuildSegments();
        selectedChain = [];
            drillFetched = {};   // 新树:补拉缓存作废(反馈轮14#4)
        showUnindexedHint = false;
        rootVolume = null;
        panX = 0; panY = 0;
        canvas.requestPaint();
        mapLoading = false;
    }

    // ── Flat segment cache ──
    // {depth, a0, a1, key} for every ring segment, key = "0/4/2" chain
    // indices. Rebuilt only when the tree changes — paint and hit
    // tests are O(n) scans with no tree walk, no per-frame allocation.
    // 反馈轮6#5:根从 depth -1 起走 —— 根自身不再画整圈(那个"第一环
    // 点不亮"的匿名环),第一环直接是根的孩子(总览=硬盘/单盘=顶层目录)。
    property var flatSegs: []
    // 反馈轮15#6:环数动态(至少 8)——外环补拉并入的子树会多出一层,
    // 第 9 环也要画出来,点到它才有"点亮"反馈。
    property int segRings: 8
    function rebuildSegments() {
        if (!treeData) { flatSegs = []; segRings = 8; return; }
        var segs = [];
        var md = 8;
        (function walk(node, depth, a0, a1, key) {
            if (depth >= 9) return;
            if (depth >= 0) {
                segs.push({ depth: depth, a0: a0, a1: a1, key: key });
                if (depth + 1 > md) md = depth + 1;
            }
            if (!node.children || node.children.length === 0) return;
            var total = 0;
            for (var i = 0; i < node.children.length; i++) total += node.children[i].bytes;
            if (total <= 0) return;
            var a = a0;
            for (var j = 0; j < node.children.length; j++) {
                var span = (node.children[j].bytes / total) * (a1 - a0);
                walk(node.children[j], depth + 1, a, a + span,
                     key === "" ? String(j) : key + "/" + j);
                a += span;
            }
        })(treeData, -1, 0, Math.PI * 2, "");
        flatSegs = segs;
        segRings = md;
    }

    // Ring geometry shared by paint and hit tests (mirror exactly).
    // panX/panY shift the center (中键拖动, 反馈轮4#5).
    function geom() {
        var maxR = (Math.min(canvas.width, canvas.height) / 2 - 16) * scaleFactor;
        return { cx: canvas.width / 2 + panX, cy: canvas.height / 2 + panY,
                 maxR: maxR, ringW: maxR / segRings, base: 14 * scaleFactor };
    }

    Component.onCompleted: {
        try {
            volumes = JSON.parse(bridge.volumeListJson());
        } catch (e) {
            volumes = [];
        }
        volumeBox.model = [{ label: "全部硬盘", path: "" }].concat(volumes.map(function(v) {
            return { label: (v.label || v.path) + " (" + v.path + ")", path: v.path };
        }));
        // 反馈轮9#8:启动不再同步拉组合根(曾把主线程堵住数秒,列表
        // 兜底计时器全被拖过点)——进本页时由 Main 调 reload() 再载。
    }

    // The engine's open completes with a statsChanged emission — the
    // creation-time load ran against a closed handle, so catch that
    // moment once. 反馈轮9#8:只在已经在本页时才拉(否则启动就被拖住)。
    Connections {
        target: bridge
        function onStatsChanged() {
            if (!treeData && pageActive) scheduleLoad("");
        }
        // 反馈轮6#5:硬盘映射异步到达(首次进入容量页才发起采集)
        function onDiskMapReady() {
            if (rootPath === "") {
                compositeRetries = 0;
                diskMapWait = 0;
                mapLoading = true;
                loadCompositeRoot();   // 出口自理 mapLoading
            }
        }
    }

    // Page-activation reload: Main.qml calls this when the page becomes
    // current. 反馈轮9#8:先调度——点击立刻切页,数据加载中给提示。
    function reload() {
        try {
            volumes = JSON.parse(bridge.volumeListJson());
        } catch (e) {
            volumes = [];
        }
        volumeBox.model = [{ label: "全部硬盘", path: "" }].concat(volumes.map(function(v) {
            return { label: (v.label || v.path) + " (" + v.path + ")", path: v.path };
        }));
        diskMapWait = 0;  // 每次进页重新允许等待硬盘映射
        scheduleLoad(rootPath);
    }

    // 反馈轮21#1:手动刷新——重取当前根(所选硬盘/目录)的这棵树,
    // 与进页重载同一口径。数据来自热索引的即时聚合,监听已把删除/新增
    // 落进索引,重取即对齐。图不自动重画(用户要的就是手动点一下),
    // 也不挂「文件有变化」之类的提示:全盘监听在一台常开着浏览器、
    // 杀毒的机器上每秒都有事件,那种提示等于常亮,没有信息量。
    function refreshInPlace() {
        if (rootPath === "") { reload(); return; }
        mapLoading = true;
        scheduleLoad(rootPath);
    }

    // Node at the end of selectedChain (or the root when nothing is
    // selected) — the right card's data source.
    function selectedNode() {
        if (!treeData) return null;
        var node = treeData;
        for (var i = 0; i < selectedChain.length; i++) {
            if (!node.children || selectedChain[i] >= node.children.length) return null;
            node = node.children[selectedChain[i]];
        }
        return node;
    }

    // Index-relative path of a chain (root name + child names).
    // 硬盘节点(isDisk)不是路径,拼路径时跳过(反馈轮6#5)。
    function chainPath(chain) {
        if (!treeData) return "";
        var parts = [];
        var node = treeData;
        for (var i = 0; i < chain.length; i++) {
            if (!node.children || chain[i] >= node.children.length) break;
            node = node.children[chain[i]];
            if (!node.isDisk && (node.name || "") !== "") parts.push(node.name);
        }
        return parts.join("/");
    }

    // ── 反馈轮14#4:外环节点补拉子树 ──
    // 树按 depth=8 拉取,最外环节点的 children 被深度截断(空数组),
    // 点中后右卡就空白。选中变化后按需补拉该节点子树(depth 2)并
    // 原地并入 treeData——右卡列表、继续下钻、chainPath 全部沿用同一
    // 棵树;treeVersion 负责让"原地改 children"后的绑定重估。
    property int treeVersion: 0      // 原地并入 children 后 +1
    property var drillFetched: ({})  // chainKey -> true,防重复拉取
    property bool drillPending: false
    Timer {
        id: drillTimer
        interval: 30
        onTriggered: root.fetchDrillChildren()
    }
    onSelectedChainChanged: {
        drillPending = true;
        drillTimer.restart();
        // 反馈轮15#6:选中链一变就重画(左卡/右卡/地图点击之外的所有
        // 路径也兜住),点亮不再依赖各调用点记得 requestPaint。
        canvas.requestPaint();
    }
    function fetchDrillChildren() {
        drillPending = false;
        var node = selectedNode();
        if (!node || (node.children && node.children.length > 0)) return;
        var key = selectedChain.join("/");
        if (drillFetched[key]) return;
        drillFetched[key] = true;
        if (node.isDisk) return;           // 硬盘虚拟节点没有子树可拉
        var path = chainPath(selectedChain);
        if (path === "") return;
        try {
            var t = JSON.parse(bridge.capacityTreeJson(path, 2));
            if (t && t.children && t.children.length > 0) {
                t.children.sort(function(a, b) { return b.bytes - a.bytes; });
                node.children = t.children;
                treeVersion++;             // 右卡 model 重估
                // 反馈轮15#6:并入的子树要成为地图上的第 9 环——重算段
                // 表并重画,右卡点进去地图才有对应块可点亮。
                rebuildSegments();
                canvas.requestPaint();
            }
        } catch (e) {}
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 8

        // ── Top bar: title + volume picker + breadcrumb ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 36
            radius: 10
            color: Qt.rgba(1, 1, 1, 0.78)
            border.color: "#e0e0e0"

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 10

                Text { text: "容量地图"; font.pixelSize: 13; font.bold: true }

                AppComboBox {
                    id: volumeBox
                    Layout.preferredWidth: 170
                    textRole: "label"
                    // model is a plain JS array — index it, don't .get().
                    onActivated: function(index) {
                        scheduleLoad(volumeBox.model[index].path);
                    }
                }

                // Breadcrumb: root › segment › …; click a crumb to jump back.
                Flickable {
                    Layout.fillWidth: true
                    contentWidth: crumbRow.width
                    clip: true
                    implicitHeight: 20

                    Row {
                        id: crumbRow
                        spacing: 2

                        Text {
                            text: treeData ? (rootPath === "" ? "全部" : (treeData.name || rootPath)) : "—"
                            font.pixelSize: 11; color: selectedChain.length === 0 ? "#2e8a76" : "#59626d"
                            font.bold: selectedChain.length === 0
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    selectedChain = [];
            drillFetched = {};   // 新树:补拉缓存作废(反馈轮14#4)
                                    showUnindexedHint = false;
                                    canvas.requestPaint();
                                }
                            }
                        }

                        Repeater {
                            model: selectedChain.length

                            Row {
                                spacing: 2
                                Text { text: " › "; font.pixelSize: 11; color: "#b0b8c0" }
                                Text {
                                    property var crumbNode: {
                                        var n = treeData;
                                        for (var i = 0; i < index; i++) n = n.children[selectedChain[i]];
                                        return n.children[selectedChain[index]];
                                    }
                                    text: crumbNode ? crumbNode.name : "?"
                                    font.pixelSize: 11
                                    color: index === selectedChain.length - 1 ? "#2e8a76" : "#59626d"
                                    font.bold: index === selectedChain.length - 1
                                    elide: Text.ElideMiddle
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            selectedChain = selectedChain.slice(0, index + 1);
                                            showUnindexedHint = false;
                                            canvas.requestPaint();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // 反馈轮21#1:手动刷新(容量图不自动重画)
                Rectangle {
                    id: refreshBtn
                    Layout.preferredHeight: 26
                    Layout.preferredWidth: refreshTxt.implicitWidth + 20
                    radius: 8
                    color: refreshMa.containsMouse ? "#eef5f2" : "transparent"
                    border.width: 1
                    border.color: refreshMa.containsMouse ? "#9cc3b6" : "#dfe5ea"
                    Text {
                        id: refreshTxt
                        anchors.centerIn: parent
                        text: "\u21bb \u5237\u65b0"
                        font.pixelSize: 11
                        color: "#2e8a76"
                    }
                    MouseArea {
                        id: refreshMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.refreshInPlace()
                    }
                }
            }
        }

        // 反馈#5:旭日占满整页,左右卡片浮动覆盖(B2 §6),不再挤占中间。
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // 反馈轮9#4/#8:加载中浮层——页面先见,数据后到,点击不再
            // 感知"死了"。重活期间用户看得到状态而不是乱点。
            Column {
                anchors.centerIn: parent
                z: 6
                visible: root.mapLoading
                spacing: 10
                Rectangle {
                    width: 208; height: 96; radius: 12
                    anchors.horizontalCenter: parent.horizontalCenter
                    color: Qt.rgba(1, 1, 1, 0.92)
                    border.color: "#e0e0e0"
                    Column {
                        anchors.centerIn: parent
                        spacing: 8
                        BusyIndicator {
                            anchors.horizontalCenter: parent.horizontalCenter
                            running: root.mapLoading
                            implicitWidth: 30; implicitHeight: 30
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "容量数据加载中…"
                            font.pixelSize: 11; color: "#59626d"
                        }
                    }
                }
            }

            // Left floating card: path (current → top)
            Rectangle {
                width: 200
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.margins: 12
                z: 2
                radius: 14
                color: Qt.rgba(1, 1, 1, 0.78)
                border.color: "#e0e0e0"
                visible: treeData !== null
                clip: true

                // 反馈轮8#3:内容不满/滚到边界时,滚轮事件会穿透到
                // 下层的旭日画布触发缩放——挂一个只收不动的处理兜住。
                WheelHandler { }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 8

                    Text { text: "路径 · 当前 → 顶层"; font.pixelSize: 12; font.bold: true }
                    Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8"; Layout.bottomMargin: 4 }

                    // Build path chain from selectedChain
                    Column {
                        Layout.fillWidth: true
                        spacing: 3

                        Repeater {
                            id: pathRepeater
                            model: {
                                if (!treeData) return [];
                                var chain = [];
                                var node = treeData;
                                for (var i = 0; i < selectedChain.length; i++) {
                                    if (!node.children || selectedChain[i] >= node.children.length) break;
                                    node = node.children[selectedChain[i]];
                                    chain.push({ name: node.name, bytes: node.bytes });
                                }
                                if (chain.length === 0 && treeData) {
                                    chain.push({ name: rootPath === "" ? "全部" : (treeData.name || "根"), bytes: treeData.bytes });
                                }
                                return chain;
                            }

                            Rectangle {
                                width: parent ? parent.width : 160
                                height: 40
                                radius: 8
                                color: index === pathRepeater.count - 1 ? "#e8f5f0"
                                     : (lpMa.containsMouse ? "#f0f6f3" : "transparent")

                                // 反馈轮14#5:路径行可点——选中链截断到该层,
                                // 地图点亮对应块、右卡子目录联动(面包屑同款)。
                                MouseArea {
                                    id: lpMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.selectedChain =
                                            root.selectedChain.slice(0, index + 1);
                                        root.showUnindexedHint = false;
                                        canvas.requestPaint();
                                    }
                                }

                                // 反馈轮6#9:行内容整体垂直居中,文字
                                // 不再紧贴行顶;名称右缘留白可省略。
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    Text {
                                        text: modelData.name
                                        font.pixelSize: 11; font.bold: true
                                        color: "#2b323c"
                                        elide: Text.ElideMiddle
                                        width: parent.width
                                    }
                                    Text {
                                        text: formatBytes(modelData.bytes)
                                        font.pixelSize: 10; color: "#8b95a0"
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }
            }

            // Center: sunburst canvas fills the page (full circle)
            Canvas {
                id: canvas
                anchors.fill: parent
                // 反馈轮4#6:重绘走独立线程,滚轮缩放不再卡主线程
                renderStrategy: Canvas.Threaded

                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (!treeData) return;

                    var g = root.geom();
                    var cx = g.cx, cy = g.cy, ringW = g.ringW, base = g.base;

                    // Non-selected colors (soft muted palette)
                    var palette = ["#c8d8e6", "#d4cfc4", "#b8c8d4", "#e0d8cc",
                                   "#c4d0d8", "#d8ccb8", "#bcc8cc", "#d4ccc0"];
                    // Selected chain color (celadon gradient)
                    var selColors = ["#2e8a76", "#3a9783", "#4aa890", "#5cb89d",
                                     "#6fc5aa", "#82d0b7", "#95d9c4", "#a8e1d0"];

                    // 反馈轮3#4:高亮 = 根 → 点中段的祖先路径(含自身),
                    // 不再点亮点中段的全部后代。selKey 是点中段的 key;
                    // 一个段亮 ⟺ 它是 selKey 的边界前缀(或就是根环)。
                    var selKey = selectedChain.length ? selectedChain.join("/") : "";

                    // 反馈轮8#4:按 (选中?,环色) 分桶——每桶一条路径
                    // 一次 fill。旧"逐段 beginPath+fill+stroke"在 100k
                    // 节点预算下每次重绘要执行上万次填充调用,缩放/平移/
                    // 连续点击全被拖住,这是"卡卡/点了没反应"的主因。
                    var buckets = [[], [], [], [], [], [], [], [],
                                   [], [], [], [], [], [], [], []];
                    for (var i = 0; i < root.flatSegs.length; i++) {
                        var s = root.flatSegs[i];
                        // 弧长 < ~0.4° 的发丝段不画(深环几乎全是)。
                        if (s.a1 - s.a0 < 0.007) continue;
                        var sel = s.key === selKey
                                  || selKey.indexOf(s.key + "/") === 0;
                        buckets[(sel ? 8 : 0) + (s.depth % 8)].push(s);
                    }
                    for (var bk = 0; bk < 16; bk++) {
                        var list = buckets[bk];
                        if (list.length === 0) continue;
                        ctx.beginPath();
                        for (var j = 0; j < list.length; j++) {
                            var sg = list[j];
                            var r0 = ringW * sg.depth + base;
                            var r1 = r0 + ringW - 2;
                            ctx.moveTo(cx + Math.cos(sg.a0) * r1, cy + Math.sin(sg.a0) * r1);
                            ctx.arc(cx, cy, r1, sg.a0, sg.a1);
                            ctx.arc(cx, cy, r0, sg.a1, sg.a0, true);
                            ctx.closePath();
                        }
                        ctx.fillStyle = (bk >= 8 ? selColors : palette)[bk % 8];
                        ctx.fill();
                    }

                    // 白色分隔线只描较宽的段,一条路径一次 stroke。
                    ctx.strokeStyle = "#ffffff";
                    ctx.lineWidth = 1;
                    ctx.beginPath();
                    for (var k = 0; k < root.flatSegs.length; k++) {
                        var t = root.flatSegs[k];
                        if (t.a1 - t.a0 < 0.03) continue;
                        var tr0 = ringW * t.depth + base;
                        var tr1 = tr0 + ringW - 2;
                        ctx.moveTo(cx + Math.cos(t.a0) * tr1, cy + Math.sin(t.a0) * tr1);
                        ctx.arc(cx, cy, tr1, t.a0, t.a1);
                        ctx.arc(cx, cy, tr0, t.a1, t.a0, true);
                        ctx.closePath();
                    }
                    ctx.stroke();

                    // Unindexed gray segment (volume root only, B2 §6):
                    // a thin outer ring spanning unindexed/used of the
                    // full circle.
                    if (rootVolume && rootVolume.used_bytes > 0 &&
                        rootVolume.unindexed_bytes > 0 && selectedChain.length === 0) {
                        var gr0 = ringW * root.segRings + base + 2;
                        var gr1 = gr0 + ringW * 0.55;
                        var gspan = Math.min(1, rootVolume.unindexed_bytes / rootVolume.used_bytes) * Math.PI * 2;
                        ctx.beginPath();
                        ctx.arc(cx, cy, gr1, -Math.PI / 2, -Math.PI / 2 + gspan);
                        ctx.arc(cx, cy, gr0, -Math.PI / 2 + gspan, -Math.PI / 2, true);
                        ctx.closePath();
                        ctx.fillStyle = root.showUnindexedHint ? "#9aa2ac" : "#b8bcc2";
                        ctx.fill();
                    }

                    // Center hub:干净的圆点,不放容量数字(反馈轮6#4)。
                    ctx.fillStyle = "rgba(255,255,255,0.9)";
                    ctx.beginPath();
                    ctx.arc(cx, cy, Math.max(14, base + 2), 0, Math.PI * 2);
                    ctx.fill();
                    ctx.strokeStyle = "#2e8a76";
                    ctx.lineWidth = 1.5;
                    ctx.stroke();
                }

                // 反馈轮16#3:缩放丝滑化——目标倍率先行,动画 260ms
                // OutCubic 逼近(连发滚轮不断重定目标,平滑接力);
                // 锚点取光标当前位置,缩放中 pan 逐帧补偿(见根级
                // onScaleFactorChanged),指针指着的块不跑。
                // 反馈轮18#5:上限 1.6→4.0、步进 0.0018→0.0022——
                // 原来两档就到顶,小目录看不清;放大余地 ×2.5。
                WheelHandler {
                    acceptedModifiers: Qt.NoModifier
                    onWheel: function(wheel) {
                        var t = Math.max(0.6, Math.min(4.0,
                            root.zoomTarget - wheel.angleDelta.y * 0.0022));
                        if (Math.abs(t - root.zoomTarget) < 0.00001) return;
                        root.zoomVec = Qt.point(
                            (wheel.x - canvas.width / 2 - root.panX) / root.scaleFactor,
                            (wheel.y - canvas.height / 2 - root.panY) / root.scaleFactor);
                        root.zoomAnchorScreen = Qt.point(wheel.x, wheel.y);
                        root.zoomAnchored = true;
                        root.zoomTarget = t;
                        zoomAnim.stop();
                        zoomAnim.from = root.scaleFactor;
                        zoomAnim.to = t;
                        zoomAnim.start();
                    }
                }
                NumberAnimation {
                    id: zoomAnim
                    target: root
                    property: "scaleFactor"
                    duration: 260
                    easing.type: Easing.OutCubic
                }

                // 中键拖动平移(反馈轮4#5)
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.MiddleButton
                    cursorShape: Qt.SizeAllCursor
                    property point lastPt
                    onPressed: function(mouse) { lastPt = Qt.point(mouse.x, mouse.y); }
                    onPositionChanged: function(mouse) {
                        if (!pressed) return;
                        root.panX += mouse.x - lastPt.x;
                        root.panY += mouse.y - lastPt.y;
                        lastPt = Qt.point(mouse.x, mouse.y);
                        canvas.requestPaint();
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: function(mouse) {
                        var g = root.geom();
                        var dx = mouse.x - g.cx;
                        var dy = mouse.y - g.cy;
                        var r = Math.sqrt(dx * dx + dy * dy);

                        // Gray unindexed ring hit → toggle the hint.
                        if (rootVolume && rootVolume.unindexed_bytes > 0 && selectedChain.length === 0) {
                            var gr0 = g.ringW * root.segRings + g.base + 2;
                            var gr1 = gr0 + g.ringW * 0.55;
                            if (r >= gr0 && r <= gr1) {
                                root.showUnindexedHint = !root.showUnindexedHint;
                                canvas.requestPaint();
                                return;
                            }
                        }

                        var chain = root.hitChain(mouse.x, mouse.y);
                        if (!chain) return;
                        if (chain.length === selectedChain.length &&
                            chain.every(function(v, i) { return v === selectedChain[i]; })) {
                            selectedChain = [];
            drillFetched = {};   // 新树:补拉缓存作废(反馈轮14#4)  // Deselect on re-click
                        } else {
                            selectedChain = chain;
                        }
                        canvas.requestPaint();
                    }

                    onDoubleClicked: function(mouse) {
                        // Drill: re-root the tree at the clicked segment.
                        // 反馈轮11#2:下钻是同步 100k 节点树拉取——直接
                        // loadTree 会把点击冻在原地"没反应"。走 scheduleLoad:
                        // 先亮加载圈,数据到后自动以该目录为根展开。
                        var chain = root.hitChain(mouse.x, mouse.y);
                        if (!chain || chain.length === 0) return;
                        // 硬盘节点不是路径,不下钻(反馈轮6#5)。
                        var node = treeData;
                        for (var i = 0; i < chain.length; i++) node = node.children[chain[i]];
                        if (node.isDisk) return;
                        var path = chainPath(chain);
                        if (path !== "") scheduleLoad(path);
                    }
                }
            }

            // Right floating card: children of selected
            Rectangle {
                width: 230
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.margins: 12
                z: 2
                radius: 14
                color: Qt.rgba(1, 1, 1, 0.72)
                border.color: "#e0e0e0"
                visible: treeData !== null
                clip: true

                // 反馈轮8#3:同左卡——滚轮不穿透到画布缩放
                WheelHandler { }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 8

                    // Unindexed hint (gray-segment click)
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: root.showUnindexedHint ? 58 : 0
                        Layout.maximumHeight: root.showUnindexedHint ? 58 : 0
                        radius: 8
                        color: "#fdf0e7"
                        visible: root.showUnindexedHint
                        clip: true

                        Text {
                            anchors.fill: parent
                            anchors.margins: 8
                            text: rootVolume
                                  ? "该盘有 " + formatBytes(rootVolume.unindexed_bytes)
                                    + " 未索引(排除路径或未扫描)。可到设置页调整扫描范围。"
                                  : ""
                            font.pixelSize: 10; color: "#c9825f"
                            wrapMode: Text.WordWrap
                        }
                    }

                    Text { text: "子目录 · 按大小"; font.pixelSize: 12; font.bold: true }
                    Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8"; Layout.bottomMargin: 4 }

                    // 反馈轮14#4:真空目录的占位——外环被截断的节点补拉
                    // 后仍空,才显示"无子目录"(不再是无声空白)。
                    Text {
                        visible: childList.count === 0 && !root.drillPending
                        Layout.topMargin: 10
                        text: "（无子目录）"
                        font.pixelSize: 11; color: "#8b95a0"
                    }

                    // Children list — 反馈轮6#7/#9:ListView 虚拟化(旧
                    // Repeater 首次点击一次性实例化全部子行 → 卡顿的元
                    // 凶),行高 46 + 顶部留白;悬停只换底色,不再上移
                    // (旧 Translate 上移会被卡片 clip 裁掉上缘)。
                    ListView {
                        id: childList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 4
                        topMargin: 4
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        model: {
                            root.treeVersion;   // 反馈轮14#4:原地并入的子树也要刷新
                            var node = selectedNode();
                            return node ? (node.children || []) : [];
                        }

                        delegate: Rectangle {
                            width: childList.width
                            height: 46
                            radius: 8
                            color: ma2.containsMouse ? "#eef5f1" : "transparent"

                            Column {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                anchors.topMargin: 7
                                spacing: 4

                                RowLayout {
                                    width: parent.width
                                    Text {
                                        text: modelData.name
                                        font.pixelSize: 11; font.bold: true
                                        color: "#2b323c"
                                        elide: Text.ElideMiddle
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        text: formatBytes(modelData.bytes)
                                        font.pixelSize: 10; color: "#59626d"
                                        font.features: ({ "tnum": 1 })
                                    }
                                }
                                // Bar — share of the SELECTED node's bytes
                                Rectangle {
                                    width: {
                                        var p = selectedNode();
                                        var denom = p ? p.bytes : 0;
                                        return denom > 0
                                            ? Math.min(parent.width, (modelData.bytes / denom) * parent.width)
                                            : 0;
                                    }
                                    height: 3; radius: 2
                                    color: "#2e8a76"; opacity: 0.6
                                }
                            }
                            MouseArea {
                                id: ma2
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    // Click child → extend chain
                                    var nc = selectedChain.slice();
                                    nc.push(index);
                                    selectedChain = nc;
                                    canvas.requestPaint();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Hit-test the chain at canvas coords (full circle, flat lookup).
    function hitChain(x, y) {
        if (!treeData) return null;
        var g = geom();
        var dx = x - g.cx;
        var dy = y - g.cy;
        var r = Math.sqrt(dx * dx + dy * dy);
        if (r < g.base || r > g.maxR) return null;  // hub or outside
        var depth = Math.floor((r - g.base) / g.ringW);
        if (depth < 0 || depth >= 8) return null;

        var angle = Math.atan2(dy, dx);
        if (angle < 0) angle += Math.PI * 2;
        for (var i = 0; i < flatSegs.length; i++) {
            var s = flatSegs[i];
            if (s.depth !== depth) continue;
            if (angle >= s.a0 && angle < s.a1) {
                return s.key === "" ? [] : s.key.split("/").map(Number);
            }
        }
        return null;
    }

    function formatBytes(bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1048576) return (bytes / 1024).toFixed(1) + " KB";
        if (bytes < 1073741824) return (bytes / 1048576).toFixed(1) + " MB";
        if (bytes < 1099511627776) return (bytes / 1073741824).toFixed(1) + " GB";
        return (bytes / 1099511627776).toFixed(1) + " TB";
    }
}
