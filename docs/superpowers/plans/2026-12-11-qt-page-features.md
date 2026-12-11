# Synso Qt 页面功能完善(第一波)实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在已合并的 Qt 框架(PR #9)上补全页面核心交互与快捷窗:查重勾选/删除决策流、同名两类查重、列表与搜索排序、状态栏详情浮层、设置页真实落库、**双击 Ctrl 快捷搜索窗 Qt 原生化(用户点名,性能优于 Tauri 版)**。

**Architecture:** 沿用 Rust 引擎 → synso-ffi(C ABI)→ C++ 薄模型 → QML 分层。本轮新增:FFI 包出已有核心能力(delete_to_trash/settings/卷列表)、核心侧新增只读查询命令(同名两类分组、搜索排序变体)、QML 交互补全。hash 查重管线与扫描/watcher 行为零改动。

**Tech Stack:** Rust(synso-core/synso-ffi)· C++17(MSVC 2022)· Qt 6.8.3 QML

**Spec:** `docs/superpowers/specs/2026-12-09-qt-architecture-design.md`(架构)· `docs/superpowers/specs/2026-11-10-v1-ui-redesign-design.md`(B2 UI,§5 库/§7 查重/§9 状态栏)

## Global Constraints

- 内存红线:全程 <250MB;无 IPC 积累(Qt 架构 spec §5)
- synso-core 的 hash 查重管线、扫描、watcher 行为零改动;新增命令一律只读查询期现算(B2 §7 先例)
- FFI 字符串约定:Rust 返回的 `*mut c_char` 由 C++ 侧 `synso_free_string` 释放,每条路径恰好一次;`i64` 数组用 `synso_free_i64_array`
- sort_key 整数映射全链一致:0=Name,1=Path,2=Size,3=Mtime;搜索额外 **-1=相关度(默认)**
- Qt 6.8.3(MSVC 2022 x64);构建 `cd crates/synso-qt-app && build.bat`(先 cargo 后 qmake+nmake);构建前停掉运行中的 synso-qt.exe(PowerShell `Stop-Process`)
- Rust 侧 TDD;C++/QML 无测试框架,每任务带手动验收步骤(命令+预期)
- 视觉遵循 B2 设计稿;v1 玻璃简化裁定有效(半透明+圆角+边框,无 shader blur)
- 提交信息中文,按任务提交

## Review Focus

1. **FFI 字符串生命周期**——每个新 `*mut c_char` 返回路径(含解析失败早退)都必须可被 `synso_free_string` 恰好释放一次 → Task 1 测试覆盖 get/set/解析失败三路径
2. **删除含未知/已消失 id**——engine 跳过它们;UI 汇总条预估字节数可能与实际删除数不符,删除完成提示要报实际数 → Task 3 验收
3. **同名分组单次请求耗时**——每页请求全扫热索引(1.8M 槽位),真实库验收单次 <150ms → Task 2 真实库验收
4. **空库/首次运行**——所有新 UI 元素(0 分组/0 卷/默认设置)不崩、显示空态 → 各 QML 任务验收步骤
5. **宽泛搜索词**——命中百万级时 `search_sorted` 只物化页内 Hit,中间集保持 slot id 数组(8B/命中)→ Task 5 测试(synthetic 10 万命中分页正确性)+ 接口注释钉住设计约束

---

### Task 1: FFI 基础扩充——删除到回收站 / 设置 / 扫描范围 / 卷列表

**Files:**
- Modify: `crates/synso-ffi/src/lib.rs`
- Modify: `crates/synso-ffi/src/tests.rs`
- Modify: `crates/synso-ffi/Cargo.toml`(synso-core 依赖开 `serde` feature)
- Modify: `crates/synso-qt-app/synso_ffi.h`(手写 C 声明,与 lib.rs 同步)

**Interfaces:**
- Consumes: `Engine::delete_to_trash(&self, ids: &[FileId]) -> Result<usize>`(engine.rs:1111)、`Engine::settings()/set_settings()`、`Engine::set_scan_options(volumes, exclusions)`、`Engine::volume_overlay(root)`、`volumes::fixed_volumes()`
- Produces(全部 `#[no_mangle] pub extern "C"`):

