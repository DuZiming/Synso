<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../i18n";
  import { browseTotal } from "../lib/tauri";
  import type { BrowseScope, ExtKind } from "../lib/types";
  import type { Nav, NavView } from "../lib/nav";

  // Left rail (v1 UI plan 1 · Task 5, spec §5): wordmark, library
  // navigation (全部 + the four default format views — dynamic filters
  // with a "默认" badge), the tools section, and settings/quick at the
  // bottom. Unclassified/untagged/tag-manage/recycle/smart-folders/
  // user-folders land in plan 2 — the data-driven `sections` array is
  // their extension point. Collapses to a 44px icon strip.

  let { nav }: { nav: Nav } = $props();

  let collapsed = $state(false);
  let counts = $state<Record<string, number>>({});
  // Initial snapshot captured once on purpose (nav is a plain
  // observable); the subscription in onMount keeps it fresh.
  // svelte-ignore state_referenced_locally
  let snap = $state(nav.snapshot);

  type ShellKey =
    | "shell.all"
    | "shell.images"
    | "shell.videos"
    | "shell.audio"
    | "shell.docs";

  interface LibEntry {
    id: string;
    label: ShellKey;
    icon: "grid" | "image" | "video" | "audio" | "doc";
    view: Extract<NavView, { kind: "library" }>;
    def?: boolean; // 默认徽标(格式四视图)
  }

  const library: LibEntry[] = [
    { id: "all", label: "shell.all", icon: "grid", view: { kind: "library", scope: { kind: "all" } } },
    { id: "image", label: "shell.images", icon: "image", view: { kind: "library", scope: { kind: "byType", value: { t: "image" } } }, def: true },
    { id: "video", label: "shell.videos", icon: "video", view: { kind: "library", scope: { kind: "byType", value: { t: "video" } } }, def: true },
    { id: "audio", label: "shell.audio", icon: "audio", view: { kind: "library", scope: { kind: "byType", value: { t: "audio" } } }, def: true },
    { id: "doc", label: "shell.docs", icon: "doc", view: { kind: "library", scope: { kind: "byType", value: { t: "doc" } } }, def: true },
  ];

  /** Stable identity of a scope for rail-active comparison. */
  function kindOf(scope: BrowseScope): string {
    return scope.kind === "all" ? "all" : scope.value.t;
  }

  async function refreshCounts(): Promise<void> {
    const next: Record<string, number> = {};
    for (const entry of library) {
      try {
        // Fast path: a plain tally (no sort behind it) — the full browse
        // re-sorted 1.3M slots per badge and joined the watcher storms
        // into a CPU/memory runaway.
        next[entry.id] = await browseTotal(entry.view.scope);
      } catch {
        next[entry.id] = counts[entry.id] ?? 0; // engine busy: keep the last value
      }
    }
    counts = next;
  }

  // Watcher storms emit fs-changed every second on busy machines — the
  // debounced refresh rides at most one tally per 5s instead of per event.
  let fsTimer: ReturnType<typeof setTimeout> | undefined;
  function onFsChanged(): void {
    clearTimeout(fsTimer);
    fsTimer = setTimeout(() => void refreshCounts(), 5_000);
  }

  onMount(() => {
    void refreshCounts();
    const timer = setInterval(() => void refreshCounts(), 30_000);
    const unsubNav = nav.subscribe(() => (snap = nav.snapshot));
    const unsubFs = listen("fs-changed", onFsChanged);
    const unsubScan = listen("scan-finished", () => void refreshCounts());
    return () => {
      clearInterval(timer);
      clearTimeout(fsTimer);
      unsubNav();
      void unsubFs.then((f) => f());
      void unsubScan.then((f) => f());
    };
  });

  function active(view: NavView): boolean {
    const c = snap.current;
    if (c.kind !== "library") return false;
    if (view.kind !== "library") return false;
    return kindOf(c.scope) === kindOf(view.scope);
  }
  function toolActive(tool: string): boolean {
    return snap.current.kind === "tool" && snap.current.tool === tool;
  }
</script>

