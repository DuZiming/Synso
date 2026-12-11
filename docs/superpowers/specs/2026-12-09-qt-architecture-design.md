# Synso v2 桌面应用架构设计 · Rust 引擎 + Qt QML 前端

日期:2026-12-09
状态:设计完成,待用户审批
来源:Tauri+WebView2 方案因 IPC 内存泄漏(2.7GB 渲染进程)被迫迁移;Qt Spike 验证通过(93-245MB,百万行滚动流畅)
前置文档:`docs/superpowers/specs/2026-11-10-v1-ui-redesign-design.md`(B2 UI 设计稿,视觉/布局/交互不变,仅换实现层)

## 1. 意图与为什么

Synso 的数据底座(Rust 引擎:索引/hash/查重/容量聚合/watcher)已稳定,但 Tauri+WebView2 前端在真实库(134 万文件)上暴露出 WebView2 postMessage 桥的内存泄漏——每条 IPC 消息积累 ~27MB,10 分钟即可到 2.7GB,GC 压满主线程导致 UI 冻死。修复后空载正常(83MB),但每次 browse 仍积累、开发受限。

用户明确要求**极致资源控制 + 流畅 + 美观**,Qt QML 是同时满足三者的唯一方案(Spike 验证:93-245MB、百万行丝滑滚动、QML shader 可做玻璃质感)。

## 2. 目标 / 非目标 / 反目标

**目标**
1. 替换 Tauri+WebView2 为 Qt QML,保留 B2 设计稿的视觉/布局/交互
2. 内存目标:全程 <250MB(含 134 万文件热索引)
3. 滚动百万行流畅(Spike 已验证批量缓存方案)
4. Rust 引擎(synso-core)零改动——C ABI 静态库接入
5. 跨平台:Win/Mac/Linux
6. v1 功能对齐:逻辑目录、检索、查重(三类)、容量地图(旭日)、状态栏

**非目标**
- cxx-qt 或 qmetaobject 深度桥接(收益不成比例,见 §3 裁定)
- MCP/Synshu 接口(后续)
- 内容识别/缩略图管线(后续)
- 暗色模式(v1 亮色)

**反目标**
- 任何 IPC 桥积累(postMessage/命名管道/共享内存)——教训在案
- 内存超 300MB 或滚动掉帧
- 界面像工程工具而非消费级产品

## 3. 方案(Approaches)

### 选定:B — C++ 薄模型 + Rust C API(Spike 验证)

```
┌─────────────────────────────────────────────┐
│                Qt QML 前端                   │
│  (B2 设计:三栏玻璃 + 容量地图 + 查重视图)    │
│  纯 QML/JS 声明式,零 C++ UI 代码            │
├─────────────────────────────────────────────┤
│           C++ 薄模型层 (~500 行)             │
│  FileModel     : QAbstractListModel          │
│  SearchModel   : QAbstractListModel          │
│  CapacityModel : QAbstractListModel          │
│  DedupModel    : QAbstractListModel          │
│  StatusBridge  : QObject (属性绑定状态栏)    │
│  — 职责:角色映射 + 批量缓存窗口 + 信号桥 —   │
├─────────────────────────────────────────────┤
│         Rust C API (FFI 边界,~200 行)       │
│  extern "C" {                                 │
│    synso_engine_open/close                    │
│    synso_browse(scope,sort,offset,limit)      │
│    synso_search(query,offset,limit)           │
│    synso_rail_counts()                        │
│    synso_capacity_tree(root,depth)            │
│    synso_dedup_groups(offset,limit)           │
│    synso_library_stats()                      │
│    synso_scan_start() / synso_dedup_start()   │
│    synso_set_callback(event_cb)               │
│  }                                            │
├─────────────────────────────────────────────┤
│         synso-core (Rust,已有,零改动)        │
│  热索引 · hash · 查重管线 · 容量聚合          │
│  watcher · 排序缓存 · SQLite 存储             │
└─────────────────────────────────────────────┘
```

**为什么选 B 而不是 A(cxx-qt)或 C(纯 SQLite):**

| 维度 | A(cxx-qt) | **B(C++ 薄模型)** | C(纯 SQLite) |
|---|---|---|---|
| 性能 | 同 B | ✓ 热索引+批量缓存 | 搜索/容量图慢(SQL LIKE 秒级 vs arena 微秒级) |
| 资源 | 同 B | ✓ ~320MB | ~330MB + 搜索时额外分配 |
| 流畅 | 桥层有隐患 | ✓ 原生 Qt 线程/信号 | ✓(但无实时更新) |
| 美观 | 同 B | ✓ QML | ✓ QML |
| 构建复杂度 | CMake+cargo+cxx 三方 | ✓ qmake+cargo 各自独立 | 最简单 |
| 调试 | 跨语言断点 | ✓ 一边一门语言 | ✓ 单侧 |
| Spike 升级 | 需重写模型层 | ✓ **直接加 C API 即可** | ✓ 已是此方案 |
| Rust 引擎改动 | 需适配 cxx 类型系统 | ✓ 仅加 extern "C" 包装 | 零改动 |

