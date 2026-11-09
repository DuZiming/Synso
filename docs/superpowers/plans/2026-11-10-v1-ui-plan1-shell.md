# Synso v1 UI · 计划 1/6:玻璃令牌 + 无边框窗 + 主页三栏骨架 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 落地 v1 UI 的地基——悬浮毛玻璃令牌系统、无边框自绘标题栏、三栏主页骨架(左 rail / 中列表视图 / 右详情)、底部状态栏;"全部"与四个默认格式目录可浏览 1.8M 文件,旧 Dashboard 退役。

**Architecture:** 后端新增两个只读命令(`browse` 排序分页枚举、`library_stats` 聚合+meta 计数),其余复用现有 engine/命令面;前端把 `App.svelte` 的 wizard|dashboard 换成 wizard|**Shell**(三栏),DedupView/FlameView/SettingsView 改由 Shell 内容区挂载,导航历史/列配置/虚拟窗口是纯函数模块(vitest),Svelte 组件保持薄。

**Tech Stack:** Tauri 2 · Svelte 5 (Runes) · TypeScript · SQLite(现有 store)· vitest + jsdom(新增,仅 devDeps)

**Spec:** `docs/superpowers/specs/2026-11-10-v1-ui-redesign-design.md`(§3 约束/§4 视觉/§5 主页/§9 状态栏/§12 裁定)。系列计划:本册为 1/6;2=逻辑目录,3=缩略图+瀑布/卡片,4=旭日地图,5=查重,6=检索+收尾。

## Global Constraints

- 栈与位置:前端 `crates/synso-app/ui`(入口 `src/App.svelte`),后端命令在 `crates/synso-app/src/commands.rs`(薄封装),核心逻辑进 `crates/synso-core/src/`
- **i18n**:一切新文案进 `src/i18n/{zh,en}.ts`,提交前 `cd crates/synso-app && npm run check:i18n` 必须通过
- **禁硬编码色**:组件样式只用 `src/app.css` 令牌;强调色 `#2e8a76` 系、警示 `#c9825f`、文字 `#2b323c`;亮色为 v1 基准(dark 媒体查询保留结构、值不调)
- **玻璃配方**(spec §4 原值):`rgba(255,255,255,.52~.6)` + `backdrop-filter: blur(26px) saturate(1.5)` + `border 1px rgba(255,255,255,.65)` + `box-shadow: 0 10px 34px rgba(28,40,56,.13), 0 2px 6px rgba(28,40,56,.06), inset 0 1px 0 rgba(255,255,255,.85)`
- 图标:自绘 1.7px 细线圆角 SVG(viewBox 24,`stroke-linecap/join: round`),不用 emoji;计数/大小/时间用 `font-variant-numeric: tabular-nums`
- 动效只回应操作,`prefers-reduced-motion` 可关;无自动播放;无 webfont
- 窗口:主窗 `decorations: false`(quick 窗已有先例);Windows 11 需还原 Snap Layouts(WM_NCHITTEST)
- 性能:列表 1.8M 行虚拟滚动;`browse` 排序列必须有索引(EXPLAIN 不得 SCAN);缩略图/色卡不在本计划
- 依赖红线:运行时零新增依赖;devDeps 允许 vitest+jsdom;**不引入** d3/ffmpeg/组件库
- 构建验证:免安装包必须 `cd crates/synso-app && npm run tauri build -- --no-bundle`;构建前 PowerShell `Stop-Process -Name synso-app -Confirm:$false`(exe 被锁则失败)

## Review Focus

最可能咬人的五类输入,测试已钉进所属任务:

1. **深翻页**(滚动条拉到底,offset≈total−1):行必须正确、不慢——T3 钉 `browse_offset_last_page` + EXPLAIN 索引断言
2. **虚拟窗口极值**(total=0 / 视口高<行高 / 顶部越界回滚):T7 钉 `virtualRange` 三例
3. **空库首启**(0 文件):状态栏不得出 NaN,列表显示空态——T4 钉零值聚合、T6 钉 `formatStats(0,…)`
4. **CJK 文件名**(中文路径排序、路径含 ` \ · % ` 等):T3 钉中文 fixture 行与 LIKE 转义;T8 钉路径渲染不含未转义反斜杠
5. **拖拽区吞点击**(标题栏按钮点了变成拖窗口):T2 钉 TitleBar 按钮无 `data-tauri-drag-region` 且可聚焦

