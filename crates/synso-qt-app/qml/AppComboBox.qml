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
    // 被截成"跟...统")。反馈轮14#6:闭合控件本身也按最长项撑宽。
    // 量宽必须命令式(onModelChanged 里算),不能写绑定——绑定链
    // implicitWidth ← longestItemWidth ← model 读取会实例化内部
    // delegateModel → 又回头依赖宽度,QML 引擎报 Binding loop。
    TextMetrics { id: cbTm; font: control.font }
    property real longestItemWidth: 0
    function recomputeLongest() {
        var w = 0;
        var m = control.model;
        if (m && m.length !== undefined) {
            for (var i = 0; i < m.length; i++) {
                var it = m[i];
                var t = (control.textRole && it && it[control.textRole] !== undefined)
                        ? it[control.textRole] : it;
                cbTm.text = (t === null || t === undefined) ? "" : String(t);
                w = Math.max(w, cbTm.advanceWidth);
            }
        }
        control.longestItemWidth = w;
    }
    onModelChanged: recomputeLongest()
    onTextRoleChanged: recomputeLongest()
    Component.onCompleted: recomputeLongest()
    implicitWidth: Math.max(120, longestItemWidth + 44)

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
        // 反馈轮15#7:弹层宽 = 按钮宽(闭合按钮已按最长项撑开,两边
        // 严格同宽才协调;不再各自为政)。
        width: control.width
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
