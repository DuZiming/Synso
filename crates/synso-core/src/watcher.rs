//! Filesystem watcher (Task 8): incremental index updates from OS file
//! events, so the index stays fresh between scans without rescanning.
//!
//! Shape: recursive [`notify`] watches on the effective scan roots — plain
//! spellings, because `notify` takes ordinary paths (unlike the scanner,
//! which traverses `\\?\`-verbatim forms against MAX_PATH; a verbatim root
//! still works here, since event paths are built from the exact spelling
//! the watch was registered with). Events drain into a channel owned by one
//! debounce thread, which merges them into per-path FINAL states: within a
//! 500ms quiet window the last event for a path wins
//! (`Create`/`Modify` -> upsert, `Remove` -> remove, `Rename(from, to)` ->
//! remove `from` + upsert `to`; Windows usually splits renames into
//! `Remove(from)` + `Create(to)` pairs, which the per-path merge reduces to
//! exactly the same two operations). When the window goes quiet, ONE batch
//! is applied in three passes:
//!
//! 0. every upsert path is stat'd OUTSIDE any lock (metadata fresh from
//!    disk; a path that vanished again demotes to a removal, converging
//!    half-renames and same-window delete races instead of upserting
//!    phantom rows);
//! 1. under the STORE mutex alone: all removals — first, so a delete can
//!    never land on a row a sibling op in the same batch just wrote.
//!    Removals delete the row located by (dir segments, name) — never by
//!    rowid, which SQLite may have recycled between events — plus the
//!    removed path's subtree (catches children of a deleted directory
//!    even when their individual events were coalesced away); then all
//!    upserts (the store computes pinyin at its upsert choke point);
//! 2. the same ops apply INCREMENTALLY to the hot index
//!    ([`HotIndex::upsert_slot`] / [`HotIndex::remove_by_dir_name`]),
//!    under the canonical store -> hot pair with the store guard
//!    read-only — so the hot WRITE lock never spans pass 1's per-row
//!    store commits (Task 20 churn measurement: that span froze searches
//!    for a whole batch, 8.8s at a 400-file burst); wholesale reload
//!    stays the scan path;
//! 3. [`EngineEvent::FsChanged`] broadcasts as a UI refresh hint.
//!
//! Directory arrivals walk — ASYNC (2026-11-05 latency fix): an upsert
//! that resolves to a DIRECTORY gets its row in-batch, but its subtree
//! walk is handed to a [`WalkQueue`] drained by a dedicated walker thread
//! — the OS reports only the directory entry itself (ReadDirectoryChangesW
//! / inotify deliver no events for the children), so a populated create
//! or a rename/move would otherwise lose every descendant until the next
//! rescan. Moving the walk off the batch path fixed the measured 97s
//! new-file visibility lag: an in-batch walk of one big tree (a build's
//! `target/`, an installer's output) used to queue every later small op
//! behind it; now small ops apply at debounce speed (≤2s) regardless of
//! walk backlog, and walks coalesce (re-arrivals collapse) and cancel (a
//! removed dir drops its pending walk).
//!
//! Only ARRIVALS walk (反馈轮21): a create, a rename's new side, or a
//! directory the index has never seen. A plain modify of a directory does
//! not — Windows reports one whenever an entry inside it appears, leaves
//! or is renamed, so "walk every directory upsert" re-walked the Desktop,
//! %TEMP% and browser cache trees several times a minute, each walk
//! rewriting the same 2000 rows and parking every later small batch
//! behind it (measured: 5.8s per walk, new files 3–7s late). The walk is
//! two halves: read the disk with no lock held, then commit in ONE
//! transaction — it used to upsert row by row under the store lock, one
//! WAL sync per row. Once committed, the walked rows are hot-indexed
//! through the incremental upsert path and one FsChanged goes out; the
//! exclusion matcher + reparse-point guard and the one-walk-at-a-time
//! discipline are unchanged.
//!
//! Queue-during-scan: a running scan holds the store mutex for its whole
//! walk, so the debounce thread simply BLOCKS on the mutex at batch-apply
//! time while events keep piling up in the (unbounded) channel — nothing is
//! ever dropped, and the batch lands right after the scan releases the
//! lock. The scan's own wholesale hot reload happens under the same mutex,
//! so watcher batches can never interleave with it.
//!
//! Accepted corner: events arriving from under junction/reparse subtrees
//! may upsert rows the scanner would prune (the watcher deliberately does
//! not chase reparse ancestry per event). The next rescan purges and
//! rebuilds each root from disk truth, so the index self-heals; per-event
//! ancestry checks would cost a stat per event for a corner the rescan
//! already fixes.
//!
//! Self-feedback filter: the SQLite database's own writes must never loop
//! back into the index (a database living inside a watched root would
//! ping-pong forever), so events for the db file and its journal sidecars
//! are dropped at absorb time.
//!
//! Failure semantics: setup/watch errors are logged (`log::warn!` /
//! `log::error!`, the established engine pattern) and never fatal — a root
//! that cannot be watched only loses its live updates; a store error on one
//! batch entry skips that entry and the batch continues. Dropping the
//! [`Watcher`] handle signals the thread to stop (a final pending batch is
//! still applied, so the index reflects the last-seen disk state) and joins
//! it.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{select, unbounded, Receiver, Sender};
use globset::GlobSet;
use notify::event::{ModifyKind, RenameMode};
use notify::{
    recommended_watcher, Event as NotifyEvent, EventHandler, EventKind, RecommendedWatcher,
    RecursiveMode, Watcher as NotifyWatcher,
};

use crate::engine::{broadcast, EngineEvent};
use crate::hotindex::HotIndex;
use crate::model::{FileId, FileRecord};
use crate::scanner;
use crate::store::Store;
use crate::{Result, SynsoError};

/// Events collect for this long after the LAST event before the batch is
/// applied (the debounce quiet window from the design).
const QUIET_WINDOW: Duration = Duration::from_millis(500);
pub(crate) const MAX_DEFER: Duration = Duration::from_secs(2);

/// Wake-up granularity while no window is open (no pending ops): only a
/// safety net — events and the stop signal wake the thread immediately.
/// How long the walker yields to a set batch-priority flag before
/// proceeding anyway (see [`Ctx::batch_wants_store`]): bounded so a flag
/// stranded by a panicked batch self-heals instead of starving walks.
const BATCH_PRIORITY_YIELD_CAP: Duration = Duration::from_secs(5);

/// Hard row cap for one watcher subtree walk (2026-11-05): churning trees
/// (a build's `target/`, `%TEMP%`, browser caches — measured 108k rows /
/// 89s under the store lock) must not monopolize the pipeline. A capped
/// walk logs and defers the remainder to the next rescan; the tree's own
/// child events index its active parts anyway.
const WALK_ROW_CAP: usize = 2_000;

const SLOW_POLL: Duration = Duration::from_secs(600);

/// Per-path final disposition after merging a whole quiet window of events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// Final state on disk is "exists": upsert with fresh metadata.
    Upsert,
    /// Final state on disk is "gone": delete the row (and subtree).
    Remove,
}

/// One pending op with its index spelling precomputed at absorb time:
/// `segments` is the containing directory's `dirs`-table chain (root
/// segment first — the same spelling the scanner upserts under), `name`
/// the entry's final component, `root_idx` the watch root this path
/// belongs to (the exclusion test's rel-base and the subtree walk's root).
#[derive(Debug)]
struct PendingOp {
    root_idx: usize,
    segments: Vec<String>,
    name: String,
    op: Op,
    /// 反馈轮21: the OS reported this path ARRIVING inside the current
    /// window (a create, or a rename's new side) — kept through the merge
    /// (`absorb`) even when a later modify of the same path wins the final
    /// disposition. Only an arriving directory gets its subtree walked.
    arrived: bool,
}

/// Everything the debounce thread needs, captured once at start.
/// v1.2 invalidation callback: file ids each applied batch UPSERTED.
type UpsertHook = Arc<dyn Fn(&[FileId]) + Send + Sync>;