```rust
// 删除到系统回收站,返回成功删除数;-1 = 参数/引擎错误
pub fn synso_delete_to_trash(handle: *mut EngineHandle, ids: *const i64, ids_len: i32) -> i32;
// Settings 的 JSON(serde 序列化,synso_core::Settings 开 serde feature);失败返回 null
pub fn synso_settings_get(handle: *mut EngineHandle) -> *mut c_char;
// 0=ok,1=JSON 解析失败,2=存储错误
pub fn synso_settings_set(handle: *mut EngineHandle, settings_json: *const c_char) -> i32;
// volumes/exclusions 为换行分隔列表(\n);0=ok,2=错误
pub fn synso_set_scan_options(handle: *mut EngineHandle, volumes_nl: *const c_char,
                              exclusions_nl: *const c_char) -> i32;
// JSON 数组:[{path,label,total_bytes,available_bytes,used_bytes,indexed_bytes,unindexed_bytes}]
// (fixed_volumes 逐卷调 volume_overlay 补 indexed/unindexed;失败返回 null)
pub fn synso_volume_list(handle: *mut EngineHandle) -> *mut c_char;
```

- [ ] **Step 1: 写失败测试**

在 `tests.rs` 追加:①临时库 settings_set(改 lang=zh)→ settings_get 反序列化 lang==zh;②settings_set 传坏 JSON 返回 1;③建临时目录放 2 个真实文件入索引,`synso_delete_to_trash` 传 2 个 id + 1 个不存在的 id,断言返回 2(存在的删掉、未知 id 跳过);④volume_list 返回值是合法 JSON 数组且每元素含 7 个字段。

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p synso-ffi`
Expected: 编译失败(新函数未定义)

- [ ] **Step 3: 实现四个函数**

`Cargo.toml` 里 `synso-core = { path = "../synso-core", features = ["serde"] }`;Settings JSON 直接 `serde_json::to_string`。volume_list:`fixed_volumes()` 后逐卷 `engine.volume_overlay(&v.path)`,overlay 命中则补 indexed/unindexed,否则两字段填 0。`synso_ffi.h` 手写同步声明(参照现有函数风格)。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test -p synso-ffi`
Expected: 全 PASS(含既有测试)

- [ ] **Step 5: Commit**

```bash
git add crates/synso-ffi crates/synso-qt-app/synso_ffi.h
git commit -m "feat(ffi): 删除到回收站/设置读写/扫描范围/卷列表 C API"
```

---

### Task 2: 同名两类查重——核心查询期命令 + FFI

**Files:**
- Modify: `crates/synso-core/src/engine.rs`(新增 name_groups)
- Modify: `crates/synso-core/src/lib.rs`(facade 导出)
- Test: `crates/synso-core/tests/`(新增 name_groups 集成测试文件,与现有测试同目录)
- Modify: `crates/synso-ffi/src/lib.rs`(synso_dedup_groups 加 type 参数)
- Modify: `crates/synso-ffi/src/tests.rs`
- Modify: `crates/synso-qt-app/synso_ffi.h`

**Interfaces:**
- Produces(core):

```rust
pub enum NameGroupKind { SameNameSameExt, SameNameAnyExt }
pub struct NameGroup { pub name: String, pub wasted: u64, pub members: Vec<Hit> }
pub struct NameGroupPage { pub total: u64, pub groups: Vec<NameGroup> }
impl Engine {
    /// 查询期现算,不跑 hash 不过管线。同名同后缀 = GROUP BY 全名小写;
    /// 同名异格式 = GROUP BY 主干小写 且 ≥2 种后缀。
    /// 组序 = 浪费降序;wasted = Σsize − max(size);limit 钳 100。
    pub fn name_groups(&self, kind: NameGroupKind, offset: u32, limit: u32) -> NameGroupPage;
}
```

- Produces(FFI,签名变更):

```rust
// dedup_type: 0=内容相同(现有),1=同名同后缀,2=同名异格式
// JSON: {"total":N,"groups":[{"hash":..,"name":..,"size":..,"wasted":..,"members":[{id,name,path,size,mtime}]}]}
// 内容组无 "name" 字段;同名组无 "hash" 字段;内容组 wasted = size*(count-1)(现有语义)
pub fn synso_dedup_groups(handle: *mut EngineHandle, dedup_type: i32,
                          offset: i32, limit: i32) -> *mut c_char;
```

- [ ] **Step 1: 写失败测试(core)**

临时库建索引:两个目录各放 `a.txt`(大小不同)、`b.jpg`、`b.png`、`c.txt` ×1。断言:SameNameSameExt 恰 1 组(a.txt,2 成员,wasted=Σ−max);SameNameAnyExt 恰 1 组(主干 b,2 成员);offset=1 时返回空且 total 不变;空库返回 total=0。

