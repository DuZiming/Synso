//! SQLite-backed store for the file index.

use std::path::Path;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row, Statement};

use crate::model::{FileId, FileRecord};
use crate::pinyin::pinyin_keys;
use crate::{Result, SynsoError};

/// Schema of `user_version` 1, verbatim from the design. Later schema steps
/// add their own constants and bump [`SCHEMA_VERSION`].
const SCHEMA_V1_SQL: &str = "\
CREATE TABLE dirs(id INTEGER PRIMARY KEY, parent INTEGER, name TEXT, UNIQUE(parent,name));
CREATE TABLE files(id INTEGER PRIMARY KEY, dir INTEGER NOT NULL, name TEXT NOT NULL,
  size INTEGER NOT NULL, mtime INTEGER, ctime INTEGER, atime INTEGER, ext_id INTEGER NOT NULL,
  is_dir INTEGER NOT NULL, hash_first INTEGER, hash_full INTEGER, UNIQUE(dir,name));
CREATE TABLE extensions(id INTEGER PRIMARY KEY, ext TEXT UNIQUE);
CREATE TABLE collections(id INTEGER PRIMARY KEY, name TEXT UNIQUE);
CREATE TABLE collection_members(coll_id INTEGER, file_id INTEGER, snap_name TEXT, snap_size INTEGER,
  alive INTEGER NOT NULL DEFAULT 1, PRIMARY KEY(coll_id,file_id));
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
";

/// Schema of `user_version` 2, verbatim from the design: pinyin search keys
/// on `files`, computed by [`crate::pinyin::pinyin_keys`] at upsert time.
/// Existing rows are backfilled once during migration.
const SCHEMA_V2_SQL: &str = "\
ALTER TABLE files ADD COLUMN py_full TEXT NOT NULL DEFAULT '';
ALTER TABLE files ADD COLUMN py_init TEXT NOT NULL DEFAULT '';
";

/// Schema of `user_version` 3: the scan-generation columns. A rescan no
/// longer purges-and-reinserts rows (that forced a full in-memory hash
/// snapshot to preserve hashes — ~0.5GB transient at 1M files); instead
/// every upsert stamps the current generation and a post-scan sweep
/// deletes rows the walk did not touch. Unchanged rows survive in place,
/// so their persisted hashes survive with them.
const SCHEMA_V3_SQL: &str = "\
ALTER TABLE files ADD COLUMN scan_gen INTEGER NOT NULL DEFAULT 0;
ALTER TABLE dirs ADD COLUMN scan_gen INTEGER NOT NULL DEFAULT 0;
";

/// Schema of `user_version` 4: the persisted heat snapshot (v1.4's heat
/// persistence). One row per scored file id — `score` holds the raw
/// ×256 fixed-point decayed hit count (the promotion gate on BOTH ends
/// compares `raw / 256 >= hot_threshold`, never a floored unit), `at`
/// the wall-clock unix second the snapshot was taken. The engine
/// rewrites the whole table per snapshot ([`Store::replace_heat`]) and
/// replays it through [`crate::dimensions::ColdReader::read_heat`] at
/// startup, so heat survives a restart instead of re-earning from zero.
const SCHEMA_V4_SQL: &str = "\
CREATE TABLE heat(file_id INTEGER PRIMARY KEY, score INTEGER NOT NULL, at INTEGER NOT NULL);
";

/// Schema of `user_version` 5(反馈轮17#3):`hash_full` 建索引——库内
/// 哈希分组回退要按它取成员(`WHERE hash_full = ?`),无索引时 100 个组
/// 就是 100 次全表扫(百万行库分钟级)。一次性建索引,取成员变点查。
const SCHEMA_V5_SQL: &str = "\
CREATE INDEX IF NOT EXISTS idx_files_hash_full ON files(hash_full);
";

/// Current schema version, stored in `PRAGMA user_version`.
const SCHEMA_VERSION: i64 = 5;

/// One row's freshly computed hashes, together with the snapshot identity
/// the write is guarded by (`mtime` AND `size` from the dedup snapshot the
/// hashes were computed against). The `files` table has no AUTOINCREMENT,
/// so a rescan's purge-and-reinsert can REUSE row ids for different files;
/// a batch persisted without the guard would stamp the old files' hashes
/// onto the new rows and forge dupe groups the incremental path never
/// re-verifies.
pub struct HashUpdate {
    pub id: FileId,
    pub mtime: i64,
    pub size: u64,
    pub hash_first: Option<u64>,
    pub hash_full: Option<u64>,
}

/// Persistent index store over a single SQLite database file.
pub struct Store {
    conn: Connection,
    /// The scan generation new upserts stamp (see [`SCHEMA_V3_SQL`]).
    /// Bumped once per full scan by [`Store::next_scan_generation`].
    scan_gen: i64,
}

impl Store {
    /// Opens (creating if needed) the database at `path` and brings its
    /// schema up to [`SCHEMA_VERSION`].
    pub fn open(path: &Path) -> Result<Store> {
        let mut conn = Connection::open(path)?;
        // Scans, watcher batches and dedup persists share this database from
        // different threads (and a test may open a second connection); the
        // short busy wait turns their rare overlap into a wait instead of an
        // immediate SQLITE_BUSY error.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // WAL (v1.2): the cold-tier dimension reader runs on its own
        // read-only connection and must see committed data without
        // contending the writer's mutex — WAL snapshot reads are exactly
        // that. Persistent `-wal`/`-shm` siblings beside the DB are
        // expected.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        migrate(&mut conn)?;
        // Generation resumes above anything a previous run ever stamped, so
        // a stale row from an interrupted scan can never look current.
        let last_gen: i64 =
            conn.query_row("SELECT COALESCE(MAX(scan_gen), 0) FROM files", [], |row| {
                row.get(0)
            })?;
        Ok(Store {
            conn,
            scan_gen: last_gen,
        })
    }

    /// Inserts `rec` under the directory built from `dir_path` segments
    /// (e.g. `["Users", "a", "docs"]` for `Users/a/docs`), or updates the
    /// existing `(dir, name)` row. On success `rec.id`, `rec.parent` and
    /// `rec.ext_id` hold the values actually stored, and `rec.py_full` /
    /// `rec.py_init` hold the pinyin keys computed here from the name —
    /// the single choke point, so callers never pass pinyin in.
    pub fn upsert_file(&mut self, dir_path: &[&str], rec: &mut FileRecord) -> Result<()> {
        upsert_file_on(&self.conn, self.scan_gen, dir_path, rec)
    }

    /// Advances and returns the scan generation. The engine calls this
    /// once per full scan; every upsert during the walk stamps the new
    /// generation, and [`sweep_stale`] afterwards deletes rows still on
    /// older ones (files that vanished while the app was closed).
    pub fn next_scan_generation(&mut self) -> i64 {
        self.scan_gen += 1;
        self.scan_gen
    }

