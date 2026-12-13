import QtQuick
import QtQuick.Controls.Basic

// AppCheckBox:B2 主题复选框(青瓷选中、白底圆角、悬停描边)。
// 反馈轮11#1:Basic 默认样式和应用配色不搭,全站统一换这个。

CheckBox {
    id: control

    implicitWidth: indicator.implicitWidth + (text ? (label.implicitWidth + spacing) : 0)
    implicitHeight: 22
    spacing: 6

    indicator: Rectangle {
        implicitWidth: 18
        implicitHeight: 18
        x: 0
        y: parent.height / 2 - height / 2
        radius: 5
        color: control.checked ? "#2e8a76" : "#ffffff"
        border.width: control.checked || control.hovered ? 2 : 1
        border.color: control.checked ? "#1f6455"
                     : (control.hovered ? "#9db8b0" : "#c6ccd6")
        Text {
            anchors.centerIn: parent
            text: "✓"
            visible: control.checked
            color: "#ffffff"
            font.pixelSize: 12
            font.bold: true
        }
    }

    contentItem: Text {
        id: label
        text: control.text
        font: control.font
        color: control.checked ? "#1f6455" : "#2b323c"
        verticalAlignment: Text.AlignVCenter
        leftPadding: control.indicator.width + control.spacing
    }
}