/// Everything the debounce thread needs, captured once at start. `Clone`:
/// the async walker thread (subtree walks, 2026-11-05) gets its own copy —
/// every field is an `Arc`, a `Clone` globset, or a plain `Vec`.
#[derive(Clone)]
struct Ctx {
    store: Arc<Mutex<Store>>,
    hot: Arc<RwLock<HotIndex>>,
    subscribers: Arc<Mutex<Vec<Sender<EngineEvent>>>>,
    /// Batch-priority handshake (2026-11-05): the debounce thread sets
    /// this BEFORE taking the store mutex for a batch's store half and
    /// clears it when done; the walker yields (sleeps) while it is set,
    /// so small batches never queue behind a stream of subtree walks —
    /// they wait out at most the walk already in flight. The walker's
    /// yield is deadline-bounded: a flag stuck by a panicked batch
    /// self-heals after `BATCH_PRIORITY_YIELD_CAP` instead of starving
    /// the walker forever.
    batch_wants_store: Arc<AtomicBool>,
    /// v1.2 dimension-cache invalidation: called with the file ids each
    /// applied batch UPSERTED (their cached detail rows are stale by
    /// definition — the store may have nulled hashes on mtime/size
    /// change). Removals don't need it: a deleted file's id stops being
    /// reachable, so its cache entry merely occupies budget until TTL.
    on_upserted_ids: UpsertHook,
    matcher: crate::scanner::ScanMatcher,
    /// Watch roots, in the spelling the watches were registered with (so
    /// `strip_prefix` on event paths always succeeds).
    roots: Vec<PathBuf>,
    /// Parallel `scanner::root_segment` per root (the first `dirs` segment).
    root_segments: Vec<String>,
    /// Lowercased database path + journal sidecars: events for these are
    /// self-feedback from the store's own writes and are dropped.
    db_filter: Vec<String>,
}

/// One queued subtree walk: the arrived directory's path, its
/// `dirs`-table chain (root segment first, the dir itself LAST — the
/// spelling [`scanner::collect_subtree`] takes), and the
/// watch root index the dir belongs to.
struct WalkJob {
    path: PathBuf,
    dir_segments: Vec<String>,
    root_idx: usize,
}

/// The off-the-batch-path walk queue (latency fix, 2026-11-05). Directory
/// arrivals used to walk their whole subtree INSIDE the batch apply under
/// the store lock — one big tree (a build's `target/`, an installer's
/// output) then queued every later small op behind a minutes-long walk,
/// and new-file visibility lagged by the whole backlog (measured 97s on a
/// churning machine). The batch now only upserts the dir ROW and hands
/// the walk to this queue; a dedicated walker thread drains it. Small
/// file ops never wait behind a walk again (≤ debounce window + ms).
///
/// Coalescing: a path already pending keeps its one job (a create-walk
/// cancelled by a later rename-walk of the same tree is the common case —
/// `cancel_under` drops it on the rename's remove side). Cancellation is
/// best-effort case-SENSITIVE (Windows paths differ in case only under
/// exotic input); a stale walk reads disk truth, so the worst outcome is
/// a wasted walk, never a wrong row.
struct WalkQueue {
    tx: Sender<WalkJob>,
    /// Paths with a queued job; the claim-on-pop half of coalescing.
    pending: Mutex<HashSet<PathBuf>>,
}

impl WalkQueue {
    /// The queue and the receiver its walker thread drains.
    fn new() -> (Arc<WalkQueue>, Receiver<WalkJob>) {
        let (tx, rx) = unbounded();
        let queue = Arc::new(WalkQueue {
            tx,
            pending: Mutex::new(HashSet::new()),
        });
        (queue, rx)
    }

    /// Enqueues `job` unless its path is already pending (coalesce).
    /// Returns whether this call actually queued.
    fn submit(&self, job: WalkJob) -> bool {
        let mut pending = lock_unpoisoned(&self.pending);
        if pending.insert(job.path.clone()) {
            let _ = self.tx.send(job);
            true
        } else {
            false
        }
    }

    /// Pops `path` from the pending set. `false` = cancelled while queued;
    /// the walker skips the delivered job instead of walking it.
    fn claim(&self, path: &Path) -> bool {
        lock_unpoisoned(&self.pending).remove(path)
    }

    /// Drops pending walks whose root is `removed` or lies beneath it
    /// (the batch's removal pass calls this for every removed path).
    fn cancel_under(&self, removed: &Path) {
        let mut pending = lock_unpoisoned(&self.pending);
        pending.retain(|p| !(p == removed || p.starts_with(removed)));
    }
}

impl Ctx {
    /// Turns one raw event path into a pending op, or `None` when it must
    /// not be indexed: outside every root, the root itself, the database's
    /// own files, excluded by the scan's globset patterns, or non-UTF-8
    /// (skipped exactly like the scanner skips unstoreable names).
    fn make_pending(&self, path: &Path, op: Op, arrived: bool) -> Option<PendingOp> {
        if self.db_filter.contains(&filter_key(path)) {
            return None;
        }
        for (root_idx, (root, segment)) in self.roots.iter().zip(&self.root_segments).enumerate() {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            if rel.as_os_str().is_empty() {
                return None; // the root itself is never indexed
            }
            let name = rel.file_name().and_then(|n| n.to_str())?;
            if scanner::excluded(&self.matcher, path, root) {
                return None;
            }
            let mut segments = Vec::with_capacity(rel.components().count() + 1);
            segments.push(segment.clone());
            if let Some(parent) = rel.parent() {
                for component in parent.components() {
                    segments.push(component.as_os_str().to_str()?.to_string());
                }
            }
            return Some(PendingOp {
                root_idx,
                segments,
                name: name.to_string(),
                op,
                arrived,
            });
        }
        None
    }
}

/// Handle keep-alive for the debounce thread. Dropping it stops the thread
/// (after one final batch drain) and joins it; while it lives, the thread
/// owns the notify watches and keeps applying batches.
pub struct Watcher {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
    /// The walker thread's stop signal + handle (async subtree walks,
    /// 2026-11-05). Stopped AFTER the debounce thread joins: the debounce
    /// thread's final batch may still submit walks, and the walker's own
    /// final drain must see them.
    stop_walk: Sender<()>,
    walker: Option<JoinHandle<()>>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // Order matters: debounce first (its final drain submits the last
        // walk jobs), walker second (its final drain then applies them).
        let _ = self.stop.send(());
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        let _ = self.stop_walk.send(());
        if let Some(handle) = self.walker.take() {
            let _ = handle.join();
        }
    }
}

impl Watcher {
    /// Starts watching `roots` (recursive) and applying debounced batches
    /// to `store` + `hot`, broadcasting [`EngineEvent::FsChanged`] to
    /// `subscribers` after each applied batch. `exclusions` are the same
    /// globset patterns the scan prunes with; `db_path` feeds the
    /// self-feedback filter. Errors only from matcher compilation, notify
    /// watcher creation, or thread spawn; per-root watch failures are
    /// logged and never disable the other roots.
    pub fn start(
        roots: &[String],
        exclusions: &[String],
        inclusions: &[String],
        db_path: &Path,
        store: Arc<Mutex<Store>>,
        hot: Arc<RwLock<HotIndex>>,
        subscribers: Arc<Mutex<Vec<Sender<EngineEvent>>>>,
        on_upserted_ids: UpsertHook,
    ) -> Result<Watcher> {
        let matcher = scanner::build_matcher(exclusions, inclusions)?;
        let (event_tx, event_rx) = unbounded();
        let (stop_tx, stop_rx) = unbounded::<()>();
        let mut fs_watcher: RecommendedWatcher =
            recommended_watcher(EventForwarder { tx: event_tx }).map_err(notify_error)?;
        let roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
        let root_segments: Vec<String> = roots.iter().map(|r| scanner::root_segment(r)).collect();
        for root in &roots {
            if let Err(err) = NotifyWatcher::watch(&mut fs_watcher, root, RecursiveMode::Recursive)
            {
                log::warn!("synso: watching {root:?} failed: {err}");
            }
        }
        let db_filter = self_feedback_filter(db_path);
        let ctx = Ctx {
            store,
            hot,
            subscribers,
            batch_wants_store: Arc::new(AtomicBool::new(false)),
            on_upserted_ids,
            matcher,
            roots,
            root_segments,
            db_filter,
        };
        let (walks, walk_rx) = WalkQueue::new();
        let (stop_walk_tx, stop_walk_rx) = unbounded::<()>();
        let walker_ctx = ctx.clone();
        let walks_for_walker = Arc::clone(&walks);
        let spawn_walker = std::thread::Builder::new()
            .name("synso-walker".into())
            .spawn(move || run_walker(&walker_ctx, &walks_for_walker, &walk_rx, &stop_walk_rx));
        let spawn = std::thread::Builder::new()
            .name("synso-watcher".into())
            .spawn(move || {
                // The notify watcher must outlive the loop: it is moved
                // here on purpose, so dropping this handle stops watching.
                let _fs_watcher = fs_watcher;
                let mut pending = BTreeMap::new();
                run_loop(&ctx, &walks, &event_rx, &stop_rx, &mut pending);
                // Final drain: stopping with a non-empty window still
                // applies it, so the index reflects last-seen disk state.
                // (Its walk submits are honored: the walker is stopped
                // only after this thread joins — see [`Watcher`].)
                apply_batch(&ctx, &walks, &mut pending);
            });
        match (spawn, spawn_walker) {
            (Ok(thread), Ok(walker)) => Ok(Watcher {
                stop: stop_tx,
                thread: Some(thread),
                stop_walk: stop_walk_tx,
                walker: Some(walker),
            }),
            (spawn, spawn_walker) => {
                // One side failed to spawn: stop + join whatever did, so a
                // half-started watcher never leaks a thread.
                let _ = stop_tx.send(());
                let _ = stop_walk_tx.send(());
                if let Ok(handle) = spawn {
                    let _ = handle.join();
                }
                if let Ok(handle) = spawn_walker {
                    let _ = handle.join();
                }
                log::error!("synso: failed to spawn the watcher/walker threads");
                Err(SynsoError::Io(std::io::Error::other(
                    "watcher thread spawn failed",
                )))
            }
        }
    }
}

