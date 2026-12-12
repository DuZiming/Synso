import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// 智能目录 — placeholder page (feedback #3: rail entry exists, page to come).
// Saved searches ("大于100MB的视频" etc.) will land here; B2 §5 grouping.

Rectangle {
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)
    border.color: "#e0e0e0"
    border.width: 1

    ColumnLayout {
        anchors.centerIn: parent
        spacing: 14

        Text {
            text: "智能目录"
            font.pixelSize: 22; font.bold: true
            color: "#2b323c"
            Layout.alignment: Qt.AlignHCenter
        }
        Text {
            text: "把常用的检索条件保存成目录,例如「最近 30 天的视频」「大于 100MB 的文档」"
            font.pixelSize: 13
            color: "#59626d"
            Layout.alignment: Qt.AlignHCenter
        }
        Text {
            text: "即将上线 — 本轮先占位接入左侧导航"
            font.pixelSize: 11
            color: "#8b95a0"
            Layout.alignment: Qt.AlignHCenter
        }
    }
}
