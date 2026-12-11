import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// StatusBar: bottom glass bar with library stats.
// Binds to EngineBridge's stats properties (30s refresh).

Rectangle {
    radius: 11
    color: Qt.rgba(1, 1, 1, 0.7)
    border.color: "#e0e0e0"
    border.width: 1

    Timer {
        interval: 30000
        running: true
        repeat: true
        onTriggered: bridge.refreshStats()
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        spacing: 15

        Text {
            text: "索引 " + (bridge.totalFiles || 0)
            font.pixelSize: 10; color: "#7d8792"
        }
        Text {
            text: "库容量 " + (bridge.totalBytesText || "—")
            font.pixelSize: 10; color: "#7d8792"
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
