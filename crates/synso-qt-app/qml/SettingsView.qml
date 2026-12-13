import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// SettingsView: scan/dedup triggers, language, dedup gear, index
// volumes, blacklist/whitelist path rules (反馈轮19#3:内置排除规则置顶
// 只读展示;白名单优先于黑名单) — persisted through the engine's settings
// (read-modify-write the full Settings JSON so other fields survive)
// plus the live scan-scope apply. Language/gear persist for their
// consumers (Qt i18n is the B2 closing round; gear takes effect on the
// next dedup run).

Rectangle {
    id: root
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.78)

    // The full Settings object as loaded; edits mutate this copy.
    property var settings: null
    // Fixed volumes (label/path) for the checkbox list.
    property var volumes: []
    // 反馈轮16#5:扫描进行中(按钮禁用 + 状态行进度)。点击即置位,
    // 引擎的 scanProgress/scanFinished/scanFailed 信号随后接管。
    property bool scanning: false

    function loadSettings() {
        try {
            root.settings = JSON.parse(bridge.settingsGetJson());
        } catch (e) {
            root.settings = {};
        }
        // 反馈轮16#5:卷列表改异步(r15#9 同款)——同步版遇掉线网络卷
        // 能把 GUI 卡住几秒,而设置页正是用户最常停留的页面。
        bridge.volumeListAsync();

        var lang = root.settings.lang || "auto";
        langBox.currentIndex = lang === "zh" ? 1 : (lang === "en" ? 2 : 0);

        var gear = root.settings.dedup_gear || "standard";
        gearBox.currentIndex = gear === "gentle" ? 0 : (gear === "turbo" ? 2 : 1);

        exclModel.clear();
        // 反馈轮19#3:引擎内置的排除规则置顶展示(不可移除,引擎侧
        // 硬规则,不进 settings.exclusions——存一份会在下次规则演化时
        // 变成可删的旧条目)。
        var builtins = [
            { rule: "$Recycle.Bin",     note: "回收站(永不索引)" },
            { rule: "WPSDrive",         note: "WPS 云盘" },
            { rule: "WPS Cloud Files",  note: "WPS 云文件" },
            { rule: "OneDrive",         note: "OneDrive 同步" },
            { rule: "iCloudDrive",      note: "iCloud 同步" }
        ];
        for (var b = 0; b < builtins.length; b++)
            exclModel.append({ rule: builtins[b].rule, note: builtins[b].note, builtin: true });
        var ex = root.settings.exclusions || [];
        for (var j = 0; j < ex.length; j++)
            exclModel.append({ rule: ex[j], note: "", builtin: false });

        // 反馈轮19#3:白名单(命中的路径优先于黑名单收录;回收站除外)
        inclModel.clear();
        var inc = root.settings.inclusions || [];
        for (var k = 0; k < inc.length; k++) inclModel.append({ rule: inc[k] });
        statusText.text = "";
    }

    // 卷列表异步到达 → 建勾选列表(checked 取自 settings.volumes,
    // 空列表 = 全部固定卷,渲染为全勾)。
    function buildVolumeChecks(vols) {
        root.volumes = vols;
        var included = (root.settings ? root.settings.volumes : null) || [];
        volumeChecks.clear();
        for (var v = 0; v < vols.length; v++) {
            volumeChecks.append({
                label: vols[v].label,
                path: vols[v].path,
                checked: included.length === 0 || included.indexOf(vols[v].path) >= 0
            });
        }
    }

    // Page-activation reload (Main.qml calls this when the page becomes
    // current): the page is created before the engine opens, so the
    // creation-time load ran against a closed handle.
    function reloadFromEngine() {
        loadSettings();
    }

    function saveSettings() {
        // Refuse the read-modify-write from an empty base — the engine
        // is not open yet and serde defaults would wipe every
        // non-edited persisted field.
        if (!root.settings || Object.keys(root.settings).length === 0) {
            statusText.color = "#c9825f";
            statusText.text = "引擎尚未就绪,请稍候再试";
            return;
        }
        var langValues = ["auto", "zh", "en"];
        root.settings.lang = langValues[langBox.currentIndex];
        var gearValues = ["gentle", "standard", "turbo"];
        root.settings.dedup_gear = gearValues[gearBox.currentIndex];

        var vols = [];
        var allChecked = true;
        for (var i = 0; i < volumeChecks.count; i++) {
            if (!volumeChecks.get(i).checked) { allChecked = false; }
            else vols.push(volumeChecks.get(i).path);
        }
        // Nothing checked is ALSO "all" in core semantics — an empty
        // list means every fixed volume. Keep the all-checked spelling.
        root.settings.volumes = allChecked ? [] : vols;

        // 反馈轮19#3:内置展示行(builtin)不落盘——引擎侧常开;
        // 只把用户自己加的黑名单条目存进 settings.exclusions。
        var ex = [];
        for (var j = 0; j < exclModel.count; j++)
            if (!exclModel.get(j).builtin) ex.push(exclModel.get(j).rule);
        root.settings.exclusions = ex;

        var inc = [];
        for (var k = 0; k < inclModel.count; k++) inc.push(inclModel.get(k).rule);
        root.settings.inclusions = inc;

        var rc = bridge.settingsSetJson(JSON.stringify(root.settings));
        if (rc !== 0) {
            statusText.color = "#c9825f";
            statusText.text = rc === 1 ? "保存失败:配置格式错误" : "保存失败:数据库错误";
            return;
        }
        var exclNl = ex.join("\n");
        var inclNl = inc.join("\n");
        var volNl = (allChecked || vols.length === 0) ? "" : vols.join("\n");
        var rc2 = bridge.applyScanOptions(volNl, exclNl, inclNl);
        if (rc2 !== 0) {
            statusText.color = "#c9825f";
            statusText.text = "扫描范围应用失败";
            return;
        }
        statusText.color = "#2e8a76";
        statusText.text = "已保存(黑/白名单自下次扫描生效;查重档位自下次查重生效)";
    }

    function addRule() {
        var t = exclInput.text.trim();
        if (t === "") return;
        exclModel.append({ rule: t, note: "", builtin: false });
        exclInput.text = "";
    }

    // 反馈轮19#3:白名单添加(与黑名单同款交互)
    function addInclRule() {
        var t = inclInput.text.trim();
        if (t === "") return;
        inclModel.append({ rule: t });
        inclInput.text = "";
    }

    Component.onCompleted: loadSettings()

    // The engine's open completes with a statsChanged emission — load
    // the persisted values the moment they become readable (the
    // creation-time load ran against a closed handle).
    Connections {
        target: bridge
        function onStatsChanged() {
            if (!root.settings || Object.keys(root.settings).length === 0)
                loadSettings();
        }
        // 反馈轮16#5:异步卷列表到达,补建勾选区
        function onVolumeListReady(json) {
            try {
                root.buildVolumeChecks(JSON.parse(json));
            } catch (e) { /* 保持现状 */ }
        }
        // 反馈轮16#5:扫描全程可见反馈(此前点击后毫无动静,失败也
        // 只进日志)。进度节流:引擎每 1000 项发一次,直接刷新即可。
        function onScanProgress(done, total) {
            root.scanning = true;
            statusText.color = "#2e8a76";
            statusText.text = "全盘扫描进行中…已索引 " + done + " 项";
        }
        function onScanFinished(files, dirs) {
            root.scanning = false;
            statusText.color = "#2e8a76";
            statusText.text = "扫描完成:" + files + " 文件," + dirs + " 目录";
        }
        function onScanFailed(message) {
            root.scanning = false;
            statusText.color = "#c9825f";
            statusText.text = "扫描失败:" + message;
        }
    }

    // 反馈轮19#3:黑/白名单两节加进来后内容超一屏——整页套 Flickable
    // 垂直可滚(此前内容刚好一屏,直接铺 Column)。
    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: settingsCol.implicitHeight + 40
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        ColumnLayout {
            id: settingsCol
            x: 20
            y: 20
            width: parent.width - 40
            spacing: 12

        RowLayout {
            Layout.fillWidth: true
            Text { text: "设置"; font.pixelSize: 16; font.bold: true }
            Item { Layout.fillWidth: true }
            Text {
                id: statusText
                text: ""
                font.pixelSize: 10
            }
            AppButton { text: "保存设置"; onClicked: root.saveSettings() }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        // ── Maintenance triggers ──
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "全盘扫描"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            // 反馈轮16#5:扫描中禁用按钮 + 状态行实时反馈
            AppButton {
                text: root.scanning ? "扫描中…" : "开始扫描"
                enabled: !root.scanning
                onClicked: {
                    root.scanning = true;
                    statusText.color = "#2e8a76";
                    statusText.text = "全盘扫描进行中…";
                    bridge.scanStart();
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "查重分析"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            AppButton { text: "开始查重"; onClicked: bridge.dedupStart() }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        // ── Language (persisted; Qt-side i18n is the B2 closing round) ──
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "语言"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            AppComboBox {
                id: langBox
                model: ["跟随系统", "中文", "English"]
                font.pixelSize: 11
            }
        }

        // ── Dedup gear ──
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text { text: "查重档位"; font.pixelSize: 13 }
            Item { Layout.fillWidth: true }
            AppComboBox {
                id: gearBox
                model: ["轻柔(1 线程,低优先级)", "标准(2 线程)", "极速(4 线程)"]
                font.pixelSize: 11
            }
        }

        // ── Index volumes ──
        Text { text: "索引卷(不勾选任何项 = 索引全部固定卷)"; font.pixelSize: 13 }
        ListView {
            id: volumeList
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(120, volumeChecks.count * 30 + 8)
            clip: true
            spacing: 2
            model: ListModel { id: volumeChecks }
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                width: volumeList.width
                height: 28
                radius: 6
                color: "transparent"
                border.color: "#efefef"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    spacing: 8
                    AppCheckBox {
                        checked: model.checked
                        onCheckedChanged: volumeChecks.setProperty(index, "checked", checked)
                    }
                    Text {
                        text: (model.label || "") + "  (" + model.path + ")"
                        font.pixelSize: 11
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                }
            }
        }

        // ── Blacklist(反馈轮19#3:更名黑名单,内置规则置顶只读) ──
        Text { text: "黑名单(不索引的路径/名称;glob,如 *.tmp、node_modules)"; font.pixelSize: 13 }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            AppTextField {
                id: exclInput
                Layout.fillWidth: true
                placeholderText: "输入路径或规则后添加…"
                font.pixelSize: 11
                onAccepted: root.addRule()
            }
            AppButton {
                text: "添加"
                onClicked: root.addRule()
            }
        }

        ListView {
            id: exclView
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(140, exclModel.count * 28 + 8)
            clip: true
            spacing: 2
            model: ListModel { id: exclModel }
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                width: exclView.width
                height: 26
                radius: 6
                // 反馈轮19#3:内置规则淡底色 + 徽标,和用户条目区分
                color: model.builtin ? "#eef2f6" : "#f8f9fa"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 4
                    spacing: 8

                    Rectangle {
                        visible: model.builtin
                        width: builtinTag.implicitWidth + 12
                        height: 16
                        radius: 8
                        color: "#dfe8f0"
                        Text {
                            id: builtinTag
                            anchors.centerIn: parent
                            text: "内置"
                            font.pixelSize: 9
                            color: "#5f7183"
                        }
                    }
                    Text {
                        text: model.rule
                        font.pixelSize: 11
                        font.family: "Consolas"
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    Text {
                        // 内置行的用途说明(用户条目为空)
                        visible: model.note !== ""
                        text: model.note
                        font.pixelSize: 10
                        color: "#8b95a0"
                    }
                    ToolButton {
                        // 反馈轮19#3:内置规则不可移除——引擎硬规则
                        visible: !model.builtin
                        text: "×"
                        font.pixelSize: 12
                        onClicked: exclModel.remove(index)
                    }
                }
            }
        }

        // ── Whitelist(反馈轮19#3 新增) ──
        Text {
            text: "白名单(命中的路径优先于黑名单收录;回收站除外)"
            font.pixelSize: 13
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            AppTextField {
                id: inclInput
                Layout.fillWidth: true
                placeholderText: "如 OneDrive、某项目目录名…"
                font.pixelSize: 11
                onAccepted: root.addInclRule()
            }
            AppButton {
                text: "添加"
                onClicked: root.addInclRule()
            }
        }

        ListView {
            id: inclView
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(96, inclModel.count * 28 + 8)
            clip: true
            spacing: 2
            model: ListModel { id: inclModel }
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                width: inclView.width
                height: 26
                radius: 6
                color: "#f4faf6"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 4
                    spacing: 8
                    Text {
                        text: model.rule
                        font.pixelSize: 11
                        font.family: "Consolas"
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                    ToolButton {
                        text: "×"
                        font.pixelSize: 12
                        onClicked: inclModel.remove(index)
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: "#e8e8e8" }

        Text {
            text: "Synso Qt v0.2 · " + (bridge ? bridge.totalFiles : 0) + " files indexed"
            font.pixelSize: 11; color: "#8b95a0"
        }
        Text {
            text: "Database: " + (typeof dbPath !== 'undefined' ? dbPath : "")
            font.pixelSize: 10; color: "#b0b0b0"
            elide: Text.ElideMiddle
            Layout.fillWidth: true
        }
        }
    }
}
