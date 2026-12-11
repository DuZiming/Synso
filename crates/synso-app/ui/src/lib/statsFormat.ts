// Status-bar text assembly (v1 UI plan 1 · Task 6, spec §9). Pure and
// zero-safe: an empty library must render numbers and placeholders, never
// NaN/undefined (Review Focus #3). Labels come from the caller so the
// component can bind i18n; the defaults keep this module testable
// without a locale.

import { humanBytes, formatTime } from "./format";
import type { LibraryStats } from "./types";

export interface StatsLabels {
  indexed: string;
  hash: string;
  skipped: string;
  pending: string;
  bytes: string;
  lastUpdate: string;
}

const DEFAULT_LABELS: StatsLabels = {
  indexed: "Indexed",
  hash: "Hash",
  skipped: "skipped",
  pending: "pending",
  bytes: "Library",
  lastUpdate: "Updated",
};

/** Percentage with a zero-safe placeholder — `d <= 0` never divides. */
export function pct(n: number, d: number): string {
  if (d <= 0) return "—";
  return `${Math.round((n / d) * 100)}%`;
}

/** The status bar's four segments (order is the bar's layout order):
 * 0 index count · 1 hash progress (computed / skipped / pending) ·
 * 2 library bytes · 3 last successful scan. */
export function formatStats(s: LibraryStats, L: StatsLabels = DEFAULT_LABELS): string[] {
  const pending = Math.max(0, s.files - s.hashedFull);
  return [
    `${L.indexed} ${s.files.toLocaleString()} · ${L.bytes} ${humanBytes(s.totalBytes)}`,
    `${L.hash} ${pct(s.hashedFull, s.files)} · ${L.skipped} ${s.hashSkipped.toLocaleString()} · ${L.pending} ${pending.toLocaleString()}`,
    humanBytes(s.totalBytes),
    s.lastScanAt === null
      ? `${L.lastUpdate} —`
      : `${L.lastUpdate} ${formatTime(s.lastScanAt)}`,
  ];
}
