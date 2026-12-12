# Qt 第一波 · 体验反馈轮(PR #10 review)实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 落地用户 2026-12-12 体验包反馈六条:懒加载确认、系统资料库分组、智能目录入口、时间倒序默认、容量地图居中、主栏可收起。

**Architecture:** 全部为 Qt/QML 层改动(FileModel 一处默认值 + LeftRail 重构 + CapacityMap 布局重构 + 新占位页),不动 Rust/FFI。

**Spec:** PR #10 反馈(用户原话,下方逐条);B2 spec `docs/superpowers/specs/2026-11-10-v1-ui-redesign-design.md`(§5 左栏/§6 容量地图浮卡)

## Global Constraints

- 不动 synso-core / synso-ffi(纯 QML/C++ 薄层)
- 构建 build.bat;验证 = BUILD_OK + 深链/净机烟测 + 截图
- 提交信息中文,按任务提交;完成后重出体验包并推 PR #10

---

### Task 1: 默认时间倒序 + 滚动预取打磨(反馈 1+4)

**Files:** `src/filemodel.h`(默认值)、`qml/FileCanvas.qml`(cacheBuffer)

- [ ] FileModel 默认 `m_sortKey=3 (Mtime)`、`m_sortDesc=true`——库页默认最新在前
- [ ] ListView `cacheBuffer: 600`——确认现有窗口式懒加载(200 行/批,ensureCached 随滚动滑窗取数)滚到底顺滑无白屏
- [ ] 验收:启动后列表按修改时间倒序;表头"修改时间"高亮 ▼

### Task 2: 系统资料库分组 + 智能目录入口 + 主栏可收起(反馈 2+3+6)

**Files:** `qml/LeftRail.qml`(重构)、`qml/Main.qml`(宽度绑定 + smart 页)、新建 `qml/SmartView.qml`(占位)

- [ ] 左栏结构:Logo → **系统资料库**(▸/▾,默认收起)→ 子项 全部/图片/视频/音频/文档/**智能目录**(缩进);工具区(容量地图/查重/设置)不变
- [ ] 智能目录 → navigateTo("smart");Main.qml StackLayout 加占位页(玻璃面板 + "智能目录即将上线"空态 + B2 §8 占位原则说明)
- [ ] 收起/展开:收起=48px 细栏仅图标(分组图标/工具图标);**自动模式默认开**——鼠标离开即收起、悬停细栏即展开;展开/收起按钮点击后**固定**(pinned),📌 再点解除固定回自动
- [ ] 宽度动画 Behavior 120ms;Main.qml 绑定 rail 实际宽度
- [ ] 验收:默认进 App 栏是展开的、鼠标移开自动收起成图标栏;点按钮固定后不再自动;智能目录页可达;五个库页切换正常、计数显示

### Task 3: 容量地图居中(反馈 5)

**Files:** `qml/CapacityMap.qml`(布局重构)

- [ ] 去掉页内三栏(左卡|画布|右卡):画布 anchors.fill 铺满页面,半圆旭日水平居中(cx=(width-R)/2,命中测试同步)
- [ ] 左"路径"卡/右"子目录"卡改为**浮卡覆盖**(绝对定位贴左右边,半透明 0.85,顶部浮条之下);B2 §6 原设计即浮卡
- [ ] 验收:旭日在自己页面视觉居中不被栏挤压;浮卡可读不挡核心区;选中链/缩放/下钻/灰段交互回归

### Task 4: 重出体验包 + 推 PR

- [ ] build.bat → 净机烟测(启动/双击Ctrl/容量页深链截图)→ 覆盖 `Desktop\Synso-Qt-Wave1` 包内容 → push 到 worktree-qt-page-features(PR #10 自动更新)
