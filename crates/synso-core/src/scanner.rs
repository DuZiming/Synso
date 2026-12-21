//! Full-scan walker: parallel jwalk traversal feeding a single sequential
//! `Store` writer, with globset-based exclusions and a reparse-point guard
//! (symlinks/junctions are neither indexed nor descended, so the walk stays
//! acyclic on every platform).
//!
//! On Windows every root is traversed through its `\\?\`-verbatim form so
//! the walk is immune to the 260-char MAX_PATH limit on hosts without
//! LongPathsEnabled; user-visible paths (exclusion matching, dirs-table
//! segments) keep their ordinary spelling.
//!
//! Threading shape: jwalk's worker threads only read directories, prune
//! excluded/reparse-point children and prefetch metadata into each entry's
//! `client_state`; they never touch [`Store`] (which is `&mut`, not `Sync`).
//! The calling thread drains the iterator and upserts records sequentially.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use globset::{GlobBuilder, GlobSet};
use jwalk::WalkDirGeneric;

use crate::model::FileRecord;
use crate::store::Store;
use crate::{Result, SynsoError};

/// Records per progress batch. The progress closure is invoked with the
/// files-done count after every full batch and once more at the end of the
/// scan (the total is unknown during a walk, so batches are the only unit).
const PROGRESS_BATCH: usize = 1000;

/// Contention recovery for the batch flush (see `flush_batch`): how many
/// BUSY retries and how long each waits. A live conflicting write is one
/// small transaction, so a handful of short waits covers it.
const BUSY_RETRIES: usize = 10;
const BUSY_BACKOFF: Duration = Duration::from_millis(25);

/// What to scan. Empty `roots` means "all fixed local volumes"
/// (see [`crate::volumes::fixed_volumes`]). `exclusions` are globset
/// patterns matched against the forward-slash full path and against every
/// individual path segment, so `node_modules` excludes a directory of that
/// name anywhere in the tree. A match prunes the whole subtree. An empty
/// list indexes everything EXCEPT the system exclusion every matcher
/// carries (`build_matcher`'s `$Recycle.Bin` hard rule, Task 9).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanOptions {
    pub roots: Vec<String>,
    pub exclusions: Vec<String>,
    /// 反馈轮19#3:白名单(包含优先)——路径或任一段名命中即压过
    /// 黑名单与云目录内置规则(回收站除外,永不放行)。
    pub inclusions: Vec<String>,
}

/// Aggregate outcome of one full scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanStats {
    pub files: u64,
    pub dirs: u64,
    pub errors: u64,
}

/// Walks every root (all fixed volumes when `opts.roots` is empty) and
/// upserts what it finds into `store`. Filesystem errors are counted in
/// [`ScanStats::errors`] and never abort the scan; store errors are
/// returned. `progress` receives the files-done count after every
/// [`PROGRESS_BATCH`] records and once at the end.
///
/// On Windows, traversal uses the `\\?\`-verbatim form of each root (see
/// [`traversal_root`]) while exclusion matching and the `dirs` table keep
/// the ordinary, non-verbatim spelling.
pub fn scan(store: &mut Store, opts: &ScanOptions, progress: &dyn Fn(u64)) -> Result<ScanStats> {
    let matcher = build_matcher(&opts.exclusions, &opts.inclusions)?;
    let roots = effective_roots(&opts.roots);
    let mut stats = ScanStats::default();
    // (dir segments, record) pairs buffered from the walk; upserted on the
    // calling thread in batches so walker output never blocks on the store.
    let mut batch: Vec<(Vec<String>, FileRecord)> = Vec::with_capacity(PROGRESS_BATCH);

    for root in &roots {
        let root_path = PathBuf::from(root);
        // Traversal form (verbatim on Windows, identical elsewhere);
        // user-visible spelling below stays non-verbatim.
        let walk_root = traversal_root(&root_path);
        let root_segment = root_segment(&root_path);

        // The root entry itself is never indexed. A reparse-point root
        // (symlink/junction) would undermine the acyclicity guarantee, so
        // such roots are skipped and counted as errors; an excluded root is
        // skipped silently (that is caller intent, not a failure).
        if excluded(&matcher, &root_path, &root_path) {
            continue;
        }
        if is_reparse_point(&walk_root) {
            stats.errors += 1;
            continue;
        }

        let walker = WalkDirGeneric::<((), Option<Metadata>)>::new(walk_root.clone())
            // Serial walk (user requirement): jwalk's default rayon pool
            // stats directories on EVERY core and maxed out the CPU on the
            // target machine. The walk is IO-bound, so a single thread costs
            // throughput but not correctness; revisit (or make configurable)
            // if full-volume scan duration becomes the bottleneck.
            .parallelism(jwalk::Parallelism::Serial)
            .follow_links(false)
            .min_depth(1)
            .process_read_dir({
                let matcher = matcher.clone();
                let walker_root = walk_root.clone();
                move |_depth, _path, _read_dir_state, children| {
                    // Prune excluded subtrees and reparse points. Removing a
                    // directory here also stops jwalk from descending into
                    // it, which is what makes junction cycles impossible.
                    // Prune excluded subtrees, reparse points and cloud
                    // placeholders (反馈轮18#3:云盘占位不索引不下钻).
                    // Removing a directory here also stops jwalk from
                    // descending into it, which is what makes junction
                    // cycles impossible.
                    children.retain(|child| match child {
                        // Keep read errors so the main loop can count them.
                        Err(_) => true,
                        Ok(entry) => {
                            let path = entry.path();
                            !excluded(&matcher, &path, &walker_root)
                                && !entry.file_type().is_symlink()
                                && !has_reparse_attr(&path)
                                && !has_cloud_placeholder_attr(&path)
                        }
                    });
                    // Prefetch metadata on the walker threads; the calling
                    // thread only upserts (it owns the store).
                    for entry in children.iter_mut().flatten() {
                        entry.client_state = entry.path().symlink_metadata().ok();
                    }
                }
            });

        for entry in walker {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    stats.errors += 1;
                    continue;
                }
            };
            // Defense in depth for the reparse guard above; `file_type` was
            // copied from the directory listing, so this is free.
            if entry.file_type().is_symlink() {
                continue;
            }

            let path = entry.path();
            let rel = match path.strip_prefix(&walk_root) {
                Ok(rel) => rel,
                Err(_) => {
                    stats.errors += 1;
                    continue;
                }
            };
            let Some(name) = rel.file_name().and_then(|n| n.to_str()) else {
                stats.errors += 1; // non-UTF-8 names cannot be stored as TEXT
                continue;
            };
            let Some(meta) = entry.client_state.as_ref() else {
                stats.errors += 1; // stat failed (vanished/unreadable)
                continue;
            };
            let is_dir = entry.file_type().is_dir();

            let mut segments = Vec::with_capacity(entry.depth + 1);
            segments.push(root_segment.clone());
            if let Some(parent) = rel.parent() {
                let mut all_utf8 = true;
                for component in parent.components() {
                    match component.as_os_str().to_str() {
                        Some(segment) => segments.push(segment.to_string()),
                        None => {
                            all_utf8 = false;
                            break;
                        }
                    }
                }
                if !all_utf8 {
                    stats.errors += 1;
                    continue;
                }
            }

            if is_dir {
                stats.dirs += 1;
            } else {
                stats.files += 1;
            }
            batch.push((segments, new_record(name, meta, is_dir)));

            if batch.len() >= PROGRESS_BATCH {
                flush_batch(store, &mut batch)?;
                progress(stats.files);
            }
        }
    }

    flush_batch(store, &mut batch)?;
    progress(stats.files);
    Ok(stats)
}

