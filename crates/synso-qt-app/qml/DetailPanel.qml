import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// DetailPanel: right sidebar showing the selected file's metadata.
// Glass-panel aesthetic with pin (collapse) button.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1

    // Set from Main.qml when the FileCanvas selection changes
    property int selectedRow: -1
    property bool pinned: true

    onSelectedRowChanged: updateDetail()
    onVisibleChanged: if (visible) updateDetail()

    function updateDetail() {
        if (selectedRow < 0 || !fileModel) {
            dName = ""; dPath = ""; dSize = ""; dTime = ""; dDir = "";
            return;
        }
        dName = fileModel.detailData(selectedRow, "name").toString();
        dPath = fileModel.detailData(selectedRow, "path").toString();
        dSize = fileModel.detailData(selectedRow, "sizeText").toString();
        dTime = fileModel.detailData(selectedRow, "mtimeText").toString();
        dDir = fileModel.detailData(selectedRow, "dirPath").toString();
    }

    property string dName: ""
    property string dPath: ""
    property string dSize: ""
    property string dTime: ""
    property string dDir: ""

    // ── Collapsed state (thin edge strip) ──
    states: [
        State {
            name: "collapsed"
            when: !pinned
            PropertyChanges { target: contentCol; visible: false }
            PropertyChanges { target: root; width: 18; color: Qt.rgba(1, 1, 1, 0.5); radius: 6 }
        }
    ]

    // ── Content ──
    ColumnLayout {
        id: contentCol
        anchors.fill: parent
        anchors.margins: 12
        spacing: 6

        // Header + pin
        RowLayout {
            Layout.fillWidth: true
            Text {
                text: "详细信息"
                font.pixelSize: 13; font.bold: true
            }
            Item { Layout.fillWidth: true }
            ToolButton {
                text: root.pinned ? "📌" : "📌"
                font.pixelSize: 10
                opacity: root.pinned ? 1.0 : 0.4
                onClicked: root.pinned = !root.pinned
                ToolTip.visible: hovered
                ToolTip.text: root.pinned ? "取消固定" : "固定面板"
            }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        // Empty state or file details
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: dName === ""

            Text {
                anchors.centerIn: parent
                text: "选择一个文件查看详情"
                font.pixelSize: 12; color: "#8b95a0"
            }
        }

        // File info (visible when a file is selected)
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6
            visible: dName !== ""

            // Preview placeholder
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 120
                radius: 9
                color: "#f4f5f8"
                border.color: "#e0e0e0"
                Text {
                    anchors.centerIn: parent
                    text: "(预览即将上线)"
                    font.pixelSize: 10; color: "#c0c0c0"
                }
            }

            // Name
            Text {
                Layout.fillWidth: true
                text: dName
                font.pixelSize: 12; font.bold: true
                elide: Text.ElideMiddle
                wrapMode: Text.WrapAnywhere
                maximumLineCount: 2
            }

            // Info rows
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 8
                rowSpacing: 5

                Text { text: "大小"; font.pixelSize: 11; color: "#8b95a0" }
                Text { text: dSize; font.pixelSize: 11; color: "#2b323c" }

                Text { text: "路径"; font.pixelSize: 11; color: "#8b95a0" }
                Text {
                    text: dPath; font.pixelSize: 10; color: "#59626d"
                    wrapMode: Text.WrapAnywhere; Layout.maximumWidth: 140
                }

                Text { text: "修改时间"; font.pixelSize: 11; color: "#8b95a0" }
                Text { text: dTime; font.pixelSize: 11; color: "#2b323c" }
            }

            // Tags placeholder
            Text {
                text: "标签 (即将上线)"
                font.pixelSize: 10; color: "#c0c0c0"
            }

            // Folders placeholder
            Text {
                text: "文件夹 (即将上线)"
                font.pixelSize: 10; color: "#c0c0c0"
            }
        }
    }

    // ── Expand strip (visible when collapsed) ──
    MouseArea {
        anchors.fill: parent
        visible: !root.pinned
        cursorShape: Qt.PointingHandCursor
        onClicked: root.pinned = true
        Text {
            anchors.centerIn: parent
            text: "‹"
            font.pixelSize: 14; color: "#8b95a0"
        }
    }
}