---

### Task 1: 令牌系统与玻璃工具类(app.css 重写)

**Files:**
- Modify: `crates/synso-app/ui/src/app.css`(整体替换令牌区,保留滚动条隐藏等行为规则)
- Create: `crates/synso-app/ui/src/lib/glass.css`(玻璃工具类)

**Interfaces:**
- Produces: CSS 自定义属性 `--bg`(光域)、`--panel`(玻璃)、`--accent/--accent-strong/--accent-soft`、`--warn`、`--text/--text-2/--text-3`、`--border-glass`、`--radius-s/m/l`(9/13/16px)、`--shadow-lift`、`--blur-glass`;工具类 `.glass`(悬浮玻璃砖)、`.glass-raised`(选中抬升:`translateY(-2px)` + accent 描边)、`.num`(tabular-nums)、`.light-field`(窗口背景:两层 linear-gradient + 四块 radial 柔光斑 + feTurbulence 噪点 data: URI ~3%)

- [ ] **Step 1: 重写令牌区**

`app.css` 的 `:root` 按 Interfaces 列出的令牌赋值(spec §4 原值);`@media (prefers-color-scheme: dark)` 块保留全部变量名(值暂复制亮色,注释"v1 亮色基准")。光域四块柔光斑位置/色值照 spec §4:青 `rgba(88,178,154,.5)` 左上、藤紫 `rgba(126,138,205,.42)` 右上、暖沙 `rgba(228,176,124,.42)` 右下、藕粉 `rgba(214,150,170,.3)` 左下。现有组件引用的旧变量名(`--panel` 等)全部保留别名,避免一次性改穿全应用。

- [ ] **Step 2: 写 glass.css 工具类**

`.glass` 用 Global Constraints 里的玻璃配方原值;`.glass-raised` = `.glass` + `box-shadow: 0 0 0 2px var(--accent), 0 14px 34px rgba(46,138,118,.3)` + translateY(-2px) + `transition: transform .12s ease, box-shadow .12s ease`(包 `@media (prefers-reduced-motion: reduce)` 禁过渡)。`main.ts` 引入 glass.css。

- [ ] **Step 3: 验证**

Run: `cd crates/synso-app && npm run check`
Expected: svelte-check 0 error(旧页面靠变量别名继续编译)

- [ ] **Step 4: Commit**

```bash
git add crates/synso-app/ui/src/app.css crates/synso-app/ui/src/lib/glass.css crates/synso-app/ui/src/main.ts
git commit -m "feat(ui): 玻璃令牌系统与光域背景落地(spec §4)"
```

---

### Task 2: 无边框主窗与自绘标题栏

**Files:**
- Modify: `crates/synso-app/tauri.conf.json`(主窗 `"decorations": false`)
- Modify: `crates/synso-app/src/lib.rs`(Windows 命中测试钩子)
- Create: `crates/synso-app/ui/src/shell/TitleBar.svelte`
- Create: `crates/synso-app/ui/src/shell/__tests__/TitleBar.test.ts`

**Interfaces:**
- Consumes: `@tauri-apps/api/window`(`getCurrentWindow` 的 `minimize/toggleMaximize/close/startDragging`)
- Produces: `<TitleBar title={string} />`(props:标题文案;自身高 40px,整条 `data-tauri-drag-region`,双击切换最大化;右侧三枚按钮 window-btn:最小化/最大化/关闭,悬停态,关闭悬停 `--error`;macOS 布局预留 80px 左内边距);Rust 侧 `fn patch_hit_test(hwnd)`(Windows:`WM_NCHITTEST` 命中标题栏区返回 `HTCAPTION`、最大化按钮区返回 `HTMAXBUTTON`,其余 `HTCLIENT`)

- [ ] **Step 1: 写失败的组件测试(vitest 尚未配置,本任务一并搭)**

