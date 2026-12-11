// Virtual-list window math (v1 UI plan 1 · Task 7): which slice of a
// huge (1.8M-row) list to render for a scroll position. Pure and clamped
// at every edge — empty table, viewport smaller than a row, scroll past
// the end (Review Focus #2). The component feeds it scrollTop/viewport
// and renders only [start, start+count).

export interface VirtualRange {
  start: number;
  count: number;
}

export function virtualRange(
  total: number,
  rowH: number,
  scrollTop: number,
  viewportH: number,
  overscan = 6,
): VirtualRange {
  if (total <= 0 || rowH <= 0) return { start: 0, count: 0 };
  // ceil: a partially visible row still needs its DOM node.
  const visible = Math.ceil(viewportH / rowH);
  const count = Math.min(total, visible + 2 * overscan);
  // Clamp into [0, total - count] so the window never runs past the end.
  const maxStart = total - count;
  const start = Math.max(0, Math.min(Math.floor(scrollTop / rowH) - overscan, maxStart));
  return { start, count };
}