/// The comparison key of the self-feedback filter: lowercased, every
/// separator in the platform's own spelling. notify reports paths with
/// native separators; an embedder may hand `Engine::open` any spelling.
/// 反馈轮21: the Qt shell builds `%APPDATA% + "/com.synso.app/synso.db"`
/// and that forward slash survived into every entry of this filter, so not
/// one of them could equal an event path again — every store commit turned
/// the `-wal`/`-shm` sidecars into file events, each event opened the next
/// batch, and the app wrote a transaction every half second for as long
/// as it ran.
fn filter_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', &std::path::MAIN_SEPARATOR.to_string())
        .to_lowercase()
}

/// The paths the watcher must never index — its own writes: the database,
/// its journal sidecars, and the app's own log files (same class as the
/// sidecars, 2026-11-05: every watcher batch / walk logs a line, the
/// write re-enters as a file event, and a warn storm would amplify itself
/// into an event flood). All three rotation generations (`synso.log`,
/// `.1`, `.2` — see the app's `logging` module) are listed; rotation
/// renames land on one of them. Stored as [`filter_key`]s.
fn self_feedback_filter(db_path: &Path) -> Vec<String> {
    let mut filter = vec![filter_key(db_path)];
    for sidecar in ["-journal", "-wal", "-shm"] {
        let mut sidecar_path = db_path.as_os_str().to_os_string();
        sidecar_path.push(sidecar);
        filter.push(filter_key(Path::new(&sidecar_path)));
    }
    if let Some(data_dir) = db_path.parent() {
        for name in ["synso.log", "synso.log.1", "synso.log.2"] {
            filter.push(filter_key(&data_dir.join("logs").join(name)));
        }
    }
    filter
}

/// Forwards notify events into the debounce channel. notify's own errors
/// (e.g. an overflow of the OS event buffer) are logged, never fatal.
struct EventForwarder {
    tx: Sender<NotifyEvent>,
}

impl EventHandler for EventForwarder {
    fn handle_event(&mut self, event: notify::Result<NotifyEvent>) {
        match event {
            Ok(event) => {
                let _ = self.tx.send(event);
            }
            Err(err) => log::warn!("synso: watcher event error: {err}"),
        }
    }
}

/// The debounce loop: absorb events, sliding a 500ms quiet-window deadline
/// forward on every arrival; once the window holds, apply ONE batch. See
/// the module docs for the lock/queueing story.
fn run_loop(
    ctx: &Ctx,
    walks: &WalkQueue,
    event_rx: &Receiver<NotifyEvent>,
    stop_rx: &Receiver<()>,
    pending: &mut BTreeMap<PathBuf, PendingOp>,
) {
    let mut deadline: Option<Instant> = None;
    // When the CURRENT batch's first op queued; None while no batch is
    // pending. Caps the sliding window at MAX_DEFER (see its doc).
    let mut batch_started: Option<Instant> = None;
    loop {
        if let Some(started) = batch_started {
            let capped = (Instant::now() - started) >= MAX_DEFER;
            if let Some(at) = deadline {
                if Instant::now() >= at || capped {
                    apply_batch(ctx, walks, pending);
                    deadline = None;
                    batch_started = None;
                    continue;
                }
            }
        }
        let wait = deadline.map_or(SLOW_POLL, |at| at.saturating_duration_since(Instant::now()));
        select! {
            recv(event_rx) -> msg => match msg {
                Ok(event) => {
                    // Only REAL ops (re)open the quiet window: an event the
                    // matcher filtered (excluded subtree, db sidecars,
                    // outside every root) must not push the deadline out —
                    // a flood of filtered noise would otherwise keep
                    // sliding the window and starve the pending batch.
                    if absorb(ctx, event, pending) {
                        if batch_started.is_none() {
                            batch_started = Some(Instant::now());
                        }
                        deadline = Some(Instant::now() + QUIET_WINDOW);
                    }
                }
                Err(_) => return, // sender gone: nothing watchable remains
            },
            recv(stop_rx) -> _ => return,
            default(wait) => {} // woke at the deadline (or a slow poll)
        }
    }
}

/// Merges one notify event into the pending map: per path, the latest
/// disposition wins (create-then-delete becomes a removal,
/// delete-then-create an upsert — disk truth at apply time decides).
/// An arrival flag is the one thing a later event never erases for the
/// window: `Create(dir)` followed by `Modify(dir)` is still an arrival.
/// Returns whether at least one op was actually queued — filtered paths
/// contribute nothing and must not reopen the debounce window.
fn absorb(ctx: &Ctx, event: NotifyEvent, pending: &mut BTreeMap<PathBuf, PendingOp>) -> bool {
    let mut queued = false;
    for (path, op, arrived) in event_ops(&event) {
        if let Some(mut entry) = ctx.make_pending(&path, op, arrived) {
            if let Some(previous) = pending.get(&path) {
                entry.arrived |= previous.arrived;
            }
            // DEBUG, not INFO: per-event lines are storm-chatty. Safe to
            // log at any level since 2026-11-05's self-feedback filter
            // (the log files' own events never reach here).
            log::debug!("synso: watcher event: {path:?} ({:?})", entry.op);
            pending.insert(path, entry);
            queued = true;
        }
    }
    queued
}

/// Reduces a notify event to `(path, op, arrived)` triples. Rename kinds
/// map their two paths to remove-from + upsert-to; a single-path `From`/
/// `To` half maps accordingly; unknown name modes fall back to upsert — an
/// upsert of a path that vanished by apply time degrades into a removal
/// there, so the fallback converges from either direction. Access (reads)
/// and unknown kinds never change the index.
///
/// `arrived` is 反馈轮21: true only where the event says the path showed UP
/// — a create, or a rename's new side (unknown name modes too, the safe
/// reading). It is the trigger for walking a directory's subtree: the
/// children of a moved-in tree report no events of their own. A plain
/// modify is never an arrival, however many of them a directory gets.
fn event_ops(event: &NotifyEvent) -> Vec<(PathBuf, Op, bool)> {
    let paths = &event.paths;
    let mut ops = Vec::new();
    match event.kind {
        EventKind::Create(_) => ops.extend(paths.iter().map(|p| (p.clone(), Op::Upsert, true))),
        EventKind::Remove(_) => ops.extend(paths.iter().map(|p| (p.clone(), Op::Remove, false))),
        EventKind::Modify(ModifyKind::Name(mode)) => match mode {
            RenameMode::From => ops.extend(paths.first().map(|p| (p.clone(), Op::Remove, false))),
            RenameMode::To => ops.extend(paths.first().map(|p| (p.clone(), Op::Upsert, true))),
            RenameMode::Both if paths.len() >= 2 => {
                ops.push((paths[0].clone(), Op::Remove, false));
                ops.push((paths[1].clone(), Op::Upsert, true));
            }
            _ => ops.extend(paths.iter().map(|p| (p.clone(), Op::Upsert, true))),
        },
        EventKind::Modify(_) => ops.extend(paths.iter().map(|p| (p.clone(), Op::Upsert, false))),
        EventKind::Access(_) | EventKind::Other | EventKind::Any => {}
    }
    ops
}