`ui` devDeps 加 `vitest`、`jsdom`;`vite.config.ts` 加 `test: { environment: "jsdom" }`;package.json scripts 加 `"test": "vitest run"`。测试(`svelte` 的 `mount`/`unmount`,jsdom):渲染 `<TitleBar title="Synso" />` 后——(a)存在三个 `button[data-window-btn]`;(b)按钮元素都**没有** `data-tauri-drag-region` 属性;(c)按钮 `tabindex` 可达(按 DOM 顺序 focus())。

- [ ] **Step 2: 跑测试确认失败**

Run: `cd crates/synso-app && npm run test`
Expected: FAIL(TitleBar.svelte 不存在)

- [ ] **Step 3: 实现 TitleBar.svelte 与窗口配置**

`tauri.conf.json` 主窗加 `"decorations": false`(quick 窗先例在旁)。按钮调 `getCurrentWindow()`;拖拽靠 `data-tauri-drag-region`(按钮是其后代但自身不带该属性,点击即按钮)。标题文案由 props 传入,左侧预留 8px。

- [ ] **Step 4: Windows Snap Layouts 还原(lib.rs)**

`lib.rs` 窗口创建后(`#[cfg(target_os = "windows")]`)用 `windows` crate(tauri 已传递依赖,显式声明 features `Win32_UI_WindowsAndMessaging, Win32_Foundation`)子类化主窗过程:`WM_NCHITTEST` 时按光标位置对标题栏矩形返回 `HTCAPTION`、对最大化按钮矩形返回 `HTMAXBUTTON`。矩形常量与 TitleBar 的 40px/按钮宽对齐(抽出 `pub const TITLEBAR_H: f32 = 40.0;` 供两侧引用)。

- [ ] **Step 5: 跑测试通过 + 手验清单**

Run: `cd crates/synso-app && npm run test && npm run check`
Expected: PASS / 0 error
手验(Windows 11):标题栏可拖动、双击最大化、三键工作、悬停最大化键弹出 Snap Layouts、Win+方向键吸附仍可用

- [ ] **Step 6: Commit**

```bash
git add crates/synso-app/tauri.conf.json crates/synso-app/src/lib.rs crates/synso-app/ui/src/shell crates/synso-app/ui/package.json crates/synso-app/ui/vite.config.ts crates/synso-app/package-lock.json
git commit -m "feat(ui): 无边框主窗+自绘标题栏,Win11 SnapLayouts 命中测试还原"
```

---

### Task 3: `browse` 命令(排序分页枚举,后端)

**Files:**
- Create: `crates/synso-core/src/browse.rs`
- Modify: `crates/synso-core/src/{lib.rs, engine.rs, store.rs}`
- Modify: `crates/synso-core/src/store.rs`(schema 迁移 v→v+1:三个索引)
- Modify: `crates/synso-app/src/commands.rs`、`crates/synso-app/ui/src/lib/{tauri.ts, types.ts}`
- Test: `crates/synso-core/src/browse.rs` 内 `mod tests`

**Interfaces:**
- Produces(Rust,serde camelCase):
```rust
pub enum ExtKind { Image, Video, Audio, Doc, Other }        // browse.rs;serde rename_all="camelCase"
pub fn ext_kind(ext: &str) -> ExtKind                       // 小写扩展名(含点否)→类别
#[serde(tag = "kind", content = "value", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BrowseScope { All, ByType { t: ExtKind } }         // ⇄ TS: {kind:"all"} | {kind:"byType"; value:{t}}
pub enum BrowseSortKey { Name, Path, Size, Mtime }
pub struct BrowseSort { pub key: BrowseSortKey, pub desc: bool }
pub struct BrowseItem { pub id: FileId, pub path: String, pub name: String,
    pub size: u64, pub mtime: Option<i64>, pub ext: Option<String> }
pub struct BrowsePage { pub items: Vec<BrowseItem>, pub total: u64 }
// Engine::browse(&self, scope, sort, offset: u32, limit: u32) -> BrowsePage  (limit 上限 200)
// commands.rs: #[tauri::command] pub fn browse(state, scope, sort, offset, limit) -> BrowsePage
```
- Produces(TS 同形 camelCase:`{ kind: "all" } | { kind: "byType"; value: { t: ExtKind } }`;tauri.ts:`export function browse(scope: BrowseScope, sort: {key: BrowseSortKey; desc: boolean}, offset: number, limit: number): Promise<BrowsePage>`)
- Consumes: store 现有读连接与 `Hit` 的路径重建辅助(query.rs 内 dir 树拼路径的私有函数——抽成 `pub(crate) fn path_for(...)` 复用,勿复制实现)

