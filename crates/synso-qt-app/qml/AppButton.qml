import QtQuick
import QtQuick.Controls.Basic

// AppButton:B2 主题按钮——青瓷实心主按钮,悬停加深、按下更沉、
// 禁用淡灰。反馈轮11#1:Basic 默认样式和配色不搭,全站统一。

Button {
    id: control

    implicitHeight: 28
    implicitWidth: Math.max(64, btnText.implicitWidth + 28)
    font.pixelSize: 11

    background: Rectangle {
        radius: 8
        color: !control.enabled ? "#c9d6d2"
             : control.pressed ? "#1f6455"
             : control.hovered ? "#277a67"
             : "#2e8a76"
        border.width: 1
        border.color: control.enabled ? "#1f6455" : "transparent"
    }

    contentItem: Text {
        id: btnText
        text: control.text
        font: control.font
        color: "white"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
