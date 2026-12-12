import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// FileCanvas: toolbar (nav/title/search) + virtual-scrolling file list.
// The search box switches FileModel between browse and search modes.

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    clip: true

    // Expose the ListView's currentIndex for DetailPanel
    property alias currentRow: listView.currentIndex

    // 反馈轮5#2:可调列宽(大小/修改时间两列,名称列吃剩余宽度)
    property real sizeColWidth: 78
    property real mtimeColWidth: 104

    // 反馈轮4#3:启动竞态兜底——若引擎 filesChanged 在列表就绪前错过,
    // 列表会一直空白;延迟两次重拉(引擎慢启动/首开 DB 忙时覆盖)。
    Timer {
        interval: 1500
        running: true
        repeat: false
        onTriggered: if (fileModel.totalCount === 0) fileModel.reload()
    }
    Timer {
        interval: 4500
        running: true
        repeat: false
        onTriggered: if (fileModel.totalCount === 0) fileModel.reload()
    }
    // 反馈轮9#2:引擎慢启动兜底——两个固定延时的兜底计时器都放过之后
    // 引擎才 open 完(冷盘/DB 忙)的窗口期,靠 statsChanged(引擎 open
    // 完成的可靠信号)再补拉一次,列表不再停在空白。
    Connections {
        target: bridge
        function onStatsChanged() {
            if (fileModel.totalCount === 0) fileModel.reload();
        }
    }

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

        // ── Column headers (click to sort) ──
        // 反馈轮5#1:三态循环 不排序(-1) → 升 → 降 → 不排序。默认只有
        // 修改时间是倒序,其他列都是不排序。搜索模式下 -1 = 相关度。
        // 反馈轮5#2:大小/修改时间两列可拖左缘调宽。
        // 反馈轮7#2:表头条与工具栏拉开 12px,底色加深到 #edf1f6、字重
        // 加大——上一轮 #f4f6f9 在白玻璃底上几乎看不出变化。
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 36
            Layout.topMargin: 12
            Layout.bottomMargin: 8
            radius: 8
            color: "#edf1f6"
            border.color: "#dbe2ec"
            border.width: 1

            RowLayout {
                anchors.fill: parent
                spacing: 0

                component SortHeader : Item {
                    id: hdr
                    property string label
                    property int key
                    property real colWidth: -1
                    readonly property int activeKey: fileModel.searchMode
                        ? fileModel.searchSortKey : fileModel.sortKey
                    readonly property bool activeDesc: fileModel.searchMode
                        ? fileModel.searchSortDesc : fileModel.sortDesc
                    implicitWidth: colWidth > 0 ? colWidth : hdrTxt.implicitWidth + arrowTxt.implicitWidth + 30
                    height: 36

                    signal widthDragged(real dx)

                    // 分格底色:激活列青瓷浅底,悬停浅灰底
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 2
                        radius: 6
                        color: hdr.activeKey === hdr.key ? "#dcece6"
                             : (hdrMa.containsMouse ? "#e2e8f1" : "transparent")
                    }
                    Text {
                        id: hdrTxt
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: hdr.label
                        font.pixelSize: 11
                        font.bold: true
                        color: hdr.activeKey === hdr.key ? "#1f6455" : "#4a5560"
                        font.letterSpacing: 0.5
                    }
                    Text {
                        id: arrowTxt
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: hdr.activeKey === hdr.key
                              ? (hdr.activeDesc ? "▼" : "▲") : ""
                        font.pixelSize: 8
                        color: "#2e8a76"
                    }
                    // 反馈轮8#6:固定宽列的左缘分隔线(名称列吃剩余宽,
                    // 不画;与行内分隔线对齐)
                    Rectangle {
                        visible: hdr.colWidth > 0
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.topMargin: 6
                        anchors.bottomMargin: 6
                        width: 1
                        color: "#dfe5ec"
                    }
                    MouseArea {
                        id: hdrMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            var inSearch = fileModel.searchMode;
                            function set(k, d) {
                                if (inSearch) {
                                    fileModel.searchSortKey = k;
                                    fileModel.searchSortDesc = d;
                                } else {
                                    fileModel.sortKey = k;
                                    fileModel.sortDesc = d;
                                }
                            }
                            if (hdr.activeKey !== hdr.key) {
                                // 首次点击:名称升序,其他降序
                                set(hdr.key, hdr.key !== 0);
                            } else if (!hdr.activeDesc) {
                                set(hdr.key, true);       // 升 → 降
                            } else {
                                set(-1, false);           // 降 → 不排序
                            }
                        }
                    }
                    // 左缘拖动调宽条(反馈轮5#2)。反馈轮8#6:mouse.x 是
                    // 相对坐标,列宽一变、句柄跟着挪,相对差恒为零——旧实现
                    // 拖一下就锁死不跟鼠标。改算 FileCanvas 根坐标下的光标
                    // 位置(几何重排不影响场景坐标),取逐次差值。
                    MouseArea {
                        visible: hdr.colWidth > 0
                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        width: 8
                        hoverEnabled: true
                        cursorShape: Qt.SizeHorCursor
                        property real prevSceneX: 0
                        function cursorSceneX(m) {
                            return mapToItem(root, 0, 0).x + m.x;
                        }
                        onPressed: function(mouse) { prevSceneX = cursorSceneX(mouse) }
                        onPositionChanged: function(mouse) {
                            if (!pressed) return;
                            var now = cursorSceneX(mouse);
                            hdr.widthDragged(now - prevSceneX);
                            prevSceneX = now;
                        }
                    }
                }

                SortHeader { label: "文件名"; key: 0; Layout.fillWidth: true }
                SortHeader {
                    label: "修改时间"; key: 3
                    colWidth: root.mtimeColWidth
                    onWidthDragged: root.mtimeColWidth = Math.max(84, root.mtimeColWidth - dx)
                }
                SortHeader {
                    label: "大小"; key: 2
                    colWidth: root.sizeColWidth
                    onWidthDragged: root.sizeColWidth = Math.max(54, root.sizeColWidth - dx)
                }
            }
        }

        // ── Paged file list(反馈轮5#3) ──
        // 模型只暴露已加载行(每页 200),滚到接近底部自动 loadMore 追加
        // 下一页;totalCount 仍是全量。ensureCached 的 200 行窗口缓存
        // 继续按需取数。
        ListView {
            id: listView
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            cacheBuffer: 600
            model: fileModel
            currentIndex: -1  // 反馈轮3#3:默认不选,详情栏不出现
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            onContentYChanged: {
                if (contentY + height > contentHeight - 320) {
                    fileModel.loadMore();
                }
            }
            onDragEnded: {
                if (contentY + height > contentHeight - 320) {
                    fileModel.loadMore();
                }
            }

            delegate: Rectangle {
                width: listView.width
                height: 30
                // 反馈轮5#2:斑马纹 + 行分隔线,不再"看着一片"
                color: ListView.isCurrentItem ? "#e8f5f0"
                     : (ma.containsMouse ? "#f0f6f3"
                       : (index % 2 === 0 ? "#f7f9fb" : "transparent"))

                // Selection's celadon left bar (B2 §4)
                Rectangle {
                    visible: ListView.isCurrentItem
                    width: 3; height: parent.height - 6
                    y: 3
                    color: "#2e8a76"
                }

                // 行底分隔线(反馈轮5#2)
                Rectangle {
                    anchors.bottom: parent.bottom
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 1
                    color: "#f0f2f5"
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
                    // 反馈轮8#6:列分隔线,与表头分隔对齐
                    Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; Layout.topMargin: 5; Layout.bottomMargin: 5; color: "#e4e9f0" }
                    // 反馈轮9#9:列序 修改时间在前、内容左对齐
                    Text {
                        text: mtimeText || ""
                        font.pixelSize: 11; color: "#8b95a0"
                        font.features: ({ "tnum": 1 })
                        Layout.preferredWidth: root.mtimeColWidth - 13
                    }
                    Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; Layout.topMargin: 5; Layout.bottomMargin: 5; color: "#e4e9f0" }
                    Text {
                        text: sizeText || ""
                        font.pixelSize: 11; color: "#59626d"
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: root.sizeColWidth - 13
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