- [ ] **Step 1: 写失败的测试**

`browse.rs::tests`(临时库 fixture,含中文与特殊字符文件名:`报告 v2.pdf`、`a%b_c.txt`):`ext_kind("png")==Image`、`ext_kind("mkv")==Video`、`ext_kind("")==Other`;`browse(All, size desc, 0, 50)` 首行是最大文件且 `total`==文件数;`browse(All, size desc, total-1, 50)` 最后一行正确(深翻页);`browse(ByType(Image), name, 0, 50)` 只含图片;排序 desc/asc 对称;路径为 `MAIN_SEPARATOR` 连接的完整拼写。

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p synso-core browse`
Expected: 编译失败(browse 模块不存在)

- [ ] **Step 3: 实现**

SQL 模板:`SELECT f.id, f.dir, f.name, f.size, f.mtime, e.ext FROM files f JOIN dirs ... JOIN extensions e ... [WHERE e.ext IN (...)] ORDER BY <key> [DESC], f.id LIMIT ? OFFSET ?`,total 用同 WHERE 的 `COUNT(*)`(scope 不变时 Engine 内 30s 缓存)。索引迁移:`idx_files_size(size)`、`idx_files_mtime(mtime)`、`idx_files_name(name)`。`Path` 排序键 = `ORDER BY f.dir, f.name`(树序,免拼串)。Engine 方法走 store 读锁(参照 `search_parsed` 的取锁方式)。

- [ ] **Step 4: 跑测试通过 + EXPLAIN 断言**

Run: `cargo test -p synso-core browse`
Expected: PASS;测试内加一条:`EXPLAIN QUERY PLAN ... ORDER BY size DESC LIMIT 50 OFFSET 1799999` 输出不含 `SCAN`(USE TEMP B-TREE 也不可——出现即缺索引)

- [ ] **Step 5: 接命令面 + TS 封装**

commands.rs 注册 `browse`(thin,同文件风格注释取锁口径);tauri.ts/types.ts 按 Interfaces 加封装与类型。

- [ ] **Step 6: 验证与提交**

Run: `cargo test -p synso-core && cd crates/synso-app && npm run check`
Expected: 全 PASS / 0 error

```bash
git add crates/synso-core/src crates/synso-app/src/commands.rs crates/synso-app/ui/src/lib
git commit -m "feat(core): browse 命令——全库/按类型排序分页枚举(索引化深翻页)"
```

---

### Task 4: `library_stats` 命令与 meta 计数持久化

**Files:**
- Modify: `crates/synso-core/src/{engine.rs, store.rs}`
- Modify: `crates/synso-app/src/commands.rs`、`crates/synso-app/ui/src/lib/{tauri.ts, types.ts}`
- Test: engine.rs `mod tests` 增例

**Interfaces:**
- Produces:
```rust
#[serde(rename_all = "camelCase")]
pub struct LibraryStats { pub files: u64, pub dirs: u64, pub total_bytes: u64,
    pub hashed_first: u64, pub hashed_full: u64, pub hash_skipped: u64,
    pub last_scan_at: Option<i64> }   // epoch 秒
// Engine::library_stats(&self) -> LibraryStats
// 扫描完成时 Engine 增量写 meta: hashed_first_total/hashed_full_total/hash_skip_total(+= 本次 outcome), last_scan_at=now
// commands.rs: #[tauri::command] pub fn library_stats(state) -> LibraryStats
```
- Produces(TS 同形 camelCase;tauri.ts `libraryStats()`)

- [ ] **Step 1: 写失败的测试**

fixture 空库:`library_stats()` 全 0、`last_scan_at=None`(不得 panic/NaN);造 3 文件(1 个 `hash_full` 非空、1 个仅 `hash_first`):files=3、bytes=Σ、hashed_full=1;模拟两次扫描 outcome 累加:第二次后 totals=两次之和、`last_scan_at` 更新。

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p synso-core library_stats`
Expected: FAIL(方法不存在)