/// One indexed entry's [`FileRecord`] from prefetched metadata — the
/// shared construction for the full scan and the watcher's subtree walk
/// (directories record size 0; unavailable timestamps become 0; hashes and
/// pinyin are filled in elsewhere: dedup later, the store at upsert).
pub(crate) fn new_record(name: &str, meta: &Metadata, is_dir: bool) -> FileRecord {
    FileRecord {
        id: 0,
        parent: 0,
        name: name.to_string(),
        size: if is_dir { 0 } else { meta.len() },
        mtime: unix_secs(meta.modified()),
        ctime: unix_secs(meta.created()),
        atime: unix_secs(meta.accessed()),
        ext_id: 0,
        is_dir,
        hash_first: None,
        hash_full: None,
        // Pinyin keys are store-assigned at upsert time; the scanner never
        // computes them itself.
        py_full: String::new(),
        py_init: String::new(),
    }
}

/// Collects the DESCENDANTS of `dir` (never `dir` itself) as
/// `(dir segments, record)` pairs ready for [`flush_batch`], applying the
/// exact conventions of [`scan`]: the exclusion patterns prune whole
/// subtrees, symlinks/reparse points are neither indexed nor descended
/// (so the walk stays acyclic), directories record size 0, and each
/// descendant's `dirs` chain is `dir_segments` — the chain of `dir`
/// itself, root segment first — extended by its relative path components.
///
/// Disk only — no store, no lock (反馈轮21). The caller commits what it
/// collected afterwards; until then every record is un-stored (`id` 0).
///
/// Watcher-only today (Task 8): a created or renamed-in directory arrives
/// as a single event — ReadDirectoryChangesW/inotify report just the
/// directory entry, children generate no events — so the batch must walk
/// what moved inside it. It used to walk AND upsert under the store lock
/// the caller held for its batch, one autocommit per row; that is now two
/// halves, read here and commit in [`flush_batch`] (one transaction), so
/// a walk never parks the writer for the length of a disk read. Non-purging
/// by design: purging belongs to the rescan path. FS errors are counted in
/// [`ScanStats::errors`] and never abort the walk.
pub(crate) fn collect_subtree(
    dir: &Path,
    dir_segments: &[String],
    root: &Path,
    matcher: &ScanMatcher,
    row_cap: usize,
) -> (ScanStats, Vec<(Vec<String>, FileRecord)>) {
    let mut stats = ScanStats::default();
    let mut batch: Vec<(Vec<String>, FileRecord)> = Vec::with_capacity(PROGRESS_BATCH);
    // Nothing sane to walk under a reparse point (cycle risk); the entry
    // itself was already indexed from its event, and the accepted
    // junction corner self-heals at the next rescan.
    if is_reparse_point(dir) {
        stats.errors += 1;
        return (stats, batch);
    }

    let walker = WalkDirGeneric::<((), Option<Metadata>)>::new(dir)
        // Same serial-walk requirement as `scan` (see the comment there).
        .parallelism(jwalk::Parallelism::Serial)
        .follow_links(false)
        .min_depth(1)
        .process_read_dir({
            let matcher = matcher.clone();
            let root = root.to_path_buf();
            move |_depth, _path, _read_dir_state, children| {
                // Same pruning as `scan`: excluded subtrees, reparse points
                // and cloud placeholders (反馈轮18#3) never yield, which is
                // what bounds the walk and keeps it out of junction cycles.
                children.retain(|child| match child {
                    // Keep read errors so the main loop can count them.
                    Err(_) => true,
                    Ok(entry) => {
                        let path = entry.path();
                        !excluded(&matcher, &path, &root)
                            && !entry.file_type().is_symlink()
                            && !has_reparse_attr(&path)
                            && !has_cloud_placeholder_attr(&path)
                    }
                });
                // Prefetch metadata on the walker threads; the calling
                // thread only upserts (it owns the store).
                for entry in children.iter_mut().flatten() {
                    entry.client_state = entry.path().symlink_metadata().ok();
                }
            }
        });

    for entry in walker {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                stats.errors += 1;
                continue;
            }
        };
        // Defense in depth for the reparse guard above.
        if entry.file_type().is_symlink() {
            continue;
        }

        let path = entry.path();
        let rel = match path.strip_prefix(dir) {
            Ok(rel) => rel,
            Err(_) => {
                stats.errors += 1;
                continue;
            }
        };
        let Some(name) = rel.file_name().and_then(|n| n.to_str()) else {
            stats.errors += 1; // non-UTF-8 names cannot be stored as TEXT
            continue;
        };
        let Some(meta) = entry.client_state.as_ref() else {
            stats.errors += 1; // stat failed (vanished/unreadable)
            continue;
        };
        let is_dir = entry.file_type().is_dir();

        let mut segments = Vec::with_capacity(dir_segments.len() + entry.depth + 1);
        segments.extend_from_slice(dir_segments);
        if let Some(parent) = rel.parent() {
            let mut all_utf8 = true;
            for component in parent.components() {
                match component.as_os_str().to_str() {
                    Some(segment) => segments.push(segment.to_string()),
                    None => {
                        all_utf8 = false;
                        break;
                    }
                }
            }
            if !all_utf8 {
                stats.errors += 1;
                continue;
            }
        }

        if is_dir {
            stats.dirs += 1;
        } else {
            stats.files += 1;
        }
        batch.push((segments, new_record(name, meta, is_dir)));

        // Walk-size cap (2026-11-05): a churning tree (a build's target/,
        // %TEMP%, a browser cache) can hold six figures of rows — a
        // watcher walk of it monopolizes the store lock for minutes. Stop
        // at `row_cap`; the caller logs and defers the rest to the next
        // rescan (and the tree's own child events index the active parts
        // anyway). Exact-cap trees report "capped" spuriously — a log
        // line, never a behavior difference.
        if (stats.files + stats.dirs) as usize >= row_cap {
            break;
        }
    }

    (stats, batch)
}