- [ ] **Step 2: 运行确认失败 → 实现 → 通过**

实现:热索引单遍扫槽位,`HashMap<key, Vec<slot>>`(key=全名小写或主干小写;主干=去最后一个 `.` 后缀,无后缀即全名);异格式组过滤 distinct ext ≥2;算 wasted;全组按 wasted 降序排序后切片;页内物化 `Hit`(id/name/path/size/mtime 走 hot 现有访问器)。主干提取与 B2 §7"去后缀主干"一致,点开头的隐藏文件名(如 `.gitignore`)不视作后缀分割。

Run: `cargo test -p synso-core name_groups`
Expected: RED → GREEN

- [ ] **Step 3: FFI 扩展 + 测试**

`synso_dedup_groups` 加 `dedup_type` 参数,type 0 走现有 `engine.dedup_groups`,1/2 走 `name_groups`;JSON 按 Interfaces 块字段拼(沿用现有手拼风格)。测试:type 1/2 返回可解析 JSON 且 total 与 core 测试同库一致。

Run: `cargo test -p synso-ffi`
Expected: 全 PASS

- [ ] **Step 4: 真实库验收**

Run: `cargo test -p synso-core name_groups -- --ignored`(若加真实库忽略测试)或手动:release 构建后跑一次 name_groups 计时。Expected: 单次请求 <150ms(热索引下)

- [ ] **Step 5: Commit**

```bash
git add crates/synso-core crates/synso-ffi crates/synso-qt-app/synso_ffi.h
git commit -m "feat(core+ffi): 同名两类查重查询期命令——GROUP BY 全名/主干,wasted 降序分页"
```

---

### Task 3: 查重页决策流——勾选 / 删除 / 汇总条

**裁定(v1 简化,可否决):** 勾选 = 待删除标记(与底部汇总条"已选 N 个待删"自洽);B2 §7 组头"保留所选/删除其他"快捷键、排序/搜索组名/导出 CSV 归入后续"查重页 B2 完整化"轮,本轮不做。

**Files:**
- Modify: `crates/synso-qt-app/src/engine_bridge.h/cpp`(deleteToTrash + filesChanged 信号)
- Modify: `crates/synso-qt-app/src/dedupmodel.h/cpp`(勾选状态 + 删除)
- Modify: `crates/synso-qt-app/qml/DedupView.qml`
- Modify: `crates/synso-qt-app/src/filemodel.cpp`(订阅 filesChanged 重载)

**Interfaces:**
- Consumes: Task 1 的 `synso_delete_to_trash`、Task 2 的 type 参数 JSON
- Produces:
  - `EngineBridge::Q_INVOKABLE int deleteToTrash(const QList<qint64>& ids)`——返回删除数;完成后发 `filesChanged()` 信号
  - `DedupModel`:`Q_INVOKABLE void setMemberChecked(int groupRow, int memberIdx, bool checked)`、`Q_INVOKABLE bool isMemberChecked(qint64 fileId)`(成员行是 Repeater over JSON 数组,勾选态按 id 查询,不走 list role)、`Q_INVOKABLE int checkedCount()`、`Q_INVOKABLE QString checkedBytesText()`、`Q_INVOKABLE int deleteChecked()`(勾选存 `QSet<qint64>` 按 member id;删除后自 reload)
  - `FileModel` 私有槽连接 `EngineBridge::filesChanged` → `reload()`(setScopeJson 里的现有 reload 逻辑复用)

- [ ] **Step 1: EngineBridge::deleteToTrash + filesChanged 信号**

C ABI 调用(`ids.data(), ids.size()`);`delete_to_trash` 在引擎内同步更新热索引,不发事件——所以删除返回后 bridge 主动发 `filesChanged()`,FileModel/DedupModel 都连接它重载。

- [ ] **Step 2: DedupModel 勾选状态 + deleteChecked**

成员勾选按文件 id 记(`QSet<qint64> m_checked`),不随分页/重置丢失;`deleteChecked()` 收集 id → `bridge->deleteToTrash` → 清勾选 → `reload()` → 返回实际删除数。reload 后 `members` JSON 里 id 仍在的文件勾选保留(id 集合驱动)。

- [ ] **Step 3: DedupView QML——成员行补全 + 勾选框 + 汇总条**