- [ ] **Step 3: 实现**

计数 SQL:`COUNT(*)/SUM(size)`(is_dir=0)与 `COUNT(hash_full)`/`COUNT(hash_first)`;skip 与 totals 走 meta(键不存在按 0 起);扫描完成路径(engine 处理 ScanFinished 的地方)旁路写入——注意不得在持 store 写锁时再取读锁。

- [ ] **Step 4: 跑测试通过**

Run: `cargo test -p synso-core library_stats`
Expected: PASS

- [ ] **Step 5: 接命令面 + 提交**

commands.rs/tauri.ts 按 Interfaces;`cargo test -p synso-core && cd crates/synso-app && npm run check` 全绿后:

```bash
git add crates/synso-core/src crates/synso-app/src/commands.rs crates/synso-app/ui/src/lib
git commit -m "feat(core): library_stats 聚合命令+hash/扫描 meta 计数持久化"
```

---

### Task 5: App 壳重构(三栏骨架 + 左 rail + 工具区)

**Files:**
- Create: `crates/synso-app/ui/src/shell/{Shell.svelte, LeftRail.svelte}`、`crates/synso-app/ui/src/lib/nav.ts`、`crates/synso-app/ui/src/shell/__tests__/nav.test.ts`
- Modify: `crates/synso-app/ui/src/App.svelte`
- Delete: `crates/synso-app/ui/src/dashboard/Dashboard.svelte`(overview 页签退役;DedupView/FlameView/SettingsView 文件保留,改由 Shell 挂载)
- Modify: `crates/synso-app/ui/src/i18n/{zh,en}.ts`

**Interfaces:**
- Produces: `nav.ts` 的 `createNav(): { current: NavView, open(v: NavView): void, back(): void, forward(): void, canBack/canForward: boolean }`,`type NavView = { kind: "library"; scope: BrowseScope } | { kind: "tool"; tool: "search" | "dedup" | "flame" } | { kind: "settings" }`(back/forward 走历史栈,open 清空前进栈)
- Produces: `<Shell>` 内部:TitleBar(T2)→ 三栏(左 `<LeftRail nav>` 固定宽 190px 可折叠成 44px 图条 / 中 `<Toolbar>+画布`(T8 填充,本任务先占位"画布") / 右 `<DetailPanel>`(T9,先占位))→ `<StatusBar>`(T6,先占位条)
- Produces: `LeftRail` 分区(本计划渲染):字标区(S 玻璃砖+Synso)→ 库导航(全部 / 图片 / 视频 / 音频 / 文档,后四者带"默认"徽标,计数徽标=各自 scope total)→ 工具区(检索[占位禁用+title 提示] / 查重 / 容量地图)+ 齿轮设置 + quick 呼出小按钮;未分类/未标签/标签管理/回收站/智能文件夹/自建文件夹**本计划不渲染**(计划 2 加,数据驱动数组预留)
- Consumes: T3 `browse`(计数:`browse(scope, {key:"path",desc:false}, 0, 1).total`,进入视口/30s 失效重取);托盘 `nav-tab` 事件(现 Dashboard 监听)迁到 Shell,`{tab:"dedup"|"flame"|"settings"}` → `nav.open`

- [ ] **Step 1: 写失败的 nav 测试**

`nav.test.ts`:open A→open B→back() 回 A 且 `canForward`;back 后 open C 则前进栈清空;forward() 到 B;同 view 重复 open 不入栈。

- [ ] **Step 2: 跑测试确认失败**

Run: `cd crates/synso-app && npm run test`
Expected: FAIL(nav.ts 不存在)

- [ ] **Step 3: 实现 nav.ts + Shell/LeftRail/App 改接**