/// Upserts and clears one buffered batch on the calling thread.
/// One flush = ONE transaction: the batch's upserts commit atomically
/// (crash mid-batch loses at most this batch's rows — the engine's
/// half-finished-scan reconciliation story is batch-granular anyway), and
/// the journal churn is amortized over the batch instead of paid per file.
/// Task 20 measurement: per-row autocommit put a 100k-file first scan at
/// ~113 files/s on this machine — journal create/commit/delete per row,
/// further taxed by on-access scanning — against the 3300 files/s budget;
/// the single transaction per 1000-row batch is the fix.
pub(crate) fn flush_batch(store: &mut Store, batch: &mut Vec<(Vec<String>, FileRecord)>) -> Result<()> {
    if batch.is_empty() {
        return Ok(());
    }
    commit_rows(store, batch)?;
    batch.clear();
    Ok(())
}

/// Commits a collected subtree walk (反馈轮21) and hands its rows back AS
/// PERSISTED — `id`, `parent`, `ext_id` and the pinyin keys filled in —
/// for the walker's hot-index replay. The whole walk is ONE transaction;
/// it used to be one autocommit per row under the store lock (a WAL sync
/// each), which is where a capped 2000-row walk got its 5.8 seconds.
pub(crate) fn commit_subtree(
    store: &mut Store,
    rows: Vec<(Vec<String>, FileRecord)>,
) -> Result<Vec<FileRecord>> {
    let mut rows = rows;
    commit_rows(store, &mut rows)?;
    Ok(rows.into_iter().map(|(_, rec)| rec).collect())
}

/// The body of [`flush_batch`] and [`commit_subtree`]: every row of
/// `batch` upserted in ONE transaction, each record filled with its stored
/// values. The caller owns the buffer — it is left intact either way.
fn commit_rows(store: &mut Store, batch: &mut [(Vec<String>, FileRecord)]) -> Result<()> {
    let scan_gen = store.current_scan_generation();
    // A batch's whole upsert set re-runs on contention: the transaction
    // rolls back atomically, so a retry starts from a clean slate (the
    // batch is only drained after the commit below succeeded).
    let mut attempt = 0usize;
    loop {
        let tx = store.conn_mut().transaction()?;
        let mut failure = None;
        for (segments, rec) in batch.iter_mut() {
            let dir_path: Vec<&str> = segments.iter().map(String::as_str).collect();
            if let Err(err) = crate::store::upsert_file_on(&tx, scan_gen, &dir_path, rec) {
                failure = Some(err);
                break;
            }
        }
        if failure.is_none() {
            if let Err(err) = tx.commit() {
                failure = Some(err.into());
            }
        }
        match failure {
            None => return Ok(()),
            Some(err) if is_busy(&err) && attempt < BUSY_RETRIES => {
                // The transaction drops here (rolled back). Another
                // process's writer held the WAL write lock while this
                // read snapshot tried to upgrade — SQLite returns BUSY
                // IMMEDIATELY for that upgrade without consulting the
                // busy timeout, so a short backoff-and-retry is the only
                // recovery. A live contention window is microseconds
                // (one small write transaction); a dead-engine writer
                // (tests opening engines back to back) is the same shape.
                attempt += 1;
                std::thread::sleep(BUSY_BACKOFF);
            }
            Some(err) => return Err(err),
        }
    }
}

/// True for SQLite BUSY-class failures: `SQLITE_BUSY` and
/// `SQLITE_BUSY_SNAPSHOT` — the lock-contention errors whose recovery is
/// "the other writer finished; do it again".
fn is_busy(err: &SynsoError) -> bool {
    use rusqlite::ffi::{SQLITE_BUSY, SQLITE_BUSY_SNAPSHOT};
    matches!(
        err,
        SynsoError::Db(rusqlite::Error::SqliteFailure(ffi_err, _))
            if ffi_err.extended_code == SQLITE_BUSY || ffi_err.extended_code == SQLITE_BUSY_SNAPSHOT
    )
}

/// `opts.roots`, or the mount points of all fixed volumes when empty.
/// Public so the engine resolves the exact same effective roots when it
/// purges each root's index subtree before a rescan.
pub fn effective_roots(roots: &[String]) -> Vec<String> {
    if roots.is_empty() {
        crate::volumes::fixed_volumes()
            .into_iter()
            .map(|volume| volume.path)
            .collect()
    } else {
        roots.to_vec()
    }
}

/// The system-level exclusion appended to EVERY matcher (`build_matcher`
/// is the single factory for the scan and the watcher alike): any path
/// segment named `$Recycle.Bin` — in ANY casing, on every platform —
/// prunes its whole subtree. Case-insensitive even where user patterns
/// are not (`cfg!(windows)` above): Windows volumes create the folder
/// variously as `$Recycle.Bin` / `$RECYCLE.BIN` (its per-user SID
/// children hold the deleted content), and recycle-bin content is system
/// data no user index should ever carry — the same rule the dedup
/// candidate loader applies by name (`dedup.rs`'s `RECYCLE_BIN_DIR`).
/// A bare segment pattern reaches `excluded`'s per-segment check, so it
/// matches the folder at any depth exactly like a user's bare
/// `node_modules`.
const RECYCLE_BIN_PATTERN: &str = "$Recycle.Bin";

/// 反馈轮18#3:云同步盘目录名硬规则(与回收站同一机制、同一匹配方式——
/// 裸段名、任意深度、大小写不敏感)。WPS 云盘(WPSDrive / WPS Cloud
/// Files)、OneDrive、iCloudDrive 在 NTFS 上就是普通目录(2026-12-13 实测
/// 用户机:属性 0x10,无重解析点、无云占位标记),属性过滤抓不到;
/// 百度网盘等新版用云占位符的由 `has_reparse_attr` 的 RECALL 属性剪。
/// 代价:任何同名目录都不入库——这些名字属于同步盘根目录约定,误伤面
/// 可接受;用户真把本地工作目录起成这些名字属于极端情形。
const CLOUD_DIR_PATTERNS: [&str; 4] = ["WPSDrive", "WPS Cloud Files", "OneDrive", "iCloudDrive"];

/// Compiles the exclusion patterns plus the system-level
/// [`RECYCLE_BIN_PATTERN`] hard rule. The user patterns keep their own
/// semantics (case-insensitive on Windows, case-sensitive elsewhere);
/// the hard rule is always case-insensitive. `pub(crate)`: the watcher
/// (Task 8) compiles the same matcher so events under excluded paths —
/// the recycle bin included, automatically — are ignored exactly like
/// the scan prunes them.
/// 反馈轮19#3:扫描匹配器——黑名单(用户规则 + 云目录内置规则)、
/// 白名单(包含优先)与回收站硬规则(永不放行)三合一。watcher 与
/// 全量扫描共用,保证事件路径与扫描剪枝同一套语义。
#[derive(Clone)]
pub(crate) struct ScanMatcher {
    /// 用户黑名单 + 云目录内置规则;白名单可压过。
    black: GlobSet,
    /// 用户白名单;命中即放行(回收站除外)。
    white: GlobSet,
    /// 回收站硬规则,白名单也不放行(那是已删除内容)。
    recycle: GlobSet,
}

