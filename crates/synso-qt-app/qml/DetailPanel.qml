import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// DetailPanel: right sidebar showing the selected file's metadata.
// 反馈轮7#4:取消"固定/取消固定"两态——只留一个 X,点了关掉侧栏
// 并清空列表选中(恢复到未弹出的样子)。

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1

    // X 按下 → Main.qml 清 canvas.currentRow,面板随 visible 绑定收起
    signal closeRequested()

    // Set from Main.qml when the FileCanvas selection changes
    property int selectedRow: -1

    onSelectedRowChanged: updateDetail()
    onVisibleChanged: if (visible) updateDetail()

    function updateDetail() {
        if (selectedRow < 0 || !fileModel) {
            dName = ""; dPath = ""; dSize = ""; dTime = ""; dCtime = ""; dDir = "";
            return;
        }
        dName = fileModel.detailData(selectedRow, "name").toString();
        dPath = fileModel.detailData(selectedRow, "path").toString();
        dSize = fileModel.detailData(selectedRow, "sizeText").toString();
        dTime = fileModel.detailData(selectedRow, "mtimeText").toString();
        // 反馈轮17#2:详情栏补创建时间
        dCtime = fileModel.detailData(selectedRow, "ctimeText").toString();
        dDir = fileModel.detailData(selectedRow, "dirPath").toString();
    }

    property string dName: ""
    property string dPath: ""
    property string dSize: ""
    property string dTime: ""
    property string dCtime: ""
    property string dDir: ""

    // ── Content ──
    ColumnLayout {
        id: contentCol
        anchors.fill: parent
        anchors.margins: 12
        spacing: 6

        // Header + close (反馈轮7#4:X 取代固定/取消固定)
        RowLayout {
            Layout.fillWidth: true
            Text {
                text: "详细信息"
                font.pixelSize: 13; font.bold: true
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                width: 22; height: 22; radius: 6
                color: closeMa.containsMouse ? "#f0f0f0" : "transparent"
                Text {
                    anchors.centerIn: parent
                    text: "✕"
                    font.pixelSize: 11
                    color: "#59626d"
                }
                MouseArea {
                    id: closeMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.closeRequested()
                }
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

            // Name(反馈轮19#4:可选中文本——鼠标划选后 Ctrl+C 复制,
            // 方便把文件名/路径发给别人。Text 没有选择能力,值列一律
            // 用只读 TextEdit 承载,视觉与原 Text 一致)
            TextEdit {
                Layout.fillWidth: true
                text: dName
                readOnly: true
                selectByMouse: true
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.WrapAnywhere
                font.pixelSize: 12; font.bold: true
                color: "#2b323c"
            }

            // Info rows(反馈轮19#4:值列全部可划选复制)
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 8
                rowSpacing: 5

                Text { text: "大小"; font.pixelSize: 11; color: "#8b95a0" }
                TextEdit {
                    text: dSize; font.pixelSize: 11; color: "#2b323c"
                    readOnly: true; selectByMouse: true
                    textFormat: TextEdit.PlainText
                }

                Text { text: "路径"; font.pixelSize: 11; color: "#8b95a0" }
                TextEdit {
                    text: dPath; font.pixelSize: 10; color: "#59626d"
                    wrapMode: TextEdit.WrapAnywhere; Layout.maximumWidth: 140
                    readOnly: true; selectByMouse: true
                    textFormat: TextEdit.PlainText
                }

                Text { text: "创建时间"; font.pixelSize: 11; color: "#8b95a0" }
                TextEdit {
                    text: dCtime; font.pixelSize: 11; color: "#2b323c"
                    readOnly: true; selectByMouse: true
                    textFormat: TextEdit.PlainText
                }

                Text { text: "修改时间"; font.pixelSize: 11; color: "#8b95a0" }
                TextEdit {
                    text: dTime; font.pixelSize: 11; color: "#2b323c"
                    readOnly: true; selectByMouse: true
                    textFormat: TextEdit.PlainText
                }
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
}
