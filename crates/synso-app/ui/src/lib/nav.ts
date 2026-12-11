// Navigation history for the app shell (v1 UI plan 1 · Task 5, spec §5):
// a back/forward stack over `NavView`s — library scopes, tool pages, the
// settings page. `open` pushes and clears the forward stack (browser
// semantics); opening an equivalent view is a no-op that adds no history.
//
// Plain observable (snapshot + subscribe), not `$state` runes: a
// framework-free store is unit-testable without component mounting, and
// components mirror it into one local `$state` snapshot on subscribe.

import type { BrowseScope } from "./types";

export type NavView =
  | { kind: "library"; scope: BrowseScope }
  | { kind: "tool"; tool: "search" | "dedup" | "flame" }
  | { kind: "settings" };

/** Immutable view of the nav a component can bind as one `$state`. */
export interface NavSnapshot {
  current: NavView;
  canBack: boolean;
  canForward: boolean;
}

export interface Nav {
  readonly snapshot: NavSnapshot;
  open(v: NavView): void;
  back(): void;
  forward(): void;
  /** Subscribe to snapshot changes; returns the unsubscribe fn. */
  subscribe(fn: () => void): () => void;
}

function sameScope(a: BrowseScope, b: BrowseScope): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "all" || b.kind === "all") return a.kind === b.kind;
  return a.value.t === b.value.t;
}

function sameView(a: NavView, b: NavView): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "library" && b.kind === "library") {
    return sameScope(a.scope, b.scope);
  }
  if (a.kind === "tool" && b.kind === "tool") {
    return a.tool === b.tool;
  }
  return true; // both settings
}

export function createNav(
  initial: NavView = { kind: "library", scope: { kind: "all" } },
): Nav {
  let history: NavView[] = [initial];
  let index = 0;
  const subs = new Set<() => void>();
  const snap = (): NavSnapshot => ({
    current: history[index],
    canBack: index > 0,
    canForward: index < history.length - 1,
  });
  const commit = (): void => {
    for (const fn of subs) fn();
  };
  return {
    get snapshot(): NavSnapshot {
      return snap();
    },
    open(v: NavView): void {
      if (sameView(history[index], v)) return;
      history = [...history.slice(0, index + 1), v];
      index = history.length - 1;
      commit();
    },
    back(): void {
      if (index > 0) {
        index -= 1;
        commit();
      }
    },
    forward(): void {
      if (index < history.length - 1) {
        index += 1;
        commit();
      }
    },
    subscribe(fn: () => void): () => void {
      subs.add(fn);
      return () => {
        subs.delete(fn);
      };
    },
  };
}
