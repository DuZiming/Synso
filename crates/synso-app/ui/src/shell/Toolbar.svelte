<script lang="ts">
  import { onMount } from "svelte";
  import type { Snippet } from "svelte";
  import { t } from "../i18n";
  import type { Nav } from "../lib/nav";

  // Canvas toolbar (v1 UI plan 1 · Task 8, spec §5): back/forward,
  // view title, the zoom slider (row height in list mode), the format
  // funnel, and the search box (typing switches the canvas to search
  // mode; Ctrl+F focuses it from anywhere). The trailing slot hosts the
  // column-configuration popover trigger.

  interface Props {
    nav: Nav;
    title: string;
    rowH: number;
    filter: "all" | "image" | "video" | "audio" | "doc";
    query: string;
    sortable: boolean;
    onrowh: (px: number) => void;
    onfilter: (f: "all" | "image" | "video" | "audio" | "doc") => void;
    onquery: (q: string) => void;
    searchInput: Snippet<[{ focus: () => void }]>;
    trailing?: Snippet;
  }

  let {
    nav,
    title,
    rowH,
    filter,
    query,
    sortable,
    onrowh,
    onfilter,
    onquery,
    searchInput,
    trailing,
  }: Props = $props();

  // Initial snapshot captured once on purpose (plain observable);
  // the subscription keeps it fresh.
  // svelte-ignore state_referenced_locally
  let snap = $state(nav.snapshot);

  onMount(() => nav.subscribe(() => (snap = nav.snapshot)));

  const filterOptions = [
    { id: "all", label: "shell.all" },
    { id: "image", label: "shell.images" },
    { id: "video", label: "shell.videos" },
    { id: "audio", label: "shell.audio" },
    { id: "doc", label: "shell.docs" },
  ] as const;
</script>

<div class="bar glass">
  <button
    class="btn"
    disabled={!snap.canBack}
    title={$t("toolbar.back")}
    aria-label={$t("toolbar.back")}
    onclick={() => nav.back()}
  >
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M15 5l-7 7 7 7"/></svg>
  </button>
  <button
    class="btn"
    disabled={!snap.canForward}
    title={$t("toolbar.forward")}
    aria-label={$t("toolbar.forward")}
    onclick={() => nav.forward()}
  >
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 5l7 7-7 7"/></svg>
  </button>

  <span class="title" title={title}>{title}</span>

  <label class="zoom">
    <input
      type="range"
      min="22"
      max="56"
      step="2"
      value={rowH}
      oninput={(e) => onrowh(Number(e.currentTarget.value))}
      aria-label={$t("toolbar.zoom")}
      disabled={!sortable}
      title={$t("toolbar.zoom")}
    />
  </label>

  <div class="funnel">
    <select
      aria-label={$t("toolbar.filter")}
      value={filter}
      onchange={(e) => onfilter(e.currentTarget.value as Props["filter"])}
    >
      {#each filterOptions as o (o.id)}
        <option value={o.id}>{$t(o.label)}</option>
      {/each}
    </select>
  </div>

  {@render searchInput({ focus: () => document.getElementById("canvas-search")?.focus() })}

  {#if trailing}
    {@render trailing()}
  {/if}
</div>

<style>
  .bar {
    flex-shrink: 0;
    border-radius: var(--radius-m);
    height: 44px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
  }
  .btn {
    width: 27px;
    height: 27px;
    border-radius: var(--radius-s);
    border: 1px solid var(--border);
    background: rgba(255, 255, 255, 0.6);
    color: var(--text-2);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .btn:disabled {
    color: #c3cbd2;
    cursor: default;
    box-shadow: none;
  }
  .btn:not(:disabled):hover {
    background: #fff;
    color: var(--text);
  }
  .btn svg {
    width: 14px;
    height: 14px;
  }
  .title {
    font-weight: 700;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .zoom input {
    width: 120px;
    accent-color: var(--accent);
  }
  .funnel select {
    font: inherit;
    font-size: 11.5px;
    color: var(--text-2);
    background: rgba(255, 255, 255, 0.6);
    border: 1px solid var(--border);
    border-radius: var(--radius-s);
    padding: 4px 6px;
  }
</style>