### 未选:A — cxx-qt 深度桥接

Rust 直接写 QAbstractListModel,cxx-qt 生成 QObject。理论上最"纯 Rust",但:
- 模型层很薄(~500 行),不值得为此引入构建复杂度
- cxx-qt 的信号/槽跨语言机制增加调试难度
- Spike 已用 C++ 模型验证,重写无收益

### 未选:C — 纯 SQLite 桥

Qt 直接读写 SQLite,Rust 引擎只做后台维护。最简单但:
- 搜索 134 万文件走 SQL LIKE 需要数秒(热索引 arena 是微秒级)
- 容量地图的递归聚合 SQL 非常慢
- 失去实时更新能力(watcher 事件无法推送到 UI)

## 4. 架构细节

### 4.1 进程模型

单进程,三个线程域:
- **Qt 主线程**:QML 渲染、事件循环、用户交互
- **Rust 引擎线程(后台)**:扫描/hash/查重/watcher(synso-core 已有线程模型)
- **回调桥**:Rust 事件(扫描进度/查重完成)通过 C 函数指针回调 → C++ 侧用 `QMetaObject::invokeMethod` 调度到主线程更新模型

### 4.2 数据流

**虚拟滚动(文件列表)**:
```
QML ListView → FileModel.data(row, role)
  → 批量缓存命中? → 返回(纯内存,微秒)
  → 未命中 → synso_browse(scope,sort,offset,200) [Rust C API]
    → BrowseCache 排序缓存命中? → 返回
    → build_sorted() → 返回
  → 填充缓存窗口 → 返回给 QML
```
每 200 行一次 Rust 调用,滚动纯内存命中(Spike 验证)。

**搜索**:
```
QML 输入框 → C++ 调 synso_search(query,offset,limit)
  → Rust 热索引 arena 匹配(微秒级)
  → 返回命中列表 → SearchModel → QML ListView
```

**容量地图(旭日图)**:
```
QML 点击目录 → C++ 调 synso_capacity_tree(root, depth)
  → Rust sizeagg 递归聚合(已有)
  → 返回树结构 JSON → CapacityModel → QML Canvas/自定义绘制
```

**查重**:
```
QML 切换类型 → C++ 调 synso_dedup_groups(offset,limit)
  → Rust 查重管线产物(已有)
  → 返回分组数据 → DedupModel → QML TreeView/ExpandableListView
```

### 4.3 Rust C API 设计原则

- **无状态调用**:每个函数接收上下文指针 + 参数,返回结果指针/结构体。不暴露 Rust 对象生命周期给 C++。
- **字符串约定**:Rust 返回 `*const u8` + `*const i32` 长度;C++ 侧负责释放(或 Rust 内部保留、C++ 只读)。
- **回调**:单一 `synso_event_callback(event_type, payload_json)` 函数指针;C++ 侧解析 JSON 分发到对应 Qt 信号。
- **线程安全**:Rust 侧内部加锁(已有);C++ 只从任意线程调用,不做自己的锁。

### 4.4 C++ 模型层设计

```cpp
// 所有模型的共同模式:批量缓存 + 惰性加载
template <typename T>
class BatchCachedModel : public QAbstractListModel {
    // 缓存窗口(CACHE_ROWS=200),ensureCached() 在 data() 里调用
    // 结果从 synso_browse / synso_search / synso_dedup_groups 填充
};
```

五个具体模型(每个 ~100 行):
1. `FileModel` — 虚拟滚动文件列表(Spike 的 filemodel.h/cpp 直接升级)
2. `SearchModel` — 搜索结果(复用 FileModel,数据源换 search)
3. `CapacityTreeModel` — 容量地图的层级数据(树形,供 QML Canvas 绘旭日)
4. `DedupGroupsModel` — 查重分组(树形,可展开)
5. `StatusBridge` — 非列表;QObject 属性绑定(libFilesCount、hashPercent 等)

### 4.5 QML 前端设计

遵循 B2 设计稿(`2026-11-10-v1-ui-redesign-design.md`),主要文件:

```
qml/
├── Main.qml              — 窗口 + 光域背景 + 三栏布局
├── LeftRail.qml          — 左栏导航(库/工具/设置)
├── FileCanvas.qml        — 中栏(工具条 + 文件列表/搜索结果)
├── DetailPanel.qml       — 右栏(选中文件详情)
├── StatusBar.qml         — 底部状态栏
├── CapacityMap.qml       — 容量地图页(旭日图 Canvas)
├── DedupView.qml         — 查重页(分组树 + 决策面板)
├── SettingsView.qml      — 设置页
└── components/
    ├── GlassPanel.qml    — 通用玻璃面板(半透明+圆角+投影)
    ├── FileRow.qml       — 文件行(缩略图占位+名称+路径+数字列)
    └── SunburstChart.qml — 旭日图(Canvas 自绘)
```

**玻璃质感实现**(QML):
```qml
// GlassPanel.qml — 半透明悬浮面板
Rectangle {
    radius: 14
    color: Qt.rgba(1, 1, 1, 0.75)
    // 投影(简化版,v1 不用 shader)
    Rectangle {
        anchors.fill: parent; anchors.margins: -2
        radius: parent.radius + 2; color: "transparent"
        border.color: "#e0e0e0"; border.width: 1; z: -1
    }
    // v2 可升级为:layer.enabled + MultiEffect { blur }
}
```

### 4.6 构建系统

```
crates/synso-core/       → cargo build --release → libsynso_core.rlib
crates/synso-ffi/        → cargo build --release → synso_ffi.lib(C ABI 静态库)
crates/synso-qt-app/     → qmake + nmake(链接 synso_ffi.lib + Qt6)
```

两条独立构建链:
- Rust 侧:`cargo build -p synso-ffi --release`
- Qt 侧:`build.bat`(qmake + nmake,链接 Rust 静态库)
- 总构建脚本:先 cargo 再 qmake(依赖顺序)

### 4.7 事件桥

Rust 引擎已有事件系统(`EngineEvent` 枚举 + crossbeam channel)。FFI 层:

```rust
// synso-ffi/src/lib.rs
pub type EventCallback = extern "C" fn(event_type: i32, payload: *const c_char);

#[no_mangle]
pub extern "C" fn synso_set_callback(cb: EventCallback) {
    // 存回调;引擎事件到达时调用 cb(type, json_payload)
    // 在引擎的后台线程上调用(不阻塞主线程)
}
```

C++ 侧接收后:
```cpp
static void onRustEvent(int type, const char* json) {
    // QMetaObject::invokeMethod 调度到主线程
    QMetaObject::invokeMethod(qApp, [type, json]() {
        // 解析 JSON → 发射 Qt 信号 → QML 属性绑定更新
    }, Qt::QueuedConnection);
}
```

## 5. 约束

- **Rust 引擎零改动**:synso-core 的所有现有代码、测试、行为不变;FFI 层只加包装
- **Qt 6.8+**:使用 Qt Quick(QML)、Qt SQL(仅 Spike 调试)、Qt Concurrent
- **许可证**:Qt LGPL v3(动态链接即可,桌面应用免费商用)
- **平台**:Win10+(MSVC 2022)、macOS 12+(后续移植)、Linux(后续)
- **内存红线**:全程 <250MB(含热索引);无 IPC 积累
- **构建依赖**:VS 2022(C++)、Qt 6.8.3(aqt 已装)、Rust(toolchain 已有)

## 6. 裁定(设计者决定,可否决)

- 选择 B 方案(C++ 薄模型 + Rust C API)而非 cxx-qt——理由见 §3
- QML 不用 shader 做玻璃(v1 用半透明+圆角+投影;v2 可升级 MultiEffect)
- 容量地图旭日图用 QML Canvas 自绘(不用第三方图表库,保持零依赖)
- 状态栏 30s 定时轮询(事件桥只推 scan-finished / dedup-finished)
- 查重三类(内容相同/同名同后缀/同名异格式)在 FFI 层合并为一个接口带类型参数
- 文件列表默认排序:路径升序(与 Tauri 版一致)

## 7. 实施切分建议

1. **synso-ffi**:Rust C API 包装(~200 行 + 测试)
2. **Qt 壳 + 文件列表**:FileModel 升级(Spike → C API)+ QML 三栏 + 左栏 + 状态栏
3. **搜索**:SearchModel + 搜索框交互
4. **容量地图**:CapacityTreeModel + SunburstChart QML Canvas
5. **查重**:DedupGroupsModel + DedupView QML
6. **收尾**:设置页、i18n、跨平台、真实验收

每步独立可验收;1→2 有依赖,3/4/5 可并行。

## 8. 遗留给实施者

- QML 玻璃面板的具体视觉参数(透明度/圆角/投影)——参照 B2 设计稿微调
- 旭日图的交互细节(点击/悬停/下钻)——参照 B2 容量地图交互描述
- 查重页的树形展示组件——QML TreeView 或自建可展开列表
- 设置页的具体控件——从 Tauri 版 SettingsView 翻译
- macOS/Linux 的 Qt 构建——后续移植轮
