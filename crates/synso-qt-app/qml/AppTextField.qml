import QtQuick
import QtQuick.Controls.Basic

// AppTextField:B2 主题输入框——白底圆角、聚焦青瓷描边、悬停浅描边。
// 反馈轮11#1:Basic 默认样式和配色不搭,全站统一。

TextField {
    id: control

    font.pixelSize: 11
    color: "#2b323c"
    placeholderTextColor: "#b0b8c0"
    selectByMouse: true
    leftPadding: 10
    rightPadding: 10
    topPadding: 5
    bottomPadding: 5
    implicitHeight: 28

    background: Rectangle {
        radius: 8
        color: "#ffffff"
        border.width: 1
        border.color: control.activeFocus ? "#2e8a76"
                     : (control.hovered ? "#c4ccd8" : "#dfe2ea")
    }
}