App.svelte:`view = "wizard" | "shell"`;语言选择器与 quick 按钮迁入 TitleBar 右区(quick)+设置页(语言,若设置页已有语言项则只迁 quick)。Shell 按 Interfaces 布局(中/右先占位玻璃砖);LeftRail 计数用 T3 封装。i18n 新键全量补 zh/en。

- [ ] **Step 4: 验证**

Run: `cd crates/synso-app && npm run test && npm run check && npm run check:i18n`
Expected: nav 测试 PASS;0 error;i18n 对账通过

- [ ] **Step 5: Commit**

```bash
git add crates/synso-app/ui/src crates/synso-app/ui/src/i18n
git commit -m "feat(ui): 三栏壳+左 rail+导航历史,旧 Dashboard 退役(spec §5)"
```

---

### Task 6: StatusBar(全局状态栏)

**Files:**
- Create: `crates/synso-app/ui/src/shell/StatusBar.svelte`、`crates/synso-app/ui/src/lib/statsFormat.ts`、`crates/synso-app/ui/src/shell/__tests__/statsFormat.test.ts`
- Modify: `crates/synso-app/ui/src/i18n/{zh,en}.ts`、`crates/synso-app/ui/src/shell/Shell.svelte`(挂底栏)

**Interfaces:**
- Produces: `statsFormat.ts` 的 `formatStats(s: LibraryStats, t): string[]`(四段:索引 N ✓/进度、hash 已算·跳过·未算(%)、库容量、上次更新)与 `pct(n, d)`(d=0 返回 `"—"`,永不出 NaN);`<StatusBar>` 轮询 `libraryStats()`(10s)+ 监听 `scan-progress/scan-finished/fs-changed/dedup-finished` 即刻刷新;点击展开详情浮层(玻璃):各盘 files/bytes(复用 `listVolumes`+按盘前缀聚合?v1 浮层=各卷容量与库总计,逐盘文件数不做)、队列状态文案、暂停/恢复按钮**禁用+title 说明**(引擎无此能力,占位原则)

- [ ] **Step 1: 写失败的测试**

`statsFormat.test.ts`:空库 `{files:0,…}` → 索引段含 "0"、百分比段为 `"—"`,无 `NaN/undefined`;`pct(62,100)=="62%"`;容量格式(1024³→"1.0 GB" 量级,复用现有 format.ts 的人类可读函数——有则用,无则在本文件加并测)。

- [ ] **Step 2: 跑测试确认失败 → 实现 → 通过**

Run: `cd crates/synso-app && npm run test`(红→绿)

- [ ] **Step 3: 组件接入与文案**

StatusBar 挂 Shell 底部(悬浮玻璃条,高 30px);zh/en 文案键补齐(`status.indexed/hash/bytes/lastUpdate/…`);`npm run check && npm run check:i18n` 全绿。

- [ ] **Step 4: Commit**

```bash
git add crates/synso-app/ui/src/shell crates/synso-app/ui/src/lib/statsFormat.ts crates/synso-app/ui/src/i18n
git commit -m "feat(ui): 底部状态栏——索引/hash/容量/上次更新,零值安全(spec §9)"
```

---

### Task 7: 虚拟列表窗口数学 + ListView 组件

**Files:**
- Create: `crates/synso-app/ui/src/lib/virtualList.ts`、`crates/synso-app/ui/src/lib/columns.ts`、`crates/synso-app/ui/src/shell/ListView.svelte`
- Create: `crates/synso-app/ui/src/lib/__tests__/{virtualList.test.ts, columns.test.ts}`

**Interfaces:**
- Produces: `virtualList.ts` 的 `virtualRange(total: number, rowH: number, scrollTop: number, viewportH: number, overscan = 6): { start: number; count: number }`(start 钳制 [0, max(0,total-1)];count = ceil(viewportH/rowH)+2·overscan 且 start+count 钳到 total;**纯函数**)
- Produces: `columns.ts`:`type ColId = "name" | "path" | "ext" | "size" | "mtime"`;`defaultColumns(): ColId[]`;`loadColumns()/saveColumns(cols: ColId[])`(localStorage 键 `synso.cols.v1`,坏 JSON 回默认);`<ListView items={BrowseItem[]} cols total rowH activeId onactivate onsort sort>`(内部:滚动容器 + 上下撑高 spacer + 只渲染窗口行;表头可点击排序(升/降切换);行点击=选中+`onactivate(id)`;键盘 ↑↓ 移动选中并滚入视图、Enter 触发 onactivate;空态玻璃卡)
- Consumes: T3 `BrowseItem` 类型

