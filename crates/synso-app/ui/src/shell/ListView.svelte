<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "../i18n";
  import { humanBytes, formatTime } from "../lib/format";
  import { virtualRange } from "../lib/virtualList";
  import type { ColId } from "../lib/columns";
  import type { BrowseItem, BrowseSortKey } from "../lib/types";

  // Virtualized list (v1 UI plan 1 · Task 7): renders only the visible
  // window (see virtualList.ts) of a `total`-long enumeration. The rows
  // themselves come page-buffered from the parent — `items` starts at
  // absolute index `offset`, and `onvisible(start, end)` tells the parent
  // which absolute range must be resident. Styles are all tokens; row
  // height is a prop (the toolbar's zoom slider drives it in list mode).

  interface Props {
    items: BrowseItem[];
    /** Absolute index of items[0] in the full enumeration. */
    offset: number;
    /** True full length (scrollbar sizing) — may vastly exceed items. */
    total: number;
    rowH: number;
    cols: ColId[];
    activeId: number | null;
    sort: { key: BrowseSortKey; desc: boolean };
    /** Allow sorting (search-result mode disables the headers). */
    sortable?: boolean;
    onsort?: (key: BrowseSortKey) => void;
    onselect?: (id: number) => void;
    onactivate?: (id: number) => void;
    onvisible?: (start: number, end: number) => void;
  }

  let {
    items,
    offset = 0,
    total,
    rowH,
    cols,
    activeId,
    sort,
    sortable = true,
    onsort,
    onselect,
    onactivate,
    onvisible,
  }: Props = $props();

  let scrollEl: HTMLElement | undefined = $state();
  let scrollTop = $state(0);
  let viewportH = $state(0);

  const range = $derived(virtualRange(total, rowH, scrollTop, viewportH));

  // Recompute on inputs; the derived triggers Svelte automatically.
  // `onvisible` runs UNTRACKED: it is an inline closure whose identity
  // changes on every parent render — tracking it turned this effect into
  // an infinite render pump (parent re-render → new callback → effect →
  // ensure → commit → parent re-render …) that froze the renderer and
  // ballooned memory. Only `range` may drive the effect.
  $effect(() => {
    const r = range;
    untrack(() => onvisible?.(r.start, r.start + r.count));
  });

  onMount(() => {
    const el = scrollEl;
    if (!el) return;
    viewportH = el.clientHeight;
    const ro = new ResizeObserver(() => {
      // Two guards against the scrollbar oscillation loop: a reserved
      // gutter keeps clientHeight constant (below), and sub-8px churn
      // (hover outlines, 1px layout rounding) must not re-window.
      const h = el.clientHeight;
      if (Math.abs(h - viewportH) >= 8) viewportH = h;
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  function itemAt(abs: number): BrowseItem | undefined {
    const i = abs - offset;
    return i >= 0 && i < items.length ? items[i] : undefined;
  }
  function activeIndex(): number {
    if (activeId === null) return -1;
    return items.findIndex((it) => it.id === activeId);
  }
  function scrollIntoWindow(abs: number): void {
    const el = scrollEl;
    if (!el) return;
    const top = abs * rowH;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + rowH > el.scrollTop + el.clientHeight) {
      el.scrollTop = top + rowH - el.clientHeight;
    }
  }
  function moveActive(delta: number): void {
    const idx = activeIndex();
    const nextAbs = Math.max(
      0,
      Math.min(total - 1, (idx >= 0 ? idx + offset : 0) + delta),
    );
    const it = itemAt(nextAbs);
    if (it) {
      onselect?.(it.id);
      scrollIntoWindow(nextAbs);
    }
  }
  // Click handling is delegated to the container so rows themselves
  // carry no interactive handlers (keyboard lives on the container too).
  function delegate(kind: "click" | "dblclick"): (e: MouseEvent) => void {
    return (e: MouseEvent) => {
      const id = Number(
        (e.target as HTMLElement).closest(".row")?.getAttribute("data-id"),
      );
      if (!Number.isFinite(id) || id <= 0) return;
      if (kind === "click") onselect?.(id);
      else onactivate?.(id);
    };
  }
  function onKeydown(e: KeyboardEvent): void {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      moveActive(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveActive(-1);
    } else if (e.key === "Enter") {
      if (activeId !== null) onactivate?.(activeId);
    }
  }
  function cellText(it: BrowseItem, col: ColId): string {
    switch (col) {
      case "name":
        return it.name;
      case "path":
        return it.path;
      case "ext":
        return it.ext ?? "—";
      case "size":
        return humanBytes(it.size);
      case "mtime":
        return it.mtime > 0 ? formatTime(it.mtime) : "—";
    }
  }
  const SORTABLE: ReadonlySet<ColId> = new Set<ColId>([
    "name",
    "path",
    "size",
    "mtime",
  ]);

  function headerClick(col: ColId): void {
    if (SORTABLE.has(col)) onsort?.(col as BrowseSortKey);
  }

  const colLabels: Record<ColId, string> = {
    name: $t("list.colName"),
    path: $t("list.colPath"),
    ext: $t("list.colExt"),
    size: $t("list.colSize"),
    mtime: $t("list.colMtime"),
  };
</script>

<div
  class="list"
  bind:this={scrollEl}
  onscroll={() => (scrollTop = scrollEl?.scrollTop ?? 0)}
  onkeydown={onKeydown}
  onclick={delegate("click")}
  ondblclick={delegate("dblclick")}
  tabindex="0"
  role="listbox"
  aria-label={$t("list.aria")}
>
  {#if total === 0}
    <div class="empty glass">
      <p>{$t("list.empty")}</p>
    </div>
  {:else}
    <div style="height:{range.start * rowH}px" aria-hidden="true"></div>
    {#each { length: range.count } as _, i (range.start + i)}
      {@const abs = range.start + i}
      {@const it = itemAt(abs)}
      <div
        class="row"
        class:active={it?.id === activeId}
        style="height:{rowH}px"
        role="option"
        aria-selected={it?.id === activeId}
        tabindex="-1"
        data-id={it?.id}
      >
        {#if it}
          {#each cols as col (col)}
            <span class="cell c-{col}" class:num={col === "size"}>{cellText(it, col)}</span>
          {/each}
        {:else}
          <span class="cell ghost">…</span>
        {/if}
      </div>
    {/each}
    <div
      style="height:{Math.max(0, total - range.start - range.count) * rowH}px"
      aria-hidden="true"
    ></div>
  {/if}
</div>

{#if sortable}
  <div class="head">
    {#each cols as col (col)}
      {#if SORTABLE.has(col)}
        <button class="hcell c-{col}" class:on={sort.key === col} onclick={() => headerClick(col)}>
          {colLabels[col]}
          {#if sort.key === col}<span class="arrow">{sort.desc ? "▾" : "▴"}</span>{/if}
        </button>
      {:else}
        <span class="hcell c-{col}" aria-hidden="true">{colLabels[col]}</span>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .head {
    display: flex;
    gap: 10px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }
  .hcell {
    font: inherit;
    font-size: 10.5px;
    color: var(--text-3);
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .hcell:hover {
    color: var(--text);
  }
  .hcell.on {
    color: var(--accent-strong);
    font-weight: 600;
  }
  .arrow {
    font-size: 9px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* A reserved scrollbar gutter: without it the bar's appearance flips
     * clientHeight by ~15px, the visible-row count flips with it, and the
     * re-render toggles the bar again — an infinite reaction loop that
     * pegged the renderer and ballooned memory. */
    scrollbar-gutter: stable;
    outline: none;
  }
  .list:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    font-size: 12px;
    cursor: default;
    border-radius: 6px;
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.45);
  }
  .row.active {
    background: rgba(255, 255, 255, 0.85);
    box-shadow: 0 0 0 2px var(--accent);
  }
  .cell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .c-name {
    width: 22%;
    font-weight: 600;
    color: var(--text);
  }
  .c-path {
    flex: 1;
    color: var(--text-2);
    font-size: 11px;
  }
  .c-ext {
    width: 64px;
    color: var(--text-2);
  }
  .c-size {
    width: 72px;
    text-align: right;
    color: var(--text-2);
  }
  .c-mtime {
    width: 110px;
    text-align: right;
    color: var(--text-3);
    font-size: 11px;
  }
  .ghost {
    color: var(--text-3);
  }
  .empty {
    margin: 24px auto;
    max-width: 320px;
    border-radius: var(--radius-m);
    padding: 18px;
    text-align: center;
    color: var(--text-3);
    font-size: 12px;
  }
</style>
