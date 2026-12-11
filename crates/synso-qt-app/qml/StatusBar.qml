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
    Popup {
        id: detailPopup
        y: -detailPopup.height - 8
        width: Math.min(420, root.width - 16)
        height: popupCol.implicitHeight + 24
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
            try {
                var vols = JSON.parse(bridge.volumeListJson());
                for (var i = 0; i < vols.length; i++) {
                    volumeModel.append(vols[i]);
                }
            } catch (e) {
                volumeModel.clear();
            }
        }

        ColumnLayout {
            id: popupCol
            anchors.fill: parent
            anchors.margins: 12
            spacing: 6

            Text { text: "各盘明细"; font.pixelSize: 12; font.bold: true }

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
                visible: volumeModel.count === 0
                text: "未检测到固定卷"
                font.pixelSize: 10; color: "#8b95a0"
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
