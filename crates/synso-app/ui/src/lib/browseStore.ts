// Paged data source for the library canvas (v1 UI plan 1 · Task 8).
// One paging/LRU engine, two fetchers: `browse` (scope+sort, the rail's
// views) and `search` (query, ranked) — the canvas swaps the fetcher and
// resets, so search results flow through the same virtual list.
//
// Plain observable (snapshot + subscribe), same pattern as `nav.ts`:
// unit-testable without a component tree. Page = PAGE rows, LRU-capped
// at MAX_PAGES (40 × 50 = 2000 resident rows); fetch failures keep the
// last good snapshot (state="error") so mid-scroll blips don't blank the
// list.

import type { BrowseItem, BrowsePage } from "./types";

export const PAGE = 50;
export const MAX_PAGES = 40;

export type FetchPage = (offset: number, limit: number) => Promise<BrowsePage>;

export interface BrowseSnapshot {
  state: "idle" | "loading" | "ready" | "error";
  /** Window slice starting at absolute index `offset`. */
  items: BrowseItem[];
  offset: number;
  total: number;
}

export interface BrowseStore {
  readonly snapshot: BrowseSnapshot;
  /** Make absolute [start, end) resident (fetch missing pages). */
  ensure(start: number, end: number): void;
  /** Drop the cache (scope/sort/query changed) — back to idle. */
  reset(): void;
  subscribe(fn: () => void): () => void;
}

export function createBrowseStore(fetchPage: FetchPage): BrowseStore {
  // page number -> rows; Map order doubles as the LRU order (hit = delete
  // + re-insert). Eviction happens after an insert, so the cap holds.
  const cache = new Map<number, BrowseItem[]>();
  const inflight = new Map<number, Promise<void>>();
  const subs = new Set<() => void>();

  let snap: BrowseSnapshot = { state: "idle", items: [], offset: 0, total: 0 };
  let seq = 0; // bump on reset: late resolutions from a previous source die

  const commit = (next: BrowseSnapshot): void => {
    // Equal-value short-circuit: re-publishing an identical window must
    // not notify (subscribers re-render → new closures → callers that
    // track those closures loop; the render-pump hardening).
    const same =
      snap.state === next.state &&
      snap.offset === next.offset &&
      snap.total === next.total &&
      snap.items.length === next.items.length &&
      (snap.items.length === 0 || snap.items[0] === next.items[0]);
    if (same) return;
    snap = next;
    for (const fn of subs) fn();
  };

  function residentWindow(start: number, end: number): void {
    // Publish only the CONTIGUOUS cached run forward from the first
    // cached page at-or-before the asked range — a missing middle page
    // ends the window (never skip a hole: rows would render at wrong
    // absolute positions in a sorted list).
    let first = Math.floor(start / PAGE);
    while (first > 0 && cache.has(first - 1)) first -= 1;
    if (!cache.has(first)) {
      // Nothing resident before/inside the range; keep the old snapshot.
      return;
    }
    const items: BrowseItem[] = [];
    let p = first;
    while (cache.has(p)) {
      items.push(...(cache.get(p) as BrowseItem[]));
      p += 1;
    }
    commit({ ...snap, items, offset: first * PAGE });
  }

  function fetchPageNum(page: number, mySeq: number): void {
    if (inflight.has(page)) return;
    const offset = page * PAGE;
    const p = fetchPage(offset, PAGE)
      .then((result) => {
        if (mySeq !== seq) return; // source changed under us
        cache.delete(page);
        cache.set(page, result.items);
        while (cache.size > MAX_PAGES) {
          cache.delete(cache.keys().next().value as number);
        }
        if (snap.state !== "ready") {
          commit({ ...snap, state: "ready", total: result.total });
        } else if (result.total !== snap.total) {
          commit({ ...snap, total: result.total });
        }
        residentWindow(offset, offset + PAGE);
      })
      .catch(() => {
        if (mySeq !== seq) return;
        // Keep the old rows; surface the failure as state only.
        commit({ ...snap, state: "error" });
      })
      .finally(() => {
        inflight.delete(page);
      });
    inflight.set(page, p);
  }

  return {
    get snapshot(): BrowseSnapshot {
      return snap;
    },
    ensure(start: number, end: number): void {
      const first = Math.floor(start / PAGE);
      const last = Math.floor(Math.max(start, end - 1) / PAGE);
      let missing = false;
      for (let p = first; p <= last; p++) {
        if (!cache.has(p)) {
          missing = true;
          fetchPageNum(p, seq);
        } else {
          // LRU touch
          const rows = cache.get(p) as BrowseItem[];
          cache.delete(p);
          cache.set(p, rows);
        }
      }
      // Prefetch neighbors when the window sits on a cached boundary —
      // cheap way to stay ahead of a steady scroll.
      if (cache.has(first - 1) === false && first > 0 && !inflight.has(first - 1)) {
        // only prefetch ahead in the scroll direction: the page below
        const below = last + 1;
        if (!cache.has(below) && !inflight.has(below)) fetchPageNum(below, seq);
      } else if (!cache.has(last + 1) && !inflight.has(last + 1)) {
        fetchPageNum(last + 1, seq);
      }
      if (missing && snap.state !== "error") {
        commit({ ...snap, state: snap.items.length ? snap.state : "loading" });
      }
      // Republish only when a cached page actually intersects the asked
      // range — a far jump with nothing resident must keep the old rows
      // (and possibly surface their state) until the fetch resolves.
      const intersects = Array.from({ length: last - first + 1 }, (_, i) => first + i).some(
        (p) => cache.has(p),
      );
      if (intersects) residentWindow(start, end);
    },
    reset(): void {
      seq += 1;
      cache.clear();
      for (const p of inflight) void p; // late resolutions die via seq
      inflight.clear();
      commit({ state: "idle", items: [], offset: 0, total: 0 });
    },
    subscribe(fn: () => void): () => void {
      subs.add(fn);
      return () => {
        subs.delete(fn);
      };
    },
  };
}
