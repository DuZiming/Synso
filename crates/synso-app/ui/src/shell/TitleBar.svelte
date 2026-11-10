<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { Snippet } from "svelte";
  import { t } from "../i18n";

  // 与 src/lib.rs 的 `TITLEBAR_H` / `TITLEBAR_BTN_W` 保持一致——
  // Windows 的 WM_NCHITTEST 钩子用这两个常量还原原生命中(Snap Layouts)。
  export const TITLEBAR_H = 40;
  export const TITLEBAR_BTN_W = 46;

  let {
    title,
    trailing,
  }: { title: string; trailing?: Snippet } = $props();

  // macOS 红绿灯在左:整条左移 80px 让位(Windows/Linux 只留 8px)。
  const isMac =
    typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);

  // 惰性取 window:组件渲染/测试(jsdom)不依赖 Tauri internals。
  function onMinimize(): void {
    void getCurrentWindow().minimize();
  }
  function onToggleMaximize(): void {
    void getCurrentWindow().toggleMaximize();
  }
  function onClose(): void {
    void getCurrentWindow().close();
  }
  // 双击标题栏 = 最大化/还原(原生 HTCAPTION 命中后 Windows 也自带此行为,
  // 这里兜底非 Windows 平台)。
  function onDoubleClick(e: MouseEvent): void {
    if ((e.target as HTMLElement).closest("button")) return;
    void getCurrentWindow().toggleMaximize();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<header
  class="titlebar"
  class:mac={isMac}
  data-tauri-drag-region
  ondblclick={onDoubleClick}
>
  <span class="title" data-tauri-drag-region>{title}</span>
  {#if trailing}
    <div class="trailing">
      {@render trailing()}
    </div>
  {/if}
  <div class="btns">
    <button
      data-window-btn
      type="button"
      aria-label={$t("win.minimize")}
      onclick={onMinimize}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M6 12h12" /></svg>
    </button>
    <button
      data-window-btn
      type="button"
      aria-label={$t("win.maximize")}
      onclick={onToggleMaximize}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="6.5" y="6.5" width="11" height="11" rx="1.5" /></svg>
    </button>
    <button
      data-window-btn
      type="button"
      class="close"
      aria-label={$t("win.close")}
      onclick={onClose}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M6.5 6.5l11 11M17.5 6.5l-11 11" /></svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: 40px; /* = TITLEBAR_H,与 lib.rs 命中测试矩形对齐 */
    display: flex;
    align-items: center;
    padding-left: 8px;
    user-select: none;
    flex-shrink: 0;
  }
  .titlebar.mac {
    padding-left: 80px; /* 红绿灯让位 */
  }
  .title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .trailing {
    margin-left: auto;
    display: flex;
    align-items: center;
    padding-right: 6px;
  }
  .btns {
    display: flex;
    height: 100%;
  }
  .btns button {
    width: 46px; /* = TITLEBAR_BTN_W */
    height: 100%;
    border: none;
    background: none;
    color: var(--text-2);
    cursor: default;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
  }
  .btns button:hover {
    background: rgba(43, 50, 60, 0.08);
    color: var(--text);
  }
  .btns button.close:hover {
    background: var(--error);
    color: #fff;
  }
  .btns button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .btns svg {
    width: 14px;
    height: 14px;
  }
</style>
