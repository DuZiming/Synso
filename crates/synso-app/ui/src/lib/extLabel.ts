// Extension → human label (v1 UI plan 1 · Task 9): uppercase the ext and
// append the (already-localized) category word when the caller knows one.
// `label` may be null (unknown category / thumbnails pipeline pending) —
// the ext alone still reads. `null`/empty ext renders the "—" placeholder.

export function formatExt(ext: string | null, label: string | null): string {
  const clean = (ext ?? "").trim().replace(/^\./, "").toLowerCase();
  if (!clean) return "—";
  const upper = clean.toUpperCase();
  return label ? `${upper} ${label}` : upper;
}
