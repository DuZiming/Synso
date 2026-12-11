import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// FileCanvas: toolbar (nav/title/search) + virtual-scrolling file list.
// The search box switches FileModel between browse and search modes.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.85)
    clip: true

    // Expose the ListView's currentIndex for DetailPanel
    property alias currentRow: listView.currentIndex

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 8
        spacing: 0

        // ── Toolbar ──
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            spacing: 10

            ToolButton {
                text: "‹"
                font.pixelSize: 16
                enabled: false  // TODO: nav history
            }
            ToolButton {
                text: "›"
                font.pixelSize: 16
                enabled: false
            }

            Text {
                text: fileModel.searchMode ? "搜索: " + fileModel.query : "全部文件"
                font.pixelSize: 14; font.bold: true
            }
            Text {
                text: fileModel.totalCount + " 条"
                font.pixelSize: 11; color: "#8b95a0"
            }

            Item { Layout.fillWidth: true }

            TextField {
                id: searchBox
                Layout.preferredWidth: 200
                placeholderText: "搜索文件名…"
                font.pixelSize: 12
                color: "#2b323c"
                background: Rectangle {
                    radius: 13
                    color: "#f4f5f8"
                    border.color: searchBox.activeFocus ? "#2e8a76" : "#dfe2ea"
                    border.width: 1
                }
                onTextChanged: {
                    // Debounce handled in FileModel.setQuery
                    fileModel.query = text
                }
                onAccepted: fileModel.query = text
            }
        }

        Rectangle { height: 1; Layout.fillWidth: true; color: "#e8e8e8" }

        // ── Column headers ──
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 28
            Text { text: "  文件名"; font.pixelSize: 10; color: "#8b95a0"; Layout.fillWidth: true }
            Text { text: "大小    "; font.pixelSize: 10; color: "#8b95a0"; Layout.preferredWidth: 70 }
            Text { text: "修改时间    "; font.pixelSize: 10; color: "#8b95a0"; Layout.preferredWidth: 100 }
        }

        // ── Virtual-scrolling file list ──
        ListView {
            id: listView
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: fileModel
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                width: listView.width
                height: 30
                color: ListView.isCurrentItem ? "#e8f5f0" : "transparent"

                Rectangle {
                    anchors.fill: parent
                    color: "#f0f0f0"
                    visible: ma.containsMouse && !ListView.isCurrentItem
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: 8
                    Text {
                        text: name || ""
                        font.pixelSize: 12
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    Text {
                        text: sizeText || ""
                        font.pixelSize: 11; color: "#59626d"
                        Layout.preferredWidth: 65
                    }
                    Text {
                        text: mtimeText || ""
                        font.pixelSize: 11; color: "#8b95a0"
                        Layout.preferredWidth: 95
                    }
                }

                MouseArea {
                    id: ma
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: listView.currentIndex = index
                }
            }
        }
    }
}
