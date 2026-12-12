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

        // ── Column headers (click to sort) ──
        // Keys follow the FFI mapping: 0=Name 2=Size 3=Mtime. In search
        // mode no column is highlighted until one is picked (-1 =
        // relevance, the per-search default); picking one sorts the FULL
        // match set server-side. Clicking the active column toggles
        // direction; a new column starts asc for names, desc otherwise.
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 26
            spacing: 0

            component SortHeader : Item {
                id: hdr
                property string label
                property int key
                property int labelWidth: -1
                readonly property int activeKey: fileModel.searchMode
                    ? fileModel.searchSortKey : fileModel.sortKey
                readonly property bool activeDesc: fileModel.searchMode
                    ? fileModel.searchSortDesc : fileModel.sortDesc
                implicitWidth: labelWidth > 0 ? labelWidth : hdrTxt.implicitWidth + arrowTxt.implicitWidth + 22
                height: 26

                Text {
                    id: hdrTxt
                    anchors.left: parent.left
                    anchors.leftMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: hdr.label
                    font.pixelSize: 10
                    color: hdr.activeKey === hdr.key ? "#2e8a76" : "#8b95a0"
                    font.bold: hdr.activeKey === hdr.key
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
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        var inSearch = fileModel.searchMode;
                        if (hdr.activeKey === hdr.key) {
                            if (inSearch) fileModel.searchSortDesc = !hdr.activeDesc;
                            else fileModel.sortDesc = !hdr.activeDesc;
                        } else {
                            var desc = (hdr.key !== 0); // Name asc, Size/Mtime desc
                            if (inSearch) {
                                fileModel.searchSortKey = hdr.key;
                                fileModel.searchSortDesc = desc;
                            } else {
                                fileModel.sortKey = hdr.key;
                                fileModel.sortDesc = desc;
                            }
                        }
                    }
                }
            }

            SortHeader { label: "文件名"; key: 0; Layout.fillWidth: true }
            SortHeader { label: "大小"; key: 2; labelWidth: 78 }
            SortHeader { label: "修改时间"; key: 3; labelWidth: 104 }
        }

        // ── Virtual-scrolling file list ──
        // Lazy by design: rowCount is the full count, data() fetches
        // 200-row windows (ensureCached) as rows become visible; the
        // cacheBuffer pre-renders ahead so hitting the bottom appends
        // the next batch without blank rows.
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

            delegate: Rectangle {
                width: listView.width
                height: 30
                color: ListView.isCurrentItem ? "#e8f5f0" : "transparent"

                // Selection's celadon left bar (B2 §4)
                Rectangle {
                    visible: ListView.isCurrentItem
                    width: 3; height: parent.height - 6
                    y: 3
                    color: "#2e8a76"
                }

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
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: 65
                    }
                    Text {
                        text: mtimeText || ""
                        font.pixelSize: 11; color: "#8b95a0"
                        font.features: ({ "tnum": 1 })
                        horizontalAlignment: Text.AlignRight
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
