import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// StatusBar: bottom glass bar with library stats.
// Binds to EngineBridge's stats properties (30s refresh).
// Click anywhere to open the detail popup: per-volume capacity +
// index coverage, hash counters, last scan (B2 §9).

Rectangle {
    id: root
    radius: 11
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1

    // 反馈轮15#9:卷列表异步加载中(弹层占位文案)
    property bool volLoading: false

    function fmtBytes(b) {
        var s = b || 0;
        if (s < 1048576) return (s/1024).toFixed(1) + " KB";
        if (s < 1073741824) return (s/1048576).toFixed(1) + " MB";
        if (s < 1099511627776) return (s/1073741824).toFixed(1) + " GB";
        return (s/1099511627776).toFixed(1) + " TB";
    }

    Timer {
        interval: 30000
        running: true
        repeat: true
        onTriggered: bridge.refreshStats()
    }

    // ── Detail popup (per-volume + hash coverage) ──
    // 反馈轮15#9:两处修——① 卷列表改异步(volumeListAsync):同步查卷
    // 遇掉线网络卷能卡住 GUI 数秒,点开就"无响应";② 内容列改顶部锚定
    // +显式上下边距,不再整体贴着卡片底边。
    Popup {
        id: detailPopup
        y: -detailPopup.height - 10
        width: Math.min(420, root.width - 16)
        height: popupCol.implicitHeight + 28
        padding: 0
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        modal: false

        background: Rectangle {
            radius: 12
            color: Qt.rgba(1, 1, 1, 0.94)
            border.color: "#e0e0e0"
        }

        onAboutToShow: {
            bridge.refreshStats();
            volumeModel.clear();
            root.volLoading = true;
            bridge.volumeListAsync();
        }
        onClosed: root.volLoading = false

        Connections {
            target: bridge
            function onVolumeListReady(json) {
                if (!detailPopup.visible) return;
                volumeModel.clear();
                try {
                    var vols = JSON.parse(json);
                    for (var i = 0; i < vols.length; i++) {
                        volumeModel.append(vols[i]);
                    }
                } catch (e) {
                    volumeModel.clear();
                }
                root.volLoading = false;
            }
            // 反馈轮17#4:扫描完成/统计刷新时弹卡若开着,卷明细跟着
            // 重拉——此前只在打开瞬间取数,开着弹卡看扫描,数字永远
            // 停在打开那一刻。
            function onStatsChanged() {
                if (!detailPopup.visible) return;
                bridge.volumeListAsync();
            }
        }

        ColumnLayout {
            id: popupCol
            anchors { top: parent.top; left: parent.left; right: parent.right }
            anchors.margins: 14
            spacing: 6

            Text { text: "各盘明细"; font.pixelSize: 12; font.bold: true }

            Text {
                visible: root.volLoading
                text: "卷信息加载中…"
                font.pixelSize: 10; color: "#8b95a0"
            }

            Repeater {
                id: volumeRepeater
                model: ListModel { id: volumeModel }

                Rectangle {
                    Layout.fillWidth: true
                    height: 44
                    radius: 8
                    color: "transparent"
                    border.color: "#efefef"
                    border.width: 1

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 1

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: (model.label || model.path) + "  (" + model.path + ")"
                                font.pixelSize: 11; font.bold: true
                                elide: Text.ElideMiddle
                                Layout.fillWidth: true
                            }
                            Text {
                                text: fmtBytes(model.used_bytes) + " / " + fmtBytes(model.total_bytes)
                                font.pixelSize: 10; color: "#59626d"
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: "可用 " + fmtBytes(model.available_bytes)
                                font.pixelSize: 9; color: "#8b95a0"
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: model.used_bytes > 0
                                    ? "已索引 " + fmtBytes(model.indexed_bytes)
                                      + " · 覆盖 " + Math.round(model.indexed_bytes * 100 / model.used_bytes) + "%"
                                    : "已索引 " + fmtBytes(model.indexed_bytes)
                                font.pixelSize: 9
                                color: model.unindexed_bytes > 0 ? "#c9825f" : "#2e8a76"
                            }
                        }
                    }
                }
            }

            Text {
                visible: volumeModel.count === 0 && !root.volLoading
                text: "未检测到固定卷"
                font.pixelSize: 10; color: "#8b95a0"
            }

            // 反馈轮17#4:覆盖率的口径写在弹卡里——"已索引/磁盘已用",
            // 缺口是页面文件/系统保护区这类不索引内容;扫描不会让它
            // 涨到 100%,不是没生效。
            Text {
                visible: volumeModel.count > 0
                Layout.fillWidth: true
                text: "覆盖 = 已索引 ÷ 磁盘已用;缺口为页面文件/系统区等不入库内容"
                font.pixelSize: 9; color: "#a8b0ba"
                wrapMode: Text.WordWrap
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: "#eee" }

            Text {
                text: "hash:首算 " + (bridge.hashedFirst || 0)
                      + " · 全量 " + (bridge.hashedFull || 0)
                      + " · 跳过 " + (bridge.hashSkipped || 0)
                font.pixelSize: 10; color: "#59626d"
            }
            Text {
                text: "上次更新 " + (bridge.lastScanText || "—")
                      + " · 目录 " + (bridge.totalDirs || 0)
                font.pixelSize: 10; color: "#8b95a0"
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: detailPopup.open()
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        spacing: 15

        Text {
            text: "索引 " + (bridge.totalFiles || 0)
            font.pixelSize: 10; color: "#7d8792"
            font.features: ({ "tnum": 1 })
        }
        Text {
            text: "库容量 " + (bridge.totalBytesText || "—")
            font.pixelSize: 10; color: "#7d8792"
            font.features: ({ "tnum": 1 })
        }
        Text {
            text: "hash " + (bridge.hashPercentText || "—")
            font.pixelSize: 10; color: "#7d8792"
        }
        Item { Layout.fillWidth: true }
        Text {
            text: "上次更新 " + (bridge.lastScanText || "—")
            font.pixelSize: 10; color: "#7d8792"
        }
    }
}
