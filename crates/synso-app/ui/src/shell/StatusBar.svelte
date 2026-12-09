<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../i18n";
  import { humanBytes } from "../lib/format";
  import { formatStats } from "../lib/statsFormat";
  import { pollDue } from "../lib/pollGate";
  import { libraryStats, listVolumes } from "../lib/tauri";
  import type { LibraryStats, VolumeInfo } from "../lib/types";

  // Bottom status bar (v1 UI plan 1 · Task 6, spec §9): the background
  // work's only surface — index/hash/bytes/last-update, live during
  // scans. Polls every 10s and refreshes on engine events. Clicking
  // opens the detail popover: per-volume capacities + library totals +
  // queue state; pause/resume is a DISABLED placeholder (the engine has
  // no such control — the spec's 占位原则).

  let stats = $state<LibraryStats | null>(null);
  let scanning = $state(false);
  let done = $state(0);
  let open = $state(false);
  let volumes = $state<VolumeInfo[]>([]);

  const labels = $derived({
    indexed: $t("status.indexed"),
    hash: $t("status.hash"),
    skipped: $t("status.skipped"),
    pending: $t("status.pending"),
    bytes: $t("status.bytes"),
    lastUpdate: $t("status.lastUpdate"),
  });
  const segments = $derived(stats ? formatStats(stats, labels) : []);

  async function refresh(): Promise<void> {
    try {
      stats = await libraryStats();
    } catch {
      // engine busy (a scan holds the store lock): keep the last stats
    }
  }

  async function refreshVolumes(): Promise<void> {
    try {
      volumes = await listVolumes();
    } catch {
      volumes = [];
    }
  }

  let lastPoll = 0;

  onMount(() => {
    void refresh();
    lastPoll = Date.now();
    // Poll gate (final review #1): a running scan holds the store mutex
    // for its whole walk — polling library_stats then parks async-runtime
    // workers one by one until every command stalls. Event refreshes
    // (scan-finished) still fire and carry the fresh numbers.
    const timer = setInterval(() => {
      if (pollDue(scanning, lastPoll, Date.now())) {
        lastPoll = Date.now();
        void refresh();
      }
    }, 2_000);
    const unsubs = [
      listen<{ done: number }>("scan-progress", ({ payload }) => {
        scanning = true;
        done = payload.done;
      }),
      listen("scan-finished", () => {
        scanning = false;
        done = 0;
        void refresh();
      }),
      listen("scan-failed", () => {
        scanning = false;
        done = 0;
        void refresh();
      }),
      listen("fs-changed", () => void refresh()),
      listen("dedup-finished", () => void refresh()),
    ];
    return () => {
      clearInterval(timer);
      for (const u of unsubs) void u.then((f) => f());
    };
  });

  function toggle(): void {
    open = !open;
    if (open) void refreshVolumes();
  }
</script>

<footer class="statusbar glass">
  <button
    class="row"
    aria-expanded={open}
    onclick={toggle}
    title={$t("status.detail")}
  >
    {#if stats === null}
      <span>{$t("status.loading")}</span>
    {:else}
      <span class="num" class:dim={scanning}
        >{scanning
          ? `${$t("status.indexing")} ${done.toLocaleString()} / ${stats.files.toLocaleString()} …`
          : segments[0]}</span
      >
      <span class="num">{segments[1]}</span>
      <span class="num">{segments[2]}</span>
      <span class="num" style="margin-left:auto">{segments[3]}</span>
    {/if}
  </button>

  {#if open}
    <div class="pop glass" role="dialog" aria-label={$t("status.detail")}>
      <h3>{$t("status.detail")}</h3>
      {#if stats}
        <div class="grid">
          <span>{$t("status.files")}</span><span class="num">{stats.files.toLocaleString()}</span>
          <span>{$t("status.dirs")}</span><span class="num">{stats.dirs.toLocaleString()}</span>
          <span>{$t("status.bytes")}</span><span class="num">{humanBytes(stats.totalBytes)}</span>
          <span>{$t("status.hashedFull")}</span><span class="num">{stats.hashedFull.toLocaleString()}</span>
          <span>{$t("status.hashedFirst")}</span><span class="num">{stats.hashedFirst.toLocaleString()}</span>
          <span>{$t("status.skipped")}</span><span class="num">{stats.hashSkipped.toLocaleString()}</span>
        </div>
      {/if}
      <h4>{$t("status.volumes")}</h4>
      <ul>
        {#each volumes as v (v.path)}
          <li>
            <span class="vol">{v.label || v.path}</span>
            <span class="num"
              >{humanBytes(v.total_bytes - v.available_bytes)} / {humanBytes(
                v.total_bytes,
              )}</span
            >
          </li>
        {/each}
        <li>
          <span class="vol">JS 堆</span>
          <span class="num"
            >{(performance as unknown as { memory?: { usedJSHeapSize: number; totalJSHeapSize: number } })
              .memory
              ? Math.round(
                  (performance as unknown as { memory: { usedJSHeapSize: number } }).memory
                    .usedJSHeapSize / 1048576,
                ) +
                " MB / " +
                Math.round(
                  (performance as unknown as { memory: { totalJSHeapSize: number } }).memory
                    .totalJSHeapSize / 1048576,
                ) +
                " MB"
              : "—"}</span
          >
        </li>
      </ul>
      <div class="queue">
        <button disabled title={$t("status.pauseSoon")}>{$t("status.pause")}</button>
        <button disabled title={$t("status.pauseSoon")}>{$t("status.resume")}</button>
      </div>
    </div>
  {/if}
</footer>

<style>
  .statusbar {
    position: relative;
    flex-shrink: 0;
    height: 30px;
    margin: 0 10px 10px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    font-size: 10.5px;
    color: var(--text-3);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 15px;
    width: 100%;
    height: 100%;
    padding: 0 14px;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .dim {
    color: var(--accent-strong);
    font-weight: 600;
  }
  .pop {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(100% + 8px);
    border-radius: var(--radius-m);
    padding: 12px 14px;
    color: var(--text);
    font-size: 11.5px;
    cursor: default;
  }
  .pop h3 {
    margin: 0 0 8px;
    font-size: 12.5px;
  }
  .pop h4 {
    margin: 12px 0 4px;
    font-size: 11px;
    color: var(--text-3);
  }
  .grid {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 3px 14px;
    justify-items: start;
  }
  .grid span:nth-child(odd) {
    color: var(--text-3);
  }
  .grid span:nth-child(even) {
    justify-self: end;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 2px 0;
  }
  .vol {
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .queue {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .queue button {
    font: inherit;
    font-size: 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius-s);
    background: rgba(255, 255, 255, 0.6);
    color: var(--text-3);
    padding: 4px 12px;
  }
</style>