- [ ] **Step 1: 写失败的测试**

`virtualList.test.ts`:`virtualRange(0, 30, 0, 600)`→`{start:0,count:0}`;`(1_800_000, 30, 53_999_970, 600)`→start=1_799_999 附近、count≥21 且 start+count≤1_800_000;`(10, 100, 0, 50)`(视口<行高)→count≥2。`columns.test.ts`:save→load 往返;`loadColumns()` 对 `"not json"` 回默认。

- [ ] **Step 2: 红→绿实现**;ListView 组件按 Interfaces(样式全走令牌,行高=prop)

- [ ] **Step 3: 验证与提交**

Run: `cd crates/synso-app && npm run test && npm run check`(全绿)

```bash
git add crates/synso-app/ui/src/lib crates/synso-app/ui/src/shell/ListView.svelte
git commit -m "feat(ui): 虚拟列表(1.8M 行窗口数学)+列配置持久化"
```

---

### Task 8: 中栏画布组装(Toolbar + BrowseStore)

**Files:**
- Create: `crates/synso-app/ui/src/shell/{Toolbar.svelte, Canvas.svelte}`、`crates/synso-app/ui/src/lib/browseStore.svelte.ts`、`crates/synso-app/ui/src/shell/__tests__/browseStore.test.ts`
- Modify: `crates/synso-app/ui/src/shell/Shell.svelte`(接真画布)、`i18n/{zh,en}.ts`

**Interfaces:**
- Produces: `browseStore.svelte.ts` 的 `createBrowseStore(): { state: "idle"|"loading"|"ready"|"error", items, total, sort, rowH, setScope(scope), setSort(s), setRowH(px), reload(), loadPage(aroundIndex) }`(页缓存 50 行/页·最多 40 页 LRU;滚动接近窗口边缘预取邻页;`loadPage` 由 ListView 的可见区间驱动);`<Toolbar>`(← → 禁用态联动 nav / 当前标题 / 缩放滑杆(list 下调行高 22–56px,持久化 localStorage `synso.rowH.v1`)/ 漏斗(格式筛选下拉→切 scope)/ 搜索框:输入即切"检索结果模式"用现有 `search(q, offset, limit)` 渲染同一 ListView(相关性序,表头排序禁用),清空回 browse 模式;**全局 Ctrl+F 聚焦搜索框**,spec §12 键位);`<Canvas>` = Toolbar + 模式切换 + ListView + 详情联动选中
- Consumes: T3 `browse`、T7 `ListView/columns`、T5 `nav`

- [ ] **Step 1: 写失败的测试**

`browseStore.test.ts`(mock `tauri.ts` 的 browse):setScope 重置页缓存并取第 0 页;LRU 超 40 页逐出最旧;loadPage(1_799_000) 请求 offset 落在含该行的页;错误态置 `state="error"` 且不清空已有 items(滚动中失败保旧数据)。

- [ ] **Step 2: 红→绿实现**;Canvas/Toolbar 按 Interfaces(i18n 补齐;路径列渲染走 `format.ts` 现有路径处理,不得出现未转义反斜杠进模板字符串)

- [ ] **Step 3: 验证与提交**

Run: `cd crates/synso-app && npm run test && npm run check && npm run check:i18n`(全绿)

```bash
git add crates/synso-app/ui/src/shell crates/synso-app/ui/src/lib crates/synso-app/ui/src/i18n
git commit -m "feat(ui): 中栏画布——browse 分页预取/排序/滑杆/搜索双模式"
```

---

### Task 9: 右栏详情面板 v1(现有数据 + 占位区块)

