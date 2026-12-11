import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// DedupView: left type filter + center group list (expandable) + summary bar.
// Content-dedup groups show hash, member count, waste; click to expand
// the file list with paths/sizes/dates.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.85)
    clip: true

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 8
        spacing: 0

        // ── Header + type filter ──
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            spacing: 10

            Text {
                text: "查重"
                font.pixelSize: 14; font.bold: true
            }
            Text {
                text: dedupModel.totalCount + " 组"
                font.pixelSize: 11; color: "#8b95a0"
            }

            Item { Layout.fillWidth: true }

            ComboBox {
                id: typeFilter
                model: ["内容相同", "同名同后缀", "同名异格式"]
                currentIndex: 0
                font.pixelSize: 11
                onCurrentIndexChanged: dedupModel.dedupType = currentIndex
            }
        }

        Rectangle { height: 1; Layout.fillWidth: true; color: "#e8e8e8" }

        // ── Group list ──
        ListView {
            id: groupList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: dedupModel
            boundsBehavior: Flickable.StopAtBounds
            spacing: 4
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                width: groupList.width
                height: expanded ? groupHeader.height + memberList.height + 8 : groupHeader.height
                radius: 9
                color: expanded ? Qt.rgba(1, 1, 1, 0.9) : "#f8f9fa"
                border.color: expanded ? "#2e8a76" : "#e8e8e8"
                border.width: expanded ? 1 : 1
                clip: true

                // ── Group header ──
                RowLayout {
                    id: groupHeader
                    anchors { top: parent.top; left: parent.left; right: parent.right }
                    anchors.margins: 8
                    spacing: 10

                    Text {
                        text: expanded ? "▾" : "▸"
                        font.pixelSize: 12; color: "#8b95a0"
                    }
                    Text {
                        text: groupName ? groupName : "#" + (groupHash || "").substring(0, 8)
                        font.pixelSize: groupName ? 12 : 11
                        font.bold: !!groupName
                        color: groupName ? "#2b323c" : "#8b95a0"
                        font.family: groupName ? "" : "Consolas"
                        elide: Text.ElideMiddle
                        Layout.maximumWidth: 220
                    }
                    Text {
                        text: groupCount + " 份"
                        font.pixelSize: 12; font.bold: true
                    }
                    Text {
                        text: groupSizeText ? "每份 " + groupSizeText : ""
                        font.pixelSize: 11; color: "#59626d"
                    }
                    Rectangle {
                        width: wastedLabel.implicitWidth + 16
                        height: 22; radius: 11
                        color: "#fdf0e7"
                        Text {
                            id: wastedLabel
                            anchors.centerIn: parent
                            text: "浪费 " + groupWastedText
                            font.pixelSize: 10; color: "#c9825f"; font.bold: true
                        }
                    }
                    Item { Layout.fillWidth: true }
                }

                // ── Expanded member list ──
                Column {
                    id: memberList
                    anchors { top: groupHeader.bottom; left: parent.left; right: parent.right }
                    anchors.leftMargin: 28
                    anchors.rightMargin: 8
                    visible: expanded
                    spacing: 2

                    Repeater {
                        model: members || []

                        Rectangle {
                            width: parent ? parent.width : 400
                            height: 28
                            radius: 5
                            color: memberMa.containsMouse ? "#f0f0f0" : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                spacing: 8

                                Text {
                                    text: modelData.name || ""
                                    font.pixelSize: 11
                                    elide: Text.ElideMiddle
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: {
                                        var s = modelData.size || 0;
                                        if (s < 1048576) return (s/1024).toFixed(1) + " KB";
                                        if (s < 1073741824) return (s/1048576).toFixed(1) + " MB";
                                        return (s/1073741824).toFixed(1) + " GB";
                                    }
                                    font.pixelSize: 10; color: "#59626d"
                                }
                            }
                            MouseArea {
                                id: memberMa
                                anchors.fill: parent
                                hoverEnabled: true
                            }
                        }
                    }
                }

                MouseArea {
                    anchors.fill: groupHeader
                    onClicked: dedupModel.toggleExpanded(index)
                }
            }
        }

        // ── Summary bar ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 28
            radius: 6
            color: "#f8f9fa"

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                spacing: 15

                Text {
                    text: "选中操作"
                    font.pixelSize: 10; color: "#8b95a0"
                }
                Text {
                    text: "点击分组展开/收起 · 展开后勾选文件"
                    font.pixelSize: 10; color: "#8b95a0"
                }
                Item { Layout.fillWidth: true }
            }
        }
    }
}
