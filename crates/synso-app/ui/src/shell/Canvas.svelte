<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "../i18n";
  import { browse, openPath, search } from "../lib/tauri";
  import type {
    BrowseItem,
    BrowseScope,
    BrowseSortKey,
    Hit,
  } from "../lib/types";
  import type { Nav, NavView } from "../lib/nav";
  import { createBrowseStore } from "../lib/browseStore";
  import {
    type ColId,
    loadColumns,
    saveColumns,
  } from "../lib/columns";
  import Toolbar from "./Toolbar.svelte";
  import ListView from "./ListView.svelte";

  // Canvas (v1 UI plan 1 · Task 8, spec §5): toolbar + virtual list over
  // the paged browse store. Two modes share the pipeline — library
  // scopes (browse, sortable) and search results (typing in the box,
  // relevance order, headers inert). Selection feeds the detail panel
  // (Task 9 reads `activeId` via props); double-click opens the file.

  interface Props {
    nav: Nav;
    title: string;
    onselect?: (item: BrowseItem | null) => void;
  }

  let { nav, title, onselect }: Props = $props();

  // svelte-ignore state_referenced_locally
  let snap = $state(nav.snapshot);
  let mode = $state<"browse" | "search">("browse");
  let query = $state("");
  let sort = $state<{ key: BrowseSortKey; desc: boolean }>({
    key: "path",
    desc: false,
  });
  let rowH = $state(loadRowH());
  let cols = $state<ColId[]>(loadColumns());
  let activeId = $state<number | null>(null);
  let snapStore = $state(createBrowseStore(() => Promise.resolve({ items: [], total: 0 })));
  let colsOpen = $state(false);

  const scopeOf = (v: NavView): BrowseScope =>
    v.kind === "library"
      ? v.scope
      : { kind: "all" };
  const filterOf = (v: NavView): "all" | "image" | "video" | "audio" | "doc" => {
    const s = scopeOf(v);
    if (s.kind === "all" || s.value.t === "other") return "all";
    return s.value.t;
  };

  function loadRowH(): number {
    const raw = Number(localStorage.getItem("synso.rowH.v1"));
    return Number.isFinite(raw) && raw >= 22 && raw <= 56 ? raw : 30;
  }

  // browse fetcher closes over the CURRENT scope+sort; rebuilt on change.
  function makeBrowseFetcher(scope: BrowseScope, s: { key: BrowseSortKey; desc: boolean }) {
    return (offset: number, limit: number) => browse(scope, s, offset, limit);
  }
  function makeSearchFetcher(q: string) {
    return async (offset: number, limit: number) => {
      const r = await search(q, offset, limit);
      const items: BrowseItem[] = r.hits
        .filter((h: Hit) => !h.is_dir)
        .map((h: Hit) => ({
          id: h.id,
          path: h.path,
          name: h.name,
          size: h.size,
          mtime: h.mtime,
          ext: h.ext || null,
        }));
      return { items, total: r.total };
    };
  }

  let unsubStore: (() => void) | undefined;

  let autoSelected = false;

  function rebuild(): void {
    // Drop the previous store's subscription FIRST (final review #3):
    // its in-flight page could otherwise resolve after this rebuild and
    // re-point snapStore at the stale store.
    unsubStore?.();
    autoSelected = false;
    const store = createBrowseStore(
      mode === "search"
        ? makeSearchFetcher(query)
        : makeBrowseFetcher(scopeOf(snap.current), sort),
    );
    snapStore = store;
    unsubStore = store.subscribe(() => {
      snapStore = store; // snapshot identity churn triggers the deriveds
      // spec §5:默认选中第一个 — visual highlight ONLY (set activeId
      // directly). Calling onSelect would fire a fileDetail invoke (one
      // more IPC message per scope switch); the detail panel updates
      // on the user's first explicit click instead.
      if (!autoSelected && store.snapshot.items.length > 0) {
        autoSelected = true;
        untrack(() => {
          activeId = store.snapshot.items[0].id;
        });
      }
    });
    store.ensure(0, 40);
  }

  // Library view/scope or sort changed → back to browse mode page 0.
  // `onselect` is a parent inline closure (new identity per parent
  // render) — UNTRACKED so this effect depends only on view/sort; the
  // tracked version re-ran rebuild() on every parent re-render.
  $effect(() => {
    void snap.current; // track
    void sort.key; // track
    void sort.desc; // track
    mode = "browse";
    activeId = null;
    untrack(() => onselect?.(null));
    rebuild();
  });

  // Debounced search entry/exit.
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onQuery(q: string): void {
    query = q;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      const next: "browse" | "search" = q.trim() ? "search" : "browse";
      if (next === mode && next === "browse") return;
      mode = next;
      activeId = null;
      onselect?.(null);
      rebuild();
    }, 200);
  }

  function onSelect(id: number): void {
    activeId = id;
    const it = snapStore.snapshot.items.find((i) => i.id === id) ?? null;
    onselect?.(it);
  }
  function onActivate(id: number): void {
    void openPath(id);
  }

  function toggleCol(c: ColId): void {
    // The name column always stays — a row without a name is useless.
    if (c === "name") return;
    cols = cols.includes(c) ? cols.filter((x) => x !== c) : [...cols, c];
    saveColumns(cols);
  }
  function moveCol(c: ColId, delta: number): void {
    const idx = cols.indexOf(c);
    const to = idx + delta;
    if (idx < 1 || to < 1 || to >= cols.length) return; // name stays first
    const next = [...cols];
    const [x] = next.splice(idx, 1);
    next.splice(to, 0, x);
    cols = next;
    saveColumns(cols);
  }
  const colLabels: Record<ColId, string> = {
    name: $t("list.colName"),
    ext: $t("list.colExt"),
    size: $t("list.colSize"),
    res: $t("list.colRes"),
    tags: $t("list.colTags"),
    dirs: $t("list.colDirs"),
    mtime: $t("list.colMtime"),
  };

  onMount(() => {
    const unNav = nav.subscribe(() => (snap = nav.snapshot));
    function onKey(e: KeyboardEvent): void {
      if (e.ctrlKey && (e.key === "f" || e.key === "F")) {
        e.preventDefault();
        document.getElementById("canvas-search")?.focus();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => {
      unNav();
      unsubStore?.();
      window.removeEventListener("keydown", onKey);
      clearTimeout(searchTimer);
    };
  });
</script>

<div class="canvas">
  <Toolbar
    {nav}
    {title}
    {rowH}
    filter={filterOf(snap.current)}
    {query}
    sortable={mode === "browse"}
    onrowh={(px) => {
      rowH = px;
      localStorage.setItem("synso.rowH.v1", String(px));
    }}
    onfilter={(f) =>
      nav.open({
        kind: "library",
        scope: f === "all" ? { kind: "all" } : { kind: "byType", value: { t: f } },
      })}
    onquery={onQuery}
  >
    {#snippet searchInput({ focus })}
      <input
        id="canvas-search"
        class="search"
        type="search"
        placeholder={$t("canvas.searchPlaceholder")}
        value={query}
        oninput={(e) => onQuery(e.currentTarget.value)}
        onkeydown={(e) => e.key === "Escape" && focus()}
        aria-label={$t("canvas.searchPlaceholder")}
      />
    {/snippet}
    {#snippet trailing()}
      <div class="cols">
        <button
          class="cols-btn"
          aria-expanded={colsOpen}
          onclick={() => (colsOpen = !colsOpen)}
          title={$t("canvas.cols")}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M4 6h16M4 12h10M4 18h13"/></svg>
        </button>
        {#if colsOpen}
          <div class="pop glass">
            {#each cols as c, i (c)}
              <div class="pop-row">
                <label>
                  <input
                    type="checkbox"
                    checked={cols.includes(c)}
                    disabled={c === "name"}
                    onchange={() => toggleCol(c)}
                  />
                  {colLabels[c]}
                </label>
                <span class="mv">
                  <button disabled={i <= 1} onclick={() => moveCol(c, -1)} aria-label={$t("canvas.colUp")}>↑</button>
                  <button disabled={i === 0 || i >= cols.length - 1} onclick={() => moveCol(c, 1)} aria-label={$t("canvas.colDown")}>↓</button>
                </span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/snippet}
  </Toolbar>

  {#if snapStore.snapshot.state === "loading" && snapStore.snapshot.items.length === 0}
    <div class="loading glass" role="status">
      <div class="spinner" aria-hidden="true"></div>
      <span>{$t("canvas.loading")}</span>
    </div>
  {/if}

  <ListView
    items={snapStore.snapshot.items}
    offset={snapStore.snapshot.offset}
    total={snapStore.snapshot.total}
    {rowH}
    {cols}
    {activeId}
    {sort}
    sortable={mode === "browse"}
    onsort={(key) => {
      sort = sort.key === key ? { key, desc: !sort.desc } : { key, desc: false };
    }}
    onselect={onSelect}
    onactivate={onActivate}
    onvisible={(s, e) => snapStore.ensure(s, e)}
  />
</div>

<style>
  .loading {
    position: absolute;
    inset: 50% auto auto 50%;
    transform: translate(-50%, -50%);
    z-index: 10;
    border-radius: var(--radius-m);
    padding: 16px 24px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .spinner {
    width: 16px;
    height: 16px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }
  @media (prefers-reduced-motion: reduce) {
    .spinner { animation-duration: 2s; }
  }
  .canvas {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .search {
    flex: 1;
    min-width: 90px;
    max-width: 220px;
    height: 27px;
    font: inherit;
    font-size: 12px;
    background: rgba(255, 255, 255, 0.66);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 0 11px;
    color: var(--text);
  }
  .search::placeholder {
    color: var(--text-3);
  }
  .cols {
    position: relative;
  }
  .cols-btn {
    width: 27px;
    height: 27px;
    border: 1px solid var(--border);
    border-radius: var(--radius-s);
    background: rgba(255, 255, 255, 0.6);
    color: var(--text-2);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .cols-btn svg {
    width: 14px;
    height: 14px;
  }
  .pop {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 20;
    border-radius: var(--radius-m);
    padding: 10px;
    min-width: 200px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
  }
  .pop-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 2px 4px;
  }
  .pop label {
    display: flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
  }
  .pop input {
    accent-color: var(--accent);
  }
  .mv {
    display: flex;
    gap: 2px;
  }
  .mv button {
    width: 20px;
    height: 20px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.6);
    color: var(--text-2);
    cursor: pointer;
    font-size: 10px;
    line-height: 1;
  }
  .mv button:disabled {
    opacity: 0.35;
    cursor: default;
  }
</style>