<nav class="rail glass" class:collapsed aria-label={$t("shell.railA11y")}>
  <div class="wordmark">
    <div class="mark" aria-hidden="true">S</div>
    {#if !collapsed}<span class="name">Synso</span>{/if}
  </div>

  {#if !collapsed}
    <div class="sect">{$t("shell.library")}</div>
  {/if}
  {#each library as entry (entry.id)}
    <button
      class="item"
      class:on={active(entry.view)}
      class:icon-only={collapsed}
      title={$t(entry.label)}
      onclick={() => nav.open(entry.view)}
    >
      <span class="ic" aria-hidden="true">
        {#if entry.icon === "grid"}<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/></svg>
        {:else if entry.icon === "image"}<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5.5" width="17" height="13" rx="2"/><circle cx="9" cy="10.5" r="1.6"/><path d="M3.5 16l5-4 4 3 3-2.5 5 4"/></svg>
        {:else if entry.icon === "video"}<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5.5" width="17" height="13" rx="2"/><path d="M10.5 9.5l5 2.5-5 2.5v-5z"/></svg>
        {:else if entry.icon === "audio"}<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/></svg>
        {:else}<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M7 3.5h7l4 4v13H7v-17z"/><path d="M14 3.5v4h4M10 12h5M10 15.5h5"/></svg>
        {/if}
      </span>
      {#if !collapsed}
        <span class="lbl">{$t(entry.label)}</span>
        {#if entry.def}<span class="def">{$t("shell.defaultBadge")}</span>{/if}
        {#if counts[entry.id] !== undefined}
          <span class="ct num">{counts[entry.id].toLocaleString()}</span>
        {/if}
      {/if}
    </button>
  {/each}

  {#if !collapsed}<div class="sect">{$t("shell.tools")}</div>{/if}
  <button
    class="item disabled"
    class:icon-only={collapsed}
    disabled
    title={$t("shell.searchSoon")}
  >
    <span class="ic" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="11" cy="11" r="6"/><path d="M20 20l-3.6-3.6"/></svg></span>
    {#if !collapsed}<span class="lbl">{$t("shell.search")}</span>{/if}
  </button>
  <button
    class="item"
    class:on={toolActive("dedup")}
    class:icon-only={collapsed}
    title={$t("shell.dedup")}
    onclick={() => nav.open({ kind: "tool", tool: "dedup" })}
  >
    <span class="ic" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h9l3 3v13H8V4z"/><path d="M4 8v12h4M11 12h5M11 15.5h5"/></svg></span>
    {#if !collapsed}<span class="lbl">{$t("shell.dedup")}</span>{/if}
  </button>
  <button
    class="item"
    class:on={toolActive("flame")}
    class:icon-only={collapsed}
    title={$t("shell.flame")}
    onclick={() => nav.open({ kind: "tool", tool: "flame" })}
  >
    <span class="ic" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.5"/><circle cx="12" cy="12" r="7.5"/><circle cx="12" cy="12" r="11"/><path d="M12 1v22M1 12h22"/></svg></span>
    {#if !collapsed}<span class="lbl">{$t("shell.flame")}</span>{/if}
  </button>

  <div class="bottom">
    <button
      class="item"
      class:on={snap.current.kind === "settings"}
      class:icon-only={collapsed}
      title={$t("shell.settings")}
      onclick={() => nav.open({ kind: "settings" })}
    >
      <span class="ic" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1"/></svg></span>
      {#if !collapsed}<span class="lbl">{$t("shell.settings")}</span>{/if}
    </button>
    <button
      class="item collapse"
      class:icon-only={collapsed}
      title={collapsed ? $t("shell.expandRail") : $t("shell.collapseRail")}
      aria-expanded={!collapsed}
      onclick={() => (collapsed = !collapsed)}
    >
      <span class="ic" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M15 5l-7 7 7 7"/></svg></span>
      {#if !collapsed}<span class="lbl">{$t("shell.collapseRail")}</span>{/if}
    </button>
  </div>
</nav>

<style>
  .rail {
    width: 190px;
    flex-shrink: 0;
    border-radius: var(--radius-m);
    display: flex;
    flex-direction: column;
    padding: 10px 8px;
    gap: 1px;
    overflow: hidden auto;
    transition: width 0.15s ease;
  }
  .rail.collapsed {
    width: 44px;
  }
  .wordmark {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 2px 6px 12px;
  }
  .mark {
    width: 27px;
    height: 27px;
    border-radius: var(--radius-s);
    background: linear-gradient(150deg, #2e8a76, #1f6455);
    color: #eef8f4;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 800;
    font-size: 14px;
    font-family: Georgia, serif;
    flex-shrink: 0;
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.35),
      0 3px 8px rgba(31, 100, 85, 0.35);
  }
  .name {
    font-size: 14.5px;
    font-weight: 700;
    letter-spacing: 0.2px;
  }
  .sect {
    padding: 11px 9px 4px;
    font-size: 10.5px;
    color: var(--text-3);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 9px;
    border: none;
    border-radius: var(--radius-s);
    background: none;
    color: var(--text-2);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
    min-width: 0;
    text-align: left;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.45);
  }
  .item.on {
    background: rgba(255, 255, 255, 0.8);
    color: var(--accent-strong);
    font-weight: 600;
    box-shadow:
      0 3px 10px rgba(28, 40, 56, 0.09),
      inset 0 1px 0 rgba(255, 255, 255, 0.9);
  }
  .item.disabled {
    opacity: 0.45;
    cursor: default;
  }
  .item.icon-only {
    justify-content: center;
    padding: 6px 0;
  }
  .ic {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    display: inline-flex;
  }
  .ic svg {
    width: 100%;
    height: 100%;
  }
  .lbl {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .def {
    font-size: 9px;
    color: var(--text-3);
    background: rgba(255, 255, 255, 0.55);
    border-radius: 5px;
    padding: 0 4px;
    flex-shrink: 0;
  }
  .ct {
    font-size: 10px;
    color: var(--text-3);
    flex-shrink: 0;
  }
  .bottom {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding-top: 8px;
  }
  .collapse .ic {
    transition: transform 0.15s ease;
  }
  .rail.collapsed .collapse .ic {
    transform: rotate(180deg);
  }
  @media (prefers-reduced-motion: reduce) {
    .rail,
    .collapse .ic {
      transition: none;
    }
  }
</style>