**Files:**
- Create: `crates/synso-app/ui/src/shell/DetailPanel.svelte`、`crates/synso-app/ui/src/lib/extLabel.ts`、`crates/synso-app/ui/src/lib/__tests__/extLabel.test.ts`
- Modify: `crates/synso-app/ui/src/shell/Shell.svelte`(接真面板)、`i18n/{zh,en}.ts`

**Interfaces:**
- Produces: `extLabel.ts` 的 `formatExt(ext: string | null, t): string`("png"→"PNG 图片" 类,未知→ext 大写);`<DetailPanel file={BrowseItem | null} pinned={boolean} onpin>` 区块顺序(spec §5):预览(占位:类型图标玻璃卡)→ 颜色(占位:6 空心圆+“待缩略图管线” title)→ 标签(占位 chips)→ 文件夹(占位)→ 基本信息(**真实**:`fileDetail(id)` 取 ctime/atime/hash 状态;文件名/大小/格式/分辨率"—"/添加日期=索引无此列显"—"/创建/修改日期;hash 状态徽章:未算/抽样/全算);📌 右上角固定针:未固定=鼠标离开右栏 800ms 自动收起成贴边箭头,固定=常驻(pin 状态 localStorage `synso.detailPin.v1`)
- Consumes: T3 `BrowseItem`、现有 `fileDetail`

- [ ] **Step 1: 写失败的测试**:`extLabel.test.ts`("png"→含 "PNG";null→"—";".PDF"→"PDF")。Step 2: 红→绿 + 组件实现(收起动画尊重 reduced-motion)。Step 3: `npm run test && npm run check && npm run check:i18n` 全绿。

- [ ] **Step 4: Commit**

```bash
git add crates/synso-app/ui/src/shell crates/synso-app/ui/src/lib crates/synso-app/ui/src/i18n
git commit -m "feat(ui): 右栏详情 v1——真实元信息+占位区块+固定针(spec §5/§8)"
```

---

### Task 10: 换皮收尾 + 全量验收 + 免安装包

**Files:**
- Modify: `crates/synso-app/ui/src/{settings/SettingsView.svelte, welcome/Wizard.svelte, quick/*}`(硬编码色→令牌)、`app.css`(残留清理)

**Interfaces:**
- Consumes: 前九个任务全部产物

- [ ] **Step 1: 三页换皮**:settings/welcome/quick 通读,硬编码颜色/圆角/阴影替换为令牌或 `.glass`;结构不动(spec §12:只换皮)

- [ ] **Step 2: 键盘/可达性走查**:↑↓/Enter 全局可用、focus-visible 可见、对比度抽查(文字对玻璃底 ≥4.5:1)、`prefers-reduced-motion` 生效

- [ ] **Step 3: 全量回归**

Run: `cargo test && cd crates/synso-app && npm run test && npm run check && npm run check:i18n`
Expected: 全 PASS

- [ ] **Step 4: 真实库手验**(用户机器):1.8M 库滚动到底无卡顿(深翻页 <300ms 观感)、四默认目录计数正确、中文路径显示正确、状态栏零值/满值两态、无边框窗交互(拖动/双击/三键/Snap)、托盘"设置"仍能跳设置

- [ ] **Step 5: 免安装包验证**

PowerShell: `Stop-Process -Name synso-app -Confirm:$false`(若在跑);`cd crates/synso-app; npm run tauri build -- --no-bundle`;验证 `target/release/synso-app.exe` 内嵌资源(grep `main-*.js` 哈希存在)且双击非白屏

- [ ] **Step 6: Commit**

```bash
git add -A crates/synso-app/ui crates/synso-app/tauri.conf.json
git commit -m "feat(ui): 计划1收尾——三页换皮/可达性/真实验收/免安装包"
```

---

## 执行说明

- 任务顺序 1→10 有依赖(3/4 可并行;5 依赖 2+3;7 可与 3/4 并行;8 依赖 3+5+7;9 依赖 3);每任务一次独立可评审交付
- 计划 2(逻辑目录)将扩展 LeftRail 的数据驱动数组与 `NavView`,并给 DetailPanel 的占位区块填真——本计划已为此留接口
- 快捷窗(quick)不受影响持续可用;`nav-tab` 托盘事件行为保持
