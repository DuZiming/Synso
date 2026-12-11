<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../i18n";
  import { quickShow } from "../lib/tauri";
  import type { Nav, NavSnapshot, NavView } from "../lib/nav";
  import type { NavTabPayload } from "../lib/types";
  import TitleBar from "./TitleBar.svelte";
  import LeftRail from "./LeftRail.svelte";
  import DedupView from "../dedup/DedupView.svelte";
  import FlameView from "../flame/FlameView.svelte";
  import SettingsView from "../settings/SettingsView.svelte";
  import StatusBar from "./StatusBar.svelte";
  import Canvas from "./Canvas.svelte";
  import DetailPanel from "./DetailPanel.svelte";
  import type { BrowseItem } from "../lib/types";

  // App shell (v1 UI plan 1 · Task 5, spec §5): the three-column frame —
  // TitleBar on top, LeftRail / canvas / detail floating on the light
  // field, StatusBar at the bottom (a placeholder until Task 6). The
  // canvas hosts the tool pages (DedupView/FlameView/SettingsView — the
  // old Dashboard's tabs) and, for library views, the browse canvas that
  // Tasks 7/8 fill in. The tray's `nav-tab` events land here now.

  let { nav }: { nav: Nav } = $props();

  // The initial snapshot is deliberately captured once — `nav` is a
  // plain observable, not runes state, and the subscription below keeps
  // this fresh.
  // svelte-ignore state_referenced_locally
  let snap = $state<NavSnapshot>(nav.snapshot);
  let activeItem = $state<BrowseItem | null>(null);
  // ?p=rail,status,detail,canvas 子集白名单(调试;缺省全开)
  const parts = new Set((new URLSearchParams(location.search).get("p") ?? "rail,status,detail,canvas").split(","));

  onMount(() => {
    const un = nav.subscribe(() => (snap = nav.snapshot));
    const unNavTab = listen<NavTabPayload>("nav-tab", ({ payload }) => {
      if (payload.tab === "dedup") {
        nav.open({ kind: "tool", tool: "dedup" });
      } else if (payload.tab === "flame") {
        nav.open({ kind: "tool", tool: "flame" });
      } else if (payload.tab === "settings") {
        nav.open({ kind: "settings" });
      }
    });
    return () => {
      un();
      void unNavTab.then((f) => f());
    };
  });

  function titleFor(v: NavView): string {
    switch (v.kind) {
      case "settings":
        return $t("shell.settings");
      case "tool":
        return $t(v.tool === "dedup" ? "shell.dedup" : v.tool === "flame" ? "shell.flame" : "shell.search");
      case "library":
        if (v.scope.kind === "all") return $t("shell.all");
        const labels = { image: "shell.images", video: "shell.videos", audio: "shell.audio", doc: "shell.docs", other: "shell.all" } as const;
        return $t(labels[v.scope.value.t]);
    }
  }
</script>

<div class="shell light-field">
  <TitleBar title={titleFor(snap.current)}>
    {#snippet trailing()}
      <button
        class="quick"
        title={$t("shell.quick")}
        onclick={() => void quickShow()}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="11" cy="11" r="6"/><path d="M20 20l-3.6-3.6"/></svg>
      </button>
    {/snippet}
  </TitleBar>

  <div class="body">
    {#if parts.has("rail")}
      <LeftRail {nav} />
    {/if}

    <main class="canvas">
      {#if snap.current.kind === "tool" && snap.current.tool === "dedup"}
        <DedupView />
      {:else if snap.current.kind === "tool" && snap.current.tool === "flame"}
        <FlameView />
      {:else if snap.current.kind === "settings"}
        <SettingsView />
      {:else if parts.has("canvas")}
        <Canvas {nav} title={titleFor(snap.current)} onselect={(it) => (activeItem = it)} />
      {:else}
        <div class="soon">canvas off</div>
      {/if}
    </main>

    {#if parts.has("detail")}
      <DetailPanel file={activeItem} />
    {/if}
  </div>

  {#if parts.has("status")}
    <StatusBar />
  {/if}
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
    overflow: hidden;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 10px;
    padding: 0 10px 10px;
  }
  .canvas {
    flex: 1;
    min-width: 0;
    border-radius: var(--radius-m);
    overflow: hidden auto;
    padding: 10px 12px;
    /* Design-spec alignment: the canvas is a TRANSPARENT area floating on
     * the light field — NOT a glass panel (spec §5). A backdrop-filter
     * here meant the 700×560 blur texture recomputed every scroll frame,
     * a major GPU cost. Glass belongs to the small floating panels. */
    background: transparent;
  }
  .quick {
    width: 28px;
    height: 26px;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--text-2);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .quick:hover {
    background: rgba(43, 50, 60, 0.08);
    color: var(--text);
  }
  .quick svg {
    width: 15px;
    height: 15px;
  }
</style>
