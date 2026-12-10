import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// LeftRail: library navigation (全部/图片/视频/音频/文档) + tools.
// Glass-panel aesthetic: semi-transparent white, rounded, soft shadow.

Rectangle {
    id: root

    radius: 14
    color: Qt.rgba(1, 1, 1, 0.75)
    border.color: "#e0e0e0"
    border.width: 1

    property int selectedIndex: 0
    property var items: [
        { label: "全部", scope: '{"kind":"all"}', count: "…" },
        { label: "图片", scope: '{"kind":"byType","value":{"t":"image"}}', count: "…" },
        { label: "视频", scope: '{"kind":"byType","value":{"t":"video"}}', count: "…" },
        { label: "音频", scope: '{"kind":"byType","value":{"t":"audio"}}', count: "…" },
        { label: "文档", scope: '{"kind":"byType","value":{"t":"doc"}}', count: "…" },
    ]

    // Rail counts (single FFI call, 30s poll)
    property var railCounts: [0, 0, 0, 0, 0]

    Timer {
        interval: 100
        running: true
        repeat: false
        onTriggered: refreshCounts()
    }

    Timer {
        interval: 30000
        running: true
        repeat: true
        onTriggered: refreshCounts()
    }

    function refreshCounts() {
        // Call via bridge.railCounts() → returns [5] array
        // For now, use totalCount from fileModel as approximation
        railCounts = [fileModel.totalCount, 0, 0, 0, 0];
    }

    Column {
        anchors.fill: parent
        anchors.margins: 12
        spacing: 4

        // Wordmark
        Row {
            spacing: 8
            Rectangle {
                width: 28; height: 28; radius: 8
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
                anchors.verticalCenter: parent.verticalCenter
            }
        }

        Item { height: 16 }

        Text { text: "库"; font.pixelSize: 10; color: "#8b95a0" }

        // Nav items
        Repeater {
            model: root.items
            Rectangle {
                width: root.width - 24
                height: 32
                radius: 8
                color: index === root.selectedIndex ? "#ffffff" : "transparent"
                border.width: index === root.selectedIndex ? 1 : 0
                border.color: "#d0d0d0"

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    spacing: 8
                    Text {
                        text: modelData.label
                        font.pixelSize: 13
                        color: index === root.selectedIndex ? "#1f6455" : "#59626d"
                        font.bold: index === root.selectedIndex
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: {
                            if (index === 0) return fileModel.totalCount || "…"
                            return root.railCounts[index] || "…"
                        }
                        font.pixelSize: 10; color: "#8b95a0"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.selectedIndex = index
                        fileModel.scopeJson = modelData.scope
                    }
                }
            }
        }

        Item { height: 12 }

        Text { text: "工具"; font.pixelSize: 10; color: "#8b95a0" }
        Text {
            text: "  检索 (即将上线)"
            font.pixelSize: 12; color: "#c0c0c0"
        }

        // Capacity map entry
        Rectangle {
            width: root.width - 24
            height: 32
            radius: 8
            color: capMapMa.containsMouse ? "#f0f0f0" : "transparent"
            border.width: 1
            border.color: capMapMa.containsMouse ? "#d0d0d0" : "transparent"

            Text {
                anchors {
                    left: parent.left; leftMargin: 10
                    verticalCenter: parent.verticalCenter
                }
                text: "容量地图"
                font.pixelSize: 13; color: "#59626d"
            }
            MouseArea {
                id: capMapMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    var main = root.parent;
                    while (main && main.currentPage === undefined) main = main.parent;
                    if (main) {
                        main.currentPage = main.currentPage === "capacity" ? "library" : "capacity";
                    }
                }
            }
        }

        // Dedup entry
        Rectangle {
            width: root.width - 24
            height: 32
            radius: 8
            color: dedupMa.containsMouse ? "#f0f0f0" : "transparent"
            border.width: 1
            border.color: dedupMa.containsMouse ? "#d0d0d0" : "transparent"

            Text {
                anchors {
                    left: parent.left; leftMargin: 10
                    verticalCenter: parent.verticalCenter
                }
                text: "查重"
                font.pixelSize: 13; color: "#59626d"
            }
            MouseArea {
                id: dedupMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    var main = root.parent;
                    while (main && main.currentPage === undefined) main = main.parent;
                    if (main) {
                        main.currentPage = main.currentPage === "dedup" ? "library" : "dedup";
                    }
                }
            }
        }

        Item { height: 8 }

        // Settings entry
        Rectangle {
            width: root.width - 24
            height: 32
            radius: 8
            color: settingsMa.containsMouse ? "#f0f0f0" : "transparent"
            border.width: 1
            border.color: settingsMa.containsMouse ? "#d0d0d0" : "transparent"

            Text {
                anchors {
                    left: parent.left; leftMargin: 10
                    verticalCenter: parent.verticalCenter
                }
                text: "设置"
                font.pixelSize: 13; color: "#59626d"
            }
            MouseArea {
                id: settingsMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    var main = root.parent;
                    while (main && main.currentPage === undefined) main = main.parent;
                    if (main) {
                        main.currentPage = main.currentPage === "settings" ? "library" : "settings";
                    }
                }
            }
        }
    }
}
