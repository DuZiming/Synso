import QtQuick
import QtQuick.Controls.Basic

// AppComboBox:B2 主题下拉框——白底圆角、青瓷聚焦描边、弹层圆角白卡、
// 悬停浅青瓷高亮。反馈轮11#1:Basic 默认样式和配色不搭,全站统一。
// 兼容字符串数组和 textRole 对象数组两种 model。

ComboBox {
    id: control

    implicitHeight: 28
    font.pixelSize: 11

    // 反馈轮12#1:弹层宽度按最长选项自适应(旧=控件宽度,"跟随系统"
    // 被截成"跟...统")。TextMetrics 量 textAt(i),文本模型和
    // textRole 对象模型都覆盖。
    TextMetrics { id: cbTm; font: control.font }
    property real longestItemWidth: {
        var w = 0;
        for (var i = 0; i < count; i++) {
            cbTm.text = textAt(i) || "";
            w = Math.max(w, cbTm.advanceWidth);
        }
        return w;
    }

    background: Rectangle {
        radius: 8
        color: control.hovered ? "#f6faf8" : "#ffffff"
        border.width: 1
        border.color: control.popup.visible ? "#2e8a76"
                     : (control.hovered ? "#c4ccd8" : "#dfe2ea")
    }

    contentItem: Text {
        leftPadding: 10
        rightPadding: 28
        text: control.displayText
        font: control.font
        color: "#2b323c"
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideMiddle
    }

    indicator: Text {
        x: control.width - width - 10
        y: control.topPadding + control.height / 2 - height / 2
        text: "▾"
        font.pixelSize: 10
        color: control.popup.visible ? "#2e8a76" : "#8b95a0"
    }

    delegate: ItemDelegate {
        id: item
        required property int index
        required property var modelData
        width: ListView.view.width
        highlighted: ListView.isCurrentItem

        contentItem: Text {
            leftPadding: 8
            rightPadding: 8
            text: {
                var md = item.modelData;
                if (md !== undefined && md !== null && control.textRole
                    && md[control.textRole] !== undefined)
                    return md[control.textRole];
                return String(md);
            }
            font: control.font
            color: item.ListView.isCurrentItem ? "#1f6455" : "#2b323c"
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideMiddle
        }
        background: Rectangle {
            radius: 6
            color: item.hovered ? "#e8f5f0"
                 : (item.ListView.isCurrentItem ? "#f0f8f5" : "transparent")
        }
    }

    popup: Popup {
        y: control.height + 4
        width: Math.max(control.width, control.longestItemWidth + 40)
        padding: 6
        implicitHeight: Math.min(contentItem.implicitHeight + 12, 320)

        background: Rectangle {
            radius: 10
            color: "#ffffff"
            border.color: "#e0e4eb"
            border.width: 1
        }
        contentItem: ListView {
            clip: true
            implicitHeight: contentHeight
            model: control.popup.visible ? control.delegateModel : null
            currentIndex: control.highlightedIndex
            spacing: 2
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        }
    }
}