成员行:CheckBox(checked 绑 `setMemberChecked`)+ 名字 + 路径(次级色 ElideMiddle)+ 大小 + 修改时间(`Qt.formatDateTime(new Date(mtime*1000), "yyyy-MM-dd hh:mm")`)。底部汇总条改活:`已选 N 个文件待删 · 预计回收 X` + 右侧 `[删除到回收站]` 按钮(N=0 时禁用);点击弹确认 Dialog("将删除 N 个文件到系统回收站,预计回收 X。")确认后调 `dedupModel.deleteChecked()`,完成后 Toast/文本行显示"已删除 M 个"(M 为实际返回数,与 N 不符时提示"其余文件已不在磁盘上")。

- [ ] **Step 4: 手动验收**

build.bat 构建运行:①展开一个内容组,勾 1 个成员 → 汇总条"已选 1 · 预计回收(该文件大小)";②类型切"同名同后缀/同名异格式"有数据(Task 2);③确认删除后文件进系统回收站、列表刷新、左栏计数与状态栏文件数减少;④空库(新库路径启动)查重页显示 0 组不崩。

- [ ] **Step 5: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 查重决策流——成员勾选/删除到回收站/底部汇总条+确认弹窗"
```

---

### Task 4: 库页列表排序——表头点击(浏览态)

**Files:**
- Modify: `crates/synso-qt-app/src/filemodel.h/cpp`
- Modify: `crates/synso-qt-app/qml/FileCanvas.qml`

**Interfaces:**
- Consumes: FFI `synso_browse` 已有 sort_key/sort_desc(filemodel.cpp:38 已传 m_sortKey)
- Produces: `FileModel` 新增 `Q_PROPERTY(int sortKey READ sortKey WRITE setSortKey NOTIFY sortKeyChanged)`、`Q_PROPERTY(bool sortDesc ...)`——WRITE 触发 `reload()`;QML 表头三列(文件名/大小/修改时间)可点,同列再点切换升降,箭头 ▲▼ 指示

- [ ] **Step 1: FileModel 排序属性**

setSortKey/setSortDesc 变更后调 `reload()`(复用现有路径,FFI 已支持)。

- [ ] **Step 2: FileCanvas 表头交互**

表头 Text 换成 MouseArea 包裹的可点项;点击:同键翻转 sortDesc,异键设新键且默认(名字=升,大小/时间=降)。当前排序列显示 ▲/▼。列→键映射:文件名=0(Name),大小=2(Size),修改时间=3(Mtime)。

- [ ] **Step 3: 手动验收**

build.bat 构建运行:点"大小"→ 列表按大小降序,表头 ▼;再点"大小"→ 升序 ▲;点"文件名"→ 名字升序;切左栏"图片/视频"作用域后排序保持;滚动到深页(>10 万行)排序仍正确(翻页一致)。

- [ ] **Step 4: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 库页列表表头排序——点击切换键与升降,箭头指示"
```

---

### Task 5: 搜索结果排序——核心排序变体 + FFI + QML

**Files:**
- Modify: `crates/synso-core/src/query.rs`(run_sorted)
- Modify: `crates/synso-core/src/engine.rs`(search_sorted)
- Modify: `crates/synso-core/src/lib.rs`(facade 导出)
- Test: `crates/synso-core/tests/`(追加搜索排序测试)
- Modify: `crates/synso-ffi/src/lib.rs` + `crates/synso-ffi/src/tests.rs`(synso_search 加排序参数)
- Modify: `crates/synso-qt-app/synso_ffi.h`、`src/engine_bridge.h/cpp`(search 包装)、`src/filemodel.h/cpp`、`qml/FileCanvas.qml`

**Interfaces:**
- Produces(core):

```rust
/// 与 search 同解析同过滤,但命中全集按 key 全序排序后再分页。
/// key=Size/Mtime/Name 之外(含 Path)回退 Name。空查询走 mtime 降序(与现有 recent 一致)。
/// 中间集保持 Vec<slot>(8B/命中),只物化页内 Hit。
pub fn search_sorted(&self, text: &str, key: BrowseSortKey, desc: bool,
                     offset: u32, limit: u32) -> SearchResult;
```

- Produces(FFI,签名变更):`synso_search(handle, query, sort_key: i32, sort_desc: i32, offset, limit)`——`sort_key=-1` 走原相关度路径,0..3 映射同 browse
- Produces(C++):`FileModel` 搜索态默认 `searchSortKey=-1`(相关度);表头在搜索态同样可点,点后按该键排序

- [ ] **Step 1: 写失败测试(core)**