/// Applies one debounced batch in three passes: (0) stat every upsert path
/// OUTSIDE any lock (fresh metadata, and vanished paths demote to removals
/// — converging half-renames and same-window delete races instead of
/// upserting phantom rows); (1) all removals, then all upserts — under the
/// STORE lock alone; (2) the same ops replayed into the hot index, under
/// the canonical store -> hot pair. Removals run before upserts so a
/// delete can never land on a row a sibling op in the same batch just
/// wrote (e.g. a case-renamed path whose two spellings are distinct map
/// keys).
///
/// The store/hot split is the Task 20 churn finding's fix: the original
/// version held the hot WRITE lock across pass 1's per-row autocommit
/// store writes, so a 400-file burst froze every search for the whole
/// batch — measured at 8.8s on this machine. Searches take only the hot
/// READ lock, so keeping pass 1 store-only (and pass 2's store access
/// read-only: `upsert_slot`'s ancestor reads hit the fully committed
/// store) shrinks the hot-lock hold to the in-memory replay, microseconds
/// per row. The watcher thread still blocks on the store mutex for the
/// batch duration — same store -> hot ordering as the scan path, so a
/// concurrent scan either finishes first (events safely queue in the
/// channel) or runs after this batch wholesale, and batches can never
/// interleave with a scan reload.
fn apply_batch(ctx: &Ctx, walks: &WalkQueue, pending: &mut BTreeMap<PathBuf, PendingOp>) {
    if pending.is_empty() {
        return;
    }
    let mut removals: Vec<(&Path, &PendingOp)> = Vec::new();
    let mut upserts: Vec<(&Path, &PendingOp, FileRecord)> = Vec::new();
    for (path, entry) in pending.iter() {
        match entry.op {
            Op::Upsert => match std::fs::symlink_metadata(path) {
                Ok(meta) => upserts.push((
                    path,
                    entry,
                    scanner::new_record(&entry.name, &meta, meta.is_dir()),
                )),
                // Gone again by apply time: apply a removal instead.
                Err(_) => removals.push((path, entry)),
            },
            Op::Remove => removals.push((path, entry)),
        }
    }
    // The hot halves replayed in pass 2, in batch order (removals first).
    enum HotOp {
        Remove { segments: Vec<String>, name: String },
        Upsert(FileRecord),
    }
    let mut hot_ops: Vec<HotOp> = Vec::new();
    let mut applied = 0u32;
    {
        // Pass 1: store writes only — ONE transaction for the whole batch
        // (2026-11-05: per-row autocommit paid a WAL sync per row; a busy
        // batch's rows serialised into seconds of latency for every small
        // op riding it) — and the hot index is not held, so searches never
        // wait on this pass's commits. Per-op failures stay per-op: each
        // is logged inside the closure and the batch continues, so a
        // partial batch still commits its successful rows like before.
        // Batch-priority handshake: raise the flag, THEN take the store
        // mutex — the walker (which holds the mutex for whole walks)
        // yields while the flag is set, so this pass waits out at most
        // the one walk already in flight, never a queue of them.
        ctx.batch_wants_store.store(true, Ordering::Release);
        let batch_result = {
            let mut store = lock_unpoisoned(&ctx.store);
            let result = store.watcher_tx(|conn, gen| {
                for (path, entry) in &removals {
                    let segments: Vec<&str> = entry.segments.iter().map(String::as_str).collect();
                    if let Err(err) =
                        crate::store::delete_file_by_path_on(conn, &segments, &entry.name)
                    {
                        log::error!("synso: watcher delete of {path:?} failed: {err}");
                    }
                    let mut subtree: Vec<&str> = segments.clone();
                    subtree.push(entry.name.as_str());
                    if let Err(err) = crate::store::delete_subtree_on(conn, &subtree) {
                        log::error!("synso: watcher subtree delete of {path:?} failed: {err}");
                    }
                    // A removed dir takes its pending walk with it (the walk
                    // would only index what the removal just purged — or,
                    // after a rename, re-walk what the rename's own new-side
                    // walk covers).
                    walks.cancel_under(path);
                    hot_ops.push(HotOp::Remove {
                        segments: entry.segments.clone(),
                        name: entry.name.clone(),
                    });
                    applied += 1;
                }
                for (path, entry, rec) in &upserts {
                    let segments: Vec<&str> = entry.segments.iter().map(String::as_str).collect();
                    let mut rec = rec.clone();
                    // 反馈轮21: asked BEFORE the upsert creates the row. A
                    // directory walks only when it ARRIVED (the event says
                    // so) or when the index has never heard of it (created
                    // while nothing watched, first seen through a modify).
                    let walk_subtree = rec.is_dir
                        && (entry.arrived
                            || !crate::store::file_row_exists_on(conn, &segments, &entry.name)
                                .unwrap_or(true));
                    match crate::store::upsert_file_on(conn, gen, &segments, &mut rec) {
                        Ok(()) => {
                            // A directory arrives as ONE event with no child
                            // events: a populated create, or a rename/move
                            // whose whole subtree silently rode along (the
                            // Remove side above already purged the old
                            // location AND cancelled any walk pending for
                            // it). The descendants are indexed by the ASYNC
                            // walker (`WalkQueue`, 2026-11-05 latency fix) —
                            // never in-batch, so one big tree cannot queue
                            // small ops behind its walk. Not every directory
                            // upsert: a plain modify is no arrival (反馈轮21).
                            if walk_subtree {
                                let mut dir_segments = entry.segments.clone();
                                dir_segments.push(entry.name.clone());
                                walks.submit(WalkJob {
                                    path: path.to_path_buf(),
                                    dir_segments,
                                    root_idx: entry.root_idx,
                                });
                            }
                            hot_ops.push(HotOp::Upsert(rec));
                            applied += 1;
                        }
                        Err(err) => log::error!("synso: watcher upsert of {path:?} failed: {err}"),
                    }
                }
                Ok(())
            });
            result
        };
        // Store guard dropped with the block: clear the flag only after
        // the mutex is released, so the walker (which re-checks before
        // TAKING the lock) can never observe a cleared flag and then
        // collide with this pass's still-held mutex.
        ctx.batch_wants_store.store(false, Ordering::Release);
        if let Err(err) = batch_result {
            log::error!("synso: watcher batch transaction failed: {err}");
        }
        log::info!(
            "synso: watcher batch: {applied} ops, {} queued walk(s)",
            lock_unpoisoned(&walks.pending).len()
        );
        // Renames already contribute removals through their from-side.
    }
    {
        // Pass 2: hot replay under the canonical store -> hot order (the
        // store guard is read-only here: `upsert_slot`'s on-demand
        // ancestor/extension reads hit the fully committed store).
        let store = lock_unpoisoned(&ctx.store);
        let mut hot = write_unpoisoned(&ctx.hot);
        for op in &hot_ops {
            match op {
                HotOp::Remove { segments, name } => {
                    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
                    hot.remove_by_dir_name(&segments, name);
                }
                HotOp::Upsert(rec) => {
                    if let Err(err) = hot.upsert_slot(&store, rec) {
                        log::error!("synso: watcher hot upsert of {rec:?} failed: {err}");
                    }
                }
            }
        }
        // Churn check: the arena is append-only, so a busy day strands
        // dead bytes until compaction (user-observed 112MB ballooning to
        // 1.78GB). Two integer compares per batch; the rebuild is rare.
        hot.maybe_compact_arena();
    }
    pending.clear();
    if applied > 0 {
        // v1.2: upserted rows invalidate their cached dimension data.
        let upserted: Vec<FileId> = hot_ops
            .iter()
            .filter_map(|op| match op {
                HotOp::Upsert(rec) => Some(rec.id),
                HotOp::Remove { .. } => None,
            })
            .collect();
        if !upserted.is_empty() {
            (ctx.on_upserted_ids)(&upserted);
        }
        broadcast(&ctx.subscribers, EngineEvent::FsChanged);
    }
}

/// Walks ONE queued directory (the async half of the old in-batch walk).
/// Two halves (反馈轮21): the subtree is READ with no lock held, then
/// committed in one transaction under the store lock — batches queue behind
/// at most that commit, never behind a disk read. The walked rows then
/// replay into the hot index under the canonical store→hot pair, the
/// upserted ids invalidate their cached dimensions, and `FsChanged`
/// broadcasts so the UI sees the descendants land. Disk truth at walk
/// time is the arbiter: rows the walk does not see on disk are never
/// (re-)added, so a cancelled-but-delivered stale walk wastes effort at
/// worst.
fn walk_one(ctx: &Ctx, walks: &WalkQueue, job: &WalkJob) {
    let started = Instant::now();
    // Batch-priority yield: a small batch raising its flag beats this
    // walk to the store mutex. Bounded by BATCH_PRIORITY_YIELD_CAP so a
    // flag stranded by a panicked batch cannot starve walks forever.
    let yield_until = Instant::now() + BATCH_PRIORITY_YIELD_CAP;
    while ctx.batch_wants_store.load(Ordering::Acquire) && Instant::now() < yield_until {
        std::thread::sleep(Duration::from_millis(2));
    }
    // Disk half, with NO lock held (反馈轮21): reading a tree — a slow
    // disk, an antivirus hooking every attribute probe — must not park the
    // store. Bounded by `WALK_ROW_CAP`; a capped walk logs and defers the
    // remainder to the next rescan (the tree's own child events index its
    // active parts anyway).
    let (walked_stats, walked) = scanner::collect_subtree(
        &job.path,
        &job.dir_segments,
        &ctx.roots[job.root_idx],
        &ctx.matcher,
        WALK_ROW_CAP,
    );
    if (walked_stats.files + walked_stats.dirs) as usize >= WALK_ROW_CAP {
        log::warn!(
            "synso: watcher subtree walk of {:?} capped at {WALK_ROW_CAP} rows — remainder defers to the next rescan",
            job.path
        );
    }
    if walked_stats.errors > 0 {
        log::warn!(
            "synso: watcher subtree walk of {:?} skipped {walked_stats:?}",
            job.path
        );
    }
    // Store half: the whole walk commits as ONE transaction (反馈轮21; it
    // was one autocommit per row — a WAL sync each — under the lock, the
    // 5.8s a capped walk used to cost), and comes back as the persisted
    // rows for the hot replay. All or nothing: a failed commit logs,
    // indexes nothing of this walk, and leaves the rows to the next rescan.
    let walked = {
        let mut store = lock_unpoisoned(&ctx.store);
        match scanner::commit_subtree(&mut store, walked) {
            Ok(walked) => walked,
            Err(err) => {
                log::error!(
                    "synso: watcher subtree walk of {:?} failed: {err}",
                    job.path
                );
                return;
            }
        }
    };
    let mut upserted: Vec<FileId> = Vec::with_capacity(walked.len());
    {
        let store = lock_unpoisoned(&ctx.store);
        let mut hot = write_unpoisoned(&ctx.hot);
        for rec in &walked {
            if let Err(err) = hot.upsert_slot(&store, rec) {
                log::error!("synso: watcher hot upsert of {rec:?} failed: {err}");
            }
            upserted.push(rec.id);
        }
        hot.maybe_compact_arena();
    }
    if !upserted.is_empty() {
        (ctx.on_upserted_ids)(&upserted);
        broadcast(&ctx.subscribers, EngineEvent::FsChanged);
    }
    log::info!(
        "synso: watcher walk: {:?} → {} row(s) in {}ms, {} queued",
        job.path,
        walked.len(),
        started.elapsed().as_millis(),
        lock_unpoisoned(&walks.pending).len()
    );
}

