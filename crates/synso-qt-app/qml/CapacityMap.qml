import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// CapacityMap: full-page sunburst chart + left path card + right children card.
// The sunburst is a Canvas-drawn 8-ring half-circle (flat edge left, arcs
// right); selected chain highlighted in celadon.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.3)  // very light (sunburst is the background)
    clip: true

    // ── Data ──
    property var treeData: null     // JSON tree from synso_capacity_tree
    property var selectedChain: []  // array of selected node indices per ring
    property string rootPath: ""

    function loadTree(path) {
        rootPath = path;
        if (!bridge || !bridge.m_handle) return;
        var json = bridge.capacityTree(path, 8);
        if (json) {
            treeData = JSON.parse(json);
            bridge.freeString(json);
            selectedChain = [];
            canvas.requestPaint();
        }
    }

    Component.onCompleted: {
        // Default: load from a common root (empty = all)
        loadTree("");
    }

    // ── Layout ──
    RowLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 10

        // Left card: path (current → top)
        Rectangle {
            Layout.preferredWidth: 200
            Layout.fillHeight: true
            radius: 14
            color: Qt.rgba(1, 1, 1, 0.72)
            border.color: "#e0e0e0"
            visible: treeData !== null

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

        // Center: sunburst canvas
        Canvas {
            id: canvas
            Layout.fillWidth: true
            Layout.fillHeight: true

            onPaint: {
                var ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (!treeData) return;

                var cx = 0;           // flat edge at left (x=0)
                var cy = height / 2;
                var maxR = Math.min(width, height) / 2 - 20;
                var ringW = maxR / 8;  // 8 rings

                // Non-selected colors (soft muted palette)
                var palette = ["#c8d8e6", "#d4cfc4", "#b8c8d4", "#e0d8cc",
                               "#c4d0d8", "#d8ccb8", "#bcc8cc", "#d4ccc0"];
                // Selected chain color (celadon gradient)
                var selColors = ["#2e8a76", "#3a9783", "#4aa890", "#5cb89d",
                                "#6fc5aa", "#82d0b7", "#95d9c4", "#a8e1d0"];

                function drawRing(node, depth, startAngle, endAngle, isSel) {
                    if (depth >= 8) return;
                    var r0 = ringW * depth + 20;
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
                var selIdx = selectedChain.length > 0 ? selectedChain[0] : -1;
                drawRing(treeData, 0, -Math.PI / 2, Math.PI / 2, true);

                // Center hub label
                ctx.fillStyle = "rgba(255,255,255,0.85)";
                ctx.beginPath();
                ctx.arc(cx, cy, 18, -Math.PI / 2, Math.PI / 2);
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

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    // Determine which ring/segment was clicked
                    var dx = mouse.x;
                    var dy = mouse.y - canvas.height / 2;
                    var r = Math.sqrt(dx * dx + dy * dy);
                    var ringW = (Math.min(canvas.width, canvas.height) / 2 - 20) / 8;
                    var depth = Math.floor((r - 20) / ringW);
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
            }
        }

        // Right card: children of selected
        Rectangle {
            Layout.preferredWidth: 230
            Layout.fillHeight: true
            radius: 14
            color: Qt.rgba(1, 1, 1, 0.72)
            border.color: "#e0e0e0"
            visible: treeData !== null

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12
                spacing: 4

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
                                if (!treeData) return [];
                                var node = treeData;
                                for (var i = 0; i < selectedChain.length; i++) {
                                    if (!node.children || selectedChain[i] >= node.children.length) return [];
                                    node = node.children[selectedChain[i]];
                                }
                                return node.children || [];
                            }

                            Rectangle {
                                width: parent ? parent.width : 200
                                height: 42
                                radius: 8
                                color: ma2.containsMouse ? "#f0f0f0" : "transparent"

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

    function formatBytes(bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1048576) return (bytes / 1024).toFixed(1) + " KB";
        if (bytes < 1073741824) return (bytes / 1048576).toFixed(1) + " MB";
        if (bytes < 1099511627776) return (bytes / 1073741824).toFixed(1) + " GB";
        return (bytes / 1099511627776).toFixed(1) + " TB";
    }
}