临时索引:3 个文件名都含 "doc" 但大小/时间不同。断言:`search_sorted("doc", Size, true, 0, 10)` 首个 Hit 是最大文件;Mtime 升序首 Hit 是最旧;`total` 与 `search("doc")` 一致;空查询 Mtime 降序首 Hit 是最新;offset 越界返回空 hits 且 total 不变。再补规模化:`HotIndex::synthetic(100_000)` 宽词命中 ≥5 万,断言 total 正确、深 offset 分页连续无缝。

- [ ] **Step 2: 运行确认失败 → 实现 → 通过**

`query.rs` 增 `run_sorted`:复用 run_parsed 的过滤语义(ext:/size:/path: 维度 + 全词与匹配),但收集**全部**命中 slot(不做现有 ranked head 截断),按 key 取 hot 字段排序(size/mtime/name_lower),切片物化 Hit。实现上可提取共用匹配谓词或平行实现,以测试钉行为。

Run: `cargo test -p synso-core search_sorted`
Expected: RED → GREEN

- [ ] **Step 3: FFI 签名扩展 + filemodel 接线**

`synso_search` 加 sort_key/sort_desc;`EngineBridge::search` 同步;`FileModel` 搜索态记住独立 `m_searchSortKey=-1/m_searchSortDesc`;表头点击在搜索态写这两个值。

- [ ] **Step 4: 手动验收**

搜索 "mp4":默认相关度顺序;点"大小"表头 → 结果按大小重排;清空搜索回浏览态,表头恢复浏览排序互不污染;空库搜索不崩。

- [ ] **Step 5: Commit**

```bash
git add crates/synso-core crates/synso-ffi crates/synso-qt-app
git commit -m "feat: 搜索结果排序——核心 search_sorted 全集排序分页,FFI/QML 表头接线"
```

---

### Task 6: 状态栏详情浮层——点击展开各盘明细

**Files:**
- Modify: `crates/synso-qt-app/src/engine_bridge.h/cpp`(volumeListJson + hash 计数属性)
- Modify: `crates/synso-qt-app/qml/StatusBar.qml`

**Interfaces:**
- Consumes: Task 1 的 `synso_volume_list`;`SynsoLibraryStatsC` 已有 hashed_first/hashed_full/hash_skipped
- Produces: `EngineBridge::Q_INVOKABLE QString volumeListJson()`(内部 free C 串);`Q_PROPERTY(qint64 hashedFirst/hashedFull/hashSkipped READ .. NOTIFY statsChanged)`;StatusBar 点击展开 Popup(B2 §9:各盘明细 + hash 计数 + 上次扫描)

- [ ] **Step 1: Bridge 属性与 invokable**

hashedFirst/hashedFull/hashSkipped 从 m_stats 直读;volumeListJson 调 FFI 后复制进 QString 再 `synso_free_string`。

- [ ] **Step 2: StatusBar Popup**

整条 MouseArea 点击开 Popup(向上弹出,玻璃面板):每卷一行 `标签 · 总 X · 可用 Y · 已索引 Z(覆盖 P%)`,P = indexed/used 百分比(used=0 显示 "—");下方 hash 三行(首 hash/全量 hash/跳过)+ 上次更新时间。点击外部关闭。空卷列表(异常)显示占位一行。

- [ ] **Step 3: 手动验收**

点击状态栏弹出浮层,卷数与资源管理器一致(用户机器 2-3 个固定卷);数字与设置页/状态栏一致;再点收起;空库新库不崩。

