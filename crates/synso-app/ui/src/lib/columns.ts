// List-view column visibility/order persistence (v1 UI plan 1 · Task 7):
// the "配置列" feature's storage. localStorage keyed `synso.cols.v1`;
// anything unparsable or not a permutation of the known ids falls back to
// the default order (never throws — a corrupt value costs a reset, not a
// crash).

export type ColId = "name" | "path" | "ext" | "size" | "mtime";

export const DEFAULT_COLUMNS: ColId[] = [
  "name",
  "path",
  "ext",
  "size",
  "mtime",
];

const KEY = "synso.cols.v1";

const KNOWN = new Set<string>(DEFAULT_COLUMNS);

export function defaultColumns(): ColId[] {
  return [...DEFAULT_COLUMNS];
}

export function loadColumns(): ColId[] {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return defaultColumns();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return defaultColumns();
    const cols = parsed.filter(
      (c): c is ColId => typeof c === "string" && KNOWN.has(c),
    );
    // Accept any SUBSET in any order (hidden columns stay hidden across
    // restarts — the 配置列 popover's whole point), as long as every id
    // is known and none repeats; the name column can even be hidden.
    const unique = new Set(cols);
    if (unique.size !== cols.length || cols.length < 1) {
      return defaultColumns();
    }
    return cols;
  } catch {
    return defaultColumns();
  }
}

export function saveColumns(cols: ColId[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(cols));
  } catch {
    // Storage full/blocked: the layout just won't persist.
  }
}