    /// The generation new upserts currently stamp (a scan in progress, or
    /// the last finished one — watcher upserts between scans stamp the
    /// latest generation so a later sweep never eats them).
    pub fn current_scan_generation(&self) -> i64 {
        self.scan_gen
    }

    /// Deletes every `files` and `dirs` row stamped below `generation`
    /// — the reconciliation half of a generation-based rescan: rows the
    /// walk touched were re-stamped, so survivors below `generation` are
    /// paths that no longer exist on disk. Returns files rows deleted.
    /// Call ONLY on scan success (a failed walk has not re-stamped the
    /// roots it never reached; the next successful scan sweeps them).
    pub fn sweep_stale(&mut self, generation: i64) -> Result<u64> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM files WHERE scan_gen < ?1", params![generation])?;
        let files_deleted = tx.changes();
        tx.execute("DELETE FROM dirs WHERE scan_gen < ?1", params![generation])?;
        tx.commit()?;
        Ok(files_deleted)
    }

    /// Deletes the `files` row `id`; `Err(NotFound)` if it does not exist.
    /// No production path removes single rows by id (the watcher deletes by
    /// path, rescans by subtree) — this stays for the test suite, which
    /// uses it to simulate files dying between operations.
    #[allow(dead_code)]
    pub fn delete_file(&mut self, id: FileId) -> Result<()> {
        let deleted = self
            .conn
            .execute("DELETE FROM files WHERE id = ?1", params![id])?;
        if deleted == 0 {
            return Err(SynsoError::NotFound);
        }
        Ok(())
    }

    /// Deletes the directory resolved from `dir_path`, every descendant
    /// directory row, and every `files` row under them. Returns the number
    /// of `files` rows deleted (directory entries are stored as `files`
    /// rows too, so they are included in the count); `Ok(0)` when
    /// `dir_path` resolves to no existing directory, which is what lets a
    /// rescan purge a root on a fresh database. Rescans call this per root
    /// before walking it so files deleted while the app was closed do not
    /// linger in the index.
    pub fn delete_subtree(&mut self, dir_path: &[&str]) -> Result<u64> {
        delete_subtree_on(&self.conn, dir_path)
    }

    /// Deletes the `files` row located by its containing directory segments
    /// and entry name — the watcher's removal path (Task 8), which only ever
    /// knows a path, never a rowid (rowids churn under it between events).
    /// The comparison is exact (BINARY, like the `UNIQUE(dir, name)`
    /// constraint): OS events report names in their stored casing on every
    /// platform, so a mismatch cannot occur for real events, and a drifted
    /// spelling leaves store and hot index CONSISTENTLY stale until the
    /// next rescan rather than diverging. Returns the number of rows
    /// deleted (`Ok(0)` when the row is already gone, which is a normal
    /// outcome for create-then-delete inside one batch).
    pub fn delete_file_by_path(&mut self, dir_path: &[&str], name: &str) -> Result<u64> {
        delete_file_by_path_on(&self.conn, dir_path, name)
    }

    /// Deletes every indexed row inside a recycle-bin subtree: all `dirs`
    /// rows named `$Recycle.Bin` (case-insensitively, at any depth —
    /// Windows volumes spell the folder variously) plus their whole
    /// descendant subtrees, together with every `files` row under them.
    /// Returns the number of `files` rows deleted (directory entries are
    /// `files` rows too, like `delete_subtree`'s count); `Ok(0)` when the
    /// index carries no recycle-bin rows. ONE transaction: the purge
    /// commits atomically or not at all.
    ///
    /// `Engine::open` runs this once, under the store lock and before the
    /// hot-index load spawns (guarded by the `recycle_purge_done` meta
    /// key), so purged rows never surface in searches.
    ///
    /// Subtree collection is in-memory: one id-ordered read of `dirs`
    /// (~370k rows at the target machine's index size — a parent→children
    /// map over it is cheap) keeps the case-insensitive name test in
    /// Rust, where it is exactly the rule the dedup candidate loader
    /// applies. The deletes run in id chunks so even a pathological
    /// subtree stays under SQLite's host-parameter limit; a visited set
    /// keeps a corrupt parent cycle from looping.
    pub fn purge_recycle_bin_rows(&mut self) -> Result<usize> {
        // Same literal, same case-insensitive compare as dedup.rs's
        // candidate gate (`RECYCLE_BIN_DIR` there — private to that
        // module); `$` stays literal.
        const RECYCLE_BIN_DIR: &str = "$Recycle.Bin";
        // Safe against SQLite builds with the legacy 999 host-parameter
        // cap; the real subtrees are a handful of SID dirs.
        const CHUNK: usize = 500;

        let tx = self.conn.transaction()?;
        let dirs: Vec<(FileId, Option<FileId>, String)> = {
            let mut stmt = tx.prepare("SELECT id, parent, name FROM dirs ORDER BY id")?;
            let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            rows.collect::<std::result::Result<Vec<_>, _>>()?
        };
        // parent -> children over the single read; the purge roots are
        // the name matches, at any depth.
        let mut children: std::collections::HashMap<Option<FileId>, Vec<FileId>> =
            std::collections::HashMap::new();
        for (id, parent, _) in &dirs {
            children.entry(*parent).or_default().push(*id);
        }
        let mut stack: Vec<FileId> = dirs
            .iter()
            .filter(|(_, _, name)| name.eq_ignore_ascii_case(RECYCLE_BIN_DIR))
            .map(|(id, _, _)| *id)
            .collect();
        let mut seen = std::collections::HashSet::new();
        let mut subtree: Vec<FileId> = Vec::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            subtree.push(id);
            if let Some(kids) = children.get(&Some(id)) {
                stack.extend_from_slice(kids);
            }
        }
        // Files first, then the dirs rows — the same order
        // `delete_subtree_on` uses — in chunked parameterized statements,
        // all inside the one transaction.
        let mut files_deleted = 0usize;
        for chunk in subtree.chunks(CHUNK) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            files_deleted += tx.execute(
                &format!("DELETE FROM files WHERE dir IN ({placeholders})"),
                params_from_iter(chunk.iter()),
            )?;
        }
        for chunk in subtree.chunks(CHUNK) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            tx.execute(
                &format!("DELETE FROM dirs WHERE id IN ({placeholders})"),
                params_from_iter(chunk.iter()),
            )?;
        }
        tx.commit()?;
        Ok(files_deleted)
    }

    /// Runs a whole watcher batch's store half inside ONE transaction
    /// (2026-11-05 latency fix): per-row autocommit made a churning batch
    /// pay a WAL journal sync per row — the scanner's batch flush learned
    /// this lesson in Task 20 (~10× throughput); the watcher was paying
    /// it as SECONDS of new-file visibility latency per busy batch. `run`
    /// receives the transaction (as a plain connection — every `_on` row
    /// helper takes one) and the generation its upserts must stamp; per-op
    /// errors stay per-op (the closure logs and continues), so a partial
    /// batch still commits its successful rows, exactly like the old
    /// per-row path.
    pub(crate) fn watcher_tx(
        &mut self,
        run: impl FnOnce(&Connection, i64) -> Result<()>,
    ) -> Result<()> {
        let gen = self.scan_gen;
        let tx = self.conn.transaction()?;
        run(&tx, gen)?;
        Ok(tx.commit()?)
    }

    /// The `dirs` rows from `id` up to (and including) its root ancestor,
    /// root-first: `[(id, parent, name), ..., (root_id, None, root_name)]`.
    /// Empty for an unknown `id`. The watcher (Task 8) uses this to intern
    /// a freshly upserted row's ancestor chain into the hot index. A
    /// visited-set guard keeps a corrupt parent cycle (impossible via this
    /// API, possible via a hand-edited database) from looping.
    pub fn dir_ancestors(&self, id: FileId) -> Result<Vec<(FileId, Option<FileId>, String)>> {
        let mut chain: Vec<(FileId, Option<FileId>, String)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut current = Some(id);
        while let Some(node) = current {
            if !seen.insert(node) {
                break;
            }
            let row: Option<(Option<FileId>, String)> = self
                .conn
                .query_row(
                    "SELECT parent, name FROM dirs WHERE id = ?1",
                    params![node],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((parent, name)) = row else {
                break;
            };
            current = parent;
            chain.push((node, parent, name));
        }
        chain.reverse();
        Ok(chain)
    }

    /// The `extensions` text for `id`, or `None` for the sentinel 0 / an
    /// unknown id. The watcher interns new ext ids into the hot index
    /// through this.
    pub fn ext_text_of(&self, id: i64) -> Result<Option<String>> {
        if id == 0 {
            return Ok(None);
        }
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT ext FROM extensions WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(text)
    }

    /// Persists computed hashes (Task 9's dedup pipeline) in one
    /// transaction: every `Some` overwrites its column, every `None`
    /// preserves the stored value — each pipeline stage persists its own
    /// column without clobbering the other's. An update applies only while
    /// the row STILL carries the snapshot's `mtime` and `size`; a replaced
    /// row no longer matches, so a stale in-flight batch becomes a no-op
    /// (hashes are a cache — a lost batch is recomputed by the next run).
    /// Returns the number of rows updated; unknown or replaced ids update
    /// nothing and are not an error.
    pub fn update_file_hashes(&mut self, updates: &[HashUpdate]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut updated = 0usize;
        {
            let mut stmt = tx.prepare(
                "UPDATE files
                 SET hash_first = COALESCE(?4, hash_first),
                     hash_full = COALESCE(?5, hash_full)
                 WHERE id = ?1 AND mtime = ?2 AND size = ?3",
            )?;
            for update in updates {
                updated += stmt.execute(params![
                    update.id,
                    update.mtime,
                    update.size as i64,
                    update.hash_first.map(|h| h as i64),
                    update.hash_full.map(|h| h as i64),
                ])?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }

    /// Replaces the whole persisted-heat snapshot: one transaction
    /// deletes every `heat` row and inserts `rows` fresh. A snapshot
    /// write, not an upsert stream — heat is one table-sized picture of
    /// the tier cache, so the delete+insert pair must commit together or
    /// not at all (a crash mid-write leaves the PREVIOUS snapshot, which
    /// is merely stale, never half-old-half-new). Scores are the raw
    /// ×256 fixed-point values the tier cache books (the
    /// `raw / 256 >= hot_threshold` gate reads them directly). Live
    /// writers: the engine's heat persistence — the periodic
    /// `synso-heat-persist` thread, the rescan flush and the quit path
    /// all snapshot through here.
    pub fn replace_heat(&mut self, rows: &[(FileId, u32, i64)]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM heat", [])?;
        {
            let mut stmt =
                tx.prepare("INSERT INTO heat(file_id, score, at) VALUES (?1, ?2, ?3)")?;
            for (id, score, at) in rows {
                stmt.execute(params![id, *score as i64, at])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Library-shape aggregates for the status bar (v1 UI plan 1 · Task 4,
    /// consumed by `Engine::library_stats`): (files, dir entries, total
    /// file bytes, rows with a first/sampling hash, rows with a full
    /// hash). One query over the files table: SIX full passes — measured
    /// 4.3s at 1.37M rows on the 408MB library that motivated 反馈轮21
    /// (the "tens of ms" this doc used to promise was never true at that
    /// size). Callers holding the store mutex for it stall every writer;
    /// `Engine::library_stats` only pays it once, before the hot index
    /// is warm.
    pub fn library_aggregates(
        &self,
    ) -> Result<(u64, u64, u64, u64, u64, Option<i64>)> {
        let row = self.conn.query_row(
            "SELECT
                (SELECT COUNT(*) FROM files WHERE is_dir = 0),
                (SELECT COUNT(*) FROM files WHERE is_dir = 1),
                (SELECT COALESCE(SUM(size), 0) FROM files WHERE is_dir = 0),
                (SELECT COUNT(hash_first) FROM files WHERE is_dir = 0),
                (SELECT COUNT(hash_full) FROM files WHERE is_dir = 0),
                (SELECT MAX(mtime) FROM files WHERE is_dir = 0)",
            [],
            |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, u64>(2)?,
                    row.get::<_, u64>(3)?,
                    row.get::<_, u64>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                ))
            },
        )?;
        Ok(row)
    }

    /// Reads one `meta` value. Live consumers: the settings persistence
    /// (`crate::settings`).
    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    /// Every `dirs` row as `(id, parent, name)`, id-ordered. Read source
    /// for the hot index's interned directory tree.
    pub fn all_dirs(&self) -> Result<Vec<(FileId, Option<FileId>, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, parent, name FROM dirs ORDER BY id")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Every `files` row as a [`FileRecord`] with `id`, `parent`,
    /// `ext_id` and the pinyin keys filled from the database, id-ordered.
    /// Read source for the hot index's whole-table load.
    pub fn all_files(&self) -> Result<Vec<FileRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, dir, name, size, mtime, ctime, atime, ext_id, is_dir, hash_first, hash_full, py_full, py_init
             FROM files ORDER BY id",
        )?;
        // u64 columns round-trip the same bit-preserving casts upsert used.
        let rows = stmt.query_map([], |row| {
            Ok(FileRecord {
                id: row.get(0)?,
                parent: row.get(1)?,
                name: row.get(2)?,
                size: row.get::<_, i64>(3)? as u64,
                mtime: row.get(4)?,
                ctime: row.get(5)?,
                atime: row.get(6)?,
                ext_id: row.get(7)?,
                is_dir: row.get::<_, i64>(8)? != 0,
                hash_first: row.get::<_, Option<i64>>(9)?.map(|h| h as u64),
                hash_full: row.get::<_, Option<i64>>(10)?.map(|h| h as u64),
                py_full: row.get(11)?,
                py_init: row.get(12)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Streams the dedup-candidate rows (non-directory `files` rows with
    /// `size > 0`) as seven-column [`CandidateRow`]s, id-ascending — the
    /// SQL-side prefilter of the old whole-table snapshot load, so a dedup
    /// run pays for candidates only and streams them instead of
    /// materializing `FileRecord`s. The cursor owns its prepared
    /// statement: drop it before using the `Store` again (the dedup load
    /// holds the store lock across the whole drain).
    // Task 2-6 wiring: the production caller (`load_candidates`) arrives
    // with the pipeline rewrite; until then only the test suite drains it.
    #[allow(dead_code)]
    pub(crate) fn iter_dedup_candidates(&self) -> Result<CandidateCursor<'_>> {
        let stmt = self.conn.prepare(
            "SELECT id, dir, name, size, mtime, hash_first, hash_full
             FROM files
             WHERE is_dir = 0 AND size > 0 AND id > ?1
             ORDER BY id LIMIT 1",
        )?;
        Ok(CandidateCursor {
            stmt,
            last_id: FileId::MIN,
            done: false,
        })
    }

    /// Every `extensions` row as `(id, ext)`, id-ordered. Read source for
    /// the hot index's ext-string lookup (`Hit.ext`).
    pub fn all_extensions(&self) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, ext FROM extensions ORDER BY id")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// 反馈轮17#3:按已存 `hash_full` 直接派生"内容相同"分组——重启后
    /// 没有内存运行结果时,查重页不用重新分析就能显示历史哈希分组。
    /// 返回 `(总组数, 第 offset 页的 (hash, size, 成员 id 列表))`,
    /// 组序 = 浪费量 `size*(count-1)` 降序(与运行结果的展示序一致)。
    /// hash_full 以 i64 位型存取(与 upsert 同一约定)。
    pub fn hash_group_page(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<(u64, Vec<(u64, u64, Vec<FileId>)>)> {
        let total: u64 = self.conn.query_row(
            "SELECT COUNT(*) FROM (
                SELECT 1 FROM files
                WHERE is_dir = 0 AND hash_full IS NOT NULL
                GROUP BY hash_full HAVING COUNT(*) >= 2)",
            [],
            |row| row.get(0),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT hash_full, MAX(size) AS s, COUNT(*) AS c FROM files
             WHERE is_dir = 0 AND hash_full IS NOT NULL
             GROUP BY hash_full HAVING COUNT(*) >= 2
             ORDER BY s * (c - 1) DESC, hash_full
             LIMIT ?2 OFFSET ?1",
        )?;
        let heads: Vec<(i64, u64)> = {
            let rows = stmt.query_map(params![offset as i64, limit as i64], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, u64>(1)?))
            })?;
            rows.collect::<std::result::Result<Vec<_>, _>>()?
        };
        drop(stmt);
        let mut members_stmt = self.conn.prepare(
            "SELECT id FROM files
             WHERE is_dir = 0 AND hash_full = ?1
             ORDER BY id",
        )?;
        let mut groups = Vec::with_capacity(heads.len());
        for (hash, size) in heads {
            let ids: Vec<FileId> = {
                let rows = members_stmt.query_map(params![hash], |row| {
                    Ok(row.get::<_, FileId>(0)?)
                })?;
                rows.collect::<std::result::Result<Vec<_>, _>>()?
            };
            groups.push((hash as u64, size, ids));
        }
        Ok((total, groups))
    }

    /// Upserts one `meta` value. Live consumers: the settings persistence
    /// (`crate::settings`).
    pub fn set_meta(&self, key: &str, val: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, val],
        )?;
        Ok(())
    }

    /// Raw mutable access for sibling modules in this crate. Keeps every
    /// statement in the crate on the one connection `Store` owns.
    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

/// One dedup-candidate row streamed by [`Store::iter_dedup_candidates`]:
/// the seven `files` columns the pipeline needs (the table carries
/// fifteen; the SELECT takes only these). `size` and the hashes
/// round-trip the same bit-preserving casts [`Store::all_files`] uses.
#[allow(dead_code)] // Task 2-6 wiring: drained by dedup's `load_candidates`.
pub(crate) struct CandidateRow {
    /// `files` row id (the load presses these into `u32` with a checked
    /// conversion — past `u32::MAX` it reports an explicit error, never
    /// truncates).
    pub(crate) id: FileId,
    /// Containing directory's `dirs` row id.
    pub(crate) parent: FileId,
    pub(crate) size: u64,
    /// Snapshot mtime — identity half of the hash-persist guard.
    pub(crate) mtime: i64,
    pub(crate) hash_first: Option<u64>,
    pub(crate) hash_full: Option<u64>,
    pub(crate) name: String,
}

/// Streaming cursor over the dedup candidates, id-ascending (see
/// [`Store::iter_dedup_candidates`]). Keyset pagination (`id > last`,
/// `LIMIT 1`): a rusqlite `Rows` handle resets its statement whenever it
/// is dropped, so a long-lived statement cannot be stepped one row per
/// `next()` call — the handle dropped after a single step rewinds the
/// query, and the cursor would stream row 1 forever. The walk instead
/// advances through the query itself, re-binding the last streamed id;
/// the statement is prepared once and reused (its per-call drop-reset is
/// exactly what makes each bind start clean).
#[allow(dead_code)] // Task 2-6 wiring: drained by dedup's `load_candidates`.
pub(crate) struct CandidateCursor<'a> {
    stmt: Statement<'a>,
    /// Id of the last row handed out; the next one is strictly greater.
    /// Starts at `FileId::MIN` so even a hand-inserted non-positive row
    /// id streams (and trips the load's checked u32 conversion).
    last_id: FileId,
    /// Set when the walk reports no further row (or errors): over.
    done: bool,
}

impl Iterator for CandidateCursor<'_> {
    type Item = Result<CandidateRow>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        // One keyset seek per call: `query_row` binds, steps the single
        // LIMIT 1 row and resets (via the internal Rows drop), so the
        // next call binds onto a clean statement again.
        let row =
            self.stmt
                .query_row(params![self.last_id], map_candidate_row);
        match row {
            Ok(row) => {
                self.last_id = row.id;
                Some(Ok(row))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                self.done = true;
                None
            }
            Err(e) => {
                self.done = true;
                Some(Err(e.into()))
            }
        }
    }
}

