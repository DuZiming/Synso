import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// SettingsView: scan/dedup triggers, language, dedup gear, index
// volumes, exclusion rules — persisted through the engine's settings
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

    function loadSettings() {
        try {
            root.settings = JSON.parse(bridge.settingsGetJson());
        } catch (e) {
            root.settings = {};
        }
        try {
            root.volumes = JSON.parse(bridge.volumeListJson());
        } catch (e) {
            root.volumes = [];
        }

        var lang = root.settings.lang || "auto";
        langBox.currentIndex = lang === "zh" ? 1 : (lang === "en" ? 2 : 0);

        var gear = root.settings.dedup_gear || "standard";
        gearBox.currentIndex = gear === "gentle" ? 0 : (gear === "turbo" ? 2 : 1);

        // Checked = included. Persisted empty volumes list = ALL fixed
        // volumes, rendered as everything checked. The checkbox list is
        // (re)built from the engine's fixed-volume list.
        var included = (root.settings.volumes || []);
        volumeChecks.clear();
        for (var v = 0; v < root.volumes.length; v++) {
            volumeChecks.append({
                label: root.volumes[v].label,
                path: root.volumes[v].path,
                checked: included.length === 0 || included.indexOf(root.volumes[v].path) >= 0
            });
        }

        exclModel.clear();
        var ex = root.settings.exclusions || [];
        for (var j = 0; j < ex.length; j++) exclModel.append({rule: ex[j]});
        statusText.text = "";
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

        var ex = [];
        for (var j = 0; j < exclModel.count; j++) ex.push(exclModel.get(j).rule);
        root.settings.exclusions = ex;

        var rc = bridge.settingsSetJson(JSON.stringify(root.settings));
        if (rc !== 0) {
            statusText.color = "#c9825f";
            statusText.text = rc === 1 ? "保存失败:配置格式错误" : "保存失败:数据库错误";
            return;
        }
        var exclNl = ex.join("\n");
        var volNl = (allChecked || vols.length === 0) ? "" : vols.join("\n");
        var rc2 = bridge.applyScanOptions(volNl, exclNl);
        if (rc2 !== 0) {
            statusText.color = "#c9825f";
            statusText.text = "扫描范围应用失败";
            return;
        }
        statusText.color = "#2e8a76";
        statusText.text = "已保存(扫描范围自下次扫描生效;查重档位自下次查重生效)";
    }

    function addRule() {
        var t = exclInput.text.trim();
        if (t === "") return;
        exclModel.append({rule: t});
        exclInput.text = "";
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
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 20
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
            AppButton { text: "开始扫描"; onClicked: bridge.scanStart() }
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

        // ── Exclusion rules ──
        Text { text: "排除规则(glob,如 *.tmp、node_modules)"; font.pixelSize: 13 }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            AppTextField {
                id: exclInput
                Layout.fillWidth: true
                placeholderText: "输入规则后添加…"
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
                color: "#f8f9fa"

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
                        onClicked: exclModel.remove(index)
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

        Item { Layout.fillHeight: true }
    }
}
