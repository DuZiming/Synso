import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// SettingsView: minimal settings page (language, scan trigger, about).

Rectangle {
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.85)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 20
        spacing: 12

        Text { text: "设置"; font.pixelSize: 16; font.bold: true }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        // Scan trigger
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "全盘扫描"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            Button {
                text: "开始扫描"
                onClicked: {
                    if (bridge) bridge.scanStart();
                }
            }
        }

        // Dedup trigger
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "查重分析"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            Button {
                text: "开始查重"
                onClicked: {
                    if (bridge) bridge.dedupStart();
                }
            }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        // About
        Text {
            text: "Synso Qt v0.1 · " + (bridge ? bridge.totalFiles : 0) + " files indexed"
            font.pixelSize: 11; color: "#8b95a0"
        }
        Text {
            text: "Database: " + (typeof dbPath !== 'undefined' ? dbPath : "")
            font.pixelSize: 10; color: "#b0b0b0"
        }

        Item { Layout.fillHeight: true }
    }
}