- [ ] **Step 4: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 状态栏点击展开详情浮层——各盘容量/索引覆盖/hash 计数"
```

---

### Task 7: 设置页补全——语言/查重档位/索引卷/排除规则

**Files:**
- Modify: `crates/synso-qt-app/src/engine_bridge.h/cpp`(settingsGetJson/settingsSetJson/applyScanOptions)
- Modify: `crates/synso-qt-app/qml/SettingsView.qml`

**Interfaces:**
- Consumes: Task 1 的 `synso_settings_get/set`、`synso_set_scan_options`、`synso_volume_list`;core `Settings{lang,dedup_gear,volumes,exclusions,...}`
- Produces: `EngineBridge::Q_INVOKABLE QString settingsGetJson()`、`Q_INVOKABLE int settingsSetJson(const QString&)`、`Q_INVOKABLE int applyScanOptions(const QString& volumesNl, const QString& exclusionsNl)`

- [ ] **Step 1: Bridge 三个 invokable**

薄包装;settingsSetJson 返回码透传 FFI(0/1/2)。

- [ ] **Step 2: SettingsView QML**

四组控件 + 底部 `[保存设置]`:①语言 ComboBox(自动/中文/English → lang=auto/zh/en;本轮仅落库,Qt 侧 i18n 属 B2 收尾轮,界面文案不变);②查重档位 ComboBox(轻柔/标准/极速 → dedup_gear;仅持久化,下次查重生效);③索引卷:CheckBox 列表来源 volumeListJson 的 path(初始化勾选 = settings.volumes 包含该 path;全不勾 = 全部固定卷,界面加一行小字说明);④排除规则:TextField+`添加` 按钮 + 列表(每行 × 移除)。保存:组装 Settings JSON(读出的原对象改这四个字段,避免覆写内存档位等其它字段)→ settingsSetJson → applyScanOptions(勾选卷 join "\n"、排除规则 join "\n")→ 按返回码提示"已保存/失败"。Component.onCompleted 时 settingsGetJson 填充控件。

- [ ] **Step 3: 手动验收**

改排除规则加 `*.tmp` 保存 → 重启应用仍在(读回一致);勾掉一个卷保存 → 设置页读回一致;坏 JSON 路径(手动构造)返回码 2 提示失败;空库首次运行默认设置全显不崩。

- [ ] **Step 4: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 设置页补全——语言/查重档位/索引卷勾选/排除规则,真实落库"
```

---

### Task 8: 容量地图交互打磨——面包屑 / 滚轮缩放 / 选盘 / 未索引灰段

**Files:**
- Modify: `crates/synso-qt-app/qml/CapacityMap.qml`

**Interfaces:**
- Consumes: Task 6 的 `bridge.volumeListJson()`(拿各盘 path/label/used/unindexed);现有 `bridge.capacityTree(root, 8)` 与 `loadTree(path)`
- Produces: CapacityMap 顶部浮条(标题+面包屑,点段回跳)、左上盘符 ComboBox(切盘=loadTree 该盘)、滚轮缩放(0.6–1.6 系数,Canvas 重绘)、最外圈未索引灰段(数据=所选卷的 unindexed_bytes,点击弹"去设置补扫"提示文本)

- [ ] **Step 1: 顶部浮条 + 面包屑**

Column 结构顶部加一行玻璃浮条:左侧 `容量地图` 标题;中间面包屑 = selectedChain 逐段(根 › 段1 › 段2…),点任意段 `selectedChain` 截断到该层并重绘。

- [ ] **Step 2: 盘符下拉 + 滚轮缩放**

左上 ComboBox(model 来自 volumeListJson,label 显示 `标签 (盘符)`,textRole);onActivated → `loadTree(vol.path)`。Canvas 上 `WheelHandler`:delta 累计改 `scaleFactor`(钳 0.6–1.6),`canvas.requestPaint()`;绘制时内外半径乘系数。

- [ ] **Step 3: 未索引灰段**

绘制最外圈(第 8 层外侧)追加一段灰色弧,弧长 ∝ 所选卷 `unindexed_bytes / used_bytes`;点击该段在右浮卡顶部显示"该盘有 X 未索引(排除路径或未扫描),可到设置页调整"文本行。非卷根(下钻到子目录)时隐藏灰段。

- [ ] **Step 4: 手动验收**

选 C:/D: 盘切换加载;双击段下钻后面包屑出现路径,点中间段回跳;滚轮旭日放大缩小平滑;所选盘灰段占比与 `used-indexed` 相符;空库/未索引盘不崩。