/// Maps one streamed row into a [`CandidateRow`] (columns in SELECT
/// order; u64 columns via the bit-preserving i64 casts the upsert used).
#[allow(dead_code)] // Task 2-6 wiring: drained by dedup's `load_candidates`.
fn map_candidate_row(row: &Row<'_>) -> rusqlite::Result<CandidateRow> {
    Ok(CandidateRow {
        id: row.get(0)?,
        parent: row.get(1)?,
        name: row.get(2)?,
        size: row.get::<_, i64>(3)? as u64,
        mtime: row.get(4)?,
        hash_first: row.get::<_, Option<i64>>(5)?.map(|h| h as u64),
        hash_full: row.get::<_, Option<i64>>(6)?.map(|h| h as u64),
    })
}

/// Applies pending schema migrations and records the resulting version in
/// `PRAGMA user_version`. Reopening an already-migrated database is a no-op;
/// a database written by a newer schema version is left untouched. The steps
/// run in one transaction (SQLite DDL is transactional), so a crash
/// mid-migration cannot leave a half-migrated schema behind.
fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction()?;
    if version < 1 {
        tx.execute_batch(SCHEMA_V1_SQL)?;
    }
    if version < 2 {
        tx.execute_batch(SCHEMA_V2_SQL)?;
        backfill_pinyin_keys(&tx)?;
    }
    if version < 3 {
        // No backfill: pre-v3 rows all sit at the default generation 0,
        // and the store's scan_gen resumes above MAX(scan_gen), so the
        // first generation-based rescan re-stamps everything it walks
        // and the first sweep carries off whatever it did not.
        tx.execute_batch(SCHEMA_V3_SQL)?;
    }
    if version < 4 {
        // No backfill: heat starts empty — an empty table simply means
        // "no persisted heat yet", and the engine's first snapshot write
        // populates it (re-earning from zero is the pre-v4 behavior).
        tx.execute_batch(SCHEMA_V4_SQL)?;
    }
    if version < 5 {
        // 反馈轮17#3:索引建在既有行上(SQLite 自管一次性构建)。
        tx.execute_batch(SCHEMA_V5_SQL)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

/// One-time v2 step: recompute the pinyin keys for every row written before
/// the columns existed. A whole-table pass at open time is the sanctioned
/// one-time cost.
fn backfill_pinyin_keys(conn: &Connection) -> Result<()> {
    // Collect first, update after: keeps the read cursor closed while
    // writing and mirrors the whole-table loads elsewhere.
    let rows: Vec<(FileId, String)> = {
        let mut select = conn.prepare("SELECT id, name FROM files")?;
        let mapped = select.query_map([], |row| {
            Ok((row.get::<_, FileId>(0)?, row.get::<_, String>(1)?))
        })?;
        mapped.collect::<std::result::Result<Vec<_>, _>>()?
    };
    let mut update = conn.prepare("UPDATE files SET py_full = ?1, py_init = ?2 WHERE id = ?3")?;
    for (id, name) in rows {
        let (py_full, py_init) = pinyin_keys(&name);
        update.execute(params![py_full, py_init, id])?;
    }
    Ok(())
}

/// The row-level half of [`Store::upsert_file`], connection-generic so a
/// caller can run many upserts inside ONE transaction — the full scan's
/// batch flush does (Task 20: per-row autocommit made a 100k-file first
/// scan pay journal-create/commit/delete churn per file, ~10x over the
/// throughput budget on this machine). `pub(crate)`: the scanner's batch
/// flush is the transactional caller.
pub(crate) fn upsert_file_on(
    conn: &Connection,
    scan_gen: i64,
    dir_path: &[&str],
    rec: &mut FileRecord,
) -> Result<()> {
    let dir_id = resolve_dir(conn, scan_gen, dir_path)?;
    let ext_id = intern_extension(conn, &rec.name)?;
    let (py_full, py_init) = pinyin_keys(&rec.name);
    // u64 columns (size, hashes) are stored as SQLite's signed 64-bit
    // integers via a bit-preserving cast.
    // Hash-cache rule in the conflict arm below (user requirement: mtime
    // unchanged means never recompute): an unchanged file (mtime AND size
    // match the row being replaced) keeps its persisted hashes across
    // rescans; any change invalidates them to NULL. With generation-based
    // rescans the row is UPDATED in place (never deleted), so an unchanged
    // file keeps its row — hashes included — by construction, and this
    // CASE only has to handle the changed case. See the comment above
    // `update_file_hashes` for the same-second residual.
    let id: FileId = conn.query_row(
        "INSERT INTO files(dir, name, size, mtime, ctime, atime, ext_id, is_dir, hash_first, hash_full, py_full, py_init, scan_gen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(dir, name) DO UPDATE SET
           size = excluded.size,
           mtime = excluded.mtime,
           ctime = excluded.ctime,
           atime = excluded.atime,
           ext_id = excluded.ext_id,
           is_dir = excluded.is_dir,
           hash_first = CASE
             WHEN files.mtime = excluded.mtime AND files.size = excluded.size
             THEN files.hash_first ELSE NULL END,
           hash_full = CASE
             WHEN files.mtime = excluded.mtime AND files.size = excluded.size
             THEN files.hash_full ELSE NULL END,
           py_full = excluded.py_full,
           py_init = excluded.py_init,
           scan_gen = excluded.scan_gen
         RETURNING id",
        params![
            dir_id,
            rec.name,
            rec.size as i64,
            rec.mtime,
            rec.ctime,
            rec.atime,
            ext_id,
            rec.is_dir,
            rec.hash_first.map(|h| h as i64),
            rec.hash_full.map(|h| h as i64),
            py_full,
            py_init,
            scan_gen,
        ],
        |row| row.get(0),
    )?;
    rec.id = id;
    rec.parent = dir_id;
    rec.ext_id = ext_id;
    rec.py_full = py_full;
    rec.py_init = py_init;
    Ok(())
}

/// Resolves `segments` in `dirs`, creating missing levels (each segment's
/// parent is the previous one; the first segment's parent is NULL), and
/// returns the final dir id. Every level touched is re-stamped with the
/// current generation so the post-scan sweep keeps live directories.
fn resolve_dir(conn: &Connection, scan_gen: i64, segments: &[&str]) -> Result<FileId> {
    if segments.is_empty() {
        return Err(SynsoError::BadQuery(
            "dir_path must have at least one segment".into(),
        ));
    }
    let mut parent: Option<FileId> = None;
    let mut dir_id: FileId = 0;
    for segment in segments {
        if segment.is_empty() {
            return Err(SynsoError::BadQuery(
                "dir_path segments must be non-empty".into(),
            ));
        }
        let existing: Option<FileId> = conn
            .query_row(
                "SELECT id FROM dirs WHERE parent IS ?1 AND name = ?2",
                params![parent, segment],
                |row| row.get(0),
            )
            .optional()?;
        dir_id = match existing {
            Some(id) => {
                // Re-stamp so the sweep keeps directories the walk still
                // uses (one cheap UPDATE per resolved level).
                conn.execute(
                    "UPDATE dirs SET scan_gen = ?1 WHERE id = ?2",
                    params![scan_gen, id],
                )?;
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO dirs(parent, name, scan_gen) VALUES (?1, ?2, ?3)",
                    params![parent, segment, scan_gen],
                )?;
                conn.last_insert_rowid()
            }
        };
        parent = Some(dir_id);
    }
    Ok(dir_id)
}

