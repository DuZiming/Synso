// Status-bar poll gate (final-review fix #1): while a scan runs, the
// store mutex is held for the whole walk — every `library_stats` call
// parks an async-runtime worker until the scan ends. The poller must
// stay silent during scans (event-driven refreshes on scan-finished
// still fire); this pure gate keeps that decision testable.

export function pollDue(
  scanning: boolean,
  lastPollMs: number,
  now: number,
  intervalMs = 10_000,
): boolean {
  if (scanning) return false;
  return now - lastPollMs >= intervalMs;
}