- [ ] **Step 5: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 容量地图交互——面包屑回跳/滚轮缩放/盘符切换/未索引灰段"
```

---

### Task 9: 双击 Ctrl 快捷搜索窗——Qt 原生化

**用户点名(2026-12-11)。"更快"的来源:零 WebView、零 IPC、窗口预创建隐藏(显示=纯 show)、FFI 微秒级搜索。** B2 §2"快捷窗保持现状仅换皮"的非目标随 Tauri 弃用作废,本任务即"换皮"的 Qt 落地。行为规格 = Tauri 版(`crates/synso-app/src/doublectrl.rs` + `quick.rs` + `ui/src/quick/QuickWindow.svelte`),代码留作参考不删。

**Files:**
- Modify: `crates/synso-ffi/src/lib.rs` + `src/tests.rs`(DoubleTap 移植、回调存储重构、parse_preview、file_abs_path;新增 `src/doublectrl.rs` 模块)
- Modify: `crates/synso-qt-app/synso_ffi.h`
- Modify: `crates/synso-qt-app/src/engine_bridge.h/cpp`(quickInvoke 信号 + open/reveal/copy)
- Modify: `crates/synso-qt-app/src/main.cpp`(注册 `quickModel`——第二个 FileModel 实例)
- Create: `crates/synso-qt-app/qml/QuickWindow.qml`
- Modify: `crates/synso-qt-app/qml/Main.qml`(实例化 QuickWindow)

**Interfaces:**
- Consumes: 现有 `synso_search`(经 FileModel 搜索态);core `parse_query`/`ParsedQuery`(query.rs)、`Engine::hit_by_id` + `resolve_absolute`
- Produces(Rust,synso-ffi):
  - `doublectrl.rs`:`DoubleTap` 状态机原样移植(`TAP_WINDOW=500ms`;Ctrl 自动重复抑制——仅 PRESS 沿;任何他键 PRESS 重置;触发的那拍自我复位),rdev `listen` 线程整体 `#[cfg(windows)]`(macOS rdev 崩溃先例在案);非 Windows 静默不启用
  - **回调存储重构**:现有 `synso_set_callback` 把回调 move 进引擎事件转发线程——改为进程级 `static CALLBACK: RwLock<Option<SynsoEventCallback>>`,转发线程与双击 Ctrl 线程共读;双击触发时调 `cb(6, "{}")`(事件类型 6 = quick-invoke;"仅隐藏时唤出"守卫放 QML 侧)
  - `pub fn synso_parse_preview(handle, query) -> *mut c_char`——`parse_query` 结果 JSON `{"ext":..,"min_size":..,"max_size":..,"path_prefix":..}`(空字段省略)
  - `pub fn synso_file_abs_path(handle, id: i64) -> *mut c_char`——`hit_by_id` → `resolve_absolute`,失败返回 null
- Produces(C++):`EngineBridge` 信号 `quickInvoke()`(onRustEvent 加 case 6);`Q_INVOKABLE void quickOpen(qint64 id)`(`QDesktopServices::openUrl`)、`Q_INVOKABLE void quickReveal(qint64 id)`(Windows:`explorer /select,` 绝对路径)、`Q_INVOKABLE void quickCopyPath(qint64 id)`(剪贴板,复制**绝对**路径)
- Produces(QML):`QuickWindow.qml`——`Window` 类型,`flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowStaysOnTopHint`,固定 680×460,水平居中、顶边 = 屏高 18%(Everything 式,与 Tauri 版一致);启动即创建、`visible: false`(显示零成本)

- [ ] **Step 1: Rust——DoubleTap 移植 + 测试**

状态机与 4 个测试原样迁移(500ms 内双击触发/慢双击不触发且下一快击有效/他键断链/触发后第三拍是新一拍)。`cfg(windows)` 下挂 rdev 线程:PRESS 沿检测 `ControlLeft|ControlRight`,自动重复忽略,KeyRelease 清按下标志;触发经静态回调发事件 6。

Run: `cargo test -p synso-ffi doublectrl`
Expected: RED → GREEN

- [ ] **Step 2: Rust——回调存储重构 + 两个新 FFI + 测试**

`static CALLBACK` 重构后现有事件测试仍全绿;parse_preview 测试("ext:jpg mp4" → ext 字段 jpg)、file_abs_path 测试(临时库入 1 文件,id → 绝对路径存在;未知 id → null)。

Run: `cargo test -p synso-ffi`
Expected: 全 PASS

- [ ] **Step 3: C++——quickInvoke 信号 + 三个 invokable**

onRustEvent 主线程分发加 `case 6: emit quickInvoke()`;三个 invokable 内部先 `synso_file_abs_path` 再动(QDesktopServices / explorer / clipboard),拿不到路径静默返回。

- [ ] **Step 4: QML——QuickWindow**

搜索框(30ms 防抖写 `quickModel.query`,独立 FileModel 实例);修饰符 chips(启动/查询变化时调 bridge 包装的 parse_preview,ext:/size:>N/size:<N/path: 前缀);结果行(名字+路径次级+大小+时间,悬停即选,点击=打开并隐藏);键盘 ↑↓ 移动选中并保持可见、Enter 打开、Ctrl+Enter 定位、Esc 隐藏;右键菜单(打开/打开文件位置/复制路径,复制不隐藏);`onActiveChanged: !active → 隐藏`(失焦);再显示:保留查询文字、`selectAll()`、清结果选中;`quickInvoke` 信号→`if (!visible) show()` + `raise()` + 激活聚焦;空查询显示最近条目(引擎空文本行为,白送的首屏)。Main.qml 实例化一次。