/// The walker thread: drains the [`WalkQueue`] until stopped. On stop it
/// drains what is already queued (bounded by the queue's current
/// contents) so shutdown leaves the index at last-seen state — the same
/// final-drain contract the debounce thread honors.
fn run_walker(ctx: &Ctx, walks: &WalkQueue, jobs: &Receiver<WalkJob>, stop_rx: &Receiver<()>) {
    loop {
        crossbeam_channel::select! {
            recv(jobs) -> msg => match msg {
                Ok(job) => {
                    if walks.claim(&job.path) {
                        walk_one(ctx, walks, &job);
                    }
                }
                Err(_) => return, // queue dropped: nothing walkable remains
            },
            recv(stop_rx) -> _ => {
                while let Ok(job) = jobs.try_recv() {
                    if walks.claim(&job.path) {
                        walk_one(ctx, walks, &job);
                    }
                }
                return;
            },
        }
    }
}

/// Removes one path's row (located by dir segments + name) and, when the
/// path was a directory, its whole subtree — a no-op for files, whose
/// names never resolve to a `dirs` row. Errors are logged per statement
/// and never abort the batch. `pub(crate)`: the engine's recycle-bin
/// deletion (Task 10) syncs its trashed paths through this exact purge, so
/// the two removal paths cannot drift apart. The watcher's own batch
/// applies the two halves SEPARATELY (see [`apply_batch`]'s doc: the hot
/// lock must not span the batch's store writes) — this paired form stays
/// for the engine's one-shot deletions.
pub(crate) fn remove_path(
    store: &mut Store,
    hot: &mut HotIndex,
    segments: &[&str],
    name: &str,
    path: &Path,
) {
    remove_path_store(store, segments, name, path);
    hot.remove_by_dir_name(segments, name);
}

/// The store half of [`remove_path`]: the row delete plus the subtree
/// purge, store errors logged and never fatal (the watcher's pass 1).
fn remove_path_store(store: &mut Store, segments: &[&str], name: &str, path: &Path) {
    if let Err(err) = store.delete_file_by_path(segments, name) {
        log::error!("synso: watcher delete of {path:?} failed: {err}");
    }
    let mut subtree: Vec<&str> = segments.to_vec();
    subtree.push(name);
    if let Err(err) = store.delete_subtree(&subtree) {
        log::error!("synso: watcher subtree delete of {path:?} failed: {err}");
    }
}

/// notify errors carry no io conversion; wrap the rendered message (the
/// engine pattern is logged, rendered causes).
fn notify_error(err: notify::Error) -> SynsoError {
    SynsoError::Io(std::io::Error::other(err.to_string()))
}