/// Compiles the exclusion patterns plus the system-level
/// [`RECYCLE_BIN_PATTERN`] hard rule. The user patterns keep their own
/// semantics (case-insensitive on Windows, case-sensitive elsewhere);
/// the hard rule is always case-insensitive. `pub(crate)`: the watcher
/// (Task 8) compiles the same matcher so events under excluded paths —
/// the recycle bin included, automatically — are ignored exactly like
/// the scan prunes them.
pub(crate) fn build_matcher(patterns: &[String], whitelist: &[String]) -> Result<ScanMatcher> {
    let mut builder = GlobSet::builder();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern)
            .case_insensitive(cfg!(windows))
            .build()
            .map_err(|err| {
                SynsoError::InvalidPattern(format!("bad exclusion pattern {pattern:?}: {err}"))
            })?;
        builder.add(glob);
    }
    // 反馈轮18#3:云同步盘目录同样硬剪(见 CLOUD_DIR_PATTERNS 注释;
    // 反馈轮19#3:白名单可压过——真想把 OneDrive 收进来的用户自己加白)。
    for pattern in CLOUD_DIR_PATTERNS {
        let cloud = GlobBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .map_err(|err| {
                SynsoError::InvalidPattern(format!("bad cloud-dir rule {pattern:?}: {err}"))
            })?;
        builder.add(cloud);
    }
    let black = builder
        .build()
        .map_err(|err| SynsoError::InvalidPattern(format!("bad exclusion patterns: {err}")))?;
    // Hard rule (Task 9): recycle-bin content never enters the index —
    // scan or watcher reconcile, regardless of the caller's patterns
    // (and regardless of the whitelist).
    let recycle = GlobSet::builder()
        .add(
            GlobBuilder::new(RECYCLE_BIN_PATTERN)
                .case_insensitive(true)
                .build()
                .map_err(|err| SynsoError::InvalidPattern(format!("bad recycle-bin rule: {err}")))?,
        )
        .build()
        .map_err(|err| SynsoError::InvalidPattern(format!("bad recycle-bin rule: {err}")))?;
    let mut white_builder = GlobSet::builder();
    for pattern in whitelist {
        let glob = GlobBuilder::new(pattern)
            .case_insensitive(cfg!(windows))
            .build()
            .map_err(|err| {
                SynsoError::InvalidPattern(format!("bad inclusion pattern {pattern:?}: {err}"))
            })?;
        white_builder.add(glob);
    }
    let white = white_builder
        .build()
        .map_err(|err| SynsoError::InvalidPattern(format!("bad inclusion patterns: {err}")))?;
    Ok(ScanMatcher { black, white, recycle })
}

/// Exclusion test for one path: globset patterns are matched against the
/// forward-slash absolute path, the forward-slash path relative to the scan
/// root, and each individual relative path segment (so a bare
/// `node_modules` pattern prunes directories of that name at any depth).
/// Both paths are reduced to their ordinary (non-verbatim) spelling first,
/// since patterns are written against paths like `C:/...`, never `\\?\...`.
///
/// 反馈轮19#3:白名单用同一套三路匹配(全路径/相对路径/段名),命中即
/// 放行——黑名单与云目录内置规则都被压过;回收站除外,永不放行。
///
/// `pub(crate)`: the watcher (Task 8) applies the same test to event paths.
pub(crate) fn excluded(matcher: &ScanMatcher, abs: &Path, root: &Path) -> bool {
    let abs = strip_verbatim_prefix(abs);
    let root = strip_verbatim_prefix(root);
    let abs_str = abs.to_string_lossy().replace('\\', "/");
    let rel = abs.strip_prefix(&root).ok();
    let rel_str = rel
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let hit = |set: &GlobSet| {
        set.is_match(&abs_str)
            || (!rel_str.is_empty() && set.is_match(&rel_str))
            || rel.is_some_and(|rel| {
                rel.components()
                    .any(|segment| set.is_match(&*segment.as_os_str().to_string_lossy()))
            })
    };
    if hit(&matcher.recycle) {
        return true;
    }
    if hit(&matcher.white) {
        return false;
    }
    hit(&matcher.black)
}

/// The single `dirs`-table segment representing the scan root itself:
/// entries directly under the root live in this directory row. Uses the
/// final path component when there is one (`C:\data` -> `data`), otherwise
/// the trimmed root string (`C:\` -> `C:`, `/` -> `/`); verbatim prefixes
/// are stripped first so segments stay clean (`C:`, not `\\?\C:`).
///
/// Callers should pass non-overlapping roots: two roots sharing a final
/// path component (e.g. `C:\a` and `D:\a`) merge into the same `dirs`
/// branch.
///
/// Public because the engine reuses this to compute the subtree it purges
/// from the index before rescanning a root (`delete_subtree(&[segment])`).
pub fn root_segment(root: &Path) -> String {
    let clean = strip_verbatim_prefix(root);
    if let Some(name) = clean.file_name() {
        return name.to_string_lossy().into_owned();
    }
    let full = clean.to_string_lossy();
    let trimmed = full.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        full.into_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Traversal form of a scan root: on Windows the `\\?\`-verbatim path
/// (`\\?\C:\...`, UNC `\\server\share\...` -> `\\?\UNC\server\share\...`)
/// so directory reads and stats are not bound by the 260-char MAX_PATH
/// limit on hosts without LongPathsEnabled. Already-verbatim and relative
/// roots are returned unchanged (verbatim paths must be absolute).
#[cfg(windows)]
fn traversal_root(root: &Path) -> PathBuf {
    let original = root.to_string_lossy();
    if original.starts_with(r"\\?\") || !root.is_absolute() {
        return root.to_path_buf();
    }
    // The verbatim prefix turns off Win32 path malleability, so spell the
    // path with backslashes explicitly.
    let normalized = original.replace('/', r"\");
    if let Some(rest) = normalized.strip_prefix(r"\\") {
        PathBuf::from(format!(r"\\?\UNC\{rest}"))
    } else {
        PathBuf::from(format!(r"\\?\{normalized}"))
    }
}

#[cfg(not(windows))]
fn traversal_root(root: &Path) -> PathBuf {
    root.to_path_buf()
}

/// Removes a `\\?\` / `\\?\UNC\` verbatim prefix, yielding the ordinary
/// path spelling used for glob matching and `dirs`-table segments.
#[cfg(windows)]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest.to_owned())
    } else {
        path.to_path_buf()
    }
}

#[cfg(not(windows))]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// Unix-epoch seconds for a stat timestamp; 0 when unavailable (pre-epoch
/// times or unsupported fields, e.g. `created` on some Linux filesystems).
/// `pub(crate)`: the watcher (Task 8) stats fresh records the same way.
pub(crate) fn unix_secs(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs() as i64)
}

/// True for cloud-placeholder attribute bits:
/// `FILE_ATTRIBUTE_OFFLINE` (0x1000) or
/// `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (0x400000). Consumed by dedup
/// (Task 9) so placeholders are never read; the scanner itself does not
/// use it — placeholders are indexed like any other file.
pub fn is_placeholder_attr(attrs: u32) -> bool {
    attrs & (0x1000 | 0x400000) != 0
}

/// Raw Windows attribute bits of `path` via `GetFileAttributesW`, or `None`
/// when the path cannot be statted (vanished mid-walk, inaccessible).
/// Shared by the scanner's reparse guard and dedup's placeholder skip
/// (Task 9), so both agree on one attribute source.
#[cfg(windows)]
pub(crate) fn file_attributes(path: &Path) -> Option<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let attrs = unsafe { GetFileAttributesW(PCWSTR::from_raw(wide.as_ptr())) };
    (attrs != INVALID_FILE_ATTRIBUTES).then_some(attrs)
}

