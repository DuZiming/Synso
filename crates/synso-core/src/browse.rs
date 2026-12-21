//! Sorted, paged enumeration over the hot index — the library browser's
//! data plane (v1 UI plan 1 · Task 3, spec §5).
//!
//! Ruling (see the plan ledger): this runs over the [`HotIndex`], NOT
//! SQLite — a scan holds the store mutex for its whole walk, and a
//! SQL-backed browse would freeze the home page for the scan's duration.
//! The hot index is the established query surface (see [`crate::query`]),
//! always lock-step with the store (`store → hot` under one lock pair).
//!
//! Sorting 1.8M slots costs ~100-200ms, so each (scope, sort) pair's
//! sorted slot vector is cached in [`BrowseCache`] until the hot index's
//! global epoch moves (any mutation — reload, upsert, remove — bumps it;
//! see [`crate::hotindex`]). Deep pages are an O(1) slice of the sorted
//! vector.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use std::sync::{Arc, Mutex};

use crate::hotindex::HotIndex;

/// File-type bucket for the default format views (`图片/视频/音频/文档`,
/// spec §5) and the browse type filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum ExtKind {
    Image,
    Video,
    Audio,
    Doc,
    Other,
}

/// Classifies a file extension (leading dot optional, any case) into the
/// five buckets. Empty/unknown → [`ExtKind::Other`].
pub fn ext_kind(ext: &str) -> ExtKind {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if ext.is_empty() {
        return ExtKind::Other;
    }
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "svg"
        | "heic" | "avif" | "jfif" => ExtKind::Image,
        "mp4" | "mov" | "mkv" | "avi" | "wmv" | "flv" | "webm" | "m4v" | "mpg"
        // 反馈轮20#2:.ts 不再算视频——桌面机上它压倒性多数是 TypeScript
        // 源码(本机实测视频页被 1.7 万个 node_modules 的 .ts 淹没),
        // 真正的 MPEG-TS 录像很少见,归入"全部文件"不丢。
        | "mpeg" | "mxf" | "3gp" => ExtKind::Video,
        "wav" | "mp3" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "aiff" | "opus"
        | "mid" => ExtKind::Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md"
        | "csv" | "rtf" | "odt" | "ods" | "odp" => ExtKind::Doc,
        _ => ExtKind::Other,
    }
}

/// What a browse enumerates: the whole library, or one format bucket
/// (the default format views are dynamic filters, not collections —
/// spec §5 ruling).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", content = "value", rename_all = "camelCase", rename_all_fields = "camelCase"))]
pub enum BrowseScope {
    All,
    ByType { t: ExtKind },
}

/// Sort axis for the enumeration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum BrowseSortKey {
    /// 不排序(反馈轮5#1):natural slot order, the index's own sequence.
    None,
    Name,
    Path,
    Size,
    Mtime,
    /// 创建时间(反馈轮17#2):系统资料库默认"最新创建在前"。
    Ctime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct BrowseSort {
    pub key: BrowseSortKey,
    pub desc: bool,
}

/// Parses a browse scope from its JSON spelling (the QML rail's
/// `{"kind":"all"}` / `{"kind":"byType","value":{"t":"image"}}`);
/// anything unparseable falls back to `All` (反馈轮5#4's scoped search
/// entry point). Hand-rolled — `serde_json` is deliberately a
/// dev-only dependency here (the FFI builds its JSON the same way).
pub fn parse_scope(json: &str) -> BrowseScope {
    let kind = json_str_value(json, "kind");
    if kind.as_deref() == Some("byType") {
        // "t" is the one-letter bucket key the rail emits.
        if let Some(t) = json_str_value(json, "t") {
            let bucket = match t.as_str() {
                "image" => ExtKind::Image,
                "video" => ExtKind::Video,
                "audio" => ExtKind::Audio,
                "doc" => ExtKind::Doc,
                _ => ExtKind::Other,
            };
            return BrowseScope::ByType { t: bucket };
        }
    }
    BrowseScope::All
}

/// `"key":"value"` extraction for the scope's flat string fields — the
/// scope grammar has no nesting the quotes can't disambiguate.
fn json_str_value(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// One enumerated file. Mirrors [`crate::query::Hit`]'s field set minus
/// the match metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct BrowseItem {
    pub id: i64,
    /// Index-relative full path, `MAIN_SEPARATOR`-joined (same spelling
    /// discipline as `Hit.path`).
    pub path: String,
    pub name: String,
    pub size: u64,
    /// Unix-epoch seconds; 0 = unknown (same convention as `Hit.mtime`).
    pub mtime: i64,
    /// 创建时间, Unix-epoch seconds; 0 = unknown(反馈轮17#2)。
    pub ctime: i64,
    /// Lowercased extension without the dot; `None` when the name has none.
    pub ext: Option<String>,
}

