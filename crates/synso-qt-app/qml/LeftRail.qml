import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// LeftRail: 系统资料库 group (全部/图片/视频/音频/文档, collapsible,
// collapsed by default) + 智能目录 sibling + tools.
// 反馈轮5#1: NO hover-expand — the rail opens/closes ONLY via the bottom
// button (same spot in both states, separator line above it).

Rectangle {
    id: root

    signal navigateTo(string page)

    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1
    clip: true

    // ── Expand state(仅底部按钮切换) ──
    property bool expanded: false
    readonly property int effectiveWidth: expanded ? 200 : 48

    // ── Library group ──
    property bool groupExpanded: false     // 系统资料库, default collapsed
    property int selectedIndex: 0
    property string activePage: "library"  // highlight target (bound from Main)
    property var items: [
        { label: "全部", scope: '{"kind":"all"}', icon: "M4 6h16M4 12h16M4 18h10" },
        { label: "图片", scope: '{"kind":"byType","value":{"t":"image"}}', icon: "M4 5h16v14H4z M5 17l5-5 3 3 3-3 4 4" },
        { label: "视频", scope: '{"kind":"byType","value":{"t":"video"}}', icon: "M5 5l14 7-14 7z" },
        { label: "音频", scope: '{"kind":"byType","value":{"t":"audio"}}', icon: "M9 17V5l9-2v12 M6 19a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z M15 17a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z" },
        { label: "文档", scope: '{"kind":"byType","value":{"t":"doc"}}', icon: "M6 3h8l4 4v14H6z M14 3v4h4" },
    ]

    // 反馈轮9#3:计数 0 要显示"0",不能和"还没取到"混在一个 falsy 里
    // ——默认 -1 表示未知(显示"…"),取到后 0 也是有效值。
    property var railCounts: [-1, -1, -1, -1, -1]

    Timer { interval: 1500; running: true; repeat: false; onTriggered: refreshCounts() }
    Timer { interval: 30000; running: true; repeat: true; onTriggered: refreshCounts() }
    // 反馈轮8#2:搜索重载(带 200ms 防抖)后角标跟着换成"搜到的各类型数"
    Connections {
        target: fileModel
        function onTotalCountChanged() { refreshCounts() }
    }
    // 反馈轮6#2:五联分类计数(全部/图片/视频/音频/文档)各归各位;
    // 反馈轮8#2:搜索态换成匹配集的分类计数,清空后自动回落全库。
    function refreshCounts() {
        if (!bridge) return;
        var counts;
        var q = (fileModel.searchMode && fileModel.query) ? fileModel.query : "";
        if (q.trim() !== "") {
            counts = bridge.searchCountsList(q);
        } else {
            counts = bridge.railCountsList();
        }
        var out = [];
        for (var i = 0; i < 5; i++) out.push(counts[i] || 0);
        railCounts = out;
    }

    // (hover auto-expand removed — 反馈轮5#1: button-only)

    // ── Inline SVG icon (B2 §4: 1.7px round line, no files) ──
    component RailIcon : Item {
        property string svgPath
        property string icolor: "#59626d"
        property real iscale: 1.0
        implicitWidth: 20 * iscale
        implicitHeight: 20 * iscale
        Image {
            anchors.fill: parent
            fillMode: Image.PreserveAspectFit
            smooth: true
            source: "data:image/svg+xml;utf8," +
                    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' " +
                    "stroke='" + encodeURIComponent(parent.icolor) + "' stroke-width='1.7' " +
                    "stroke-linecap='round' stroke-linejoin='round'><path d='" + parent.svgPath + "'/></svg>"
        }
    }

    function iconColor(active) { return active ? "#1f6455" : "#59626d"; }

    component ToolEntry : Rectangle {
        id: tool
        property string label
        property string svgPath
        property string page
        property string badge: ""
        readonly property bool active: root.activePage === tool.page
        width: parent ? parent.width : 0
        height: 32
        radius: 8
        color: tool.active ? "#e8f5f0" : (toolMa.containsMouse ? "#f0f0f0" : "transparent")
        border.width: tool.active ? 1 : 0
        border.color: "#bcd8cf"
        Row {
            anchors.fill: parent
            anchors.leftMargin: 6
            spacing: 8
            RailIcon {
                svgPath: tool.svgPath
                icolor: iconColor(tool.active)
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: tool.label
                font.pixelSize: 13
                color: iconColor(tool.active)
                font.bold: tool.active
                visible: root.expanded
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: tool.badge
                font.pixelSize: 9; color: "#c0c0c0"
                visible: root.expanded && tool.badge !== ""
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        MouseArea {
            id: toolMa
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.navigateTo(tool.page)
        }
    }

    // 反馈轮7#3:内容从顶排,分栏线+展开按钮钉在栏底(不再跟着设置走)。
    Column {
        id: railCol
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 8
        anchors.bottomMargin: 56  // give way to the pinned bottom bar
        spacing: 4

        // ── Wordmark ──
        Item {
            width: parent.width
            height: 30

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 2
                spacing: 8
                Rectangle {
                    width: root.expanded ? 28 : 30
                    height: 28; radius: 8
                    gradient: Gradient {
                        GradientStop { position: 0; color: "#2e8a76" }
                        GradientStop { position: 1; color: "#1f6455" }
                    }
                    Text {
                        anchors.centerIn: parent
                        text: "S"; color: "white"
                        font.bold: true; font.pixelSize: 14
                    }
                }
                Text {
                    text: "Synso"
                    font.pixelSize: 15; font.bold: true
                    visible: root.expanded
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }

        // 反馈轮3#1:logo 与系统资料库之间的分栏线
        Item { height: 12 }
        Rectangle {
            height: 1
            width: parent.width - 16
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#e4e7ec"
            visible: root.expanded
        }
        Item { height: 8 }

        // ── 系统资料库 group header ──
        Rectangle {
            width: parent.width
            height: 30
            radius: 8
            color: groupMa.containsMouse ? "#f0f0f0" : "transparent"

            Row {
                anchors.fill: parent
                anchors.leftMargin: 6
                spacing: 8

                RailIcon {
                    svgPath: "M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3z M4 7v10c0 1.7 3.6 3 8 3s8-1.3 8-3V7 M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"
                    icolor: iconColor(false)
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: "系统资料库"
                    font.pixelSize: 12; font.bold: true
                    color: "#2b323c"
                    visible: root.expanded
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: root.groupExpanded ? "▾" : "▸"
                    font.pixelSize: 11; color: "#8b95a0"
                    visible: root.expanded
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
            MouseArea {
                id: groupMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (!root.expanded) root.expanded = true;
                    root.groupExpanded = !root.groupExpanded;
                }
            }
        }

        // ── Library children (indented when expanded) ──
        Column {
            width: parent.width
            spacing: 2
            visible: root.expanded && root.groupExpanded

            Repeater {
                model: root.items

                Rectangle {
                    width: parent ? parent.width : 0
                    height: 30
                    radius: 8
                    color: index === root.selectedIndex ? "#ffffff" : (navMa.containsMouse ? "#f0f0f0" : "transparent")
                    border.width: index === root.selectedIndex ? 1 : 0
                    border.color: "#d0d0d0"

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 30
                        spacing: 8

                        Text {
                            text: modelData.label
                            font.pixelSize: 13
                            color: iconColor(index === root.selectedIndex)
                            font.bold: index === root.selectedIndex
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            // -1=未知显示"…";0 显示"0"(反馈轮9#3)
                            text: root.railCounts[index] < 0 ? "…"
                                 : String(root.railCounts[index])
                            font.pixelSize: 10; color: "#8b95a0"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    MouseArea {
                        id: navMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.selectedIndex = index;
                            fileModel.scopeJson = modelData.scope;
                            root.navigateTo("library");
                        }
                    }
                }
            }
        }

        // ── 智能目录 — 与系统资料库平级(反馈#1),同一分区 ──
        ToolEntry {
            label: "智能目录"
            page: "smart"
            badge: "即将"
            svgPath: "M12 3l1.9 4.9L19 9.8l-4.3 1.5L12 16l-1.9-4.7L6 9.8l4.4-1.9z M19 15l.9 2.3L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.7z"
        }

        // ── 分栏线:资料库/智能目录一栏,工具一栏(反馈#2) ──
        Item { height: 10 }
        Rectangle {
            height: 1
            width: parent.width - 16
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#e4e7ec"
            visible: root.expanded
        }
        Item { height: 10 }

        // ── Tools ──
        Text {
            text: "工具"
            font.pixelSize: 10; color: "#8b95a0"
            visible: root.expanded
        }

        ToolEntry { label: "容量地图"; page: "capacity"; svgPath: "M12 4a8 8 0 1 0 8 8h-8z M12 4V2 M20 12h2" }
        ToolEntry { label: "查重"; page: "dedup"; svgPath: "M9 9h10v10H9z M5 15V5h10" }

        Item { height: 8 }

        ToolEntry { label: "设置"; page: "settings"; svgPath: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" }
    }

    // ── 底部固定条:分栏线 + 展开按钮(反馈轮7#3:钉在栏底) ──
    Column {
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 8
        spacing: 8

        Rectangle {
            height: 1
            width: parent.width - 16
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#e4e7ec"
        }

        Rectangle {
            width: 32; height: 28; radius: 8
            anchors.horizontalCenter: parent.horizontalCenter
            color: expandBtnMa.containsMouse ? "#f0f0f0" : "transparent"
            // 反馈轮16#4:文字箭头"⟩/⟨"和全套线性图标不搭——换成
            // RailIcon 同款 1.7px 双箭头(收起时朝左、展开时朝右),
            // 悬停变主色,和工具条图标一套手感。
            RailIcon {
                svgPath: root.expanded
                         ? "M11 17l-5-5 5-5 M18 17l-5-5 5-5"
                         : "M6 17l5-5-5-5 M13 17l5-5-5-5"
                icolor: expandBtnMa.containsMouse ? "#2e8a76" : "#59626d"
                anchors.centerIn: parent
            }
            MouseArea {
                id: expandBtnMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.expanded = !root.expanded
            }
        }
    }
}