- [ ] **Step 5: 手动验收**

①双击 Ctrl(500ms 内)唤出,感知 <100ms;间隔 900ms 的慢双击不触发;Ctrl-X-Ctrl 不触发;②窗口开着时再双击不重弹(保持现状);③连续唤出/隐藏 50 次内存稳定不涨(Tauri IPC 泄漏的回归对照);④键入即搜(热索引下 <50ms 出结果);⑤中文输入法组词中按 Enter/↑↓ 不触发打开/移动(IME 合成保护);⑥Enter 打开默认程序、Ctrl+Enter 资源管理器选中、右键复制的是绝对路径;⑦Esc/点击窗外隐藏;⑧空库显示空态不崩。

- [ ] **Step 6: Commit**

```bash
git add crates/synso-ffi crates/synso-qt-app
git commit -m "feat: 双击Ctrl快捷搜索窗Qt原生化——rdev移植/事件6唤出/预创建窗口/打开定位复制"
```

---

### Task 10: 玻璃质感与细节统一(B2 §4 对齐,v1 简化玻璃)

**Files:**
- Modify: `crates/synso-qt-app/qml/Main.qml`、`LeftRail.qml`、`FileCanvas.qml`、`DetailPanel.qml`、`DedupView.qml`、`CapacityMap.qml`、`StatusBar.qml`、`SettingsView.qml`、`QuickWindow.qml`

**Interfaces:**
- Consumes: B2 §4 令牌(青瓷 #2e8a76 / 暖赭 #c9825f / 文字 #2b323c·#59626d·#8b95a0 / 选中上抬 translateY(-2px) / tabular 数字)
- Produces: 全页面视觉一致性(无新组件文件;参数就地统一)

- [ ] **Step 1: 数字 tabular 对齐**

所有计数/大小/时间 Text 加 `font.features: {"tnum": 1}`(Qt 6.8 支持;若个别控件不生效,fallback `font.family: "Consolas"`)。右对齐数值列(大小/时间列)。

- [ ] **Step 2: 选中/悬停态统一**

列表当前行:青瓷左边条 3px + 底色 #e8f5f0(替换纯底色);卡片(查重组、容量浮卡行)悬停 `translateY(-2px)` + 边框转 #2e8a76(B2"拿起来"隐喻);所有可点行 hover 统一 #f0f0f0。

- [ ] **Step 3: 面板参数统一**

面板 radius 14 / 子卡片 9 / 徽标胶囊 11;面板底色统一 `Qt.rgba(1,1,1,0.78)`(容量地图页保持 0.3 让旭日透出);边框 #e0e0e0 1px。逐文件核对无散落硬编码色值(B2 令牌之外的)。

- [ ] **Step 4: 手动验收(视觉)****

四页走一遍:选中态有"抬起"感、数字列对齐无跳字、悬停反馈一致;`prefers-reduced-motion` 不适用(QML 无自动播放动效,确认无新自动动效)。

- [ ] **Step 5: Commit**

```bash
git add crates/synso-qt-app
git commit -m "feat(qt): 玻璃质感统一——tabular 数字/选中上抬/面板参数对齐 B2"
```

---

## 执行说明

- Task 1、2(Rust)先行;3 依赖 1+2;4 独立;5 依赖 4 的表头交互;6、7 依赖 1;8 依赖 6 的 volumeListJson;9 独立(FFI 改动自包含);10 收尾(覆盖全部页面含快捷窗)
- 每个 Rust 任务先测试后实现;C++/QML 任务以手动验收步骤为准
- 全部完成后走 superpowers:finishing-a-development-branch(终审 + PR)
- 真实库验收(1.8M 文件)统一在 Task 2/3 步骤里,沿用"用户机器常被占 CPU,同会话相对比较"的口径
- 明确不在本轮:逻辑目录(嵌套/标签/回收站 UI,下一计划)、缩略图管线(独立计划)、查重页 B2 完整化(排序/搜索组名/导出 CSV/组头快捷决策)、Qt 侧 i18n(B2 收尾轮)、快捷窗 `Ctrl+;` 组合键全局注册兜底与跨平台唤出(macOS/Linux 移植轮,双击 Ctrl 的 rdev 缺陷先例在案)、快捷窗详情面板(file_detail 走 tier 阶梯,随缩略图轮)