/// Non-Windows stand-in: no cloud-placeholder concept, zero attribute bits
/// (`is_placeholder_attr(0)` is false, so nothing is ever skipped as one).
#[cfg(not(windows))]
pub(crate) fn file_attributes(_path: &Path) -> Option<u32> {
    Some(0)
}

/// True when `path` itself is a symlink/junction, using stat metadata.
fn is_reparse_point(path: &Path) -> bool {
    has_reparse_attr(path)
        || path
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
}

/// True when `path` carries `FILE_ATTRIBUTE_REPARSE_POINT` (0x400):
/// symlink, junction, mount point or app-exec link, queried through
/// [`file_attributes`]. An unreadable path (vanished mid-scan) reports
/// false and is later counted as an error when its metadata prefetch fails.
#[cfg(windows)]
fn has_reparse_attr(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

    file_attributes(path).is_some_and(|attrs| attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0)
}

/// 反馈轮18#3:云占位属性——重解析点之外,还要剪云盘占位符
/// (OneDrive/百度网盘新版等的 RECALL_ON_OPEN / RECALL_ON_DATA_ACCESS,
/// 以及 HSM 的 OFFLINE)。占位目录会被整个剪掉(不下钻,也不入库);
/// `GetFileAttributesW` 只读属性不触发下载,不会把云文件拉到本地。
#[cfg(windows)]
fn has_cloud_placeholder_attr(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN,
    };

    file_attributes(path).is_some_and(|attrs| {
        attrs
            & (FILE_ATTRIBUTE_RECALL_ON_OPEN.0
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
                | FILE_ATTRIBUTE_OFFLINE.0)
            != 0
    })
}

#[cfg(not(windows))]
fn has_cloud_placeholder_attr(_path: &Path) -> bool {
    // 非 Windows 无云占位概念(见 file_attributes 的替身)。
    false
}

