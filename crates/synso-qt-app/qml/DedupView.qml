import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// DedupView: left type filter + center group list (expandable) + summary bar.
// Content-dedup groups show hash, member count, waste; click to expand
// the file list with paths/sizes/dates.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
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
                border.color: expanded || cardHover.hovered ? "#2e8a76" : "#e8e8e8"
                border.width: expanded ? 1 : 1
                clip: true

                // Hover lift (B2 §4: the card picks up 2px)
                HoverHandler { id: cardHover }
                transform: Translate {
                    y: cardHover.hovered && !expanded ? -2 : 0
                    Behavior on y { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                }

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
                        font.features: ({ "tnum": 1 })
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
                            font.features: ({ "tnum": 1 })
                        }
                    }
                    Item { Layout.fillWidth: true }
                }

                // ── Expanded member list ──
                // Checked = marked for deletion (the summary bar's
                // contract). Checks are id-keyed and survive reloads.
                Column {
                    id: memberList
                    property int groupRow: index
                    anchors { top: groupHeader.bottom; left: parent.left; right: parent.right }
                    anchors.leftMargin: 28
                    anchors.rightMargin: 8
                    visible: expanded
                    spacing: 2

                    Repeater {
                        model: members || []

                        Rectangle {
                            width: parent ? parent.width : 400
                            height: 30
                            radius: 5
                            color: memberMa.containsMouse ? "#f0f0f0" : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                spacing: 8

                                CheckBox {
                                    checked: dedupModel.isMemberChecked(modelData.id)
                                    onClicked: dedupModel.setMemberChecked(
                                        memberList.groupRow, index, checked)
                                }
                                Text {
                                    text: modelData.name || ""
                                    font.pixelSize: 11
                                    elide: Text.ElideMiddle
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: modelData.path || ""
                                    font.pixelSize: 9; color: "#8b95a0"
                                    elide: Text.ElideMiddle
                                    Layout.maximumWidth: 200
                                }
                                Text {
                                    text: modelData.mtime > 0
                                        ? Qt.formatDateTime(new Date(modelData.mtime * 1000), "yyyy-MM-dd hh:mm")
                                        : "—"
                                    font.pixelSize: 10; color: "#8b95a0"
                                    font.features: ({ "tnum": 1 })
                                    Layout.preferredWidth: 90
                                }
                                Text {
                                    text: {
                                        var s = modelData.size || 0;
                                        if (s < 1048576) return (s/1024).toFixed(1) + " KB";
                                        if (s < 1073741824) return (s/1048576).toFixed(1) + " MB";
                                        return (s/1073741824).toFixed(1) + " GB";
                                    }
                                    font.pixelSize: 10; color: "#59626d"
                                    font.features: ({ "tnum": 1 })
                                    Layout.preferredWidth: 62
                                    horizontalAlignment: Text.AlignRight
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

        // ── Summary bar (live) ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            radius: 6
            color: "#f8f9fa"

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 12

                Text {
                    text: dedupModel.checkedCount > 0
                        ? "已选 " + dedupModel.checkedCount + " 个文件待删 · 预计回收 "
                          + dedupModel.checkedBytesText
                        : "展开分组,勾选要删除的文件"
                    font.features: ({ "tnum": 1 })
                    font.pixelSize: 10
                    color: dedupModel.checkedCount > 0 ? "#c9825f" : "#8b95a0"
                }
                Text {
                    id: deleteResult
                    text: ""
                    font.pixelSize: 10; color: "#2e8a76"
                    visible: text !== ""
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Item { Layout.fillWidth: !deleteResult.visible }
                Button {
                    text: "删除到回收站"
                    font.pixelSize: 10
                    enabled: dedupModel.checkedCount > 0
                    onClicked: confirmDialog.open()
                }
            }
        }
    }

    // ── Delete confirmation ──
    Dialog {
        id: confirmDialog
        modal: true
        focus: true
        title: "删除到回收站"
        width: 320
        standardButtons: Dialog.Yes | Dialog.No

        anchors.centerIn: parent

        Label {
            width: parent.width
            wrapMode: Text.WordWrap
            text: "将删除 " + dedupModel.checkedCount + " 个文件到系统回收站,预计回收 "
                  + dedupModel.checkedBytesText + "。\n删除后可在系统回收站恢复。"
        }
        onAccepted: {
            var n = dedupModel.checkedCount;
            var m = dedupModel.deleteChecked();
            if (m < 0) {
                deleteResult.text = "删除失败:引擎错误;勾选已保留,请重试";
                return;
            }
            deleteResult.text = (m === n)
                ? "已删除 " + m + " 个文件"
                : "已删除 " + m + " 个;其余 " + (n - m) + " 个已不在磁盘,自动跳过";
        }
    }
}
