// Typed wrappers around the Tauri IPC commands (see
// crates/synso-app/src/commands.rs).

import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import type {
  BrowsePage,
  BrowseScope,
  BrowseSort,
  LibraryStats,
  DedupPage,
  DedupState,
  EngineStats,
  FileDetail,
  ParsedQuery,
  QuickInfo,
  SearchResult,
  Settings,
  SizeNode,
  TierStats,
  VolumeInfo,
  VolumeOverlay,
} from "./types";

export function engineStats(): Promise<EngineStats> {
  return invoke("engine_stats");
}

export function startFullScan(): Promise<void> {
  return invoke("start_full_scan");
}

export function settingsGet(): Promise<Settings> {
  return invoke("settings_get");
}

export function settingsSet(settings: Settings): Promise<void> {
  return invoke("settings_set", { settings });
}

/** The dimension tiers' gauges (v1.2 memory dashboard). */
export function tierStats(): Promise<TierStats> {
  return invoke("tier_stats");
}

/** One file's detail through the tier ladder (the pilot dimension). */
export function fileDetail(id: number): Promise<FileDetail | null> {
  return invoke("file_detail", { id });
}

export function listVolumes(): Promise<VolumeInfo[]> {
  return invoke("list_volumes");
}

/** Native folder picker (main-thread modal on the Rust side); resolves
 * null when the user cancels. */
export function pickFolder(): Promise<string | null> {
  return invoke("pick_folder");
}

// ------------------ Task 15: quick search window -------------------------

/** Everything-style search: page `[offset, offset + limit)` of the ranked
 * matches. Modifiers are parsed engine-side; a cold index returns an empty
 * page (check `engineStats().warm` for the "warming up" hint). */
export function search(
  q: string,
  offset: number,
  limit: number,
): Promise<SearchResult> {
  return invoke("search", { q, offset, limit });
}

/** Sorted, paged library enumeration for the browser home: whole library
 * or one format bucket, any sort axis, deep-offset safe (the engine
 * caches the sorted vector per scope+sort; a cold index returns empty). */
export function browse(
  scope: BrowseScope,
  sort: BrowseSort,
  offset: number,
  limit: number,
): Promise<BrowsePage> {
  return invoke("browse", { scope, sort, offset, limit });
}

/** Matching-file count for a scope — the rail badges' fast path (no
 * sort behind it; safe to call on every refresh). */
export function browseTotal(scope: BrowseScope): Promise<number> {
  return invoke("browse_total", { scope });
}

/** All five rail badge counts in one invoke (the batched replacement
 * for five browseTotal calls — one IPC message, one lock). */
export function railCounts(): Promise<[number, number, number, number, number]> {
  return invoke("rail_counts");
}

/** The status-bar snapshot: library shape + hashing progress. Cheap
 * enough to poll (10s) and refresh on scan/dedup events. */
export function libraryStats(): Promise<LibraryStats> {
  return invoke("library_stats");
}

/** The engine's own parse of the query, for the quick window's chips. */
export function parsePreview(q: string): Promise<ParsedQuery> {
  return invoke("parse_preview", { q });
}

/** Opens the entry behind `id` with its system default app. */
export function openPath(id: number): Promise<void> {
  return invoke("open_path", { id });
}

/** Reveals the entry behind `id` in the OS file manager. */
export function revealPath(id: number): Promise<void> {
  return invoke("reveal_path", { id });
}

/** Shows + focuses the quick window (the dashboard's fallback button). */
export function quickShow(): Promise<void> {
  return invoke("quick_show");
}

/** Hides the quick window (the frontend's Esc handler). */
export function quickHide(): Promise<void> {
  return invoke("quick_hide");
}

/** Global-shortcut registration info (the dashboard's fallback toast). */
export function quickInfo(): Promise<QuickInfo> {
  return invoke("quick_info");
}

/** Shows + focuses the quick window with the query pre-filled. The
 * window receives the text via the `quick-query` event the Rust side
 * emits after showing — the same show path the dashboard button uses. */
export function quickShowQuery(q: string): Promise<void> {
  return invoke("quick_show_query", { q });
}

