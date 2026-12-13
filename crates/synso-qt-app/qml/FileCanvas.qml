import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// FileCanvas: toolbar (nav/title/search) + virtual-scrolling file list.
// The search box switches FileModel between browse and search modes.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    clip: true

    // Expose the ListView's currentIndex for DetailPanel
    property alias currentRow: listView.currentIndex

    // 反馈轮12#5:标题随类别——全部图片/全部视频/…(搜索态显示搜索词)
    function scopeTitle() {
        if (fileModel.searchMode) return "搜索: " + fileModel.query;
        try {
            var s = JSON.parse(fileModel.scopeJson || '{"kind":"all"}');
            if (s.kind === "byType" && s.value) {
                var t = s.value.t;
                if (t === "image") return "全部图片";
                if (t === "video") return "全部视频";
                if (t === "audio") return "全部音频";
                if (t === "doc") return "全部文档";
            }
        } catch (e) {}
        return "全部文件";
    }

    // 反馈轮12#6:图片类别走瀑布流(非搜索排序表)
    function scopeIsImage() {
        try {
            var s = JSON.parse(fileModel.scopeJson || '{"kind":"all"}');
            return s.kind === "byType" && s.value && s.value.t === "image";
        } catch (e) { return false; }
    }

    // ── 音频页播放(反馈轮13#5) ──
    function scopeIsAudio() {
        try {
            var s = JSON.parse(fileModel.scopeJson || '{"kind":"all"}');
            return s.kind === "byType" && s.value && s.value.t === "audio";
        } catch (e) { return false; }
    }
    readonly property bool audioMode: scopeIsAudio()
    property string playingPath: ""     // 正在播放(或暂停中)的文件路径
    property bool playingState: false   // 轮询 MCI 的播放态
    // MCI 是系统侧单流,Qt 拿不到事件——250ms 轮询模式(反馈轮13#5)
    Timer {
        interval: 250
        running: root.playingPath !== "" && root.visible
        repeat: true
        onTriggered: if (bridge) root.playingState = bridge.audioIsPlaying()
    }
    function togglePlay(p) {
        if (!bridge || p === "") return;
        if (root.playingPath === p) {
            // 同一行:播放↔暂停(反馈轮15#5:resume 不到暂停流时重播本曲,
            // 不再由 C++ 猜上一首)
            if (root.playingState) {
                bridge.audioPause();
                root.playingState = false;
            } else if (!bridge.audioResume()) {
                bridge.audioPlay(p);
            }
        } else {
            // 换曲:A 停,B 播(audioPlay 内部先 close 旧流)
            root.playingPath = p;
            root.playingState = true;
            bridge.audioPlay(p);
        }
    }
    // 反馈轮15#5:MCI 打不开的格式(m4a/ogg 等)——立刻清掉"当前播放"
    // 状态,按钮不再假绿、也不会接着播上一首。
    Connections {
        target: bridge
        function onAudioPlayFailed(path) {
            if (path === root.playingPath) {
                root.playingPath = "";
                root.playingState = false;
            }
        }
    }

    // ── 瀑布流布局状态(反馈轮15#1/#2/#3 重写) ──
    // 卡片宽度固定 220(用户拍板:宽度固定、高度随图片比例自适应),
    // 列数 = 按宽度取整,余量两侧平分(居中,不右侧独吞)。
    // 存纵横比(aspect = 高/宽)不存像素高——旧存高在窗口宽度变化、
    // 列宽摊算后全部过期,排布用的旧高和渲染的新高不一致 → 卡片重叠。
    readonly property bool imageMode: scopeIsImage()

    // 反馈轮20#2:视频页也走瀑布流(封面=MF 取帧,悬停播预览),
    // galleryMode = 图片或视频(共用瀑布流那一套布局/虚拟化/滚轮)。
    function scopeIsVideo() {
        try {
            var s = JSON.parse(fileModel.scopeJson || '{"kind":"all"}');
            return s.kind === "byType" && s.value && s.value.t === "video";
        } catch (e) { return false; }
    }
    readonly property bool videoMode: scopeIsVideo()
    readonly property bool galleryMode: imageMode || videoMode
    // 视频封面未到时按 16:9 摆位(图片默认 1.25)
    readonly property real wfDefAspect: videoMode ? 0.5625 : 1.25

    // 反馈轮20#2:视频瀑布流状态——封面帧/悬停帧到货 bump 版本换图;
    // wfHoverFileId 标记当前悬停卡,只有它的 URL 跟悬停帧版本走。
    property int wfPosterVer: 0
    property int wfFrameVer: 0
    property int wfHoverFileId: -1
    Connections {
        target: bridge
        function onVideoFrameReady(id, hover) {
            if (hover) { if (id === root.wfHoverFileId) root.wfFrameVer++; }
            else root.wfPosterVer++;
        }
    }
    readonly property real wfCardWidth: 220    // 固定卡片宽
    readonly property real wfGap: 12
    // 未加载时的默认纵横比(见 galleryMode 处声明:视频 16:9 / 图片 1.25)
    property var wfAspects: ({})   // row -> 图片纵横比 h/w
    property var wfFailed: ({})    // 反馈轮18#4:row -> 图片加载失败(重排跳过不占位)
    property var wfPos: ({})       // row -> {x, y}
    property real wfUsedWidth: 0   // 实际铺用宽(居中偏移用)
    property real wfTotalHeight: 0
    property int wfPosVersion: 0
    // 反馈轮16#1:QML var 属性改"内容"不触发通知——wfAspects[index]=a
    // 后 height 绑定根本不会重算(卡高全停在默认 1.25,上下白边)。
    // 版本号是老套路(同 wfPosVersion):wfCardH 先读它,height 绑定
    // 依赖它,图量出真实比例后 bump 一次,高度与排布立刻跟着变。
    property int wfSizeVersion: 0
    // 反馈轮17#1:滚动跟手三件套——
    // ① 每张图 Ready 不再立刻全表重排(几千行 O(n)×每图一次,滚动中
    //    就是持续的整表重算+全卡动画):改 120ms 防抖,一撮图合并成
    //    一次重排;② nearView 不再直读 contentY(逐帧全委托重估),
    //    改读量化视口带 wfViewBand,滚动中只有跨带才重估;
    // ③ 重排位移动画在滚动进行中禁用(卡片钉住,松手后才滑入)。
    property int wfViewBand: 0
    Timer {
        id: wfLayoutDebounce
        interval: 120
        onTriggered: if (root.galleryMode) root.wfRelayout()
    }

    // ── 反馈轮18#6:切页回来还原滚动位置 ──
    // ── 反馈轮19#2:升级为"按页面记忆" ──
    // 轮18只存一个 savedScrollY:图片页滚到 5000 → 切到视频页(重置回
    // 顶)→ 回图片页,还的是视频页的 0。现在按"类别+排序+搜索词"分键
    // 存一张表:每个页面各自记各自的,切走再回来各回各位。
    // 写入侧全部过 contentHeight 闸门——模型重置拆委托时 contentHeight
    // 塌 0、contentY 被钳回 0,那次钳制"不是用户滚出来的",不记,才不会
    // 把记住的位置冲掉。
    property var savedScrollByScope: ({})
    property string liveScrollKey: ""   // 当前正在记录位置的键
    Component.onCompleted: liveScrollKey = scrollKey()
    function scrollKey() {
        if (fileModel.searchMode)
            return fileModel.scopeJson + "|q:" + fileModel.query
                 + "|" + fileModel.searchSortKey + ":" + (fileModel.searchSortDesc ? "d" : "a");
        return fileModel.scopeJson + "|" + fileModel.sortKey + ":" + (fileModel.sortDesc ? "d" : "a");
    }
    // 记一拍当前位置(不查 visible;隐藏前一瞬的收尾保存用它)
    function saveScrollSnapshot() {
        var v = root.galleryMode ? waterfall : listView;
        if (v.contentHeight <= v.height + 8) return;   // 塌掉中的钳制不记
        savedScrollByScope[liveScrollKey] = v.contentY;
    }
    function saveLiveScroll() { if (root.visible) saveScrollSnapshot() }
    // 还原驱动:目标位置可能很深(几十屏),模型重置后只装了第一页——
    // 每 50ms 喂一页(loadMore 只放宽可见行数,数据仍按需取,便宜),
    // 内容长够再把 contentY 一次放过去。行数喂尽仍不够(文件变少了)
    // 就落在底部,不空转。
    Timer {
        id: scrollRestore
        interval: 50
        repeat: true
        property real targetY: 0
        property int ticks: 0
        onTriggered: {
            var v = root.galleryMode ? waterfall : listView;
            ticks++;
            if (v.moving) return;                    // 拖拽中不还,等手松
            if (targetY <= 0 || v.contentHeight >= targetY + v.height) {
                v.contentY = Math.min(targetY,
                                      Math.max(0, v.contentHeight - v.height));
                stop();
                return;
            }
            var before = fileModel.rowCount();
            fileModel.loadMore();
            // 喂进了新页且没超次数上限 → 等下一拍看内容高度;喂不动了
            // (全部行已在)直接落底部收工。
            if (fileModel.rowCount() > before && ticks < 120) return;
            v.contentY = Math.max(0, v.contentHeight - v.height);
            stop();
        }
    }
    function beginScrollRestore() {
        // 页面隐藏期间发生的重置先不还——委托没实例化、contentHeight
        // 恒为 0,还原会空转;重新可见时 onVisibleChanged 再启动。
        if (!root.visible) return;
        scrollRestore.targetY = savedScrollByScope[liveScrollKey] || 0;
        scrollRestore.ticks = 0;
        scrollRestore.restart();
    }
    onVisibleChanged: {
        if (visible) {
            beginScrollRestore()
        } else {
            // 隐藏时最后一记兜底(此时委托还没拆,contentY 仍是真值)
            saveScrollSnapshot()
            // 反馈轮20#2:页面藏起=委托全拆,悬停预览显式收流
            wfHoverFileId = -1;
            if (videoMode) bridge.videoHoverStop();
        }
    }

    function wfCardH(rowIdx) {
        wfSizeVersion;  // 依赖锚点:内容变了 bump 它,调用方绑定才重算
        var a = wfAspects[rowIdx];
        if (a === undefined) a = wfDefAspect;
        // 反馈轮15#2/#3:细长图(色条/长截图,纵横比 1:50+)会把卡片撑到
        // 几千像素高——列高爆炸,后续卡片被推到远超视口之外,看起来就是
        // "空白/新内容不渲染/重叠"。夹在 [0.5, 2.2],超限图在卡内
        // PreserveAspectFit 留白显示。
        if (a < 0.5) a = 0.5;
        if (a > 2.2) a = 2.2;
        return (wfCardWidth - 4) * a + 4;
    }

    function wfRelayout() {
        var cols = Math.max(1, Math.floor((width - wfGap) / (wfCardWidth + wfGap)));
        wfUsedWidth = cols * (wfCardWidth + wfGap) - wfGap;
        var colH = [];
        for (var c = 0; c < cols; c++) colH.push(0);
        var n = fileModel.rowCount();
        for (var i = 0; i < n; i++) {
            // 反馈轮18#4:加载失败的行不参与排布、不占位(委托的
            // visible 绑定看 wfPos,undefined 即整卡隐藏);索引等
            // 下次扫描自愈,页面不再留 × 占位卡。
            if (wfFailed[i]) { wfPos[i] = undefined; continue; }
            var col = 0;
            for (var k = 1; k < cols; k++) if (colH[k] < colH[col]) col = k;
            wfPos[i] = { x: wfGap + col * (wfCardWidth + wfGap), y: colH[col] };
            colH[col] += wfCardH(i) + wfGap;
        }
        var maxH = 0;
        for (var m = 0; m < cols; m++) maxH = Math.max(maxH, colH[m]);
        wfTotalHeight = maxH;
        wfPosVersion++;
    }

    // 反馈轮14#1:进图片页重排;宽度和行数变化都触发重排
    // (totalCountChanged 兜底所有行到达路径:reset/insert/翻页)。
    // 反馈轮19#2:不再手动 contentY=0——那一下会经 onContentYChanged
    // 把"换键后"的旧高度闸门骗过、用 0 冲掉刚记住的位置;滚动位置
    // 全权交给还原驱动(没有记忆时它落在 0,等效于从顶开始)。
    onGalleryModeChanged: if (galleryMode) wfRelayout()
    onWidthChanged: if (galleryMode) wfRelayout()
    Connections {
        target: fileModel
        function onRowsInserted() { if (root.galleryMode) root.wfRelayout() }
        function onTotalCountChanged() { if (root.galleryMode) root.wfRelayout() }
        // 反馈轮19#2:任何会触发 reload 的键先变——信号在 reload() 之前
        // 发,此刻 contentY 还是旧页面的真值,先把旧位置记走再换键。
        function onScopeJsonChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onQueryChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onSearchModeChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onSortKeyChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onSortDescChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onSearchSortKeyChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onSearchSortDescChanged() { root.saveScrollSnapshot(); root.liveScrollKey = root.scrollKey() }
        function onModelReset() {
            root.wfAspects = {};
            root.wfFailed = {};
            root.wfPos = {};
            if (root.galleryMode) root.wfRelayout();
            // 反馈轮19#2:换类别/换页回来,滚回各自记下的位置
            root.beginScrollRestore();
            // 反馈轮20#2:模型重置会拆掉全部委托(悬停事件随之丢失),
            // 预览流必须显式收掉,不然工作线程白解码到天荒地老
            root.wfHoverFileId = -1;
            if (root.videoMode) bridge.videoHoverStop();
        }
    }

    // 反馈轮5#2:可调列宽(创建/修改时间/大小三列,名称列吃剩余宽度)
    // 反馈轮18#1:时间到分钟后加宽 104→132,放下 yyyy-MM-dd hh:mm
    property real sizeColWidth: 78
    property real mtimeColWidth: 132
    property real ctimeColWidth: 132

    // 反馈轮4#3:启动竞态兜底——若引擎 filesChanged 在列表就绪前错过,
    // 列表会一直空白;延迟两次重拉(引擎慢启动/首开 DB 忙时覆盖)。
    Timer {
        interval: 1500
        running: true
        repeat: false
        onTriggered: if (fileModel.totalCount === 0) fileModel.reload()
    }
    Timer {
        interval: 4500
        running: true
        repeat: false
        onTriggered: if (fileModel.totalCount === 0) fileModel.reload()
    }
    // 反馈轮9#2:引擎慢启动兜底——两个固定延时的兜底计时器都放过之后
    // 引擎才 open 完(冷盘/DB 忙)的窗口期,靠 statsChanged(引擎 open
    // 完成的可靠信号)再补拉一次,列表不再停在空白。
    Connections {
        target: bridge
        function onStatsChanged() {
            if (fileModel.totalCount === 0) fileModel.reload();
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 8
        spacing: 0

        // ── Toolbar ──
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            spacing: 10

            // 反馈轮10#3:去掉无功能的前进/后退占位按钮

            Text {
                text: root.scopeTitle()
                font.pixelSize: 14; font.bold: true
            }
            Text {
                text: fileModel.totalCount + " 条"
                font.pixelSize: 11; color: "#8b95a0"
            }

            Item { Layout.fillWidth: true }

            AppTextField {
                id: searchBox
                Layout.preferredWidth: 200
                placeholderText: "搜索文件名…"
                onTextChanged: {
                    // Debounce handled in FileModel.setQuery
                    fileModel.query = text
                }
                onAccepted: fileModel.query = text
            }
        }

        // ── Column headers (click to sort) ──
        // 反馈轮5#1:三态循环 不排序(-1) → 升 → 降 → 不排序。默认只有
        // 修改时间是倒序,其他列都是不排序。搜索模式下 -1 = 相关度。
        // 反馈轮5#2:大小/修改时间两列可拖左缘调宽。
        // 反馈轮7#2:表头条与工具栏拉开 12px,底色加深到 #edf1f6、字重
        // 加大——上一轮 #f4f6f9 在白玻璃底上几乎看不出变化。
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 36
            Layout.topMargin: 12
            Layout.bottomMargin: 8
            radius: 8
            color: "#edf1f6"
            border.color: "#dbe2ec"
            border.width: 1
            visible: !root.galleryMode

            RowLayout {
                anchors.fill: parent
                spacing: 0

                component SortHeader : Item {
                    id: hdr
                    property string label
                    property int key
                    property real colWidth: -1
                    readonly property int activeKey: fileModel.searchMode
                        ? fileModel.searchSortKey : fileModel.sortKey
                    readonly property bool activeDesc: fileModel.searchMode
                        ? fileModel.searchSortDesc : fileModel.sortDesc
                    implicitWidth: colWidth > 0 ? colWidth : hdrTxt.implicitWidth + arrowTxt.implicitWidth + 30
                    height: 36

                    signal widthDragged(real dx)

                    // 分格底色:激活列青瓷浅底,悬停浅灰底
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 2
                        radius: 6
                        color: hdr.activeKey === hdr.key ? "#dcece6"
                             : (hdrMa.containsMouse ? "#e2e8f1" : "transparent")
                    }
                    Text {
                        id: hdrTxt
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: hdr.label
                        font.pixelSize: 11
                        font.bold: true
                        color: hdr.activeKey === hdr.key ? "#1f6455" : "#4a5560"
                        font.letterSpacing: 0.5
                    }
                    Text {
                        id: arrowTxt
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: hdr.activeKey === hdr.key
                              ? (hdr.activeDesc ? "▼" : "▲") : ""
                        font.pixelSize: 8
                        color: "#2e8a76"
                    }
                    // 反馈轮8#6:固定宽列的左缘分隔线(名称列吃剩余宽,
                    // 不画;与行内分隔线对齐)
                    Rectangle {
                        visible: hdr.colWidth > 0
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.topMargin: 6
                        anchors.bottomMargin: 6
                        width: 1
                        color: "#dfe5ec"
                    }
                    MouseArea {
                        id: hdrMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            var inSearch = fileModel.searchMode;
                            function set(k, d) {
                                if (inSearch) {
                                    fileModel.searchSortKey = k;
                                    fileModel.searchSortDesc = d;
                                } else {
                                    fileModel.sortKey = k;
                                    fileModel.sortDesc = d;
                                }
                            }
                            if (hdr.activeKey !== hdr.key) {
                                // 首次点击:名称升序,其他降序
                                set(hdr.key, hdr.key !== 0);
                            } else if (!hdr.activeDesc) {
                                set(hdr.key, true);       // 升 → 降
                            } else {
                                set(-1, false);           // 降 → 不排序
                            }
                        }
                    }
                    // 左缘拖动调宽条(反馈轮5#2)。反馈轮8#6:mouse.x 是
                    // 相对坐标,列宽一变、句柄跟着挪,相对差恒为零——旧实现
                    // 拖一下就锁死不跟鼠标。改算 FileCanvas 根坐标下的光标
                    // 位置(几何重排不影响场景坐标),取逐次差值。
                    MouseArea {
                        visible: hdr.colWidth > 0
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        width: 8
                        hoverEnabled: true
                        cursorShape: Qt.SizeHorCursor
                        property real prevSceneX: 0
                        function cursorSceneX(m) {
                            return mapToItem(root, 0, 0).x + m.x;
                        }
                        onPressed: function(mouse) { prevSceneX = cursorSceneX(mouse) }
                        onPositionChanged: function(mouse) {
                            if (!pressed) return;
                            var now = cursorSceneX(mouse);
                            hdr.widthDragged(now - prevSceneX);
                            prevSceneX = now;
                        }
                    }
                }

                SortHeader { label: "文件名"; key: 0; Layout.fillWidth: true }
                SortHeader {
                    // 反馈轮17#2:创建时间列(默认按它倒序,看"哪些最新")
                    label: "创建时间"; key: 4
                    colWidth: root.ctimeColWidth
                    onWidthDragged: root.ctimeColWidth = Math.max(84, root.ctimeColWidth - dx)
                }
                SortHeader {
                    label: "修改时间"; key: 3
                    colWidth: root.mtimeColWidth
                    onWidthDragged: root.mtimeColWidth = Math.max(84, root.mtimeColWidth - dx)
                }
                SortHeader {
                    label: "大小"; key: 2
                    colWidth: root.sizeColWidth
                    onWidthDragged: root.sizeColWidth = Math.max(54, root.sizeColWidth - dx)
                }
            }
        }

        // ── Paged file list(反馈轮5#3) ──
        // 模型只暴露已加载行(每页 200),滚到接近底部自动 loadMore 追加
        // 下一页;totalCount 仍是全量。ensureCached 的 200 行窗口缓存
        // 继续按需取数。
        // 反馈轮18#6:外面包一层 Item,放 NoButton 覆盖 MouseArea 接管
        // 滚轮(Flickable 自带的滚轮处理会先吃掉事件,子级 WheelHandler
        // 根本收不到——覆盖层 MouseArea 才拦得住),一格 ×3。
        // wrapper 自身按模式显隐——ColumnLayout 跳过不可见子项,两个
        // wrapper(表格/瀑布流)才不会各占半格。
        Item {
            visible: !root.galleryMode
            Layout.fillWidth: true
            Layout.fillHeight: true

            ListView {
                id: listView
                anchors.fill: parent
                clip: true
                cacheBuffer: 600
                model: fileModel
                currentIndex: -1  // 反馈轮3#3:默认不选,详情栏不出现
                boundsBehavior: Flickable.StopAtBounds
                visible: !root.galleryMode
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                onContentYChanged: {
                    // 反馈轮18#6起随手记;反馈轮19#2 改按页面分键记
                    // (保存函数自带 contentHeight 闸门:重置塌掉时的
                    // 钳制不记,冲不掉记住的位置)。
                    root.saveLiveScroll();
                    if (contentY + height > contentHeight - 320) {
                        fileModel.loadMore();
                    }
                }
                onDragEnded: {
                    if (contentY + height > contentHeight - 320) {
                        fileModel.loadMore();
                    }
                }

            delegate: Rectangle {
                id: rowDel
                width: listView.width
                height: 30
                // 反馈轮13#5:本行是否为当前播放曲
                readonly property string rowPath: String(path || "")
                readonly property bool isThisPlaying: root.playingPath === rowPath
                readonly property bool isPlayingNow: isThisPlaying && root.playingState
                // 反馈轮5#2:斑马纹 + 行分隔线,不再"看着一片"
                color: ListView.isCurrentItem ? "#e8f5f0"
                     : (ma.containsMouse ? "#f0f6f3"
                       : (index % 2 === 0 ? "#f7f9fb" : "transparent"))

                // Selection's celadon left bar (B2 §4)
                Rectangle {
                    visible: ListView.isCurrentItem
                    width: 3; height: parent.height - 6
                    y: 3
                    color: "#2e8a76"
                }

                // 行底分隔线(反馈轮5#2)
                Rectangle {
                    anchors.bottom: parent.bottom
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 1
                    color: "#f0f2f5"
                }

                // 反馈轮14#3:行级 MouseArea 必须声明在 RowLayout 之前——
                // 后声明的兄弟盖在上面,放后面会偷走播放按钮的点击
                // (音频页点播放没反应)。现在按钮(在 RowLayout 内)在上层
                // 先收点击,文本区不收鼠标、落到这里做行选中。
                MouseArea {
                    id: ma
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: listView.currentIndex = index
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: 8

                    // 播放/暂停按钮列(反馈轮13#5,仅音频页)
                    Item {
                        visible: root.audioMode
                        Layout.preferredWidth: 30
                        Layout.fillHeight: true
                        Rectangle {
                            anchors.centerIn: parent
                            width: 20; height: 20; radius: 10
                            color: rowDel.isThisPlaying ? "#2e8a76" : "#eef2f5"
                            // 三角(待播)/ 双竖条(播放中 → 按下变暂停)
                            Canvas {
                                id: playIcon
                                anchors.centerIn: parent
                                width: 10; height: 10
                                onPaint: {
                                    var ctx = getContext("2d");
                                    ctx.clearRect(0, 0, width, height);
                                    ctx.fillStyle = rowDel.isThisPlaying ? "#ffffff" : "#2e8a76";
                                    if (rowDel.isPlayingNow) {
                                        // 播放中图标 = 双竖条(按它即暂停)
                                        ctx.fillRect(1, 0, 3, 10);
                                        ctx.fillRect(6, 0, 3, 10);
                                    } else {
                                        ctx.beginPath();
                                        ctx.moveTo(2, 0);
                                        ctx.lineTo(9, 5);
                                        ctx.lineTo(2, 10);
                                        ctx.closePath();
                                        ctx.fill();
                                    }
                                }
                                // 状态变化时重画(播放↔暂停图标切换)
                                Connections {
                                    target: root
                                    function onPlayingPathChanged() { playIcon.requestPaint() }
                                    function onPlayingStateChanged() { playIcon.requestPaint() }
                                }
                                Component.onCompleted: requestPaint()
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.togglePlay(rowPath)
                        }
                    }
                    Text {
                        text: name || ""
                        font.pixelSize: 12
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    // 反馈轮8#6:列分隔线,与表头分隔对齐
                    Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; Layout.topMargin: 5; Layout.bottomMargin: 5; color: "#e4e9f0" }
                    // 反馈轮17#2:创建时间列(默认排序列)
                    Text {
                        text: ctimeText || ""
                        font.pixelSize: 11; color: "#59626d"
                        font.features: ({ "tnum": 1 })
                        Layout.preferredWidth: root.ctimeColWidth - 13
                    }
                    Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; Layout.topMargin: 5; Layout.bottomMargin: 5; color: "#e4e9f0" }
                    // 反馈轮9#9:列序 修改时间在前、内容左对齐
                    Text {
                        text: mtimeText || ""
                        font.pixelSize: 11; color: "#8b95a0"
                        font.features: ({ "tnum": 1 })
                        Layout.preferredWidth: root.mtimeColWidth - 13
                    }
                    Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; Layout.topMargin: 5; Layout.bottomMargin: 5; color: "#e4e9f0" }
                    Text {
                        text: sizeText || ""
                        font.pixelSize: 11; color: "#59626d"
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: root.sizeColWidth - 13
                    }
                }
            }
            }

            // 反馈轮18#6:NoButton 不拦点击(行选中/悬停照旧),只拦滚轮;
            // 标准档位 ±120 → ×3 ≈ 360px ≈ 12 行,直接定 contentY 无惯性。
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                visible: !root.galleryMode
                onWheel: function(wheel) {
                    wheel.accepted = true
                    var maxy = Math.max(0, listView.contentHeight - listView.height)
                    var ny = listView.contentY - wheel.angleDelta.y * 3
                    listView.contentY = Math.max(0, Math.min(maxy, ny))
                }
            }
        }

        // ── 图片瀑布流(反馈轮12#6) ──
        // 纯 QML 版:等宽多列、按各图纵横比排到最短列;缩略由
        // sourceSize.width 限制解码成本(真·缩略图管线在后续计划)。
        // 反馈轮18#6:外层 Item + NoButton 覆盖 MouseArea 接管滚轮
        // (Flickable 内置滚轮处理先吃事件,WheelHandler 收不到),一格 ×3。
        // wrapper 按模式显隐(见上方表格 wrapper 注释)。
        Item {
            visible: root.galleryMode
            Layout.fillWidth: true
            Layout.fillHeight: true

            Flickable {
                id: waterfall
                visible: root.galleryMode
                anchors.fill: parent
                clip: true
                contentHeight: wfContent.height
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            onContentYChanged: {
                // 反馈轮17#1:量化视口带(每 256px 一档)——nearView 的
                // 重估从逐帧降到跨档;±800 余量远大于档宽,不会漏载。
                root.wfViewBand = Math.floor(contentY / 256);
                // 反馈轮19#2:滚动位置按页面分键随手记(见 listView)
                root.saveLiveScroll();
                // 反馈轮15#3:图片页预载边加大(图片解码贵,提前两屏拉行)
                if (contentY + height > contentHeight - 600) {
                    fileModel.loadMore();
                }
            }

            Item {
                id: wfContent
                width: waterfall.width
                height: root.wfTotalHeight
                // 固定卡宽下的余量两侧平分(反馈轮15#1)
                x: Math.max(0, (waterfall.width - root.wfUsedWidth) / 2)

                Repeater {
                    model: fileModel

                    // 反馈轮13#3:卡片本体 + 底部阴影层;选中强浮起、
                    // 悬停弱浮起;卡片之间由 wfGap 分隔,不重叠;无文件名。
                    delegate: Item {
                        id: wfCell
                        // 反馈轮14#1:没有位置的行不显示(布局未跑时禁止
                        // 全部堆在 (0,0) 顶出一张的假象)。
                        // 反馈轮20#1:必须锚 wfPosVersion——wfPos[i] 是
                        // var 键写,不通知;解码失败的行被 relayout 置
                        // undefined 后 visible 不重估,卡片塌到 (0,0)
                        // 露着加载圈叠在正常卡片上(幽灵卡根因)。
                        visible: { root.wfPosVersion; root.wfPos[index] !== undefined }
                        // 重排动画(反馈轮13#1):窗口变宽/新图定高时
                        // 卡片滑到新位置,而不是瞬跳。
                        // 反馈轮17#1:滚动进行中禁用——重排的位移动画和
                        // 手指较劲,就是"不跟手"的来源之一;松手后恢复。
                        x: { root.wfPosVersion; var p = root.wfPos[index]; return p ? p.x : 0 }
                        y: { root.wfPosVersion; var p = root.wfPos[index]; return p ? p.y : 0 }
                        // 反馈轮15#1:宽度固定;高度 = 宽 × 纵横比(绑定随
                        // wfAspects 变化,排布与渲染永远同一份高度 → 不重叠)
                        width: root.wfCardWidth
                        height: root.wfCardH(index)
                        Behavior on x { enabled: !waterfall.moving; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                        Behavior on y { enabled: !waterfall.moving; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                        z: isSel ? 2 : 1

                        readonly property bool isSel: listView.currentIndex === index

                        // 视口 ±800px 才解码,滚远即卸载(反馈轮12#6;
                        // 反馈轮15#3 余量加大,翻页后新卡不至于先白后图)
                        // 反馈轮17#1:读量化视口带(不直读 contentY)——
                        // 滚动的每一帧不再触发全部委托重估。
                        property bool nearView: {
                            root.wfViewBand;       // 跨带(256px)才重估
                            root.wfPosVersion;     // 重排后位置变化也要重估
                            var top = root.wfViewBand * 256;
                            var yy = y;
                            return yy > top - 800
                                && yy < top + waterfall.height + 800;
                        }
                        property string imgSource: path
                            ? ("file:///" + String(path).replace(/\\/g, "/")) : ""

                        // 反馈轮20#2:视频卡的文件 id / 路径 / 悬停态
                        // (封面与预览帧都按 id 走 image://vposter)
                        readonly property int cardFileId: typeof fileId !== "undefined" ? fileId : -1
                        readonly property string cardPath: path || ""
                        property bool hovering: false
                        // 停留 600ms 才起播预览(路过扫过不打扰)
                        Timer {
                            id: wfHoverArm
                            interval: 600
                            onTriggered: {
                                if (root.videoMode && wfCell.hovering) {
                                    root.wfHoverFileId = wfCell.cardFileId;
                                    bridge.videoHoverStart(wfCell.cardFileId,
                                                           wfCell.cardPath);
                                }
                            }
                        }
                        // 卡滚出近视口(卸载内容)时同样要收预览——委托拆掉
                        // 不会有 mouse-leave 事件,不收就一直白解码
                        onNearViewChanged: {
                            if (!nearView && root.videoMode && hovering) {
                                hovering = false;
                                if (root.wfHoverFileId === cardFileId)
                                    root.wfHoverFileId = -1;
                                bridge.videoHoverStop();
                            }
                        }

                        // 卡片完整内容(阴影 + 本体 + 交互),由下方 Loader
                        // 按需实例化。声明在委托 Item 里(资源子对象,不会
                        // 被直接实例化),index/path/wfCell 照常可见——放
                        // Repeater 层会撞上它的 delegate 默认属性。
                        // 反馈轮19#1:离视口的卡只留一个轻壳(位置+nearView),
                        // 阴影/边框/图片/交互全部按需实例化、滚远销毁。滚动
                        // 加载几千行后不再越来越卡(旧实现 Repeater 全量
                        // 常驻,每行一堆绑定和绘制节点,数量线性涨)。
                        Component {
                            id: wfCardComponent
                            Item {
                                id: wfCardBody
                                anchors.fill: parent
                                readonly property bool isSel: wfCell.isSel
                                readonly property real lift: isSel ? 6 : (wfMa.containsMouse ? 3 : 0)

                                // 底部阴影(选中/悬停时才出现,弱→强)
                                Rectangle {
                                    x: 2; y: wfCardBody.lift / 2 + 4
                                    width: wfCardBody.width - 4
                                    height: wfCardBody.height - 4
                                    radius: 12
                                    color: "#1f2b33"
                                    opacity: wfCardBody.isSel ? 0.28 : (wfMa.containsMouse ? 0.14 : 0)
                                    Behavior on opacity { NumberAnimation { duration: 150 } }
                                }

                                // 卡片本体
                                Rectangle {
                                    id: wfCard
                                    anchors.fill: parent
                                    radius: 10
                                    color: "#ffffff"
                                    border.width: wfCardBody.isSel ? 2 : 1
                                    border.color: wfCardBody.isSel ? "#2e8a76"
                                             : (wfMa.containsMouse ? "#9cc3b6" : "#e8ecf1")
                                    clip: true

                                    transform: Translate { y: -wfCardBody.lift }

                                    Image {
                                        id: wfImg
                                        anchors.fill: parent
                                        anchors.margins: 2
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        // 反馈轮17#1:开 Qt 像素图缓存——回滚再滚
                                        // 不重解码(sourceSize 已限宽,单图缓存
                                        // 代价是 220px 缩略,不是原图)。
                                        // 反馈轮20#2:视频帧走提供者、URL 带版本
                                        // 号每帧都变,缓存必须关(330 帧≈百MB)。
                                        cache: !root.videoMode
                                        sourceSize.width: Math.round(root.wfCardWidth)
                                        // 反馈轮20#2:视频卡读 image://vposter
                                        // (p<id>=封面 / h<id>=悬停帧,尾段版本
                                        // 号变了 QML 才会重新取图)。
                                        source: {
                                            if (!root.videoMode) return wfCell.imgSource;
                                            var live = wfCell.hovering
                                                     && root.wfHoverFileId === wfCell.cardFileId;
                                            return "image://vposter/"
                                                 + (live ? "h" : "p") + wfCell.cardFileId
                                                 + "/" + (live ? root.wfFrameVer
                                                               : root.wfPosterVer);
                                        }
                                        onStatusChanged: {
                                            if (status === Image.Ready && implicitWidth > 0) {
                                                // 反馈轮15#2:只存纵横比,高度由
                                                // wfCardH 推导(见根级注释)。
                                                var a = implicitHeight / implicitWidth;
                                                var old = root.wfAspects[index];
                                                if (old === undefined || Math.abs(old - a) > 0.01) {
                                                    root.wfAspects[index] = a;
                                                    // 反馈轮16#1:var 内容突变不通知,
                                                    // bump 版本号让 height 绑定重算
                                                    root.wfSizeVersion++;
                                                    // 反馈轮17#1:重排防抖(120ms)——
                                                    // 逐图全表重排是滚动卡顿主源
                                                    wfLayoutDebounce.restart();
                                                }
                                            } else if (status === Image.Error && !root.videoMode) {
                                                // 反馈轮18#4:解码失败(文件已删/
                                                // 伪图片扩展名)不再留 × 占位卡——
                                                // 标记后防抖重排,整卡从流里消失,
                                                // 索引等下次扫描自愈。
                                                // (视频帧由提供者兜底,不会 Error)
                                                if (!root.wfFailed[index]) {
                                                    root.wfFailed[index] = true;
                                                    wfLayoutDebounce.restart();
                                                }
                                            }
                                        }
                                    }

                                    // 反馈轮20#2:视频卡右下角播放角标
                                    Rectangle {
                                        visible: root.videoMode
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        anchors.margins: 8
                                        width: 30; height: 30; radius: 15
                                        color: wfMa.containsMouse ? "#e05a3a" : "#c022303c"
                                        Behavior on color { ColorAnimation { duration: 120 } }
                                        Text {
                                            anchors.centerIn: parent
                                            text: "▶"
                                            font.pixelSize: 11
                                            color: "#ffffff"
                                        }
                                    }

                                    // 加载中的浅灰提示块
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: 44; height: 44; radius: 22
                                        color: "#f0f3f6"
                                        visible: wfImg.status !== Image.Ready
                                        BusyIndicator {
                                            anchors.centerIn: parent
                                            running: visible
                                            implicitWidth: 26; implicitHeight: 26
                                        }
                                    }
                                }

                                MouseArea {
                                    id: wfMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: listView.currentIndex = index
                                    // 反馈轮20#2:视频卡悬停起播/移开收流
                                    onContainsMouseChanged: {
                                        if (!root.videoMode) return;
                                        wfCell.hovering = containsMouse;
                                        if (containsMouse) {
                                            wfHoverArm.restart();
                                        } else {
                                            wfHoverArm.stop();
                                            if (root.wfHoverFileId === wfCell.cardFileId)
                                                root.wfHoverFileId = -1;
                                            bridge.videoHoverStop();
                                        }
                                    }
                                }
                            }
                        }

                        Loader {
                            anchors.fill: parent
                            active: wfCell.visible && wfCell.nearView
                            sourceComponent: wfCardComponent
                            // 反馈轮20#2:视频卡进视口即取封面(C++ 侧按
                            // 文件 id 去重,每会话每文件只解码一次)
                            onLoaded: if (root.videoMode)
                                bridge.videoRequestPoster(wfCell.cardFileId, wfCell.cardPath)
                        }
                    }
                }
            }
            }

            // 反馈轮18#6:NoButton 不拦卡片的点击/悬停,只拦滚轮;
            // 一格 ×3 ≈ 1.5 张卡高,直接定 contentY 无惯性。
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                visible: root.galleryMode
                onWheel: function(wheel) {
                    wheel.accepted = true
                    var maxy = Math.max(0, waterfall.contentHeight - waterfall.height)
                    var ny = waterfall.contentY - wheel.angleDelta.y * 3
                    waterfall.contentY = Math.max(0, Math.min(maxy, ny))
                }
            }
        }
    }
}