/// Poison-tolerant locking, mirroring the engine's helpers (see
/// `crate::engine` module docs: the store's invariants survive a panic).
fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `lock_unpoisoned`, for the hot-index write side.
fn write_unpoisoned<T>(rwlock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    rwlock
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::MAX_DEFER;
    use super::{absorb, apply_batch, EventKind, ModifyKind, NotifyEvent, RenameMode, WalkJob};
    use crate::engine::{Engine, EngineEvent, EngineOptions};
    use crate::hotindex::HotIndex;
    use crate::model::FileId;
    use crate::scanner;
    use crate::store::Store;
    use crossbeam_channel::Receiver;
    use notify::event::MetadataKind;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// Fixture tree: `fixture/{readme.md, seed.txt, sub/, docs/{notes.txt,
    /// final.pdf, empty_dir}}` — 4 files, 3 directories (`sub` included so
    /// the storm test can rename into a pre-scanned directory).
    fn write_fixture(base: &Path) -> PathBuf {
        let root = base.join("fixture");
        fs::create_dir_all(root.join("docs").join("empty_dir")).unwrap();
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("readme.md"), b"hello").unwrap();
        fs::write(root.join("sub").join("seed.txt"), b"seed").unwrap();
        fs::write(root.join("docs").join("notes.txt"), b"0123456789").unwrap();
        fs::write(root.join("docs").join("final.pdf"), b"x").unwrap();
        root
    }

    fn open_engine(db: &Path, root: &Path, exclusions: Vec<String>) -> Engine {
        Engine::open(
            db,
            EngineOptions {
                volumes: vec![root.to_string_lossy().into_owned()],
                inclusions: Vec::new(),
                exclusions,
            },
        )
        .unwrap()
    }

    /// Scans once and waits for `ScanFinished` so the index starts warm.
    fn scan_once(engine: &Engine) {
        let rx = engine.subscribe();
        engine.start_full_scan();
        loop {
            match rx.recv_timeout(Duration::from_secs(60)).unwrap() {
                EngineEvent::ScanProgress { .. } => continue,
                EngineEvent::ScanFinished { .. } => return,
                other => panic!("unexpected event: {other:?}"),
            }
        }
    }

    /// Polls `f` every 50ms until it returns `Some`, panicking if `budget`
    /// elapses first. Returns the witnessed value.
    fn poll_until<T>(budget: Duration, mut f: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + budget;
        loop {
            if let Some(value) = f() {
                return value;
            }
            assert!(
                Instant::now() < deadline,
                "condition not met within {budget:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn search_total(engine: &Engine, text: &str) -> u64 {
        engine.search(text, 0, 10).total
    }

    /// Recursive count of non-directory entries under `root` (disk truth).
    fn disk_file_count(root: &Path) -> u64 {
        let mut count = 0;
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                let file_type = entry.file_type().unwrap();
                if file_type.is_dir() {
                    stack.push(entry.path());
                } else {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn watcher_single_create_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        assert_eq!(engine.stats().files, 4);
        engine.start_watcher().unwrap();
        let rx = engine.subscribe();

        // Create: poll search until the file appears (brief: <=5s).
        let created = root.join("watched_new.txt");
        fs::write(&created, b"fresh").unwrap();
        let hit = poll_until(Duration::from_secs(5), || {
            let result = engine.search("watched_new", 0, 10);
            (result.total == 1).then(|| result.hits[0].clone())
        });
        assert!(
            hit.path.ends_with("watched_new.txt"),
            "path {hit:?} must end in the file name"
        );
        assert!(!hit.is_dir);

        // Delete: poll search until it disappears (brief: <=5s).
        fs::remove_file(&created).unwrap();
        poll_until(Duration::from_secs(5), || {
            (search_total(&engine, "watched_new") == 0).then_some(())
        });
        assert_eq!(engine.stats().files, 4, "back to the fixture count");

        // The store row is truly gone, not just the hot slot.
        let store = Store::open(&db_path).unwrap();
        assert!(store
            .all_files()
            .unwrap()
            .iter()
            .all(|rec| rec.name != "watched_new.txt"));

        // Each applied batch broadcast FsChanged while we polled.
        let mut fs_changed = 0;
        while let Ok(event) = rx.try_recv() {
            if matches!(event, EngineEvent::FsChanged) {
                fs_changed += 1;
            }
        }
        assert!(fs_changed > 0, "FsChanged must be broadcast per batch");
    }

    #[test]
    fn watcher_rename_updates_path() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();

        fs::rename(
            root.join("docs").join("notes.txt"),
            root.join("docs").join("renamed.txt"),
        )
        .unwrap();

        // The new path appears (with the docs chain intact)...
        let hit = poll_until(Duration::from_secs(5), || {
            let result = engine.search("renamed", 0, 10);
            (result.total == 1).then(|| result.hits[0].clone())
        });
        assert!(
            hit.path.contains("docs"),
            "path {hit:?} keeps the dir chain"
        );
        assert!(hit.path.ends_with("renamed.txt"));

        // ...and the old name is gone from search and from the store.
        poll_until(Duration::from_secs(5), || {
            (search_total(&engine, "notes.txt") == 0).then_some(())
        });
        let store = Store::open(&db_path).unwrap();
        let names: Vec<String> = store
            .all_files()
            .unwrap()
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert!(!names.contains(&"notes.txt".to_string()));
        assert!(names.contains(&"renamed.txt".to_string()));
        assert_eq!(engine.stats().files, 4, "a rename is a move, not an add");
    }

    #[test]
    fn watcher_dir_rename_keeps_descendants() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();

        // A populated tree, created while the watcher runs (each entry
        // arrives as its own event, so the pre-move index is complete).
        let moveme = root.join("moveme");
        fs::create_dir_all(moveme.join("l1").join("l2")).unwrap();
        fs::write(moveme.join("aaa.txt"), b"a").unwrap();
        fs::write(moveme.join("l1").join("bbb.txt"), b"b").unwrap();
        fs::write(moveme.join("l1").join("l2").join("ccc.txt"), b"c").unwrap();
        poll_until(Duration::from_secs(10), || {
            (search_total(&engine, "ccc") == 1).then_some(())
        });

        // THE regression: renaming a populated directory reports only the
        // directory entry itself — children move with zero events. The
        // Remove side purges the whole old subtree, so without an in-batch
        // subtree walk the descendants would vanish from the index until
        // the next rescan.
        fs::rename(&moveme, root.join("moved")).unwrap();

        // Every descendant is searchable at the NEW path (<=10s, brief).
        // The poll matches on the new tail directly: a total==1 hit at the
        // OLD path (pre-rename row) must not satisfy it.
        let sep = std::path::MAIN_SEPARATOR;
        for (text, tail) in [
            ("aaa", format!("moved{sep}aaa.txt")),
            ("bbb", format!("moved{sep}l1{sep}bbb.txt")),
            ("ccc", format!("moved{sep}l1{sep}l2{sep}ccc.txt")),
        ] {
            let hit = poll_until(Duration::from_secs(10), || {
                engine
                    .search(text, 0, 10)
                    .hits
                    .into_iter()
                    .find(|hit| hit.path.ends_with(&tail))
            });
            assert!(
                hit.path.ends_with(&tail),
                "{text} must resolve under the moved dir, got {hit:?}"
            );
        }

        // The old path is gone from search...
        poll_until(Duration::from_secs(10), || {
            (search_total(&engine, "moveme") == 0).then_some(())
        });
        // ...stats equal disk truth (4 fixture files + 3 moved)...
        let disk_files = disk_file_count(&root);
        assert_eq!(disk_files, 7);
        poll_until(Duration::from_secs(10), || {
            (engine.stats().files == disk_files).then_some(())
        });
        // ...and the store holds the new chain with no moveme segment.
        let store = Store::open(&db_path).unwrap();
        let dir_names: Vec<String> = store
            .all_dirs()
            .unwrap()
            .into_iter()
            .map(|(_, _, name)| name)
            .collect();
        assert!(
            !dir_names.contains(&"moveme".to_string()),
            "the old dir segment must be purged"
        );
        for kept in ["moved", "l1", "l2"] {
            assert!(
                dir_names.contains(&kept.to_string()),
                "dir row {kept} must exist at the new path"
            );
        }
    }

    #[test]
    fn watcher_converges_after_event_storm() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();

        // 200 rapid create/rename/delete cycles: even i leaves a survivor in
        // sub/, odd i renames then deletes. End state: 100 storm files.
        for i in 0..200u32 {
            let a = root.join(format!("s{i:03}.txt"));
            fs::write(&a, [i as u8; 8]).unwrap();
            if i % 2 == 0 {
                fs::rename(&a, root.join("sub").join(format!("s{i:03}.txt"))).unwrap();
            } else {
                let b = root.join(format!("t{i:03}.txt"));
                fs::rename(&a, &b).unwrap();
                fs::remove_file(&b).unwrap();
            }
        }

        // Directory lifecycle: a nested tree gets indexed as its own batch,
        // then removed wholesale. The children's events sort AFTER the
        // parent dir's, so this is the convergence proof for the purge's
        // child-slot sweep (without it the children linger in the hot
        // index and stats().files never reaches disk truth). A second
        // populated tree is RENAMED — its descendants ride along with zero
        // child events, so the in-batch subtree walk must re-index them at
        // the new path.
        fs::create_dir_all(root.join("bye").join("inner")).unwrap();
        fs::write(root.join("bye").join("inner").join("gone.txt"), b"g").unwrap();
        fs::write(root.join("bye").join("also.txt"), b"a").unwrap();
        fs::create_dir_all(root.join("mvme").join("deep")).unwrap();
        fs::write(root.join("mvme").join("keep.txt"), b"k").unwrap();
        fs::write(root.join("mvme").join("deep").join("buried.txt"), b"b").unwrap();
        std::thread::sleep(Duration::from_millis(800)); // land as a batch first
        fs::remove_dir_all(root.join("bye")).unwrap();
        fs::rename(root.join("mvme"), root.join("mvdone")).unwrap();

        // After quiesce (brief: <=10s): hot stats equal disk truth.
        let disk_files = disk_file_count(&root);
        assert_eq!(disk_files, 106, "4 fixture + 100 storm + 2 moved files");
        poll_until(Duration::from_secs(10), || {
            (engine.stats().files == disk_files).then_some(())
        });
        // SQLite holds no duplicate rows: the UNIQUE(dir,name) pair count
        // equals the row count, and non-dir rows equal disk truth.
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .unwrap();
        let distinct: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (SELECT dir, name FROM files GROUP BY dir, name)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let file_rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM files WHERE is_dir = 0", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(distinct, rows, "no duplicate (dir,name) rows");
        assert_eq!(file_rows, disk_files as i64, "store non-dir rows == disk");
        assert_eq!(engine.stats().files as i64, file_rows, "hot index == store");

        // Spot-check survivors, deleted names, and the moved tree.
        assert_eq!(search_total(&engine, "s000"), 1, "even i survives in sub/");
        assert_eq!(search_total(&engine, "s001"), 0, "odd i was deleted");
        assert_eq!(search_total(&engine, "t003"), 0, "rename target deleted");
        let buried = engine.search("buried", 0, 10);
        assert_eq!(buried.total, 1, "the moved tree's deep file is indexed");
        assert!(
            buried.hits[0].path.contains("mvdone"),
            "buried.txt must live under the new dir name, got {:?}",
            buried.hits[0].path
        );
        assert_eq!(search_total(&engine, "mvme"), 0, "old dir name is gone");
    }

    #[test]
    fn watcher_ignores_excluded_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        // Excluded both at scan time and in the watcher (same patterns).
        let exclusions = vec!["skipme".to_string()];
        let engine = open_engine(&db_path, &root, exclusions);
        scan_once(&engine);
        assert_eq!(engine.stats().files, 4);
        engine.start_watcher().unwrap();

        // A file under the excluded subtree, created AFTER the scan: the
        // watcher must not apply it.
        fs::create_dir_all(root.join("skipme")).unwrap();
        fs::write(root.join("skipme").join("late.txt"), b"x").unwrap();
        // Positive control proving the watcher is alive and applying.
        fs::write(root.join("keep2.txt"), b"k").unwrap();
        poll_until(Duration::from_secs(5), || {
            (search_total(&engine, "keep2") == 1).then_some(())
        });

        // Give any (wrong) application of the excluded path ample time to
        // land: more than a debounce window after the control appeared.
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(search_total(&engine, "late"), 0, "excluded path ignored");
        let store = Store::open(&db_path).unwrap();
        assert!(
            store
                .all_files()
                .unwrap()
                .iter()
                .all(|rec| rec.name != "late.txt"),
            "no store row for the excluded path either"
        );
    }

    /// Regression: events the matcher FILTERS (here: an excluded subtree)
    /// must not push the debounce deadline out — a quiet window already
    /// open on real ops still closes on time, so the batch applies while
    /// the filtered noise keeps arriving. Before the fix, every filtered
    /// event slid the deadline forward, so a continuous noise stream
    /// starved the pending batch indefinitely.
    #[test]
    fn watcher_filtered_events_do_not_starve_quiet_window() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, vec!["noise".to_string()]);
        scan_once(&engine);
        engine.start_watcher().unwrap();

        // A real op opens the quiet window (~t=0, deadline ~t+500ms).
        let real = root.join("real_op.txt");
        fs::write(&real, b"r").unwrap();
        std::thread::sleep(Duration::from_millis(100)); // let it queue first

        // Filtered noise, written continuously on another thread for 4s —
        // far past the window's close. Every event is a fresh excluded
        // path, so `make_pending` drops them all.
        let noise_dir = root.join("noise");
        fs::create_dir_all(&noise_dir).unwrap();
        let flooding = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let flood_flag = flooding.clone();
        let flood_thread = std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(4);
            let mut i = 0u32;
            while Instant::now() < end {
                fs::write(noise_dir.join(format!("n{i}.tmp")), b"n").unwrap();
                i += 1;
            }
            flood_flag.store(false, std::sync::atomic::Ordering::SeqCst);
        });

        // The real op must land ON TIME (one window, brief: <=2s) — while
        // the flood is STILL RUNNING. Without the deadline fix the batch
        // waits for the flood to end (~4s) and this budget expires first.
        poll_until(Duration::from_secs(2), || {
            (search_total(&engine, "real_op") == 1).then_some(())
        });
        assert!(
            flooding.load(std::sync::atomic::Ordering::SeqCst),
            "the batch must apply while filtered noise is still streaming"
        );

        flood_thread.join().unwrap();
        // Noise stays excluded (ample time after the flood ended).
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(search_total(&engine, "noise"), 0, "noise never indexed");
    }

    /// Liveness under a CONTINUOUS stream of REAL (in-scope) events: the
    /// sliding 500ms quiet window would otherwise never hold on a busy
    /// machine (builds, browser caches — a user-observed freeze of the
    /// capacity map's refresh), so the first pending op must force an
    /// apply within [`MAX_DEFER`] even while the storm keeps raging.
    #[test]
    fn watcher_applies_batch_under_continuous_real_event_storm() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();

        // A storm of real in-scope writes: one file every 100ms, forever
        // (no quiet gap >= QUIET_WINDOW ever occurs while it runs).
        let storm_dir = root.join("storm");
        fs::create_dir_all(&storm_dir).unwrap();
        let storming = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let storm_flag = std::sync::Arc::clone(&storming);
        let storm_root = storm_dir.to_path_buf();
        let storm_thread = std::thread::spawn(move || {
            let mut i = 0u32;
            while storm_flag.load(std::sync::atomic::Ordering::SeqCst) {
                fs::write(storm_root.join(format!("churn{i}.txt")), b"x").unwrap();
                i += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
        });

        // One deliberate file mid-storm: it must become searchable WHILE
        // the storm is still running (cap forces a batch through). Budget
        // MAX_DEFER + quiet-window + generous slack; without the cap this
        // only resolves after the storm ends.
        let marker = root.join("storm_marker.txt");
        fs::write(&marker, b"marker").unwrap();
        // poll_until panics on timeout: the marker MUST appear within the
        // budget while the storm is still running.
        poll_until(Duration::from_secs(MAX_DEFER.as_secs() + 5), || {
            (search_total(&engine, "storm_marker") == 1).then_some(())
        });
        assert!(
            storming.load(std::sync::atomic::Ordering::SeqCst),
            "the storm must still be running (no quiet window to exploit)"
        );

        storming.store(false, std::sync::atomic::Ordering::SeqCst);
        storm_thread.join().unwrap();
    }
    // ---- async subtree walks (latency fix, 2026-11-05) ------------------

    /// WalkQueue mechanics: coalescing (a path already pending keeps its
    /// job), claim-on-pop (a cancelled job is skipped), and
    /// cancel-under-path (a removed dir cancels its own pending walk and
    /// every walk beneath it).

    #[test]
    fn walk_queue_coalesces_claims_and_cancels() {
        let (queue, jobs) = super::WalkQueue::new();
        let job = |p: &str| super::WalkJob {
            path: PathBuf::from(p),
            dir_segments: vec!["C:".to_string()],
            root_idx: 0,
        };
        let b = r"C:\a\b";
        let bc = r"C:\a\b\c";
        assert!(queue.submit(job(b)), "first submit queues");
        assert!(!queue.submit(job(b)), "re-submit coalesces");
        assert!(queue.submit(job(bc)), "distinct path queues");
        // Cancelling the PARENT cancels both the parent walk and the one
        // beneath it; an unrelated walk survives.
        assert!(queue.submit(job(r"C:\other")));
        queue.cancel_under(&PathBuf::from(r"C:\a"));
        assert!(!queue.claim(&PathBuf::from(b)), "cancelled");
        assert!(!queue.claim(&PathBuf::from(bc)), "child cancelled");
        assert!(
            queue.claim(&PathBuf::from(r"C:\other")),
            "unrelated survives"
        );
        // The channel still delivered all three jobs; cancelled ones are
        // skipped by claim, never re-processed.
        assert_eq!(jobs.len(), 3);
    }

    /// 反馈轮21:自反馈过滤对任何路径拼写都成立。Qt 壳交进来的数据库路径
    /// 是 `%APPDATA% + "/com.synso.app/synso.db"`——到数据目录为止是本机
    /// 分隔符,之后是正斜杠;事件路径却全是本机分隔符。按字符串相等比对
    /// 时一条都命中不了:每次提交都让 `-wal`/`-shm` 变成文件事件,事件再
    /// 开下一批,应用开着就永远每半秒一个事务、一次刷新。
    #[test]
    fn self_feedback_filter_matches_a_mixed_separator_db_path() {
        let base = Path::new("C:\\")
            .join("Users")
            .join("a")
            .join("AppData")
            .join("Roaming");
        let data_dir = base.join("com.synso.app");
        // Spelled the way the Qt shell hands it over: native separators up
        // to the data dir, forward slashes from there.
        let mixed = PathBuf::from(format!("{}/com.synso.app/synso.db", base.display()));
        // (Compared as TEXT: `Path` equality already treats both
        // separators alike, which is exactly what the old filter did not.)
        if mixed.to_string_lossy() == data_dir.join("synso.db").to_string_lossy() {
            return; // one separator on this platform: nothing to mix
        }
        let filter = super::self_feedback_filter(&mixed);
        for rel in [
            "synso.db",
            "synso.db-wal",
            "synso.db-shm",
            "synso.db-journal",
            "logs/synso.log",
            "logs/synso.log.1",
            "logs/synso.log.2",
        ] {
            let path = data_dir.join(rel);
            assert!(
                filter.contains(&super::filter_key(&path)),
                "the store's own file is filtered however the db path is spelled: {path:?}"
            );
        }
        // Nothing neighbouring is caught by it.
        for rel in [
            "synso.db.bak",
            "other.db-wal",
            "logs/synso.log.3",
            "logs/other.log",
        ] {
            let path = data_dir.join(rel);
            assert!(
                !filter.contains(&super::filter_key(&path)),
                "{path:?} is not the store's own write"
            );
        }
    }

    /// 反馈轮21:store 自己的写入不能再喂回监听。数据库放在被监听的根
    /// 之下(全盘扫描时它本来就在里面),路径按 Qt 壳的拼法给:探测文件
    /// 落地之后,监听必须安静下来——此前的自反馈环让批次永不停止。
    #[test]
    fn store_writes_never_feed_back_into_the_watcher() {
        let tmp = tempfile::tempdir().unwrap();
        let root = write_fixture(tmp.path());
        let db_path = PathBuf::from(format!("{}/com.synso.app/synso.db", tmp.path().display()));
        std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        // The WHOLE tempdir is watched, database included.
        let engine = open_engine(&db_path, tmp.path(), Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();
        let rx = engine.subscribe();

        fs::write(root.join("probe.txt"), b"p").unwrap();
        poll_until(Duration::from_secs(5), || {
            (search_total(&engine, "probe.txt") == 1).then_some(())
        });
        // Everything the probe caused has landed by now (the debounce caps
        // at MAX_DEFER); what follows may only be other software's noise,
        // never our own commits.
        std::thread::sleep(MAX_DEFER + Duration::from_millis(900));
        while rx.try_recv().is_ok() {}
        assert!(
            rx.recv_timeout(Duration::from_millis(2500)).is_err(),
            "the store's own commits must not open another batch"
        );
    }

    /// A renamed-in populated tree (zero child events — the walk is the
    /// ONLY thing that can index the descendants) still converges with
    /// walks running off the batch path. Regression guard for the async
    /// walker: same guarantee the storm test asserts for its mvme tree.
    #[test]
    fn watcher_moved_tree_descendants_arrive_async() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let root = write_fixture(tmp.path());
        let engine = open_engine(&db_path, &root, Vec::new());
        scan_once(&engine);
        engine.start_watcher().unwrap();

        // Build the tree OUTSIDE the watch root, then rename it in: the
        // OS reports only the directory rename — descendants ride along.
        let outside = tmp.path().join("outside");
        fs::create_dir_all(outside.join("deep")).unwrap();
        fs::write(outside.join("keep.txt"), b"k").unwrap();
        fs::write(outside.join("deep").join("buried.txt"), b"b").unwrap();
        fs::rename(&outside, root.join("mvdone")).unwrap();

        // The small batch makes the dir itself searchable fast; the async
        // walk brings the descendants. Both must converge within budget.
        poll_until(Duration::from_secs(10), || {
            let dir = search_total(&engine, "mvdone");
            let buried = search_total(&engine, "buried");
            (dir == 1 && buried == 1).then_some(())
        });
        let hits = engine.search("buried", 0, 10).hits;
        assert!(
            hits[0].path.contains("mvdone"),
            "descendant indexed under the new dir, got {:?}",
            hits[0].path
        );
    }

    /// A watcher `Ctx` over an already-scanned fixture, plus its walk
    /// queue: lets a test drive `absorb` + `apply_batch` + `walk_one` by
    /// hand with synthetic events — deterministic, no OS event timing.
    fn hand_ctx(tmp: &Path, root: &Path) -> (super::Ctx, Arc<super::WalkQueue>, Receiver<WalkJob>) {
        let mut store = Store::open(&tmp.join("index.db")).unwrap();
        scanner::scan(
            &mut store,
            &scanner::ScanOptions {
                roots: vec![root.to_string_lossy().into_owned()],
                exclusions: Vec::new(),
                inclusions: Vec::new(),
            },
            &|_| {},
        )
        .unwrap();
        let store = Arc::new(std::sync::Mutex::new(store));
        let hot = Arc::new(std::sync::RwLock::new(
            HotIndex::load(&super::lock_unpoisoned(&store)).unwrap(),
        ));
        let ctx = super::Ctx {
            hot: Arc::clone(&hot),
            store: Arc::clone(&store),
            subscribers: Arc::new(std::sync::Mutex::new(Vec::new())),
            batch_wants_store: Arc::new(AtomicBool::new(false)),
            on_upserted_ids: Arc::new(|_ids: &[FileId]| {}),
            matcher: scanner::build_matcher(&[], &[]).unwrap(),
            roots: vec![root.to_path_buf()],
            root_segments: vec![scanner::root_segment(root)],
            db_filter: Vec::new(),
        };
        let (walks, jobs) = super::WalkQueue::new();
        (ctx, walks, jobs)
    }

    fn one_event(kind: EventKind, path: PathBuf) -> NotifyEvent {
        let mut event = NotifyEvent::new(kind);
        event.paths.push(path);
        event
    }

    fn queued_walks(walks: &super::WalkQueue) -> usize {
        super::lock_unpoisoned(&walks.pending).len()
    }

    fn hot_epoch(ctx: &super::Ctx) -> u64 {
        ctx.hot.read().unwrap().epoch()
    }

    /// 反馈轮21:目录「自己变了」不等于「目录到场」。Windows 在目录里
    /// 增删条目时也会为目录本身报一个 Modify(它的写入时间动了);此前
    /// 每个这样的事件都排一次整棵子树重走——桌面 / 临时目录 / 浏览器
    /// 缓存目录每分钟好几次,每次都在 store 锁内重写前 2000 行(实测
    /// 5.8 秒),后面的小批次全排在它后面,新建的文件 3~7 秒才进页面。
    /// 只有「到场」才走:新建、改名进来、原地删了又建,以及索引里从没
    /// 见过的目录。
    #[test]
    fn only_an_arriving_directory_queues_a_subtree_walk() {
        let tmp = tempfile::tempdir().unwrap();
        let root = write_fixture(tmp.path());
        let (ctx, walks, _jobs) = hand_ctx(tmp.path(), &root);
        let docs = root.join("docs");
        let dir_modified = || {
            [
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::WriteTime)),
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
                EventKind::Modify(ModifyKind::Any),
                EventKind::Modify(ModifyKind::Other),
            ]
        };

        // A populated, already indexed directory only changed: its row is
        // refreshed, its subtree is NOT walked again.
        for kind in dir_modified() {
            let before = hot_epoch(&ctx);
            let mut pending = BTreeMap::new();
            assert!(absorb(&ctx, one_event(kind, docs.clone()), &mut pending));
            apply_batch(&ctx, &walks, &mut pending);
            assert_eq!(
                queued_walks(&walks),
                0,
                "a changed directory is not an arrival ({kind:?})"
            );
            assert_ne!(hot_epoch(&ctx), before, "its own row is still refreshed");
        }

        // An arrival — created, renamed in, removed-then-recreated in the
        // same window — queues exactly one walk, and a modify that follows
        // the create inside the window does not erase it.
        let arrivals: Vec<Vec<NotifyEvent>> = vec![
            vec![one_event(
                EventKind::Create(notify::event::CreateKind::Folder),
                docs.clone(),
            )],
            vec![one_event(
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                docs.clone(),
            )],
            vec![
                one_event(
                    EventKind::Remove(notify::event::RemoveKind::Folder),
                    docs.clone(),
                ),
                one_event(
                    EventKind::Create(notify::event::CreateKind::Folder),
                    docs.clone(),
                ),
            ],
            vec![
                one_event(
                    EventKind::Create(notify::event::CreateKind::Folder),
                    docs.clone(),
                ),
                one_event(
                    EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any)),
                    docs.clone(),
                ),
            ],
        ];
        for events in arrivals {
            let mut pending = BTreeMap::new();
            for event in events {
                assert!(absorb(&ctx, event, &mut pending));
            }
            apply_batch(&ctx, &walks, &mut pending);
            assert_eq!(queued_walks(&walks), 1, "an arrival queues its walk");
            walks.pending.lock().unwrap().clear();
        }

        // A directory the index has never seen (created while nothing was
        // watching, first heard of through a plain modify) IS an arrival.
        fs::create_dir_all(root.join("late_dir").join("inner")).unwrap();
        let mut pending = BTreeMap::new();
        assert!(absorb(
            &ctx,
            one_event(
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::WriteTime)),
                root.join("late_dir"),
            ),
            &mut pending
        ));
        apply_batch(&ctx, &walks, &mut pending);
        assert_eq!(
            queued_walks(&walks),
            1,
            "an unknown directory is walked on first sight"
        );
    }

    /// 反馈轮21:子树重走 = 先无锁读盘,再一次事务提交,再回放热索引。
    /// 此前读盘和逐行自动提交一起压在 store 锁内(2000 行实测 5.8 秒,
    /// 几乎全是每行一次 WAL 同步)。后代必须全部落地到正确的目录链上,
    /// 并对外广播一次 FsChanged。
    #[test]
    fn subtree_walk_lands_every_descendant_and_broadcasts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = write_fixture(tmp.path());
        let (ctx, walks, jobs) = hand_ctx(tmp.path(), &root);
        let (tx, rx) = crossbeam_channel::unbounded();
        super::lock_unpoisoned(&ctx.subscribers).push(tx);

        // Built after the scan: the index has never seen this tree.
        let tree = root.join("moved_in");
        fs::create_dir_all(tree.join("a").join("b")).unwrap();
        fs::write(tree.join("top.txt"), b"t").unwrap();
        fs::write(tree.join("a").join("mid.txt"), b"m").unwrap();
        fs::write(tree.join("a").join("b").join("buried.txt"), b"b").unwrap();
        let mut pending = BTreeMap::new();
        assert!(absorb(
            &ctx,
            one_event(
                EventKind::Create(notify::event::CreateKind::Folder),
                tree.clone(),
            ),
            &mut pending
        ));
        apply_batch(&ctx, &walks, &mut pending);

        let job = jobs.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(walks.claim(&job.path), "the queued walk is claimed once");
        super::walk_one(&ctx, &walks, &job);

        let hot = ctx.hot.read().unwrap();
        for rel in [
            "moved_in",
            "moved_in/top.txt",
            "moved_in/a",
            "moved_in/a/mid.txt",
            "moved_in/a/b",
            "moved_in/a/b/buried.txt",
        ] {
            let path = format!("fixture/{rel}");
            assert!(
                hot.id_of_path(&path).is_some(),
                "descendant indexed under the new dir: {path:?}"
            );
        }
        drop(hot);
        let store = super::lock_unpoisoned(&ctx.store);
        let rows: Vec<String> = store
            .all_files()
            .unwrap()
            .into_iter()
            .map(|rec| rec.name)
            .collect();
        for name in ["top.txt", "mid.txt", "buried.txt"] {
            assert!(rows.iter().any(|row| row == name), "{name} persisted");
        }
        drop(store);
        // Two broadcasts and no more: the batch that indexed the dir row,
        // then the walk once its rows landed.
        let mut broadcasts = Vec::new();
        while let Ok(event) = rx.try_recv() {
            broadcasts.push(event);
        }
        assert_eq!(broadcasts.len(), 2, "one for the batch, one for the walk");
        assert!(broadcasts
            .iter()
            .all(|event| matches!(event, EngineEvent::FsChanged)));
    }
}
