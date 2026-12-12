import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// CapacityMap: full-page sunburst chart + top bar (title, volume
// picker, breadcrumb) + left path card + right children card.
// The sunburst is a Canvas-drawn 8-ring half-circle (flat edge left,
// arcs right); selected chain highlighted in celadon. Wheel zooms
// (0.6–1.6); double-click drills (re-roots the tree); an unindexed
// gray segment rings a volume root (B2 §6).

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
    property real scaleFactor: 1.0  // wheel zoom, clamped 0.6–1.6
    property bool showUnindexedHint: false

    function loadTree(path) {
        rootPath = path;
        if (!bridge) return;
        // Q_INVOKABLE QString wrapper — an owned copy, nothing to free.
        var json = bridge.capacityTreeJson(path, 8);
        if (json) {
            treeData = JSON.parse(json);
            selectedChain = [];
            showUnindexedHint = false;
            rootVolume = null;
            for (var i = 0; i < volumes.length; i++) {
                if (volumes[i].path === path) { rootVolume = volumes[i]; break; }
            }
            canvas.requestPaint();
        }
    }

    Component.onCompleted: {
        try {
            volumes = JSON.parse(bridge.volumeListJson());
        } catch (e) {
            volumes = [];
        }
        volumeBox.model = volumes.map(function(v) {
            return { label: (v.label || v.path) + " (" + v.path + ")", path: v.path };
        });
        // Default: load from a common root (empty = all)
        loadTree("");
    }

    // The engine's open completes with a statsChanged emission — the
    // creation-time load ran against a closed handle, so catch that
    // moment once.
    Connections {
        target: bridge
        function onStatsChanged() {
            if (!treeData) reload();
        }
    }

    // Page-activation reload: Main.qml calls this when the page becomes
    // current.
    function reload() {
        try {
            volumes = JSON.parse(bridge.volumeListJson());
        } catch (e) {
            volumes = [];
        }
        volumeBox.model = volumes.map(function(v) {
            return { label: (v.label || v.path) + " (" + v.path + ")", path: v.path };
        });
        loadTree(rootPath);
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
    function chainPath(chain) {
        if (!treeData) return "";
        var parts = [treeData.name || ""];
        var node = treeData;
        for (var i = 0; i < chain.length; i++) {
            if (!node.children || chain[i] >= node.children.length) break;
            node = node.children[chain[i]];
            parts.push(node.name || "");
        }
        return parts.filter(function(p) { return p !== ""; }).join("/");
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

                ComboBox {
                    id: volumeBox
                    font.pixelSize: 10
                    Layout.preferredWidth: 170
                    textRole: "label"
                    // model is a plain JS array — index it, don't .get().
                    onActivated: function(index) {
                        loadTree(volumeBox.model[index].path);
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
            }
        }

        // 反馈#5:旭日占满整页,左右卡片浮动覆盖(B2 §6),不再挤占中间。
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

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

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 4

                    Text { text: "路径 · 当前 → 顶层"; font.pixelSize: 12; font.bold: true }
                    Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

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
                                    chain.push({ name: treeData.name || "根", bytes: treeData.bytes });
                                }
                                return chain;
                            }

                            Rectangle {
                                width: parent ? parent.width : 160
                                height: 38
                                radius: 8
                                color: index === pathRepeater.count - 1 ? "#e8f5f0" : "transparent"

                                Column {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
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

            // Center: sunburst canvas fills the page
            Canvas {
                id: canvas
                anchors.fill: parent

                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (!treeData) return;

                    var cy = height / 2;
                    var maxR = (Math.min(width, height) / 2 - 20) * root.scaleFactor;
                    // 反馈#5:半圆包围盒 [cx, cx+maxR] 在页面内水平居中
                    var cx = (width - maxR) / 2;
                    var ringW = maxR / 8;  // 8 rings
                    var base = 20 * root.scaleFactor;

                    // Non-selected colors (soft muted palette)
                    var palette = ["#c8d8e6", "#d4cfc4", "#b8c8d4", "#e0d8cc",
                                   "#c4d0d8", "#d8ccb8", "#bcc8cc", "#d4ccc0"];
                    // Selected chain color (celadon gradient)
                    var selColors = ["#2e8a76", "#3a9783", "#4aa890", "#5cb89d",
                                    "#6fc5aa", "#82d0b7", "#95d9c4", "#a8e1d0"];

                    function drawRing(node, depth, startAngle, endAngle, isSel) {
                        if (depth >= 8) return;
                        var r0 = ringW * depth + base;
                        var r1 = r0 + ringW - 2;
                        var colors = isSel ? selColors : palette;

                        ctx.beginPath();
                        ctx.arc(cx, cy, r1, startAngle, endAngle);
                        ctx.arc(cx, cy, r0, endAngle, startAngle, true);
                        ctx.closePath();
                        ctx.fillStyle = colors[depth % colors.length];
                        ctx.fill();
                        ctx.strokeStyle = "#ffffff";
                        ctx.lineWidth = 1;
                        ctx.stroke();

                        // Children
                        if (!node.children || node.children.length === 0) return;
                        var total = 0;
                        for (var i = 0; i < node.children.length; i++) {
                            total += node.children[i].bytes;
                        }
                        if (total <= 0) return;

                        var angle = startAngle;
                        for (var j = 0; j < node.children.length; j++) {
                            var child = node.children[j];
                            var span = (child.bytes / total) * (endAngle - startAngle);
                            var childSel = isSel && selectedChain[depth] === j;
                            drawRing(child, depth + 1, angle, angle + span, childSel);
                            angle += span;
                        }
                    }

                    // Draw from center outward (half circle: -π/2 to π/2)
                    drawRing(treeData, 0, -Math.PI / 2, Math.PI / 2, true);

                    // Unindexed gray segment (volume root only, B2 §6):
                    // a thin outer ring spanning unindexed/used of the
                    // half-circle.
                    if (rootVolume && rootVolume.used_bytes > 0 &&
                        rootVolume.unindexed_bytes > 0 && selectedChain.length === 0) {
                        var gr0 = ringW * 8 + base + 2;
                        var gr1 = gr0 + ringW * 0.55;
                        var gspan = Math.min(1, rootVolume.unindexed_bytes / rootVolume.used_bytes) * Math.PI;
                        ctx.beginPath();
                        ctx.arc(cx, cy, gr1, -Math.PI / 2, -Math.PI / 2 + gspan);
                        ctx.arc(cx, cy, gr0, -Math.PI / 2 + gspan, -Math.PI / 2, true);
                        ctx.closePath();
                        ctx.fillStyle = root.showUnindexedHint ? "#9aa2ac" : "#b8bcc2";
                        ctx.fill();
                    }

                    // Center hub label
                    ctx.fillStyle = "rgba(255,255,255,0.85)";
                    ctx.beginPath();
                    ctx.arc(cx, cy, Math.max(16, base - 2), -Math.PI / 2, Math.PI / 2);
                    ctx.fill();
                    ctx.strokeStyle = "#2e8a76";
                    ctx.lineWidth = 1.5;
                    ctx.stroke();

                    ctx.fillStyle = "#1f6455";
                    ctx.font = "bold 10px sans-serif";
                    ctx.textAlign = "left";
                    var totalStr = formatBytes(treeData.bytes || 0);
                    ctx.fillText(totalStr, cx + 4, cy - 4);
                }

                WheelHandler {
                    acceptedModifiers: Qt.NoModifier
                    onWheel: function(wheel) {
                        root.scaleFactor = Math.max(0.6, Math.min(1.6,
                            root.scaleFactor - wheel.angleDelta.y * 0.0012));
                        canvas.requestPaint();
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: function(mouse) {
                        // Determine which ring/segment was clicked
                        // (geometry must mirror onPaint exactly).
                        var maxR = (Math.min(canvas.width, canvas.height) / 2 - 20) * root.scaleFactor;
                        var cx = (canvas.width - maxR) / 2;
                        var dx = mouse.x - cx;
                        var dy = mouse.y - canvas.height / 2;
                        var r = Math.sqrt(dx * dx + dy * dy);
                        var ringW = maxR / 8;
                        var base = 20 * root.scaleFactor;
                        var depth = Math.floor((r - base) / ringW);

                        // Gray unindexed ring hit → toggle the hint.
                        if (rootVolume && rootVolume.unindexed_bytes > 0 && selectedChain.length === 0) {
                            var gr0 = ringW * 8 + base + 2;
                            var gr1 = gr0 + ringW * 0.55;
                            if (r >= gr0 && r <= gr1) {
                                root.showUnindexedHint = !root.showUnindexedHint;
                                canvas.requestPaint();
                                return;
                            }
                        }
                        if (depth < 0 || depth >= 8 || !treeData) return;

                        // Determine angle (only right half)
                        var angle = Math.atan2(dy, dx);
                        if (angle < -Math.PI / 2 || angle > Math.PI / 2) return;

                        // Walk the tree to find the segment at this depth
                        var node = treeData;
                        var chain = [];
                        var startAngle = -Math.PI / 2;
                        var endAngle = Math.PI / 2;

                        for (var d = 0; d <= depth; d++) {
                            if (!node.children || node.children.length === 0) break;
                            var total = 0;
                            for (var i = 0; i < node.children.length; i++) {
                                total += node.children[i].bytes;
                            }
                            if (total <= 0) break;

                            var a = startAngle;
                            var found = -1;
                            for (var j = 0; j < node.children.length; j++) {
                                var child = node.children[j];
                                var span = (child.bytes / total) * (endAngle - startAngle);
                                if (angle >= a && angle < a + span) {
                                    found = j;
                                    node = child;
                                    startAngle = a;
                                    endAngle = a + span;
                                    break;
                                }
                                a += span;
                            }
                            if (found < 0) break;
                            chain.push(found);
                        }

                        // Update or extend selection
                        if (chain.length === selectedChain.length &&
                            chain.every(function(v, i) { return v === selectedChain[i]; })) {
                            selectedChain = [];  // Deselect on re-click
                        } else {
                            selectedChain = chain;
                        }
                        canvas.requestPaint();
                    }

                    onDoubleClicked: function(mouse) {
                        // Drill: re-root the tree at the clicked segment.
                        var chain = hitChain(mouse.x, mouse.y);
                        if (chain && chain.length > 0) {
                            var path = chainPath(chain);
                            if (path !== "") loadTree(path);
                        }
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

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 4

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
                    Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

                    // Children list
                    Flickable {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentHeight: childrenCol.height
                        clip: true
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        Column {
                            id: childrenCol
                            width: parent ? parent.width : 200
                            spacing: 3

                            Repeater {
                                model: {
                                    var node = selectedNode();
                                    return node ? (node.children || []) : [];
                                }

                                Rectangle {
                                    width: parent ? parent.width : 200
                                    height: 42
                                    radius: 8
                                    color: ma2.containsMouse ? "#f0f0f0" : "transparent"
                                    border.width: ma2.containsMouse ? 1 : 0
                                    border.color: "#2e8a76"
                                    transform: Translate {
                                        y: ma2.containsMouse ? -2 : 0
                                        Behavior on y { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                                    }

                                    Column {
                                        anchors.fill: parent
                                        anchors.leftMargin: 8
                                        spacing: 1
                                        RowLayout {
                                            width: parent.width
                                            Text {
                                                text: modelData.name
                                                font.pixelSize: 11; font.bold: true
                                                elide: Text.ElideMiddle
                                                Layout.fillWidth: true
                                            }
                                            Text {
                                                text: formatBytes(modelData.bytes)
                                                font.pixelSize: 10; color: "#59626d"
                                                font.features: ({ "tnum": 1 })
                                            }
                                        }
                                        // Bar
                                        Rectangle {
                                            width: Math.min(parent.parent.width - 16, (modelData.bytes / (treeData ? treeData.bytes : 1)) * 200)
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
        }
    }

    // Hit-test the chain at canvas coords (shared by double-click).
    function hitChain(x, y) {
        if (!treeData) return null;
        var dy = y - canvas.height / 2;
        var maxR = (Math.min(canvas.width, canvas.height) / 2 - 20) * scaleFactor;
        var cx = (canvas.width - maxR) / 2;   // mirror onPaint geometry
        var dx = x - cx;
        var r = Math.sqrt(dx * dx + dy * dy);
        var ringW = maxR / 8;
        var base = 20 * scaleFactor;
        var depth = Math.floor((r - base) / ringW);
        if (depth < 0 || depth >= 8) return null;

        var angle = Math.atan2(dy, dx);
        if (angle < -Math.PI / 2 || angle > Math.PI / 2) return null;

        var node = treeData;
        var chain = [];
        var startAngle = -Math.PI / 2;
        var endAngle = Math.PI / 2;
        for (var d = 0; d <= depth; d++) {
            if (!node.children || node.children.length === 0) break;
            var total = 0;
            for (var i = 0; i < node.children.length; i++) {
                total += node.children[i].bytes;
            }
            if (total <= 0) break;
            var a = startAngle;
            var found = -1;
            for (var j = 0; j < node.children.length; j++) {
                var child = node.children[j];
                var span = (child.bytes / total) * (endAngle - startAngle);
                if (angle >= a && angle < a + span) {
                    found = j; node = child;
                    startAngle = a; endAngle = a + span;
                    break;
                }
                a += span;
            }
            if (found < 0) break;
            chain.push(found);
        }
        return chain;
    }

    function formatBytes(bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1048576) return (bytes / 1024).toFixed(1) + " KB";
        if (bytes < 1073741824) return (bytes / 1048576).toFixed(1) + " MB";
        if (bytes < 1099511627776) return (bytes / 1073741824).toFixed(1) + " GB";
        return (bytes / 1099511627776).toFixed(1) + " TB";
    }
}