/// Like [`resolve_dir`] but never creates rows: resolves `segments` in
/// `dirs` and returns the final dir id, or `None` as soon as a segment is
/// missing. Empty segments are a caller error, mirroring `resolve_dir`.
/// `Store::delete_subtree` for an explicit connection — the watcher's
/// one-transaction batch path ([`Store::watcher_tx`]) calls this inside
/// its tx; behavior (recursive-CTE subtree purge) is verbatim.
pub(crate) fn delete_subtree_on(conn: &Connection, dir_path: &[&str]) -> Result<u64> {
    let Some(dir_id) = find_dir(conn, dir_path)? else {
        return Ok(0);
    };
    // A recursive CTE collects the subtree ids inside SQLite, so each
    // delete is a single statement not bound by any host-parameter
    // limit; UNION (not UNION ALL) keeps a corrupted parent cycle from
    // looping forever.
    const SUBTREE: &str = "\
         WITH RECURSIVE subtree(id) AS (\
             SELECT id FROM dirs WHERE id = ?1 \
             UNION \
             SELECT child.id FROM dirs AS child \
             JOIN subtree ON child.parent = subtree.id)";
    let files = conn.execute(
        &format!("{SUBTREE} DELETE FROM files WHERE dir IN (SELECT id FROM subtree)"),
        params![dir_id],
    )? as u64;
    conn.execute(
        &format!("{SUBTREE} DELETE FROM dirs WHERE id IN (SELECT id FROM subtree)"),
        params![dir_id],
    )?;
    Ok(files)
}

