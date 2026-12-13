import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// DedupView: left type filter + center group list (expandable) + summary bar.
// Content-dedup groups show hash, member count, waste; click to expand
// the file list with paths/sizes/dates.

Rectangle {
    id: root
    radius: 14
    // 反馈轮9#7:页面底色加深为实色浅灰,白色卡片和背景拉开层次。
    color: "#eef1f5"
    clip: true

    // 反馈轮4#10:大组(几百成员)一次性物化导致展开/收起卡顿——
    // 默认只物化前 50 个,"显示全部"按组放开。键为组名/哈希。
    property var showAllMap: ({})
    // 反馈轮9#5:组名/哈希过滤
    property string groupFilter: ""

    // 反馈轮18#6:切页回来还原滚动位置(同 FileCanvas 机制)
    property real savedScrollY: 0
    Timer {
        id: dedupScrollRestore
        interval: 50
        repeat: true
        onTriggered: {
            if (root.savedScrollY <= 0
                || groupList.contentHeight >= groupList.height + 8) {
                groupList.contentY = Math.min(root.savedScrollY,
                        Math.max(0, groupList.contentHeight - groupList.height))
                stop()
            }
        }
    }
    onVisibleChanged: {
        if (visible) {
            dedupScrollRestore.restart()
        } else {
            savedScrollY = groupList.contentY
        }
    }

    // 反馈轮17#3:补两条重拉时机——引擎 open 完成(statsChanged)和
    // 热索引就绪(fileModel 首轮列表到达)。构造期那发 500ms 单发撞上
    // 引擎未开时,内容相同页就永远停在"0 组";热索引未暖时回退分组
    // 只有总数没有成员,也要等暖后补一拉。只在空态补(0 组)——已有
    // 数据时这些信号每 30s/每次翻页都来,不设门槛就是后台空转。
    Connections {
        target: bridge
        function onStatsChanged() { if (dedupModel.totalCount === 0) dedupModel.reload() }
    }
    Connections {
        target: fileModel
        function onTotalCountChanged() { if (dedupModel.totalCount === 0) dedupModel.reload() }
    }

    function filterMatches(name, hash) {
        var f = root.groupFilter.trim().toLowerCase();
        if (f === "") return true;
        return String(name || "").toLowerCase().indexOf(f) >= 0
            || String(hash || "").toLowerCase().indexOf(f) >= 0;
    }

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
                text: dedupModel.loading ? "加载中…"
                      : dedupModel.totalCount + " 组"
                font.pixelSize: 11; color: "#8b95a0"
            }

            Item { Layout.fillWidth: true }

            // 反馈轮9#5:分组搜索框(匹配组名或哈希前缀;反馈轮11#1:B2 主题)
            AppTextField {
                id: groupSearch
                Layout.preferredWidth: 180
                placeholderText: "搜索分组…"
                onTextChanged: root.groupFilter = text
            }

            AppComboBox {
                id: typeFilter
                model: ["内容相同", "同名同后缀", "同名异格式"]
                currentIndex: 0
                onCurrentIndexChanged: dedupModel.dedupType = currentIndex
            }
        }

        Rectangle { height: 1; Layout.fillWidth: true; color: "#e8e8e8" }

        // ── Group list ──
        // 反馈轮10#2:spacing 归零、卡距挪进委托根——旧 spacing 对
        // 被过滤掉的高度 0 卡照样生效,一过滤满屏都是空档。
        // 反馈轮18#6:外层 Item + NoButton 覆盖 MouseArea 接管滚轮
        // (Flickable 内置滚轮处理先吃事件,WheelHandler 收不到),一格 ×3。
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            ListView {
                id: groupList
                anchors.fill: parent
                clip: true
                model: dedupModel
                boundsBehavior: Flickable.StopAtBounds
                spacing: 0
                topMargin: 8
                bottomMargin: 8
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                // 反馈轮18#6:滚动位置随手记——切页回来不再回顶(机制同
                // FileCanvas 的 savedScrollY)。
                onContentYChanged: if (root.visible) root.savedScrollY = contentY

            delegate: Item {
                width: groupList.width
                height: groupCard.visible ? groupCard.height + 6 : 0
                visible: groupCard.visible

                Rectangle {
                    id: groupCard
                    anchors.top: parent.top
                    width: parent.width

                    // 反馈轮4#9:计算式高度——组头固定 38(反馈轮6#8:原
                    // 44 显高、文字沉底)、成员行固定 32,不依赖子项 implicit 链。
                    readonly property var memberArray: members || []
                    readonly property string groupKey: groupName ? groupName : ("#" + groupHash)
                    readonly property bool full: !!root.showAllMap[groupKey]
                    readonly property int shownCount: full ? memberArray.length
                                                           : Math.min(memberArray.length, 50)
                    // 反馈轮9#5:搜索过滤不命中 → 整卡(含卡距)归零
                    readonly property bool matchesFilter:
                        root.filterMatches(groupName, groupHash)
                    // 反馈轮9#6:成员行"用时再物化"——旧实现 50 行在委托
                    // 创建时就全建好,展开/收起都在同一帧里翻可见性,卡顿
                    // 即来源于此。展开后 30ms 再建,收起即销毁。(expanded 是
                    // 模型角色,不能直接挂 onChanged——镜像成属性接信号。)
                    property bool rowsLive: false
                    property bool wasExpanded: expanded
                    onWasExpandedChanged: {
                        if (wasExpanded) rowDelay.restart();
                        else rowsLive = false;
                    }
                    Timer {
                        id: rowDelay
                        interval: 30
                        onTriggered: groupCard.rowsLive = true
                    }
                    height: !matchesFilter ? 0
                         : expanded
                            ? 38 + 1 + shownCount * 32 + (memberArray.length > shownCount ? 32 : 0) + 4
                            : 38
                    visible: matchesFilter

                    radius: 9
                    // 反馈轮6#8:纯白卡 + 明确描边,和玻璃底拉开层次。
                    color: "#ffffff"
                    border.color: expanded ? "#2e8a76"
                                : (cardHover.hovered ? "#bcd8cf" : "#dfe3e9")
                    border.width: 1
                    clip: true

                    // 悬停只换描边色(反馈轮6#8:上移 Translate 会把首卡
                    // 顶缘裁进 ListView 的 clip 区,也是"顶部被遮挡"的来源)。
                    HoverHandler { id: cardHover }

                // 点组头整条 38px 带切换展开(不只文字行)。
                // 反馈轮14#7:必须声明在 groupHeader 之前——后声明的兄弟盖在
                // 上面,放后面会偷走全选/取消全选的点击(点了没效果、卡片
                // 反而折叠)。现在按钮在上层先收点击,其余带区落到这里。
                MouseArea {
                    anchors { top: parent.top; left: parent.left; right: parent.right }
                    height: 38
                    onClicked: dedupModel.toggleExpanded(index)
                }

                // ── Group header(顶部固定 38px 带,内容垂直居中——
                // 反馈轮8#5:垂直居中是相对这条带,不是整张展开后的卡) ──
                RowLayout {
                    id: groupHeader
                    anchors { top: parent.top; left: parent.left; right: parent.right }
                    height: 38
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: 10

                    Text {
                        text: expanded ? "▾" : "▸"
                        font.pixelSize: 12; color: "#8b95a0"
                        Layout.alignment: Qt.AlignVCenter
                    }
                    Text {
                        text: groupName ? groupName : "#" + (groupHash || "").substring(0, 8)
                        font.pixelSize: groupName ? 12 : 11
                        font.bold: !!groupName
                        color: groupName ? "#2b323c" : "#8b95a0"
                        font.family: groupName ? "" : "Consolas"
                        elide: Text.ElideMiddle
                        Layout.maximumWidth: 220
                        Layout.alignment: Qt.AlignVCenter
                    }
                    Text {
                        text: groupCount + " 份"
                        font.pixelSize: 12; font.bold: true
                        font.features: ({ "tnum": 1 })
                        Layout.alignment: Qt.AlignVCenter
                    }
                    Text {
                        text: groupSizeText ? "每份 " + groupSizeText : ""
                        font.pixelSize: 11; color: "#59626d"
                        Layout.alignment: Qt.AlignVCenter
                    }
                    Rectangle {
                        width: wastedLabel.implicitWidth + 16
                        height: 22; radius: 11
                        color: "#fdf0e7"
                        Layout.alignment: Qt.AlignVCenter
                        Text {
                            id: wastedLabel
                            anchors.centerIn: parent
                            text: "浪费 " + groupWastedText
                            font.pixelSize: 10; color: "#c9825f"; font.bold: true
                            font.features: ({ "tnum": 1 })
                        }
                    }
                    Item { Layout.fillWidth: true }

                    // 反馈轮12#2:展开时右侧出现整组快捷勾选
                    Rectangle {
                        visible: expanded
                        width: 46; height: 22; radius: 6
                        color: selAllMa.containsMouse ? "#dff0ea" : "transparent"
                        border.width: 1
                        border.color: "#cfe3dc"
                        Layout.alignment: Qt.AlignVCenter
                        Text {
                            anchors.centerIn: parent
                            text: "全选"
                            font.pixelSize: 10; color: "#1f6455"
                        }
                        MouseArea {
                            id: selAllMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dedupModel.setGroupAllChecked(index, true)
                        }
                    }
                    Rectangle {
                        visible: expanded
                        width: 58; height: 22; radius: 6
                        color: deselAllMa.containsMouse ? "#dff0ea" : "transparent"
                        border.width: 1
                        border.color: "#cfe3dc"
                        Layout.alignment: Qt.AlignVCenter
                        Text {
                            anchors.centerIn: parent
                            text: "取消全选"
                            font.pixelSize: 10; color: "#1f6455"
                        }
                        MouseArea {
                            id: deselAllMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dedupModel.setGroupAllChecked(index, false)
                        }
                    }
                }

                // ── Expanded member list ──
                // Checked = marked for deletion (the summary bar's
                // contract). Checks are id-keyed and survive reloads.
                Column {
                    id: memberList
                    property int groupRow: index
                    anchors { top: parent.top; left: parent.left; right: parent.right }
                    anchors.topMargin: 38
                    anchors.leftMargin: 28
                    anchors.rightMargin: 8
                    visible: expanded
                    spacing: 0

                    Repeater {
                        model: groupCard.rowsLive
                               ? (groupCard.full ? groupCard.memberArray
                                                 : groupCard.memberArray.slice(0, 50))
                               : []

                        Rectangle {
                            width: parent ? parent.width : 400
                            height: 32
                            radius: 5
                            // 反馈轮10#1:成员行间隔底色(斑马纹)+ 悬停加深
                            color: memberMa.containsMouse ? "#e8eef3"
                                 : (index % 2 === 0 ? "#f5f7fa" : "transparent")

                            // 反馈轮15#8:整行可点切换勾选。MouseArea 必须
                            // 声明在 RowLayout 之前(后声明盖上面会吞掉行内
                            // 复选框的点击——反馈轮11#1 的老坑),复选框是
                            // 后声明的子树,自己收自己的点击,不与行切换
                            // 叠加。
                            MouseArea {
                                id: memberMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    dedupModel.setMemberChecked(
                                        memberList.groupRow, index,
                                        !dedupModel.isMemberChecked(modelData.id))
                                }
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                spacing: 8

                                // 反馈轮11#1:B2 主题复选框
                                // 反馈轮14#7:checked 绑定读 INVOKABLE
                                // 无通知——挂 checkVersion,批量全选/
                                // 取消全选后框才会跟着亮/灭。
                                AppCheckBox {
                                    checked: {
                                        dedupModel.checkVersion;
                                        return dedupModel.isMemberChecked(modelData.id)
                                    }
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
                        }
                    }

                    // 截断时的"显示全部"行(反馈轮4#10)
                    Rectangle {
                        visible: groupCard.memberArray.length > groupCard.shownCount
                        width: parent ? parent.width : 400
                        height: 32
                        radius: 5
                        color: moreMa.containsMouse ? "#e8f5f0" : "transparent"
                        Text {
                            anchors.left: parent.left
                            anchors.leftMargin: 34
                            anchors.verticalCenter: parent.verticalCenter
                            text: "显示全部 " + groupCard.memberArray.length + " 个 ▾"
                            font.pixelSize: 10; color: "#2e8a76"
                        }
                        MouseArea {
                            id: moreMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                var s = root.showAllMap;
                                s[groupCard.groupKey] = true;
                                root.showAllMap = s;
                            }
                        }
                    }
                }
                // 反馈轮10#1:组头与成员区的分隔线
                Rectangle {
                    visible: expanded
                    anchors { top: parent.top; left: parent.left; right: parent.right }
                    anchors.topMargin: 38
                    height: 1
                    color: "#eceff4"
                }
                }
            }
            }

            // 反馈轮18#6:NoButton 不拦卡片点击/悬停,只拦滚轮,一格 ×3。
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.NoButton
                onWheel: function(wheel) {
                    wheel.accepted = true
                    var maxy = Math.max(0, groupList.contentHeight - groupList.height)
                    var ny = groupList.contentY - wheel.angleDelta.y * 3
                    groupList.contentY = Math.max(0, Math.min(maxy, ny))
                }
            }
        }

        // ── Summary bar (live) ──
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            radius: 6
            color: "#ffffff"
            border.color: "#e4e8ee"
            border.width: 1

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
                AppButton {
                    text: "删除到回收站"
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
