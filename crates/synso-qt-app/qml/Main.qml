import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ApplicationWindow {
    id: root
    width: 1100
    height: 720
    visible: true
    property string currentPage: (typeof startPage !== 'undefined' && startPage !== "")
        ? startPage : "library"  // "library" | "smart" | "capacity" | "dedup" | "settings"
    title: "Synso — " + (fileModel.totalCount || 0) + " files"

    // 反馈轮3#6:关窗 = 退到后台(托盘);退出只走托盘右键菜单。
    onClosing: function(close) {
        close.accepted = false;
        root.hide();
    }

    // Pages are created eagerly (StackLayout) BEFORE the engine opens
    // (main.cpp defers open 100ms), so pages that fetch engine data
    // refresh here on activation.
    onCurrentPageChanged: {
        if (currentPage === "capacity") capacityView.reload();
        if (currentPage === "settings") settingsView.reloadFromEngine();
        // 反馈轮17#3:查重页进页即拉——构造期的 500ms 单发会撞上引擎
        // 未 open 的窗口期,此后无人补拉,页面就一直是"0 组"。
        // 反馈轮18#7:只在空态拉——已有数据时进页直接亮缓存,不再每次
        // 重新跑 SQL(那正是"每次打开都加载很久"的来源)。
        if (currentPage === "dedup" && dedupModel.totalCount === 0) dedupModel.reload();
    }

    // 反馈轮14:冒烟直进分类(SYNSO_START_SCOPE=image|video|audio|doc)。
    // 引擎 open 前设 scope,fileModel reload 会带着 scope 走;左栏
    // selectedIndex 不追(仅影响高亮,不影响页面本身)。
    Component.onCompleted: {
        if (typeof startScope !== 'undefined' && startScope !== "") {
            fileModel.scopeJson = '{"kind":"byType","value":{"t":"' + startScope + '"}}';
        }
    }

    // ── 光域背景 ──
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#f3f5f8" }
            GradientStop { position: 1.0; color: "#e9edf3" }
        }
        Rectangle {
            width: 400; height: 300; radius: 200
            color: "#58b29a"; opacity: 0.12
            anchors { top: parent.top; left: parent.left; margins: -100 }
        }
        Rectangle {
            width: 350; height: 250; radius: 175
            color: "#7e8acd"; opacity: 0.10
            anchors { top: parent.top; right: parent.right; margins: -80 }
        }
        Rectangle {
            width: 450; height: 350; radius: 225
            color: "#e4b07c"; opacity: 0.10
            anchors { bottom: parent.bottom; right: parent.right; margins: -120 }
        }
    }

    // ── 三栏 + 底部状态栏 ──
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 10

            // 左栏 — 反馈#6:自动收起(悬停展开,移开收起),⟨/⟩按钮固定,📌回到自动
            LeftRail {
                id: rail
                Layout.preferredWidth: rail.effectiveWidth
                Layout.fillHeight: true
                activePage: root.currentPage
                onNavigateTo: (page) => root.currentPage = page
            }

            // Content area: switch between library and capacity map
            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: {
                    if (root.currentPage === "library") return 0;
                    if (root.currentPage === "smart") return 1;
                    if (root.currentPage === "capacity") return 2;
                    if (root.currentPage === "dedup") return 3;
                    return 4; // settings
                }

                // Library view (file list + detail)
                RowLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 10

                    FileCanvas {
                        id: canvas
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                    }

                    DetailPanel {
                        id: detail
                        // 反馈轮3#3:详情栏只在列表选中了文件时出现。
                        visible: canvas.currentRow >= 0
                        Layout.preferredWidth: canvas.currentRow >= 0 ? 220 : 0
                        Layout.fillHeight: true
                        selectedRow: canvas.currentRow
                        // 反馈轮7#4:X 关闭 = 清空选中,侧栏收回
                        onCloseRequested: canvas.currentRow = -1
                    }
                }

                // Smart directories view (placeholder)
                SmartView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }

                // Capacity map view
                CapacityMap {
                    id: capacityView
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    pageActive: root.currentPage === "capacity"  // 反馈轮9#8
                }

                // Dedup view
                DedupView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }

                // Settings view
                SettingsView {
                    id: settingsView
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }
            }
        }

        // 底部状态栏
        StatusBar {
            Layout.fillWidth: true
            Layout.preferredHeight: 30
        }
    }

    // 双击 Ctrl 快捷搜索窗(预创建隐藏;唤出=纯 show)
    QuickWindow {
        id: quickWindow
    }
}