/// `Store::delete_file_by_path` for an explicit connection (see
/// [`delete_subtree_on`]).
pub(crate) fn delete_file_by_path_on(
    conn: &Connection,
    dir_path: &[&str],
    name: &str,
) -> Result<u64> {
    let Some(dir_id) = find_dir(conn, dir_path)? else {
        return Ok(0);
    };
    let deleted = conn.execute(
        "DELETE FROM files WHERE dir = ?1 AND name = ?2",
        params![dir_id, name],
    )?;
    Ok(deleted as u64)
}

/// Whether the store already holds a `files` row for `dir_path + name`
/// (反馈轮21). The watcher asks this BEFORE upserting a directory whose
/// event is a plain modify: a row that is already there means the
/// directory is indexed and only changed — its entries report their own
/// events — while no row means this is its first appearance and the
/// subtree must be walked. `false` for an unknown dir chain.
pub(crate) fn file_row_exists_on(
    conn: &Connection,
    dir_path: &[&str],
    name: &str,
) -> Result<bool> {
    let Some(dir_id) = find_dir(conn, dir_path)? else {
        return Ok(false);
    };
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM files WHERE dir = ?1 AND name = ?2)",
        params![dir_id, name],
        |row| row.get(0),
    )?;
    Ok(exists)
}

