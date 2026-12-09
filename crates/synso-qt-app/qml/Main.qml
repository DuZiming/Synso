import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ApplicationWindow {
    id: root
    width: 1100
    height: 720
    visible: true
    title: "Synso — " + (fileModel.totalCount || 0) + " files"

    // ── 光域背景 ──
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#f3f5f8" }
            GradientStop { position: 1.0; color: "#e9edf3" }
        }
        Rectangle {
            width: 400; height: 300; radius: 200
            color: "#58b29a"; opacity: 0.12
            anchors { top: parent.top; left: parent.left; margins: -100 }
        }
        Rectangle {
            width: 350; height: 250; radius: 175
            color: "#7e8acd"; opacity: 0.10
            anchors { top: parent.top; right: parent.right; margins: -80 }
        }
        Rectangle {
            width: 450; height: 350; radius: 225
            color: "#e4b07c"; opacity: 0.10
            anchors { bottom: parent.bottom; right: parent.right; margins: -120 }
        }
    }

    // ── 三栏 + 底部状态栏 ──
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 10

            // 左栏
            LeftRail {
                Layout.preferredWidth: 190
                Layout.fillHeight: true
            }

            // 中栏:文件列表
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 14
                color: Qt.rgba(1, 1, 1, 0.85)
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        spacing: 10
                        Text {
                            text: "全部文件"
                            font.pixelSize: 14; font.bold: true
                        }
                        Text {
                            text: fileModel.totalCount + " 条"
                            font.pixelSize: 11; color: "#8b95a0"
                        }
                        Item { Layout.fillWidth: true }
                    }
                    Rectangle { height: 1; Layout.fillWidth: true; color: "#e8e8e8" }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 28
                        Text { text: "  文件名"; font.pixelSize: 10; color: "#8b95a0"; Layout.fillWidth: true }
                        Text { text: "大小    "; font.pixelSize: 10; color: "#8b95a0"; Layout.preferredWidth: 70 }
                        Text { text: "修改时间    "; font.pixelSize: 10; color: "#8b95a0"; Layout.preferredWidth: 100 }
                    }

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
                                Text { text: name || ""; font.pixelSize: 12; elide: Text.ElideMiddle; Layout.fillWidth: true }
                                Text { text: sizeText || ""; font.pixelSize: 11; color: "#59626d"; Layout.preferredWidth: 65 }
                                Text { text: mtimeText || ""; font.pixelSize: 11; color: "#8b95a0"; Layout.preferredWidth: 95 }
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
        }

        // 底部状态栏
        StatusBar {
            Layout.fillWidth: true
            Layout.preferredHeight: 30
        }
    }
}