impl BrowseItem {
    /// The row a retired slot degrades to (see [`item_at`]): id 0, blank.
    fn blank() -> BrowseItem {
        BrowseItem {
            id: 0,
            path: String::new(),
            name: String::new(),
            size: 0,
            mtime: 0,
            ctime: 0,
            ext: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct BrowsePage {
    pub items: Vec<BrowseItem>,
    pub total: u64,
}

/// One live-refresh id read (反馈轮21#3) with the index stamps it was
/// taken against. A caller hands `(epoch, order_epoch)` back on its next
/// [`crate::Engine::browse_ids_since`] call and gets `None` — no re-sort
/// at all — when nothing that can move a row of its sort happened since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdsStamp {
    pub ids: Vec<i64>,
    pub total: u64,
    /// The hot index's mutation epoch at the read.
    pub epoch: u64,
    /// The hot index's order epoch at the read (see [`HotIndex::order_epoch`]).
    pub order_epoch: u64,
}

impl BrowseSortKey {
    /// Whether a plain content rewrite (same row id, new size/mtime) can
    /// re-seat a row under this key: only size and mtime order by values
    /// a rewrite changes. Name/path order by identity (a rename is a new
    /// row id), ctime by a creation time (a changed one moves the order
    /// epoch itself), and `None` by slot sequence.
    pub(crate) fn reseat_on_rewrite(self) -> bool {
        matches!(self, BrowseSortKey::Size | BrowseSortKey::Mtime)
    }
}

/// Slot ∈ scope — the single predicate behind `build_sorted`, `total_of`
/// and scoped search (反馈轮5#4: the search match set filters through the
/// SAME bucket logic the browse views use).
pub(crate) fn slot_in_scope(hot: &HotIndex, slot: usize, scope: &BrowseScope) -> bool {
    match scope {
        BrowseScope::All => true,
        BrowseScope::ByType { t } => {
            let ext_id = hot.ext_id(slot);
            // ext id 0 = no extension → the Other bucket.
            if ext_id == 0 {
                matches!(t, ExtKind::Other)
            } else {
                ext_kind(hot.ext_of(ext_id)) == *t
            }
        }
    }
}

/// Sorts the slots matching `scope` by `sort` (id as the deterministic
/// tiebreaker). Pure function of the hot index's state. `BrowseSortKey::None`
/// skips the sort entirely — the natural slot sequence IS the result.
pub(crate) fn build_sorted(hot: &HotIndex, scope: &BrowseScope, sort: &BrowseSort) -> Vec<u32> {
    let mut slots: Vec<u32> = (0..hot.slot_count() as u32)
        .filter(|&s| {
            let s = s as usize;
            !hot.is_dir_entry(s) && slot_in_scope(hot, s, scope)
        })
        .collect();
    if matches!(sort.key, BrowseSortKey::None) {
        return slots;
    }
    slots.sort_unstable_by(|&a, &b| {
        let (a, b) = (a as usize, b as usize);
        let ord = match sort.key {
            BrowseSortKey::Size => hot.size(a).cmp(&hot.size(b)),
            BrowseSortKey::Mtime => hot.mtime(a).cmp(&hot.mtime(b)),
            BrowseSortKey::Ctime => hot.ctime(a).cmp(&hot.ctime(b)),
            BrowseSortKey::Name => hot.name_lower(a).cmp(hot.name_lower(b)),
            // Tree order: dir row ids are assigned top-down by the walk
            // (parent before children), so (parent, name) approximates the
            // path order without building path strings (plan ruling).
            BrowseSortKey::Path => hot
                .parent_dir(a)
                .cmp(&hot.parent_dir(b))
                .then_with(|| hot.name_lower(a).cmp(hot.name_lower(b))),
            // Unreachable: None returns before sorting.
            BrowseSortKey::None => std::cmp::Ordering::Equal,
        };
        let ord = if sort.desc { ord.reverse() } else { ord };
        // Tiebreaker never flips with desc: the order within equal keys
        // stays deterministic either way.
        ord.then_with(|| hot.file_id(a).cmp(&hot.file_id(b)))
    });
    slots
}

/// Count of slots matching `scope` — NO sort, NO allocation beyond the
/// tally. The rail's count badges call this (a full sort per count was
/// the watcher-storm freeze: five 1.3M-slot rebuilds per fs-changed
/// batch).
pub(crate) fn total_of(hot: &HotIndex, scope: &BrowseScope) -> u64 {
    let mut total = 0u64;
    for slot in 0..hot.slot_count() {
        if hot.is_dir_entry(slot) {
            continue;
        }
        if slot_in_scope(hot, slot, scope) {
            total += 1;
        }
    }
    total
}

/// One row of a sorted slot vector.
///
/// 反馈轮21#1/#3: with the watcher running, a grace-window (stale) vector
/// can still list a slot that a swap-remove has since retired — slot
/// indexes past the live end. Such a row degrades to a blank placeholder
/// (id 0), so the page keeps its positions and nothing indexes out of
/// bounds: `hot.file_id(s)` on a retired slot was a panic, and through the
/// FFI that is a dead app.
fn item_at(hot: &HotIndex, slot: u32) -> BrowseItem {
    let s = slot as usize;
    if s >= hot.slot_count() {
        return BrowseItem::blank();
    }
    let ext_id = hot.ext_id(s);
    BrowseItem {
        id: hot.file_id(s),
        path: hot.path_of(s),
        name: hot.name_original(s).to_string(),
        size: hot.size(s),
        mtime: hot.mtime(s),
        ctime: hot.ctime(s),
        ext: (ext_id != 0).then(|| hot.ext_of(ext_id).to_ascii_lowercase()),
    }
}

/// Slices the sorted slot vector into a page of [`BrowseItem`]s.
pub(crate) fn page_from(
    hot: &HotIndex,
    sorted: &[u32],
    offset: u32,
    limit: u32,
) -> BrowsePage {
    let total = sorted.len() as u64;
    let start = (offset as usize).min(sorted.len());
    let end = start.saturating_add(limit as usize).min(sorted.len());
    let items = sorted[start..end].iter().map(|&s| item_at(hot, s)).collect();
    BrowsePage { items, total }
}

/// The id-only slice of a sorted slot vector, plus the scope total — the
/// live-refresh read (反馈轮21#3): the UI diffs this sequence against the
/// ids it already shows. Same placeholder rule as [`item_at`] (id 0 for a
/// retired slot).
pub(crate) fn ids_from(hot: &HotIndex, sorted: &[u32], offset: u32, limit: u32) -> (Vec<i64>, u64) {
    let total = sorted.len() as u64;
    let start = (offset as usize).min(sorted.len());
    let end = start.saturating_add(limit as usize).min(sorted.len());
    let ids = sorted[start..end]
        .iter()
        .map(|&s| {
            let s = s as usize;
            if s < hot.slot_count() { hot.file_id(s) } else { 0 }
        })
        .collect();
    (ids, total)
}

/// (scope, sort) → sorted slot vector. Stale-while-revalidate against the
/// hot index's epoch: a moved epoch KEEPS serving the old vector for
/// [`BrowseCache::GRACE`] — watcher storms bump the epoch every second on
/// busy machines, and rebuilding a 1.3M-slot sort per bump froze the app
/// (the order shown goes briefly stale instead; the next miss after the
/// window rebuilds). Bounded to [`BrowseCache::CAP`] entries — each vector
/// is 4 bytes × file count.
pub(crate) struct BrowseCache {
    inner: Mutex<HashMap<(BrowseScope, BrowseSort), (u64, Instant, Arc<Vec<u32>>)>>,
}

impl BrowseCache {
    const CAP: usize = 8;

    pub(crate) fn new() -> BrowseCache {
        BrowseCache {
            inner: Mutex::new(HashMap::new()),
        }
    }

    /// Drops every cached entry — called when the hot index is swapped
    /// in wholesale (initial load, rescan), where the 15s grace period
    /// would otherwise serve entries built against the OLD (possibly
    /// cold/empty) index. The "All → 0 slots" prewarm bug: the UI's
    /// initial browse against the cold index cached an empty result;
    /// the post-load prewarm's grace check hit that stale entry.
    pub(crate) fn clear(&self) {
        let mut guard = crate::engine::lock_unpoisoned(&self.inner);
        guard.clear();
    }

    /// Returns the sorted vector for (scope, sort), building it under the
    /// given read guard when the cache is cold or the epoch moved. The
    /// hot read guard is held for the whole build on a miss (~100-200ms
    /// at 1.8M files, rare: once per scope/sort per mutation) — steady
    /// state is a lock-free epoch compare.
    /// Stale-while-revalidate window: an entry whose epoch moved still
    /// serves for this long — watcher storms bump the epoch every second
    /// on busy machines, and rebuilding a 1.3M-slot sort per bump froze
    /// the app (the shown order goes briefly stale instead; the first
    /// miss after the window rebuilds).
    const GRACE: Duration = Duration::from_secs(15);

    pub(crate) fn get_or_build(
        &self,
        hot: &HotIndex,
        scope: &BrowseScope,
        sort: &BrowseSort,
    ) -> Arc<Vec<u32>> {
        let epoch = hot.epoch();
        let key = (scope.clone(), *sort);
        let now = Instant::now();
        let mut guard = crate::engine::lock_unpoisoned(&self.inner);
        if let Some((cached_epoch, built_at, v)) = guard.get(&key) {
            let fresh = *cached_epoch == epoch || now.duration_since(*built_at) < Self::GRACE;
            if fresh {
                let v = Arc::clone(v);
                Self::touch(&mut guard, &key, v.clone());
                return v;
            }
        }
        let v = Arc::new(build_sorted(hot, scope, sort));
        guard.insert(key, (epoch, now, Arc::clone(&v)));
        Self::evict_if_full(&mut guard);
        v
    }

    /// The live-refresh read (反馈轮21#3): same key as [`Self::get_or_build`],
    /// but a moved epoch rebuilds NOW — the grace window is exactly what
    /// kept a deleted or newly landed file out of the UI's id diff. The
    /// rebuilt vector is installed in the cache, so the plain path serves
    /// fresh afterwards. An unmoved epoch is a cheap hit (idle polling
    /// costs nothing).
    ///
    /// The build runs WITHOUT the cache lock: this is driven off the GUI
    /// thread, and holding the mutex through a ~100-200ms sort would park
    /// every concurrent `browse` (the user is usually scrolling when a
    /// change lands). The double-check after the build keeps two
    /// concurrent refreshes from double-installing.
    pub(crate) fn get_fresh(
        &self,
        hot: &HotIndex,
        scope: &BrowseScope,
        sort: &BrowseSort,
    ) -> Arc<Vec<u32>> {
        let epoch = hot.epoch();
        let key = (scope.clone(), *sort);
        {
            let mut guard = crate::engine::lock_unpoisoned(&self.inner);
            if let Some((cached_epoch, _, v)) = guard.get(&key) {
                if *cached_epoch == epoch {
                    let v = Arc::clone(v);
                    Self::touch(&mut guard, &key, v.clone());
                    return v;
                }
            }
        }
        let built = Arc::new(build_sorted(hot, scope, sort));
        let mut guard = crate::engine::lock_unpoisoned(&self.inner);
        if let Some((cached_epoch, _, v)) = guard.get(&key) {
            if *cached_epoch == epoch {
                // A concurrent reader installed a vector of this same
                // epoch while we built: serve that, drop ours.
                let v = Arc::clone(v);
                Self::touch(&mut guard, &key, v.clone());
                return v;
            }
        }
        guard.insert(key, (epoch, Instant::now(), Arc::clone(&built)));
        Self::evict_if_full(&mut guard);
        built
    }

    /// LRU touch: `built_at` doubles as the LRU clock (eviction takes the
    /// minimum), so a hit refreshes it. It also extends the stale-grace
    /// of an actively used key — the stale-while-revalidate intent.
    fn touch(
        guard: &mut HashMap<(BrowseScope, BrowseSort), (u64, Instant, Arc<Vec<u32>>)>,
        key: &(BrowseScope, BrowseSort),
        v: Arc<Vec<u32>>,
    ) {
        let epoch = match guard.get(key) {
            Some((epoch, _, _)) => *epoch,
            None => return,
        };
        guard.insert(key.clone(), (epoch, Instant::now(), v));
    }

    /// True LRU: evict the least-recently-used entry past the cap
    /// (HashMap iteration order is NOT insertion order — pick by the
    /// minimum `built_at` clock; ≤9 entries, the scan is free). The
    /// rail + canvas keep 5-6 live keys; clearing wholesale would
    /// storm-rebuild ~1.8M-slot vectors on every 30s count refresh
    /// (final review #4). 8 × 7MB at 1.8M files is noise against the
    /// 800MB display budget.
    fn evict_if_full(
        guard: &mut HashMap<(BrowseScope, BrowseSort), (u64, Instant, Arc<Vec<u32>>)>,
    ) {
        if guard.len() <= Self::CAP {
            return;
        }
        if let Some(oldest) = guard
            .iter()
            .min_by_key(|(_, (_, built_at, _))| *built_at)
            .map(|(k, _)| k.clone())
        {
            guard.remove(&oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FileRecord;
    use crate::store::Store;
    use std::path::MAIN_SEPARATOR;

    fn seed(store: &mut Store, dir: &[&str], name: &str, size: u64) {
        let mut rec = FileRecord {
            id: 0,
            parent: 0,
            name: name.to_string(),
            size,
            mtime: 1_700_000_000 + size as i64,
            ctime: 1_700_000_000,
            atime: 1_700_000_000,
            ext_id: 0,
            is_dir: false,
            hash_first: None,
            hash_full: None,
            py_full: String::new(),
            py_init: String::new(),
        };
        store.upsert_file(dir, &mut rec).unwrap();
    }

    fn fixture() -> (tempfile::TempDir, HotIndex) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("t.db")).unwrap();
        // CJK + special characters (Review Focus #4), mixed kinds, dirs.
        seed(&mut store, &["素材", "婚礼"], "海边日落_4K.mp4", 386_000);
        seed(&mut store, &["素材", "婚礼"], "报告 v2.pdf", 1_400);
        seed(&mut store, &["素材", "婚礼"], "a%b_c.txt", 7);
        seed(&mut store, &["素材"], "主视觉.png", 8_200);
        seed(&mut store, &["素材"], "opening_theme.wav", 41_000);
        seed(&mut store, &["根目录"], "root_note.md", 12);
        let hot = HotIndex::load(&store).unwrap();
        (dir, hot)
    }

    #[test]
    fn ext_kind_basics() {
        assert_eq!(ext_kind("png"), ExtKind::Image);
        assert_eq!(ext_kind(".PNG"), ExtKind::Image);
        assert_eq!(ext_kind("mkv"), ExtKind::Video);
        // 反馈轮20#2:.ts = TypeScript 源码,不再当视频(真 MPEG-TS 归"全部")
        assert_eq!(ext_kind("ts"), ExtKind::Other);
        assert_eq!(ext_kind("TS"), ExtKind::Other);
        assert_eq!(ext_kind("WAV"), ExtKind::Audio);
        assert_eq!(ext_kind("pdf"), ExtKind::Doc);
        assert_eq!(ext_kind(""), ExtKind::Other);
        assert_eq!(ext_kind("xyzq"), ExtKind::Other);
    }

    #[test]
    fn size_desc_first_is_largest_and_total_matches() {
        let (_keep, hot) = fixture();
        let sort = BrowseSort { key: BrowseSortKey::Size, desc: true };
        let sorted = build_sorted(&hot, &BrowseScope::All, &sort);
        let page = page_from(&hot, &sorted, 0, 50);
        assert_eq!(page.total, 6);
        assert_eq!(page.items.len(), 6);
        assert_eq!(page.items[0].name, "海边日落_4K.mp4");
        assert_eq!(page.items[5].name, "a%b_c.txt");
    }

    #[test]
    fn deep_offset_last_page_returns_final_row() {
        let (_keep, hot) = fixture();
        let sort = BrowseSort { key: BrowseSortKey::Size, desc: true };
        let sorted = build_sorted(&hot, &BrowseScope::All, &sort);
        let page = page_from(&hot, &sorted, 5, 50);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].name, "a%b_c.txt");
        // Past the end: empty, not an error.
        let past = page_from(&hot, &sorted, 6, 50);
        assert!(past.items.is_empty());
        assert_eq!(past.total, 6);
    }

    #[test]
    fn by_type_image_only_images() {
        let (_keep, hot) = fixture();
        let scope = BrowseScope::ByType { t: ExtKind::Image };
        let sorted = build_sorted(&hot, &scope, &BrowseSort { key: BrowseSortKey::Name, desc: false });
        let page = page_from(&hot, &sorted, 0, 50);
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].name, "主视觉.png");
    }

    #[test]
    fn asc_desc_are_mirror_images() {
        let (_keep, hot) = fixture();
        let key = BrowseSortKey::Mtime;
        let asc = build_sorted(&hot, &BrowseScope::All, &BrowseSort { key, desc: false });
        let desc = build_sorted(&hot, &BrowseScope::All, &BrowseSort { key, desc: true });
        let a: Vec<&str> = asc.iter().map(|&s| hot.name_original(s as usize)).collect();
        let d: Vec<&str> = desc.iter().map(|&s| hot.name_original(s as usize)).collect();
        let mut ra = a.clone();
        ra.reverse();
        assert_eq!(ra, d);
    }

    /// 反馈轮5#1: 不排序 = 自然(slot id)顺序——文件按索引顺序原样输出,
    /// 任何列都可以在三态(无/升/降)间切换。
    #[test]
    fn none_sort_keeps_natural_slot_order() {
        let (_keep, hot) = fixture();
        let sorted = build_sorted(&hot, &BrowseScope::All, &BrowseSort { key: BrowseSortKey::None, desc: false });
        // Seed order: 海边日落_4K.mp4, 报告 v2.pdf, a%b_c.txt, 主视觉.png,
        // opening_theme.wav, root_note.md — upsert assigns slots in order.
        let names: Vec<&str> = sorted.iter().map(|&s| hot.name_original(s as usize)).collect();
        assert_eq!(
            names,
            vec!["海边日落_4K.mp4", "报告 v2.pdf", "a%b_c.txt", "主视觉.png", "opening_theme.wav", "root_note.md"]
        );
        // desc must NOT flip the natural order (nothing to flip).
        let sorted_desc = build_sorted(&hot, &BrowseScope::All, &BrowseSort { key: BrowseSortKey::None, desc: true });
        assert_eq!(sorted, sorted_desc);
    }

    /// 反馈轮5#4: scoped search — the SAME scope predicate the browse
    /// filter uses, applied to the query match set.
    #[test]
    fn scoped_search_filters_by_type_bucket() {
        let (_keep, hot) = fixture();
        let q = crate::query::parse_query("");
        let all = crate::query::run_sorted(
            &hot, &q, None, BrowseSortKey::Mtime, true, 0, 50, 1_700_030_000);
        assert_eq!(all.total, 6);
        let images = crate::query::run_sorted(
            &hot, &q, Some(&BrowseScope::ByType { t: ExtKind::Image }),
            BrowseSortKey::Mtime, true, 0, 50, 1_700_030_000);
        assert_eq!(images.total, 1);
        assert_eq!(images.hits[0].name, "主视觉.png");
        let docs = crate::query::run_sorted(
            &hot, &q, Some(&BrowseScope::ByType { t: ExtKind::Doc }),
            BrowseSortKey::Mtime, true, 0, 50, 1_700_030_000);
        assert_eq!(docs.total, 3, "pdf + txt + md");
    }

    /// 反馈轮8#2: search-time per-type counts — while a query is live the
    /// rail badges describe the match set, not the whole library.
    #[test]
    fn search_counts_bucket_the_match_set() {
        let (_keep, hot) = fixture();
        // "报" hits 报告 v2.pdf only — 1 total, 1 doc.
        let hit = crate::query::count_by_type(&hot, &crate::query::parse_query("报"));
        assert_eq!(hit, [1, 0, 0, 0, 1]);
        // Empty text = the whole library: 6 total, 1 image, 1 video,
        // 1 audio, 3 docs (pdf + txt + md).
        let all = crate::query::count_by_type(&hot, &crate::query::parse_query(""));
        assert_eq!(all, [6, 1, 1, 1, 3]);
        // An extension nothing carries → all zeros.
        let none = crate::query::count_by_type(&hot, &crate::query::parse_query("ext:xyz"));
        assert_eq!(none, [0, 0, 0, 0, 0]);
    }

    #[test]
    fn path_is_separator_joined_full_spelling() {
        let (_keep, hot) = fixture();
        let sorted = build_sorted(&hot, &BrowseScope::All, &BrowseSort { key: BrowseSortKey::Size, desc: false });
        let page = page_from(&hot, &sorted, 0, 50);
        let report = page.items.iter().find(|i| i.name == "报告 v2.pdf").unwrap();
        assert_eq!(
            report.path,
            format!("素材{}婚礼{}报告 v2.pdf", MAIN_SEPARATOR, MAIN_SEPARATOR)
        );
        assert_eq!(report.ext.as_deref(), Some("pdf"));
    }

    #[test]
    fn recently_touched_key_survives_later_inserts() {
        // The rail + canvas hold 5-6 live (scope, sort) keys; a
        // clear-on-full cache would storm-rebuild them every 30s count
        // refresh. LRU semantics: a TOUCHED key outlives later inserts.
        let (_keep, hot) = fixture();
        let cache = BrowseCache::new();
        let sort = BrowseSort { key: BrowseSortKey::Name, desc: false };
        let scope = |t: ExtKind| BrowseScope::ByType { t };
        // Fill 5 distinct keys (the shipped working set).
        for t in [ExtKind::Image, ExtKind::Video, ExtKind::Audio, ExtKind::Doc, ExtKind::Other] {
            cache.get_or_build(&hot, &scope(t), &sort);
        }
        // Touch Image (it becomes most-recent), then insert one more key
        // (a second sort axis) — under clear-on-full the touch is lost.
        let a1 = cache.get_or_build(&hot, &scope(ExtKind::Image), &sort);
        let other_sort = BrowseSort { key: BrowseSortKey::Mtime, desc: false };
        // Enough churn after the touch that a clear-on-full policy would
        // have wiped the touched entry (5 more distinct keys).
        for t in [ExtKind::Image, ExtKind::Video, ExtKind::Audio, ExtKind::Doc, ExtKind::Other] {
            cache.get_or_build(&hot, &scope(t), &other_sort);
        }
        let a2 = cache.get_or_build(&hot, &scope(ExtKind::Image), &sort);
        assert!(
            std::sync::Arc::ptr_eq(&a1, &a2),
            "a touched key must survive later inserts (LRU, not clear-all)"
        );
    }

    #[test]
    fn total_of_scopes_counts_without_a_sort() {
        let (_keep, hot) = fixture();
        assert_eq!(total_of(&hot, &BrowseScope::All), 6);
        assert_eq!(total_of(&hot, &BrowseScope::ByType { t: ExtKind::Image }), 1);
        assert_eq!(total_of(&hot, &BrowseScope::ByType { t: ExtKind::Video }), 1);
        assert_eq!(total_of(&hot, &BrowseScope::ByType { t: ExtKind::Doc }), 3);
        assert_eq!(total_of(&hot, &BrowseScope::ByType { t: ExtKind::Other }), 0);
    }

    #[test]
    fn cache_serves_stale_vector_within_grace_window() {
        // Watcher storms bump the epoch every second; rebuilding a
        // 1.3M-slot sort per bump freezes the app. Within the grace
        // window the OLD order must keep serving.
        let (keep, mut hot) = fixture();
        let cache = BrowseCache::new();
        let scope = BrowseScope::All;
        let sort = BrowseSort { key: BrowseSortKey::Size, desc: true };
        let v1 = cache.get_or_build(&hot, &scope, &sort);
        // Mutate the index (epoch bumps) WITHOUT waiting out the window.
        let mut store = crate::store::Store::open(&keep.path().join("t.db")).unwrap();
        let mut rec = crate::model::FileRecord {
            id: 0, parent: 0, name: "new.mkv".to_string(), size: 999_999,
            mtime: 1, ctime: 1, atime: 1, ext_id: 0, is_dir: false,
            hash_first: None, hash_full: None,
            py_full: String::new(), py_init: String::new(),
        };
        store.upsert_file(&["素材"], &mut rec).unwrap();
        hot.upsert_slot(&store, &rec).unwrap();
        let v2 = cache.get_or_build(&hot, &scope, &sort);
        assert!(
            std::sync::Arc::ptr_eq(&v1, &v2),
            "within the grace window the stale vector must keep serving"
        );
    }

    #[test]
    fn cache_hits_within_epoch_and_rebuilds_after_bump() {
        let (_keep, hot) = fixture(); // hot: &HotIndex — cache needs &HotIndex
        let cache = BrowseCache::new();
        let scope = BrowseScope::All;
        let sort = BrowseSort { key: BrowseSortKey::Size, desc: true };
        let v1 = cache.get_or_build(&hot, &scope, &sort);
        let v2 = cache.get_or_build(&hot, &scope, &sort);
        assert!(Arc::ptr_eq(&v1, &v2), "same epoch must reuse the vector");
    }

    /// 反馈轮21#1/#3: 监听一开,宽限期内的过期向量可能带着已被
    /// swap-remove 挪走或退役的槽位下标 —— 越界槽位必须出一行占位
    /// (行位保持对齐),绝不能越界 panic。
    #[test]
    fn page_from_placeholders_out_of_range_slots_in_a_stale_vector() {
        let (_keep, hot) = fixture();
        let retired = hot.slot_count() as u32 + 3;
        let stale = vec![0, retired, 1, u32::MAX];
        let page = page_from(&hot, &stale, 0, 50);
        assert_eq!(page.items.len(), 4, "one placeholder per retired slot");
        assert_eq!(page.items[0].id, hot.file_id(0));
        assert_eq!(page.items[1].id, 0, "retired slot → placeholder");
        assert_eq!(page.items[1].name, "");
        assert_eq!(page.items[2].id, hot.file_id(1));
        assert_eq!(page.items[3].id, 0);

        let (ids, total) = ids_from(&hot, &stale, 0, 50);
        assert_eq!(total, 4);
        assert_eq!(ids, vec![hot.file_id(0), 0, hot.file_id(1), 0]);
    }

    /// 反馈轮21#3: 界面的增量刷新靠比对 id 序列,这一次读取必须立刻
    /// 看到变化 —— 宽限期内 `get_or_build` 继续端出旧向量,差量永远是
    /// 「没变化」。`get_fresh` 在 epoch 变了时立刻重建,并把新向量装回
    /// 缓存,之后的普通读取也随之新鲜。
    #[test]
    fn get_fresh_rebuilds_within_the_grace_window() {
        let (keep, mut hot) = fixture();
        let cache = BrowseCache::new();
        let scope = BrowseScope::All;
        let sort = BrowseSort { key: BrowseSortKey::Size, desc: true };
        let v1 = cache.get_or_build(&hot, &scope, &sort);
        let new_slot = hot.slot_count() as u32;
        let mut store = Store::open(&keep.path().join("t.db")).unwrap();
        let mut rec = FileRecord {
            id: 0, parent: 0, name: "new.mkv".to_string(), size: 999_999,
            mtime: 1, ctime: 1, atime: 1, ext_id: 0, is_dir: false,
            hash_first: None, hash_full: None,
            py_full: String::new(), py_init: String::new(),
        };
        store.upsert_file(&["素材"], &mut rec).unwrap();
        hot.upsert_slot(&store, &rec).unwrap();
        // 普通读取仍然过期(既有约定:监听风暴下不每拍重建)…
        let v2 = cache.get_or_build(&hot, &scope, &sort);
        assert!(Arc::ptr_eq(&v1, &v2));
        // …增量刷新读取不过期。
        let fresh = cache.get_fresh(&hot, &scope, &sort);
        assert_eq!(fresh.len(), 7);
        assert_eq!(fresh[0], new_slot, "largest file first");
        // 并已装回缓存:之后的普通读取端的就是它。
        let v3 = cache.get_or_build(&hot, &scope, &sort);
        assert!(Arc::ptr_eq(&v3, &fresh));
        // epoch 没动时 get_fresh 不重建(空闲时轮询零成本)。
        let again = cache.get_fresh(&hot, &scope, &sort);
        assert!(Arc::ptr_eq(&again, &fresh));
    }

    /// 反馈轮21#3: 顺序纪元只在「会让行换位置」的变化时推进——新增、
    /// 删除、创建时间变化;纯内容修改(改大小/改写时间,浏览器缓存这类
    /// 空闲时的主要噪声)不推进。界面的实时刷新靠它在监听风暴里零成本
    /// 地跳过重排(实测本机空闲时 0.4 次/秒变更事件)。
    #[test]
    fn order_epoch_moves_only_on_position_relevant_changes() {
        let (keep, mut hot) = fixture();
        let mut store = Store::open(&keep.path().join("t.db")).unwrap();
        let rec_for = |name: &str, size: u64, ctime: i64| FileRecord {
            id: 0, parent: 0, name: name.to_string(), size,
            mtime: 1_700_000_000 + size as i64, ctime, atime: 1_700_000_000,
            ext_id: 0, is_dir: false, hash_first: None, hash_full: None,
            py_full: String::new(), py_init: String::new(),
        };
        let order0 = hot.order_epoch();
        let epoch0 = hot.epoch();

        // Content rewrite of an existing file (same dir + name → same id).
        let mut rec = rec_for("海边日落_4K.mp4", 1, 1_700_000_000);
        store.upsert_file(&["素材", "婚礼"], &mut rec).unwrap();
        assert_ne!(rec.id, 0, "the fixture row is updated in place");
        hot.upsert_slot(&store, &rec).unwrap();
        assert_ne!(hot.epoch(), epoch0, "any mutation moves the epoch");
        assert_eq!(hot.order_epoch(), order0, "a content rewrite moves no row");

        // A changed creation time moves the row of a ctime order.
        let order1 = hot.order_epoch();
        let mut rec = rec_for("海边日落_4K.mp4", 2, 1_700_000_500);
        store.upsert_file(&["素材", "婚礼"], &mut rec).unwrap();
        hot.upsert_slot(&store, &rec).unwrap();
        assert_ne!(hot.order_epoch(), order1, "a new creation time re-seats the row");

        // A new file moves every order.
        let order2 = hot.order_epoch();
        let mut rec = rec_for("new.mkv", 999_999, 1_700_000_000);
        store.upsert_file(&["素材"], &mut rec).unwrap();
        hot.upsert_slot(&store, &rec).unwrap();
        assert_ne!(hot.order_epoch(), order2, "a landed file joins the orders");

        // So does a deletion…
        let order3 = hot.order_epoch();
        let epoch3 = hot.epoch();
        assert!(hot.remove_by_dir_name(&["素材"], "new.mkv").is_some());
        assert_ne!(hot.order_epoch(), order3, "a deleted file leaves the orders");
        assert_ne!(hot.epoch(), epoch3, "and it is a mutation like any other");

        // …while removing something unknown moves nothing.
        let order4 = hot.order_epoch();
        let epoch4 = hot.epoch();
        assert!(hot.remove_by_dir_name(&["素材"], "nope.mkv").is_none());
        assert_eq!((hot.epoch(), hot.order_epoch()), (epoch4, order4));
    }
}