#[cfg(not(windows))]
fn has_reparse_attr(_path: &Path) -> bool {
    // std's `is_symlink()` covers the only reparse mechanism here.
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use rusqlite::Connection;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::UNIX_EPOCH;

    /// The watcher's walk-size cap stops a churning monster tree (%TEMP%
    /// measured at 108k rows / 89s under the store lock) at `row_cap`
    /// rows — the exact count, never more (2026-11-05). 反馈轮21: the walk
    /// is collect-then-commit — collecting touches no store, one
    /// [`flush_batch`] lands the rows under their dir chain, and a re-walk
    /// of the same tree updates in place instead of duplicating.
    #[test]
    fn collect_subtree_stops_at_row_cap_and_commits_in_one_flush() {
        let (tmp, _db, mut store) = test_store();
        let root = tmp.path().join("tree");
        fs::create_dir_all(&root).unwrap();
        for i in 0..8 {
            fs::write(root.join(format!("f{i}.txt")), b"x").unwrap();
        }
        // No user patterns — but `build_matcher` always appends the
        // `$Recycle.Bin` hard rule (Task 9), which this fixture (plain
        // `f*.txt` under `tree/`) never trips; the cap counts still hold.
        let matcher = build_matcher(&[], &[]).unwrap();
        let (stats, rows) =
            collect_subtree(&root, &["tree".to_string()], tmp.path(), &matcher, 3);
        assert_eq!(rows.len(), 3, "the walk stops at the cap");
        assert_eq!(stats.files, 3, "stats agree with what was collected");
        assert!(
            rows.iter().all(|(_, rec)| rec.id == 0),
            "collecting is disk-only: nothing is stored yet"
        );
        assert_eq!(store.all_files().unwrap().len(), 0);
        let persisted = commit_subtree(&mut store, rows).unwrap();
        assert_eq!(store.all_files().unwrap().len(), 3);
        assert_eq!(persisted.len(), 3);
        assert!(
            persisted.iter().all(|rec| rec.id != 0),
            "the commit hands back each record with its stored id for the hot replay"
        );

        // A cap at or above the tree size walks everything.
        let (stats, all) =
            collect_subtree(&root, &["tree".to_string()], tmp.path(), &matcher, 100);
        assert_eq!(all.len(), 8, "no cap interference below the cap");
        commit_subtree(&mut store, all).unwrap();
        assert_eq!(stats.files, 8);
        let stored = store.all_files().unwrap();
        assert_eq!(stored.len(), 8, "a re-walk updates in place, never duplicates");
        assert_eq!(
            stored[0].parent,
            store.all_dirs().unwrap()[0].0,
            "rows land under the walked dir's chain"
        );
    }

    /// Fresh store in its own tempdir: `(tempdir, db_path, store)`. Keep the
    /// tempdir alive for the whole test.
    fn test_store() -> (tempfile::TempDir, PathBuf, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("index.db");
        let store = Store::open(&db).unwrap();
        (tmp, db, store)
    }

    fn opts_for(root: &Path) -> ScanOptions {
        ScanOptions {
            roots: vec![root.to_string_lossy().into_owned()],
            exclusions: Vec::new(),
            inclusions: Vec::new(),
        }
    }

    /// `(name, size, mtime, ext_id, is_dir)` of every file row, by name.
    fn all_rows(db: &Path) -> Vec<(String, u64, i64, i64, bool)> {
        let conn = Connection::open(db).unwrap();
        let mut stmt = conn
            .prepare("SELECT name, size, mtime, ext_id, is_dir FROM files ORDER BY name")
            .unwrap();
        stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)? as u64,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)? != 0,
            ))
        })
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap()
    }

    /// The interned extension text for `ext_id` (`None` for sentinel 0).
    fn ext_text(db: &Path, ext_id: i64) -> Option<String> {
        if ext_id == 0 {
            return None;
        }
        Connection::open(db)
            .unwrap()
            .query_row("SELECT ext FROM extensions WHERE id = ?1", [ext_id], |r| {
                r.get(0)
            })
            .ok()
    }

    fn fs_mtime(path: &Path) -> i64 {
        fs::metadata(path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    /// On Windows, the `\\?\`-verbatim form of `path` so that fixtures may
    /// exceed 260 chars and use reserved device names (`CON`, `NUL`) via
    /// plain `std::fs`; unix needs no translation.
    #[cfg(windows)]
    fn longpath_form(path: &Path) -> PathBuf {
        let s = path.to_string_lossy();
        if s.starts_with("\\\\?\\") {
            path.to_path_buf()
        } else {
            PathBuf::from(format!("\\\\?\\{s}"))
        }
    }

    #[cfg(not(windows))]
    fn longpath_form(path: &Path) -> PathBuf {
        path.to_path_buf()
    }

    /// A six-level chain whose total path length exceeds 260 characters
    /// (each level ~64 chars).
    fn deep_chain(root: &Path) -> PathBuf {
        let mut deep = root.to_path_buf();
        for i in 0..6 {
            deep = deep.join(format!("lvl{i}_{}", "d".repeat(58)));
        }
        deep
    }

    #[test]
    fn scan_records_fixture_tree() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("fixture");
        fs::create_dir_all(root.join("docs").join("reports")).unwrap();
        fs::write(root.join("readme.md"), b"hello").unwrap();
        fs::write(root.join("docs").join("Notes.TXT"), b"0123456789").unwrap();
        fs::write(root.join("docs").join("reports").join("Final.PDF"), b"x").unwrap();
        fs::create_dir(root.join("empty_dir")).unwrap();

        let progress_calls = Mutex::new(Vec::new());
        let stats = scan(&mut store, &opts_for(&root), &|n| {
            progress_calls.lock().unwrap().push(n)
        })
        .unwrap();

        assert_eq!(stats.files, 3, "readme.md, Notes.TXT, Final.PDF");
        assert_eq!(
            stats.dirs, 3,
            "docs, docs/reports, empty_dir (the root itself is not counted)"
        );
        assert_eq!(stats.errors, 0);
        assert_eq!(
            progress_calls.lock().unwrap().last(),
            Some(&3),
            "final progress call reports the files-done count"
        );

        let rows = all_rows(&db);
        let find = |name: &str| {
            rows.iter()
                .find(|r| r.0 == name)
                .unwrap_or_else(|| panic!("{name} must be recorded"))
        };

        let (name, size, mtime, ext_id, is_dir) = find("readme.md");
        assert_eq!((name.as_str(), *size, *is_dir), ("readme.md", 5, false));
        assert_eq!(*mtime, fs_mtime(&root.join("readme.md")));
        assert_eq!(ext_text(&db, *ext_id).as_deref(), Some("md"));

        let (_, size, mtime, ext_id, is_dir) = find("Notes.TXT");
        assert_eq!((*size, *is_dir), (10, false));
        assert_eq!(*mtime, fs_mtime(&root.join("docs").join("Notes.TXT")));
        assert_eq!(
            ext_text(&db, *ext_id).as_deref(),
            Some("txt"),
            "uppercase extension is interned lowercase without a dot"
        );

        let (_, size, _, ext_id, is_dir) = find("Final.PDF");
        assert_eq!((*size, *is_dir), (1, false));
        assert_eq!(ext_text(&db, *ext_id).as_deref(), Some("pdf"));

        let (name, size, _, ext_id, is_dir) = find("empty_dir");
        assert_eq!(
            (name.as_str(), *size, *ext_id, *is_dir),
            ("empty_dir", 0, 0, true)
        );

        assert_eq!(rows.len(), 6, "3 files + 3 dirs, nothing else");
    }

    #[test]
    fn scan_respects_exclusions() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("proj");
        fs::create_dir_all(root.join("node_modules").join("pkg")).unwrap();
        fs::create_dir_all(root.join("sub").join("node_modules")).unwrap();
        fs::create_dir_all(root.join("old.tmp")).unwrap();
        fs::write(root.join("keep.txt"), b"k").unwrap();
        fs::write(root.join("scratch.tmp"), b"s").unwrap();
        fs::write(root.join("node_modules").join("pkg").join("x.js"), b"").unwrap();
        fs::write(root.join("sub").join("node_modules").join("y.js"), b"").unwrap();
        fs::write(root.join("old.tmp").join("inside.txt"), b"").unwrap();
        fs::write(root.join("sub").join("ok.rs"), b"").unwrap();

        let opts = ScanOptions {
            roots: vec![root.to_string_lossy().into_owned()],
            exclusions: vec!["*.tmp".into(), "node_modules".into()],
            inclusions: Vec::new(),
        };
        let stats = scan(&mut store, &opts, &|_| {}).unwrap();

        assert_eq!(stats.files, 2, "keep.txt and sub/ok.rs survive");
        assert_eq!(stats.dirs, 1, "only sub/ remains as a directory");
        assert_eq!(stats.errors, 0);

        let rows = all_rows(&db);
        let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        for excluded_name in [
            "scratch.tmp",
            "old.tmp",
            "inside.txt",
            "node_modules",
            "x.js",
            "y.js",
        ] {
            assert!(
                !names.contains(&excluded_name),
                "{excluded_name} must be pruned"
            );
        }
        assert!(names.contains(&"keep.txt"));
        assert!(names.contains(&"ok.rs"));
    }

    /// 反馈轮18#3:云同步目录按名字硬排除。WPS 云盘(WPSDrive/WPS Cloud
    /// Files)、OneDrive、iCloudDrive 在盘上是普通目录(实测无重解析/云
    /// 占位属性),属性过滤抓不到,只能像回收站一样按段名匹配,任意深度
    /// 剪枝。大小写不敏感(wpsdrive 也剪)。
    #[test]
    fn scan_skips_cloud_sync_dirs() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("user");
        for cloud in [
            "WPSDrive",
            "WPS Cloud Files",
            "Onedrive",
            "iCloudDrive",
            "normal",
        ] {
            fs::create_dir_all(root.join(cloud).join("inner")).unwrap();
            fs::write(root.join(cloud).join("inner").join("doc.txt"), b"c").unwrap();
        }

        let stats = scan(&mut store, &opts_for(&root), &|_| {}).unwrap();

        assert_eq!(stats.files, 1, "only the normal/ subtree is indexed");
        let rows = all_rows(&db);
        let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        for cloud_dir in ["WPSDrive", "WPS Cloud Files", "Onedrive", "iCloudDrive"] {
            assert!(
                !names.contains(&cloud_dir),
                "{cloud_dir} must be pruned like the recycle bin"
            );
        }
        assert!(names.contains(&"normal"));
        assert!(names.contains(&"doc.txt"));
    }

    /// 反馈轮19#3:白名单优先于黑名单(含云目录内置硬规则)——用户把
    /// WPSDrive/OneDrive 等放进白名单,同名目录照常入库;回收站除外
    /// (那是已删除内容,永远不收)。
    #[test]
    fn whitelist_overrides_blacklist_and_cloud_dirs() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("user");
        for d in ["WPSDrive", "blocked", "normal"] {
            fs::create_dir_all(root.join(d).join("inner")).unwrap();
            fs::write(root.join(d).join("inner").join("doc.txt"), b"c").unwrap();
        }
        fs::create_dir_all(root.join("$Recycle.Bin").join("S-1")).unwrap();
        fs::write(root.join("$Recycle.Bin").join("S-1").join("gone.txt"), b"g").unwrap();

        let opts = ScanOptions {
            roots: vec![root.to_string_lossy().into_owned()],
            exclusions: vec!["blocked".into()],
            inclusions: vec!["WPSDrive".into()],
        };
        let stats = scan(&mut store, &opts, &|_| {}).unwrap();

        assert_eq!(stats.files, 2, "WPSDrive + normal survive, blocked/$Recycle.Bin pruned");
        let rows = all_rows(&db);
        let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        assert!(names.contains(&"WPSDrive"), "whitelisted cloud dir is indexed");
        assert!(names.contains(&"normal"));
        assert!(!names.contains(&"blocked"), "user blacklist still prunes");
        assert!(!names.contains(&"$Recycle.Bin"), "recycle bin is never whitelisted");
    }

    /// The exclusion matcher must honor the HOST filesystem's casing rules:
    /// Windows (and its users) treat `FOO.TMP` and `foo.tmp` as the same
    /// name, so an exclusion written as `*.tmp` must prune `FOO.TMP` too;
    /// case-sensitive platforms keep the plain glob behavior, where the
    /// differently-cased name survives.
    #[test]
    fn scan_exclusions_follow_platform_casing() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("casing");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("FOO.TMP"), b"f").unwrap();
        fs::write(root.join("keep.txt"), b"k").unwrap();

        let opts = ScanOptions {
            roots: vec![root.to_string_lossy().into_owned()],
            exclusions: vec!["*.tmp".into()],
            inclusions: Vec::new(),
        };
        let stats = scan(&mut store, &opts, &|_| {}).unwrap();

        if cfg!(windows) {
            assert_eq!(
                stats.files, 1,
                "FOO.TMP must be excluded case-insensitively on Windows"
            );
            let names: Vec<String> = all_rows(&db).into_iter().map(|row| row.0).collect();
            assert!(
                !names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case("foo.tmp")),
                "no casing of foo.tmp may survive on Windows: {names:?}"
            );
            assert!(
                names.iter().any(|name| name == "keep.txt"),
                "keep.txt must survive on Windows"
            );
        } else {
            assert_eq!(
                stats.files, 2,
                "case-sensitive platforms keep the differently-cased name"
            );
        }
    }

    /// Task 9: the matcher's built-in hard rule prunes any `$Recycle.Bin`
    /// segment — at the root's first level and nested deep, in every casing
    /// (Windows volumes spell the folder variously) — while same-ish names
    /// (`KRECYCLE`, `Recycle.Bin2`) keep indexing normally.
    #[test]
    fn scan_prunes_recycle_bin_at_any_depth_and_casing() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("vol");
        fs::create_dir_all(root.join("$Recycle.Bin").join("S-1-5")).unwrap();
        fs::write(
            root.join("$Recycle.Bin").join("S-1-5").join("r1.bin"),
            b"1",
        )
        .unwrap();
        fs::create_dir_all(root.join("keep").join("$recycle.bin")).unwrap();
        fs::write(
            root.join("keep").join("$recycle.bin").join("r2.bin"),
            b"2",
        )
        .unwrap();
        fs::create_dir_all(root.join("sub").join("$RECYCLE.BIN").join("deep")).unwrap();
        fs::write(
            root.join("sub")
                .join("$RECYCLE.BIN")
                .join("deep")
                .join("r3.bin"),
            b"3",
        )
        .unwrap();
        fs::create_dir_all(root.join("KRECYCLE")).unwrap();
        fs::write(root.join("KRECYCLE").join("k.txt"), b"k").unwrap();
        fs::create_dir_all(root.join("Recycle.Bin2")).unwrap();
        fs::write(root.join("Recycle.Bin2").join("r4.txt"), b"4").unwrap();
        fs::write(root.join("keep").join("ok.txt"), b"o").unwrap();

        let stats = scan(&mut store, &opts_for(&root), &|_| {}).unwrap();

        assert_eq!(
            stats.files, 3,
            "ok.txt, k.txt and r4.txt survive; every recycle-bin file is pruned"
        );
        assert_eq!(
            stats.dirs, 4,
            "keep, sub, KRECYCLE and Recycle.Bin2 survive (roots of pruned \
             subtrees do not)"
        );
        assert_eq!(stats.errors, 0);

        let names: Vec<String> = all_rows(&db).into_iter().map(|row| row.0).collect();
        for pruned in [
            "r1.bin",
            "r2.bin",
            "r3.bin",
            // The pruned directories themselves never become dir entries.
            "$Recycle.Bin",
            "$recycle.bin",
            "$RECYCLE.BIN",
        ] {
            assert!(
                !names.contains(&pruned.to_string()),
                "{pruned} must be pruned: {names:?}"
            );
        }
        for kept in ["ok.txt", "k.txt", "r4.txt", "keep", "sub", "KRECYCLE", "Recycle.Bin2"] {
            assert!(
                names.contains(&kept.to_string()),
                "{kept} is not recycle-bin content and must survive: {names:?}"
            );
        }
    }

    /// Task 9: `build_matcher` carries the recycle-bin hard rule even with
    /// NO user patterns — a bare-segment `$Recycle.Bin` match, in any
    /// casing, on every platform. This is the single factory both the full
    /// scan and the watcher's reconcile walks share, so one rule covers
    /// both. Same-ish names must stay exclusion-free.
    #[test]
    fn build_matcher_hard_rule_matches_recycle_bin_segments() {
        let matcher = build_matcher(&[], &[]).unwrap();
        let root = Path::new("C:/vol");
        for segment in ["$Recycle.Bin", "$recycle.bin", "$RECYCLE.BIN"] {
            let path = PathBuf::from(format!("C:/vol/{segment}/S-1-5/f.bin"));
            assert!(
                excluded(&matcher, &path, root),
                "{segment} must be excluded by the hard rule"
            );
        }
        for survivor in [
            "Recycle.Bin2",
            "KRECYCLE",
            "recycle.bin",
            "my$Recycle.Bin",
            "docs",
        ] {
            let path = PathBuf::from(format!("C:/vol/{survivor}/f.txt"));
            assert!(
                !excluded(&matcher, &path, root),
                "{survivor} is not a recycle-bin segment"
            );
        }
    }

    #[test]
    fn scan_handles_unicode_longpaths_reserved() {
        let (tmp, db, mut store) = test_store();
        // This fixture scans through an explicitly verbatim root (kept to
        // cover user-supplied `\\?\` roots); the plain-root long-path case
        // has its own test below.
        let root = longpath_form(&tmp.path().join("u"));

        fs::create_dir_all(root.join("文档")).unwrap();
        fs::write(root.join("文档").join("报告.docx"), b"d").unwrap();
        fs::create_dir_all(root.join("🎉party")).unwrap();
        fs::write(root.join("🎉party").join("emoji🎊.txt"), b"e").unwrap();
        fs::write(root.join("CON"), b"c").unwrap();
        fs::write(root.join("NUL"), b"n").unwrap();

        // Deep chain whose total path exceeds 260 characters.
        let deep = deep_chain(&root);
        fs::create_dir_all(&deep).unwrap();
        let deep_file = deep.join("deep.txt");
        fs::write(&deep_file, b"deep").unwrap();
        assert!(
            deep_file.as_os_str().len() > 260,
            "fixture must exceed MAX_PATH, got {}",
            deep_file.as_os_str().len()
        );

        let stats = scan(&mut store, &opts_for(&root), &|_| {}).unwrap();

        assert_eq!(
            stats.errors, 0,
            "unicode/reserved/long names are not errors"
        );
        assert_eq!(stats.files, 5, "报告.docx, emoji🎊.txt, CON, NUL, deep.txt");
        assert_eq!(stats.dirs, 8, "文档, 🎉party plus the 6 deep levels");

        let rows = all_rows(&db);
        let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        for expected in ["报告.docx", "emoji🎊.txt", "CON", "NUL", "deep.txt"] {
            assert!(names.contains(&expected), "{expected} must be recorded");
        }
    }

    /// Regression: a plain (non-verbatim) root — the form `fixed_volumes()`
    /// supplies — must still index paths deeper than 260 chars. The scan
    /// normalizes the root to its verbatim form for traversal, so this
    /// holds even on hosts without LongPathsEnabled (fixture creation goes
    /// through the verbatim form for the same reason).
    #[test]
    fn scan_long_path_under_plain_root() {
        let (tmp, db, mut store) = test_store();
        let plain_root = tmp.path().join("plain");

        let deep = deep_chain(&longpath_form(&plain_root));
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("deep.txt"), b"deep").unwrap();

        let plain_deep_file = deep_chain(&plain_root).join("deep.txt");
        assert!(
            plain_deep_file.as_os_str().len() > 260,
            "fixture must exceed MAX_PATH, got {}",
            plain_deep_file.as_os_str().len()
        );

        let stats = scan(&mut store, &opts_for(&plain_root), &|_| {}).unwrap();

        assert_eq!(stats.errors, 0, "the deep path must not be an error");
        assert_eq!(stats.files, 1, "only deep.txt exists");
        assert_eq!(stats.dirs, 6, "the six chain levels");

        let rows = all_rows(&db);
        assert!(
            rows.iter().any(|r| r.0 == "deep.txt"),
            "the >260-char path under a plain root must be recorded"
        );
    }

    #[cfg(windows)]
    #[test]
    fn scan_terminates_on_junction_cycle() {
        let (tmp, db, mut store) = test_store();
        let root = tmp.path().join("tree");
        fs::create_dir_all(root.join("dir").join("sub")).unwrap();
        fs::write(root.join("dir").join("a.txt"), b"a").unwrap();
        fs::write(root.join("dir").join("sub").join("b.txt"), b"b").unwrap();
        fs::write(root.join("top.txt"), b"t").unwrap();

        // Baseline: counts without the junction.
        let baseline = scan(&mut store, &opts_for(&root), &|_| {}).unwrap();
        assert_eq!((baseline.files, baseline.dirs, baseline.errors), (3, 2, 0));

        // Junction pointing at an ancestor directory: dir/loop -> dir.
        junction::create(root.join("dir"), root.join("dir").join("loop")).unwrap();

        // A fresh store for the second scan; must terminate with identical
        // counts and must not index the junction itself.
        let (_tmp2, db2, mut store2) = test_store();
        let cycled = scan(&mut store2, &opts_for(&root), &|_| {}).unwrap();
        assert_eq!(
            cycled.files, baseline.files,
            "the junction cycle must not change the file count"
        );
        assert_eq!(cycled.dirs, baseline.dirs);
        assert_eq!(cycled.errors, 0);

        let rows2 = all_rows(&db2);
        let names: Vec<&str> = rows2.iter().map(|r| r.0.as_str()).collect();
        assert!(
            !names.contains(&"loop"),
            "the junction entry is not indexed"
        );
        assert_eq!(names.len(), 5, "same rows as the baseline scan");
        let _ = (db, tmp);
    }

    #[test]
    fn is_placeholder_attr_bits() {
        const OFFLINE: u32 = 0x1000; // FILE_ATTRIBUTE_OFFLINE
        const RECALL_ON_DATA: u32 = 0x400_000; // FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS

        assert!(!is_placeholder_attr(0));
        assert!(!is_placeholder_attr(0x20)); // FILE_ATTRIBUTE_ARCHIVE alone
        assert!(!is_placeholder_attr(0x800)); // unrelated bit
        assert!(is_placeholder_attr(OFFLINE));
        assert!(is_placeholder_attr(RECALL_ON_DATA));
        assert!(is_placeholder_attr(OFFLINE | RECALL_ON_DATA));
        assert!(is_placeholder_attr(0x20 | OFFLINE)); // set alongside normal bits
    }

    #[test]
    fn scan_progress_reports_files_done() {
        let (tmp, _db, mut store) = test_store();
        let root = tmp.path().join("many");
        fs::create_dir_all(&root).unwrap();
        for i in 0..1002 {
            fs::write(root.join(format!("f{i:04}.txt")), b"").unwrap();
        }

        let calls = Mutex::new(Vec::new());
        let stats = scan(&mut store, &opts_for(&root), &|n| {
            calls.lock().unwrap().push(n)
        })
        .unwrap();

        assert_eq!(stats.files, 1002);
        assert_eq!(stats.errors, 0);
        assert_eq!(
            calls.lock().unwrap().first(),
            Some(&1000),
            "first batch progress fires after 1000 records"
        );
        assert_eq!(
            calls.lock().unwrap().last(),
            Some(&1002),
            "final progress reports the total"
        );
    }
}
