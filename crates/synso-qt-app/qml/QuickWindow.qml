import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// QuickWindow: the double-Ctrl launcher window (wave-1 Task 9),
// Qt-native replacement of the Tauri quick window. Created once at
// startup and kept hidden — showing is a pure show()/raise() (zero
// WebView, zero IPC). Behavior parity with the Tauri version:
// 30ms-debounced search (its own FileModel in search mode), modifier
// chips from the engine's own parse, ↑↓ moves the selection, Enter
// opens with the default app, Ctrl+Enter reveals in Explorer, Esc or
// focus loss hides, re-show keeps the query and selects it, an empty
// query lists the most recent entries.

Window {
    id: quickWin
    width: 680
    height: 460
    visible: false
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowStaysOnTopHint
    // 反馈轮6#1:不要挂在主窗的 transientParent 下——主窗隐藏在托盘时,
    // 激活 Tool 窗会把它的宿主(主窗)一起带出来。独立顶层后点击/激活
    // 只影响本窗。
    transientParent: null
    color: "transparent"
    title: "Synso Quick Search"

    property int selectedIndex: -1
    property var parsed: null
    property var menu: null
    property int ctxHitIndex: -1

    function focusInput() {
        searchInput.forceActiveFocus();
        searchInput.cursorPosition = searchInput.length;
    }

    function summon() {
        if (quickWin.visible) return;  // a double while open must not re-show
        quickWin.show();
        quickWin.raise();
        quickWin.requestActivate();
        // 反馈轮7#1:钩子唤起拿不到前台权,requestActivate 会被 Windows
        // 前台锁拒绝——原生级强提(AttachThreadInput+SetForegroundWindow)。
        if (bridge) bridge.forceForeground(quickWin);
        selectedIndex = -1;
        menu = null;
        // 反馈轮5#5/6#1:数据重拉放 show 之后;焦点在激活完成后落进
        // 输入框(不整段高亮,光标在末尾)。0/120/350ms 三次重试,
        // 激活未成则连前台一起重提。
        summonReload.restart();
        focusTimer0.restart();
        focusTimer1.restart();
        focusTimer2.restart();
    }

    Timer { id: focusTimer0; interval: 0; onTriggered: if (quickWin.visible) focusInput() }
    Timer {
        id: focusTimer1; interval: 120
        onTriggered: if (quickWin.visible && !quickWin.active) {
            if (bridge) bridge.forceForeground(quickWin);
            focusInput();
        }
    }
    Timer {
        id: focusTimer2; interval: 350
        onTriggered: if (quickWin.visible && !quickWin.active) {
            if (bridge) bridge.forceForeground(quickWin);
            focusInput();
        }
    }

    Timer {
        id: summonReload
        interval: 0
        onTriggered: {
            // Empty query = the recent-entries list; refresh it (the model's
            // initial reload races the engine's open).
            if (!quickModel.searchMode) quickModel.reload();
        }
    }

    // ── Context-menu row(反馈轮3#7:悬停高亮 + 分隔线 + 可点击) ──
    component MItem : Rectangle {
        id: mrow
        property string label
        property bool last: false
        signal chosen()
        width: parent ? parent.width : 160
        height: 32
        radius: 6
        color: mrowMa.containsMouse ? "#e8f5f0" : "transparent"
        Text {
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            text: mrow.label
            font.pixelSize: 12
            color: mrowMa.containsMouse ? "#1f6455" : "#2b323c"
        }
        Rectangle {
            visible: !mrow.last
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 6
            anchors.rightMargin: 6
            height: 1
            color: "#eef0f4"
        }
        MouseArea {
            id: mrowMa
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: mrow.chosen()
        }
    }

    function dismiss() {
        quickWin.visible = false;
        menu = null;
    }

    onVisibleChanged: {
        if (visible) {
            // Top edge at 18% of the screen, horizontally centered
            // (Everything-style, matching the Tauri window).
            quickWin.x = Math.round((Screen.width - quickWin.width) / 2);
            quickWin.y = Math.round(Screen.height * 0.18);
        }
    }
    onActiveChanged: {
        if (!active && visible) dismiss();  // hide on focus loss
        else if (active && visible) {
            // 反馈轮5#5:激活完成后聚焦,光标到末尾——不整段高亮。
            searchInput.forceActiveFocus();
            searchInput.cursorPosition = searchInput.length;
        }
    }

    Connections {
        target: bridge
        function onQuickInvoke() { summon(); }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: 12
        color: Qt.rgba(0.99, 0.99, 1.0, 0.98)
        border.color: "#d8dce4"
        border.width: 1
        clip: true

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // ── Search input ──
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 48
                color: "transparent"

                TextField {
                    id: searchInput
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    font.pixelSize: 16
                    placeholderText: "搜索文件名…(支持 ext: 类型、size:>100mb、path: 前缀)"
                    background: null
                    selectByMouse: true
                    onTextChanged: {
                        // Debounce lives in quickModel.setQuery (200ms in
                        // FileModel; the engine path itself is µs-scale).
                        quickModel.query = text;
                        selectedIndex = -1;
                        // A cleared query shows the recents — stale
                        // modifier chips must not outlive it.
                        if (text.trim() === "") quickWin.parsed = null;
                    }

                    // Enter acts ONLY outside IME composition (Chinese
                    // input: the composer owns Enter until it commits —
                    // the Tauri window's isComposing guard). Key events
                    // carry the modifier; accepted() carries nothing.
                    Keys.onReturnPressed: function(event) {
                        if (searchInput.inputMethodComposing) return;
                        activate((event.modifiers & Qt.ControlModifier) !== 0);
                    }
                    Keys.onEnterPressed: function(event) {
                        if (searchInput.inputMethodComposing) return;
                        activate((event.modifiers & Qt.ControlModifier) !== 0);
                    }
                    Keys.onDownPressed: move(1)
                    Keys.onUpPressed: move(-1)
                    Keys.onEscapePressed: dismiss()
                }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: "#eceef2" }

            // ── Modifier chips ──
            Row {
                Layout.fillWidth: true
                Layout.leftMargin: 14
                Layout.topMargin: 6
                spacing: 6
                visible: chipsRepeater.count > 0

                Repeater {
                    id: chipsRepeater
                    model: {
                        var out = [];
                        if (quickWin.parsed) {
                            var p = quickWin.parsed;
                            if (p.ext) out.push("ext:" + p.ext);
                            if (p.min_size) out.push("size:>" + fmtBytes(p.min_size - 1));
                            if (p.max_size) out.push("size:<" + fmtBytes(p.max_size + 1));
                            if (p.path_prefix) out.push("path:" + p.path_prefix);
                        }
                        return out;
                    }
                    Rectangle {
                        width: chipText.implicitWidth + 18
                        height: 20
                        radius: 10
                        color: "#f0f5f3"
                        border.color: "#cfe3dc"
                        Text {
                            id: chipText
                            anchors.centerIn: parent
                            text: modelData
                            font.pixelSize: 10; color: "#2e8a76"
                            font.family: "Consolas"
                        }
                    }
                }
            }

            // ── Results ──
            ListView {
                id: resultList
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: quickModel
                boundsBehavior: Flickable.StopAtBounds
                spacing: 1
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                delegate: Rectangle {
                    width: resultList.width
                    height: 48
                    color: index === quickWin.selectedIndex
                           ? "#e8f5f0"
                           : (rowMa.containsMouse ? "#f4f6f8" : "transparent")

                    // 反馈轮8#1:Everything 式两行——上行"类型图标+文件名"
                    //(大字),下行"完整路径 … 大小/时间"(小字同款)。
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        anchors.topMargin: 6
                        anchors.bottomMargin: 6
                        spacing: 10

                        // 文件类型图标(按扩展名分类的线型 SVG,垂直居中)
                        Image {
                            Layout.preferredWidth: 18
                            Layout.preferredHeight: 18
                            Layout.alignment: Qt.AlignVCenter
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            source: "data:image/svg+xml;utf8," +
                                    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' " +
                                    "stroke='" + encodeURIComponent(quickWin.typeColor(name)) + "' stroke-width='1.7' " +
                                    "stroke-linecap='round' stroke-linejoin='round'><path d='" +
                                    quickWin.typeIcon(name) + "'/></svg>"
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Text {
                                    text: name || ""
                                    font.pixelSize: 13
                                    color: "#2b323c"
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: sizeText || ""
                                    font.pixelSize: 10; color: "#8b95a0"
                                    font.features: ({ "tnum": 1 })
                                    horizontalAlignment: Text.AlignRight
                                    Layout.preferredWidth: 66
                                }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Text {
                                    text: path || ""
                                    font.pixelSize: 10; color: "#8b95a0"
                                    elide: Text.ElideMiddle
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: mtimeText || ""
                                    font.pixelSize: 10; color: "#8b95a0"
                                    font.features: ({ "tnum": 1 })
                                    horizontalAlignment: Text.AlignRight
                                    Layout.preferredWidth: 96
                                }
                            }
                        }
                    }

                    // 反馈轮3#7:行间分隔线,避免"看着一片"
                    Rectangle {
                        anchors.bottom: parent.bottom
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        height: 1
                        color: "#eef0f4"
                        visible: index < quickModel.totalCount - 1
                    }

                    MouseArea {
                        id: rowMa
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onPositionChanged: quickWin.selectedIndex = index
                        onClicked: function(mouse) {
                            if (mouse.button === Qt.RightButton) {
                                // Right-click selects first, then opens the
                                // menu at the WINDOW-relative point, clamped.
                                quickWin.selectedIndex = index;
                                quickWin.ctxHitIndex = index;
                                var pt = mapToItem(quickWin.contentItem, mouse.x, mouse.y);
                                quickWin.menu = {
                                    x: Math.max(0, Math.min(pt.x, quickWin.width - 190)),
                                    y: Math.max(0, Math.min(pt.y, quickWin.height - 130))
                                };
                            } else {
                                quickWin.selectedIndex = index;
                                activate(false);
                            }
                        }
                    }
                }
            }

            // ── Footer ──
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 26
                color: "#fafbfd"

                Text {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    verticalAlignment: Text.AlignVCenter
                    text: quickModel.searchMode
                          ? quickModel.totalCount + " 项 · ↑↓ 选择 · Enter 打开 · Ctrl+Enter 定位 · Esc 隐藏"
                          : "最近文件 · ↑↓ 选择 · Enter 打开 · Ctrl+Enter 定位 · Esc 隐藏"
                    font.pixelSize: 9; color: "#8b95a0"
                }
            }
        }

        // ── Context menu(反馈轮3#7) ──
        // A plain overlay INSIDE the window — the old Popup opened a
        // separate popup window that tripped the Tool window's
        // active-change dismissal, so hover/clicks never arrived.
        Item {
            id: ctxLayer
            anchors.fill: parent
            visible: quickWin.menu !== null
            z: 50

            // Click anywhere outside the menu closes it.
            MouseArea {
                anchors.fill: parent
                onClicked: quickWin.menu = null
            }

            Rectangle {
                x: quickWin.menu ? quickWin.menu.x : 0
                y: quickWin.menu ? quickWin.menu.y : 0
                width: 170
                height: menuCol.height + 8
                radius: 9
                color: "#ffffff"
                border.color: "#d8dce4"

                Column {
                    id: menuCol
                    x: 4
                    y: 4
                    width: parent.width - 8

                    MItem {
                        label: "打开"
                        onChosen: quickWin.menuAction("open")
                    }
                    MItem {
                        label: "打开文件位置"
                        onChosen: quickWin.menuAction("reveal")
                    }
                    MItem {
                        label: "复制路径"
                        last: true
                        onChosen: quickWin.menuAction("copy")
                    }
                }
            }
        }
    }

    function menuAction(action) {
        var idx = ctxLayer.visible ? quickWin.ctxHitIndex : -1;
        quickWin.menu = null;
        if (idx < 0) return;
        var id = quickModel.detailData(idx, "fileId");
        if (!id) return;
        if (action === "open") { bridge.quickOpen(id); quickWin.dismiss(); }
        else if (action === "reveal") { bridge.quickReveal(id); quickWin.dismiss(); }
        else { bridge.quickCopyPath(id); }
    }

    // Pending parse refresh (30ms-debounced with the model's own search
    // debounce, close enough for chips whose data arrives with results).
    Timer {
        id: parseTimer
        interval: 250
        running: visible && quickModel.searchMode
        repeat: true
        onTriggered: {
            try {
                quickWin.parsed = JSON.parse(bridge.parsePreview(quickModel.query));
            } catch (e) {
                quickWin.parsed = null;
            }
        }
    }

    function move(delta) {
        if (quickModel.totalCount === 0) { selectedIndex = -1; return; }
        selectedIndex = Math.max(0, Math.min(quickModel.totalCount - 1, selectedIndex + delta));
        resultList.positionViewAtIndex(selectedIndex, ListView.Contain);
        resultList.currentIndex = selectedIndex;
    }

    function activate(reveal) {
        if (selectedIndex < 0) return;
        var id = quickModel.detailData(selectedIndex, "fileId");
        if (!id) return;
        if (reveal) bridge.quickReveal(id);
        else bridge.quickOpen(id);
        dismiss();
    }

    function fmtBytes(b) {
        var s = b || 0;
        if (s < 1048576) return (s/1024).toFixed(1) + " KB";
        if (s < 1073741824) return (s/1048576).toFixed(1) + " MB";
        return (s/1073741824).toFixed(1) + " GB";
    }

    // ── 反馈轮8#1:文件类型图标(扩展名 → 线型 SVG + 类别色) ──
    function typeKind(fileName) {
        var ext = String(fileName || "").split(".").pop().toLowerCase();
        switch (ext) {
        case "jpg": case "jpeg": case "png": case "gif": case "webp":
        case "bmp": case "svg": case "ico": case "heic": case "avif":
            return "image";
        case "mp4": case "mkv": case "avi": case "mov": case "webm":
        case "wmv": case "flv": case "m4v": case "ts":
            return "video";
        case "mp3": case "wav": case "flac": case "ogg": case "m4a":
        case "aac": case "wma": case "opus":
            return "audio";
        case "pdf": case "doc": case "docx": case "xls": case "xlsx":
        case "ppt": case "pptx": case "txt": case "md": case "csv":
        case "rtf": case "odt":
            return "doc";
        case "zip": case "rar": case "7z": case "tar": case "gz":
        case "bz2": case "xz": case "iso":
            return "archive";
        case "exe": case "msi": case "bat": case "cmd": case "appx":
            return "exe";
        case "rs": case "py": case "js": case "ts": case "cpp": case "cc":
        case "c": case "h": case "hpp": case "java": case "go": case "rb":
        case "php": case "sh": case "ps1": case "json": case "xml":
        case "yml": case "yaml": case "toml": case "qml": case "css":
        case "html": case "sql":
            return "code";
        default:
            return "other";
        }
    }
    function typeIcon(fileName) {
        switch (typeKind(fileName)) {
        case "image":   return "M4 5h16v14H4z M5 17l5-5 3 3 3-3 4 4 M9 9.5a1 1 0 1 0 0-0.01";
        case "video":   return "M5 5l14 7-14 7z";
        case "audio":   return "M9 17V5l9-2v12 M6 19a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z";
        case "doc":     return "M6 3h8l4 4v14H6z M14 3v4h4 M9 12h6 M9 16h6";
        case "archive": return "M4 7h16v13H4z M4 7l2-3h12l2 3 M12 11v5 M10 13h4";
        case "exe":     return "M4 5h16v14H4z M4 9h16 M8 7v-2 M16 7v-2 M7 13h2v2H7z M13 13h2v2h-2z";
        case "code":    return "M8 6l-5 6 5 6 M16 6l5 6-5 6 M13 5l-2 14";
        default:        return "M6 3h8l4 4v14H6z M14 3v4h4";
        }
    }
    function typeColor(fileName) {
        switch (typeKind(fileName)) {
        case "image":   return "#2e8a76";
        case "video":   return "#4a7fb5";
        case "audio":   return "#9a6bb0";
        case "doc":     return "#c9825f";
        case "archive": return "#8a8f98";
        case "exe":     return "#4a5560";
        case "code":    return "#5f8a4a";
        default:        return "#b0b8c0";
        }
    }
}