fn find_dir(conn: &Connection, segments: &[&str]) -> Result<Option<FileId>> {
    if segments.is_empty() {
        return Err(SynsoError::BadQuery(
            "dir_path must have at least one segment".into(),
        ));
    }
    let mut parent: Option<FileId> = None;
    let mut dir_id: Option<FileId> = None;
    for segment in segments {
        if segment.is_empty() {
            return Err(SynsoError::BadQuery(
                "dir_path segments must be non-empty".into(),
            ));
        }
        dir_id = conn
            .query_row(
                "SELECT id FROM dirs WHERE parent IS ?1 AND name = ?2",
                params![parent, *segment],
                |row| row.get(0),
            )
            .optional()?;
        match dir_id {
            Some(id) => parent = Some(id),
            None => return Ok(None),
        }
    }
    Ok(dir_id)
}

/// Interns `name`'s extension (lowercase, no leading dot) in `extensions`
/// and returns its row id. A name without an extension maps to the sentinel
/// `0` (no row is interned for it).
fn intern_extension(conn: &Connection, name: &str) -> Result<i64> {
    // Path::extension gives std dotfile semantics (".gitignore" has no ext);
    // lossy conversion keeps interning on the String ToSql impl.
    let Some(ext) = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
    else {
        return Ok(0);
    };
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM extensions WHERE ext = ?1",
            params![ext],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match existing {
        Some(id) => id,
        None => {
            conn.execute("INSERT INTO extensions(ext) VALUES (?1)", params![ext])?;
            conn.last_insert_rowid()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{HashUpdate, SCHEMA_V1_SQL, SCHEMA_VERSION};
    use crate::dimensions::ColdReader;
    use crate::model::FileRecord;
    use crate::store::Store;
    use crate::SynsoError;
    use rusqlite::{params, Connection};

    /// Minimal record builder so each test only states what it cares about.
    fn rec(name: &str, size: u64) -> FileRecord {
        FileRecord {
            id: 0,
            parent: 0,
            name: name.to_string(),
            size,
            mtime: 1_700_000_000,
            ctime: 1_700_000_001,
            atime: 1_700_000_002,
            ext_id: 0,
            is_dir: false,
            hash_first: Some(0x00ff_00ff),
            hash_full: None,
            py_full: String::new(),
            py_init: String::new(),
        }
    }

    #[test]
    fn open_creates_schema_and_migrates() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");

        // First open: schema created, user_version bumped to the current.
        {
            let store = Store::open(&db_path).unwrap();
            let version: i64 = store
                .conn
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap();
            assert_eq!(version, SCHEMA_VERSION);
        }

        // Second open on the same file: no error, unchanged (idempotent).
        let store = Store::open(&db_path).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);

        // Every v1 table exists and starts empty.
        for table in [
            "dirs",
            "files",
            "extensions",
            "collections",
            "collection_members",
            "meta",
        ] {
            let count: i64 = store
                .conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, 0, "table {table} should exist and be empty");
        }
    }

    #[test]
    fn upsert_and_reload_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let mut store = Store::open(&db_path).unwrap();

        // a/b/report.docx
        let mut first = rec("report.docx", 1024);
        store.upsert_file(&["a", "b"], &mut first).unwrap();
        assert!(first.id > 0, "upsert must assign the row id into rec.id");

        // Same (dir, name) with a new size: the existing row is updated in place.
        let mut second = rec("report.docx", 2048);
        store.upsert_file(&["a", "b"], &mut second).unwrap();
        assert_eq!(second.id, first.id, "re-upsert must keep the same row");

        let conn = Connection::open(&db_path).unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 1, "row count must still be 1 after re-upsert");

        let (dir, size, hash_first, hash_full): (i64, i64, Option<i64>, Option<i64>) = conn
            .query_row(
                "SELECT dir, size, hash_first, hash_full FROM files WHERE id = ?1",
                params![first.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(size, 2048, "size must be updated");
        // Hash-cache rule: the re-upsert carries the same mtime but a
        // DIFFERENT size — the file changed, so the stale hash must be
        // dropped (the engine re-hashes on the next dedup run).
        assert_eq!(hash_first, None, "size changed: stale hash must be dropped");
        assert_eq!(hash_full, None);

        // dir_path segments resolved as a -> b with correct parent links.
        let (dir_a, parent_a): (i64, Option<i64>) = conn
            .query_row("SELECT id, parent FROM dirs WHERE name = 'a'", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        let (dir_b, parent_b): (i64, Option<i64>) = conn
            .query_row("SELECT id, parent FROM dirs WHERE name = 'b'", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(parent_a, None, "first segment's parent is NULL");
        assert_eq!(parent_b, Some(dir_a));
        assert_eq!(dir, dir_b, "file row sits under the final dir id");
    }

    #[test]
    fn meta_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let store = Store::open(&db_path).unwrap();

        assert_eq!(store.get_meta("missing").unwrap(), None);
        store.set_meta("schema", "v1").unwrap();
        assert_eq!(store.get_meta("schema").unwrap().as_deref(), Some("v1"));
        // set_meta upserts: the same key is overwritten.
        store.set_meta("schema", "v2").unwrap();
        assert_eq!(store.get_meta("schema").unwrap().as_deref(), Some("v2"));
    }

    #[test]
    fn delete_file_removes_row_and_errors_when_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let mut store = Store::open(&db_path).unwrap();

        let mut record = rec("gone.txt", 10);
        store.upsert_file(&["x"], &mut record).unwrap();
        store.delete_file(record.id).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);

        assert!(matches!(
            store.delete_file(record.id),
            Err(SynsoError::NotFound)
        ));
    }

    #[test]
    fn delete_subtree_removes_descendants() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&tmp.path().join("index.db")).unwrap();

        // Tree: a/{fa}, a/b/{fb, sub(dir entry)}, a/b/c/{fc}; sibling z/{fz}.
        // "sub" is a files row with is_dir = 1 (the scanner records walked
        // directories that way) but has no dirs row of its own.
        for (dir_path, name, is_dir) in [
            (vec!["a"], "fa.txt", false),
            (vec!["a", "b"], "fb.txt", false),
            (vec!["a", "b", "c"], "fc.txt", false),
            (vec!["a", "b"], "sub", true),
            (vec!["z"], "fz.txt", false),
        ] {
            let mut record = rec(name, 1);
            record.is_dir = is_dir;
            store.upsert_file(&dir_path, &mut record).unwrap();
        }

        let deleted = store.delete_subtree(&["a"]).unwrap();
        assert_eq!(
            deleted, 4,
            "fa.txt, fb.txt, fc.txt and the dir-entry row sub are removed"
        );

        let remaining_files: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining_files, 1, "only fz.txt survives");
        let remaining_dirs: Vec<String> = {
            let mut stmt = store
                .conn
                .prepare("SELECT name FROM dirs ORDER BY name")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap()
        };
        assert_eq!(
            remaining_dirs,
            vec!["z".to_string()],
            "a, a/b, a/b/c dir rows are gone; sub never had one"
        );

        // A path that resolves to nothing deletes nothing and is not an
        // error (fresh databases have no root-segment row yet).
        assert_eq!(store.delete_subtree(&["missing"]).unwrap(), 0);
        // Empty segment lists are a caller error, same as upsert_file.
        assert!(matches!(
            store.delete_subtree(&[]),
            Err(SynsoError::BadQuery(_))
        ));
    }

    /// Task 9: the one-time startup purge — every `dirs` row named
    /// `$Recycle.Bin` (in any casing, at any depth) loses its whole
    /// subtree: the `files` rows under it AND the `dirs` rows themselves,
    /// in one transaction. Same-ish names (`Recycle.Bin2`) and ordinary
    /// trees stay untouched. Idempotent: a second call finds nothing and
    /// reports 0.
    #[test]
    fn purge_recycle_bin_rows_removes_subtrees_once() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&tmp.path().join("index.db")).unwrap();

        for (dir_path, name) in [
            (vec!["$Recycle.Bin", "S-1-5"], "r1.bin"),
            (vec!["$Recycle.Bin", "S-1-5", "deep"], "r2.bin"),
            (vec!["$RECYCLE.BIN", "S-1-5-21"], "r3.bin"),
            (vec!["$recycle.bin"], "r4.bin"),
            (vec!["Recycle.Bin2"], "keep1.txt"),
            (vec!["docs"], "keep2.txt"),
        ] {
            let mut record = rec(name, 1);
            store.upsert_file(&dir_path, &mut record).unwrap();
        }

        let deleted = store.purge_recycle_bin_rows().unwrap();
        assert_eq!(
            deleted, 4,
            "r1-r4: every recycle-bin files row, nothing else"
        );

        let file_names: Vec<String> = {
            let mut stmt = store
                .conn
                .prepare("SELECT name FROM files ORDER BY name")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap()
        };
        assert_eq!(
            file_names,
            vec!["keep1.txt".to_string(), "keep2.txt".to_string()],
            "only non-recycle files survive"
        );

        let dir_names: Vec<String> = {
            let mut stmt = store
                .conn
                .prepare("SELECT name FROM dirs ORDER BY name")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap()
        };
        assert_eq!(
            dir_names,
            vec!["Recycle.Bin2".to_string(), "docs".to_string()],
            "the recycle roots, their SID children and deeper levels are gone"
        );

        // A purged index has nothing left: the second call is a clean 0.
        assert_eq!(store.purge_recycle_bin_rows().unwrap(), 0);
        // ...and the survivors still survive it.
        assert_eq!(store.all_files().unwrap().len(), 2);
    }

    #[test]
    fn upsert_persists_pinyin_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&tmp.path().join("index.db")).unwrap();

        let mut report = rec("报告.docx", 10);
        store.upsert_file(&["docs"], &mut report).unwrap();
        // ... and handed them back on the record, like id/parent/ext_id.
        assert_eq!(report.py_full, "baogao.docx");
        assert_eq!(report.py_init, "bg.docx");

        // The upsert choke point computed and persisted both keys from the
        // name — callers never pass pinyin in.
        let (py_full, py_init): (String, String) = store
            .conn
            .query_row(
                "SELECT py_full, py_init FROM files WHERE id = ?1",
                params![report.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(py_full, "baogao.docx");
        assert_eq!(py_init, "bg.docx");
    }

    #[test]
    fn migration_v2_backfills_pinyin_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");

        // A database frozen at schema v1, with rows written before the
        // pinyin columns existed.
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(SCHEMA_V1_SQL).unwrap();
            conn.execute_batch(
                "INSERT INTO dirs(id, parent, name) VALUES (1, NULL, 'docs');
                 INSERT INTO files(dir, name, size, ext_id, is_dir) VALUES
                   (1, '报告.docx', 10, 0, 0),
                   (1, '文件ABC', 10, 0, 0);",
            )
            .unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }

        // Opening migrates through v3 and backfills the v2 columns in place.
        let store = Store::open(&db_path).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        for (name, py_full, py_init) in [
            ("报告.docx", "baogao.docx", "bg.docx"),
            ("文件ABC", "wenjianabc", "wjabc"),
        ] {
            let (full, init): (String, String) = store
                .conn
                .query_row(
                    "SELECT py_full, py_init FROM files WHERE name = ?1",
                    params![name],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            assert_eq!(full, py_full, "py_full backfilled for {name}");
            assert_eq!(init, py_init, "py_init backfilled for {name}");
        }

        // Reopening the migrated database is a no-op and keeps the values.
        drop(store);
        let store = Store::open(&db_path).unwrap();
        let full: String = store
            .conn
            .query_row(
                "SELECT py_full FROM files WHERE name = '报告.docx'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(full, "baogao.docx");
    }

    #[test]
    fn update_file_hashes_coalesce_overwrite_and_snapshot_guard() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&tmp.path().join("index.db")).unwrap();

        // rec() builds rows with mtime 1_700_000_000.
        let mut record = rec("memo.txt", 5);
        store.upsert_file(&["docs"], &mut record).unwrap();
        let id = record.id;
        const MTIME: i64 = 1_700_000_000;

        let hashes = |store: &Store| -> (Option<i64>, Option<i64>) {
            store
                .conn
                .query_row(
                    "SELECT hash_first, hash_full FROM files WHERE id = ?1",
                    params![id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap()
        };
        let upd = |mtime: i64, size: u64, first: Option<u64>, full: Option<u64>| HashUpdate {
            id,
            mtime,
            size,
            hash_first: first,
            hash_full: full,
        };

        // A Some overwrites; a None preserves what the row already holds
        // (each stage persists its own column without clobbering the other)
        // — provided the snapshot identity still matches.
        assert_eq!(
            store
                .update_file_hashes(&[upd(MTIME, 5, Some(0x11), None)])
                .unwrap(),
            1,
            "exactly the addressed row is updated"
        );
        assert_eq!(hashes(&store), (Some(0x11), None));

        assert_eq!(
            store
                .update_file_hashes(&[upd(MTIME, 5, None, Some(0x22))])
                .unwrap(),
            1
        );
        assert_eq!(hashes(&store), (Some(0x11), Some(0x22)));

        assert_eq!(
            store
                .update_file_hashes(&[upd(MTIME, 5, Some(0x33), Some(0x44))])
                .unwrap(),
            1
        );
        assert_eq!(hashes(&store), (Some(0x33), Some(0x44)));

        // The snapshot guard: a row replaced (or touched) since the batch
        // was computed matches neither its mtime nor its size — the write
        // is a no-op and the stored values stay untouched.
        assert_eq!(
            store
                .update_file_hashes(&[upd(MTIME + 1, 5, Some(0x99), None)])
                .unwrap(),
            0,
            "an mtime mismatch rejects the write"
        );
        assert_eq!(
            store
                .update_file_hashes(&[upd(MTIME, 6, None, Some(0x99))])
                .unwrap(),
            0,
            "a size mismatch rejects the write"
        );
        assert_eq!(
            hashes(&store),
            (Some(0x33), Some(0x44)),
            "rejected batches leave the row untouched"
        );

        // A batch mixes rows; only matching rows count, unknown ids update
        // nothing, and a repeated id's last matching write wins.
        assert_eq!(
            store
                .update_file_hashes(&[
                    upd(MTIME, 5, Some(0x55), None),
                    upd(MTIME, 5, Some(1), Some(1)),
                    HashUpdate {
                        id: 404,
                        mtime: MTIME,
                        size: 5,
                        hash_first: Some(1),
                        hash_full: Some(1),
                    },
                ])
                .unwrap(),
            2
        );
        assert_eq!(hashes(&store), (Some(1), Some(1)));
    }

    #[test]
    fn extension_normalization_lowercase_no_dot_and_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        let mut store = Store::open(&db_path).unwrap();

        let mut upper = rec("Archive.ZIP", 1);
        store.upsert_file(&["d"], &mut upper).unwrap();
        let mut plain = rec("README", 1);
        store.upsert_file(&["d"], &mut plain).unwrap();

        assert!(upper.ext_id > 0, "dotted extension interns to a real row");
        assert_eq!(plain.ext_id, 0, "no extension maps to ext_id 0");

        // The whole table reads back id-ordered for the hot-index load.
        assert_eq!(
            store.all_extensions().unwrap(),
            vec![(upper.ext_id, "zip".to_string())]
        );

        let conn = Connection::open(&db_path).unwrap();
        let ext: String = conn
            .query_row(
                "SELECT ext FROM extensions WHERE id = ?1",
                params![upper.ext_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(ext, "zip", "extension stored lowercase without leading dot");
        let exts: i64 = conn
            .query_row("SELECT COUNT(*) FROM extensions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(exts, 1, "no sentinel/empty row is interned for missing ext");
    }

    #[test]
    fn heat_snapshot_replaces() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&tmp.path().join("index.db")).unwrap();

        store.replace_heat(&[(1, 300, 10)]).unwrap();
        let count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM heat", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);

        // A second snapshot replaces WHOLESALE: file 1's row is gone and
        // only the new snapshot's row remains — replace, never accumulate.
        store.replace_heat(&[(2, 500, 20)]).unwrap();
        let rows: Vec<(i64, i64, i64)> = {
            let mut stmt = store
                .conn
                .prepare("SELECT file_id, score, at FROM heat")
                .unwrap();
            stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap()
        };
        assert_eq!(rows, vec![(2, 500, 20)]);
    }

    #[test]
    fn heat_migration_reopen_noop() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");

        // First open migrates to v4 (fresh database: CREATE TABLE heat).
        {
            let store = Store::open(&db_path).unwrap();
            let version: i64 = store
                .conn
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap();
            assert_eq!(version, SCHEMA_VERSION);
        }

        // Second open is a no-op: the v4 step must not re-run (CREATE
        // TABLE would error on an existing table) and the heat table
        // keeps working across the reopen.
        let mut store = Store::open(&db_path).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        store.replace_heat(&[(7, 256, 99)]).unwrap();
    }

    #[test]
    fn read_heat_orders_and_limits() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");
        {
            let mut store = Store::open(&db_path).unwrap();
            store
                .replace_heat(&[
                    (1, 100, 1_700_000_000),
                    (2, 500, 1_700_000_000),
                    (3, 300, 1_700_000_000),
                ])
                .unwrap();
        }
        // The cold reader (dedicated read-only connection) serves the
        // startup preheat: hottest first, capped at `limit`.
        let reader = ColdReader::open(&db_path).unwrap();
        assert_eq!(
            reader.read_heat(2).unwrap(),
            vec![(2, 500, 1_700_000_000), (3, 300, 1_700_000_000)]
        );
    }
}
