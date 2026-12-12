import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// LeftRail: 系统资料库 group (全部/图片/视频/音频/文档/智能目录,
// collapsible, collapsed by default — feedback #2/#3) + tools.
// Collapse: 48px icon strip; AUTO mode (default) expands on hover and
// collapses when the mouse leaves; the toggle button FIXES the state
// (pinned), the pin button returns to auto (feedback #6).

Rectangle {
    id: root

    signal navigateTo(string page)

    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1
    clip: true

    // ── Collapse state machine ──
    property bool pinned: false            // manual fix (toggle button)
    property bool pinnedExpanded: true     // the fixed state
    readonly property bool expanded: pinned ? pinnedExpanded : railMa.containsMouse
    readonly property int effectiveWidth: expanded ? 200 : 48
    // Width animation lives in Main.qml (Behavior on Layout.preferredWidth):
    // Behaviors on readonly properties are not reliable.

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

    property var railCounts: [0, 0, 0, 0, 0]

    Timer { interval: 100; running: true; repeat: false; onTriggered: refreshCounts() }
    Timer { interval: 30000; running: true; repeat: true; onTriggered: refreshCounts() }
    function refreshCounts() {
        railCounts = [fileModel.totalCount, 0, 0, 0, 0];
    }

    // Hover detection for auto mode. A MouseArea with NoButton (never
    // grabs clicks) — the HoverHandler variant's `hovered` stuck true
    // after the width shrank with no Behavior smoothing the transition.
    MouseArea {
        id: railMa
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.NoButton
    }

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

    Column {
        anchors.fill: parent
        anchors.margins: 8
        spacing: 4

        // ── Wordmark + 收起/展开按钮(反馈轮3#2) ──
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

            // 收起按钮(展开态,右上角)
            Rectangle {
                visible: root.expanded
                anchors.right: parent.right
                anchors.rightMargin: 2
                anchors.verticalCenter: parent.verticalCenter
                width: 26; height: 26; radius: 7
                color: collapseMa.containsMouse ? "#f0f0f0" : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: "⟨"; font.pixelSize: 13; color: "#59626d"
                }
                MouseArea {
                    id: collapseMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: { root.pinnedExpanded = false; root.pinned = true; }
                }
            }
        }

        // 展开按钮(收起态,居中)
        Rectangle {
            visible: !root.expanded
            width: 30; height: 26; radius: 7
            anchors.horizontalCenter: parent.horizontalCenter
            color: expandMa.containsMouse ? "#f0f0f0" : "transparent"
            Text {
                anchors.centerIn: parent
                text: "⟩"; font.pixelSize: 13; color: "#59626d"
            }
            MouseArea {
                id: expandMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: { root.pinnedExpanded = true; root.pinned = true; }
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
                    if (root.expanded) {
                        root.groupExpanded = !root.groupExpanded;
                    } else {
                        // Collapsed strip: the group icon expands the rail.
                        root.pinned = false;  // let hover/next-leave manage; open now
                        root.groupExpanded = true;
                    }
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
                            text: index === 0 ? (fileModel.totalCount || "…")
                                             : (root.railCounts[index] || "…")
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

        Item { height: 4 }

        // ── Pin(回到自动收起模式;收起/展开按钮在顶部,反馈轮3#2) ──
        Row {
            spacing: 2
            leftPadding: 2

            Rectangle {
                width: 28; height: 28; radius: 8
                visible: root.expanded
                color: pinMa.containsMouse ? "#f0f0f0" : "transparent"
                opacity: root.pinned ? 1.0 : 0.45
                RailIcon {
                    anchors.centerIn: parent
                    iscale: 0.8
                    icolor: root.pinned ? "#2e8a76" : "#8b95a0"
                    svgPath: "M12 3l2 5 5 .7-3.6 3.5.9 5-4.3-2.3-4.3 2.3.9-5L5 8.7 10 8z"
                }
                MouseArea {
                    id: pinMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        // Pin button: pinned → return to auto; auto → pin now.
                        if (root.pinned) {
                            root.pinned = false;
                        } else {
                            root.pinnedExpanded = root.expanded;
                            root.pinned = true;
                        }
                    }
                }
            }
        }
    }
}