// ------------------ Task 19: settings panel / tray / autostart -----------

/** Re-registers the global quick-search shortcut LIVE (the settings
 * view's Apply button). A conflict or bad spelling rolls back to the
 * previous combo and rejects with the backend's message; success
 * persists the new spelling. */
export function setShortcut(combo: string): Promise<void> {
  return invoke("set_shortcut", { combo });
}

/** Enables/disables the OS launch-at-startup registration live AND
 * persists `Settings.autostart`. */
export function autostartSet(enabled: boolean): Promise<void> {
  return invoke("autostart_set", { enabled });
}

// ------------------ Task 16: dedup dashboard -----------------------------

/** Starts a dedup run (a no-op while one is already going). The real
 * "boost" is calling this NOW instead of waiting for the engine's 30s
 * post-scan auto-start; persisted hashes speed up later runs. */
export function dedupStart(): Promise<void> {
  return invoke("dedup_start");
}

/** Snapshot of the dedup state machine (phase + progress + group count
 * plus the run-completion aggregates `alive_groups`/`wasted_bytes`). */
export function dedupState(): Promise<DedupState> {
  return invoke("dedup_state");
}

/** One page `[offset, offset + limit)` of the last run's dupe groups,
 * size-descending — returned as a [`DedupPage`]: the page's `groups`
 * plus `total_alive`, the count of groups that still materialize (>= 2
 * live members) across ALL pages, scanned against the CURRENT hot index.
 * Deleted files drop out; groups below 2 members dissolve; a cancelled
 * run keeps serving the previous run's groups. */
export function dedupGroups(
  offset: number,
  limit: number,
): Promise<DedupPage> {
  return invoke("dedup_groups", { offset, limit });
}

/** Asks the running dedup run to stop at its next checkpoint (the
 * dashboard's stop button; idempotent, a no-op while idle). The run
 * keeps every hash it already computed, reports `cancelled` as its
 * FINAL `dedup-progress` phase, broadcasts NO `dedup-finished`, and the
 * last completed run's groups stay on duty. */
export function dedupCancel(): Promise<void> {
  return invoke("dedup_cancel");
}

/** Moves the entries behind `ids` to the recycle bin (never a permanent
 * delete); resolves with how many paths actually landed. */
export function deleteToTrash(ids: number[]): Promise<number> {
  return invoke("delete_to_trash", { ids });
}

// ------------------ Task 17: flame chart ---------------------------------

/** Directory-size tree behind `root` (an index path in the Hit::path
 * spelling; "" is the virtual root over the scan roots). Resolves `null`
 * for an unknown root — including the synthetic "(other)" nodes, which
 * name no real directory — and rejects with the engine error string if
 * the IPC fails (e.g. a poisoned index). Async server-side (the full
 * index aggregation must not run on the main thread). The flame view
 * calls this with (path, 2, 40) and drills by re-rooting at a clicked
 * node's path. */
export function sizeTree(
  root: string,
  depth: number,
  maxChildren: number,
  includeFiles: boolean,
): Promise<SizeNode | null> {
  return invoke("size_tree", {
    root,
    depth,
    maxChildren,
    includeFiles,
  });
}

/** Physical-capacity overlay for a pane root naming exactly one volume
 * (null at every other level) — see `Engine::volume_overlay`. Fetched
 * alongside every tree load so the used/free figures track deletions. */
export function volumeOverlay(root: string): Promise<VolumeOverlay | null> {
  return invoke("volume_overlay", { root });
}

/** Writes `text` to the OS clipboard (the capacity map's copy-path
 * button; the webview origin is not a secure context, so the raw
 * navigator.clipboard is unavailable). */
export function copyToClipboard(text: string): Promise<void> {
  return writeText(text);
}

/** Reveals an INDEX path in the OS file manager (Explorer with the item
 * selected) — the path-based sibling of `revealPath`, since flame-chart
 * nodes carry paths rather than row ids. Errors (synthetic or unknown
 * paths) surface verbatim for the view to toast. */
export function revealIndexPath(path: string): Promise<void> {
  return invoke("reveal_index_path", { path });
}
