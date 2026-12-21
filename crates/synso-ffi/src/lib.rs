// synso-ffi: C ABI wrapper over the synso-core engine, for the Qt C++
// frontend. The Qt side dlopens/links synso_ffi.lib and calls these
// functions; all types are C-compatible (no Rust slices/enums cross the
// boundary). Strings are UTF-8 `*mut c_char`; the caller frees them with
// `synso_free_string`. Multi-value returns use out-structs with explicit
// counts.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;

use synso_core::{
    BrowsePage, BrowseScope, BrowseSort, BrowseSortKey, Engine, EngineOptions, ExtKind,
    LibraryStats,
};

/// Parses the scope JSON string ("all" or {"kind":"byType","value":{"t":"image"}})
/// without requiring serde derives on synso-core types.
fn parse_scope(s: &str) -> Option<BrowseScope> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?;
    match v.get("kind")?.as_str()? {
        "all" => Some(BrowseScope::All),
        "byType" => {
            let t = v.get("value")?.get("t")?.as_str()?;
            let kind = match t {
                "image" => ExtKind::Image,
                "video" => ExtKind::Video,
                "audio" => ExtKind::Audio,
                "doc" => ExtKind::Doc,
                _ => ExtKind::Other,
            };
            Some(BrowseScope::ByType { t: kind })
        }
        _ => None,
    }
}

/// Opaque engine handle — a boxed `Engine` behind a raw pointer.
pub struct EngineHandle {
    pub engine: Engine,
}

// ── C-compatible result types ──

#[repr(C)]
pub struct SynsoFileItem {
    pub id: i64,
    pub name: *mut c_char,
    pub dir_path: *mut c_char,
    pub size: i64,
    pub mtime: i64,
    pub ctime: i64,
}

#[repr(C)]
pub struct SynsoBrowseResult {
    pub items: *mut SynsoFileItem,
    pub count: i32,
    pub total: i64,
}

#[repr(C)]
pub struct SynsoLibraryStatsC {
    pub files: i64,
    pub dirs: i64,
    pub total_bytes: i64,
    pub hashed_first: i64,
    pub hashed_full: i64,
    pub hash_skipped: i64,
    pub last_scan_at: i64, // epoch sec, -1 = never
}

// ── Engine lifecycle ──

#[no_mangle]
pub extern "C" fn synso_engine_open(db_path: *const c_char) -> *mut EngineHandle {
    if db_path.is_null() {
        return std::ptr::null_mut();
    }
    let path_str = match unsafe { CStr::from_ptr(db_path) }.to_str() {
        Ok(s) => PathBuf::from(s),
        Err(_) => return std::ptr::null_mut(),
    };
    let parent = path_str.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    if let Err(e) = std::fs::create_dir_all(parent) {
        eprintln!("synso-ffi: cannot create db parent dir: {e}");
        return std::ptr::null_mut();
    }
    match Engine::open(&path_str, EngineOptions::default()) {
        Ok(engine) => {
            doublectrl::spawn_once();
            Box::into_raw(Box::new(EngineHandle { engine }))
        }
        Err(e) => {
            eprintln!("synso-ffi: engine open failed: {e}");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn synso_engine_close(handle: *mut EngineHandle) {
    if !handle.is_null() {
        unsafe { drop(Box::from_raw(handle)) };
    }
}

// ── Virtual-scrolling browse (core data path) ──

/// Decodes the `scope_json` argument; `None` on null or invalid UTF-8
/// (callers fall back to the whole library, as `synso_browse` always has).
fn scope_arg(scope_json: *const c_char) -> Option<BrowseScope> {
    if scope_json.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(scope_json) }.to_str().ok()?;
    Some(parse_scope(s).unwrap_or(BrowseScope::All))
}

/// Decodes the `(sort_key, sort_desc)` argument pair.
fn sort_arg(sort_key: i32, sort_desc: i32) -> BrowseSort {
    let key = match sort_key {
        -1 => BrowseSortKey::None, // 不排序(反馈轮5#1):natural order
        0 => BrowseSortKey::Name,
        1 => BrowseSortKey::Path,
        2 => BrowseSortKey::Size,
        3 => BrowseSortKey::Mtime,
        4 => BrowseSortKey::Ctime, // 创建时间(反馈轮17#2)
        _ => BrowseSortKey::Path,
    };
    BrowseSort {
        key,
        desc: sort_desc != 0,
    }
}

#[no_mangle]
pub extern "C" fn synso_browse(
    handle: *mut EngineHandle,
    scope_json: *const c_char,
    sort_key: i32,
    sort_desc: i32,
    offset: i32,
    limit: i32,
) -> SynsoBrowseResult {
    let empty = SynsoBrowseResult {
        items: std::ptr::null_mut(),
        count: 0,
        total: 0,
    };
    if handle.is_null() || scope_json.is_null() {
        return empty;
    }
    let handle = unsafe { &*handle };
    let scope = scope_arg(scope_json).unwrap_or(BrowseScope::All);
    let sort = sort_arg(sort_key, sort_desc);

    let BrowsePage { items, total } = handle.engine.browse(
        scope,
        sort,
        offset.max(0) as u32,
        limit.max(0).max(200) as u32,
    );

    let count = items.len();
    let mut c_items: Vec<SynsoFileItem> = items
        .into_iter()
        .map(|it| {
            // 反馈轮9#1:引擎路径用 MAIN_SEPARATOR(Windows 为 '\'),
            // 只按 '/' 切在 Windows 上永远切不中 → dir_path 空、前端
            // 只剩文件名。两种分隔符都认。
            let dir = it
                .path
                .rsplit_once(|c| c == '/' || c == '\\')
                .map(|(d, _)| d.to_string())
                .unwrap_or_default();
            SynsoFileItem {
                id: it.id,
                name: CString::new(it.name).unwrap_or_default().into_raw(),
                dir_path: CString::new(dir).unwrap_or_default().into_raw(),
                size: it.size as i64,
                mtime: it.mtime,
                ctime: it.ctime,
            }
        })
        .collect();

    // Transfer ownership to C: shrink to cap==len, then leak the Vec's
    // buffer (the caller frees it via synso_free_browse_result which
    // reconstructs with Vec::from_raw_parts(ptr, len, len)).
    c_items.shrink_to_fit();
    let items_ptr = c_items.as_mut_ptr();
    std::mem::forget(c_items);

    SynsoBrowseResult {
        items: if count == 0 { std::ptr::null_mut() } else { items_ptr },
        count: count as i32,
        total: total as i64,
    }
}

#[no_mangle]
pub extern "C" fn synso_free_browse_result(result: *mut SynsoBrowseResult) {
    if result.is_null() {
        return;
    }
    let result = unsafe { &mut *result };
    if !result.items.is_null() && result.count > 0 {
        let items =
            unsafe { Vec::from_raw_parts(result.items, result.count as usize, result.count as usize) };
        for item in items {
            unsafe {
                if !item.name.is_null() {
                    drop(CString::from_raw(item.name));
                }
                if !item.dir_path.is_null() {
                    drop(CString::from_raw(item.dir_path));
                }
            }
        }
    }
    result.items = std::ptr::null_mut();
    result.count = 0;
    result.total = 0;
}

// ── Live refresh: id read + filesystem watcher (反馈轮21#1/#3) ──

#[repr(C)]
pub struct SynsoIdResult {
    pub ids: *mut i64,
    pub count: i32,
    pub total: i64,
}

/// Same `(scope_json, sort_key, sort_desc)` addressing as `synso_browse`,
/// but only the page's row ids come back (plus the scope total) — the
/// live-refresh read the UI diffs against the ids it already shows.
///
/// `mode`: 0 = the plain cached path (cheap, may be up to the sort cache's
/// grace window stale — fine for appending rows while scrolling);
/// 1 = fresh: rebuilds when the epoch moved (~100-200ms at 1.8M files —
/// drive it off the GUI thread); 2 = poll: hands the `since_epoch` /
/// `since_order` stamps of the last read back and answers `count == -1`
/// (ids null, total 0, stamps untouched) when nothing that can move a
/// row of this sort happened since — no re-sort at all. Negative stamps
/// mean "no stamp yet" and always read fresh.
///
/// `out_epoch` / `out_order` (nullable) receive the index stamps of a
/// real read — hand them back on the next poll. Free with
/// `synso_free_id_result` (a `count == -1` result needs no freeing, but
/// passing it is harmless).
#[no_mangle]
pub extern "C" fn synso_browse_ids(
    handle: *mut EngineHandle,
    scope_json: *const c_char,
    sort_key: i32,
    sort_desc: i32,
    offset: i32,
    limit: i32,
    mode: i32,
    since_epoch: i64,
    since_order: i64,
    out_epoch: *mut i64,
    out_order: *mut i64,
) -> SynsoIdResult {
    let unchanged = SynsoIdResult {
        ids: std::ptr::null_mut(),
        count: -1,
        total: 0,
    };
    if handle.is_null() || scope_json.is_null() {
        return SynsoIdResult {
            ids: std::ptr::null_mut(),
            count: 0,
            total: 0,
        };
    }
    let Some(scope) = scope_arg(scope_json) else {
        return SynsoIdResult {
            ids: std::ptr::null_mut(),
            count: 0,
            total: 0,
        };
    };
    let sort = sort_arg(sort_key, sort_desc);
    let engine = &unsafe { &*handle }.engine;
    let offset = offset.max(0) as u32;
    let limit = limit.max(0) as u32;

    let (ids, total, epoch, order) = match mode {
        1 => {
            let st = engine.browse_ids(scope, sort, offset, limit, true);
            (st.ids, st.total, st.epoch, st.order_epoch)
        }
        2 => {
            // No stamp yet: (0, 0) differs from every live stamp pair
            // (both epochs start at a nonzero global counter), so the
            // poll reads fresh.
            let seen = if since_epoch < 0 || since_order < 0 {
                (0, 0)
            } else {
                (since_epoch as u64, since_order as u64)
            };
            match engine.browse_ids_since(scope, sort, offset, limit, seen) {
                Some(stamp) => (stamp.ids, stamp.total, stamp.epoch, stamp.order_epoch),
                None => return unchanged,
            }
        }
        _ => {
            let st = engine.browse_ids(scope, sort, offset, limit, false);
            (st.ids, st.total, st.epoch, st.order_epoch)
        }
    };

    // Not a panic hazard: these are plain integer stores (no unwind past
    // the FFI edge), and null callers pass null.
    if !out_epoch.is_null() {
        unsafe { *out_epoch = epoch as i64 };
    }
    if !out_order.is_null() {
        unsafe { *out_order = order as i64 };
    }

    // Same ownership transfer as synso_browse: a boxed slice is exactly
    // len long (capacity == length, guaranteed — unlike shrink_to_fit,
    // which std may skip), then leaked (synso_free_id_result
    // reconstructs it to drop).
    let count = ids.len();
    let ids_ptr = Box::into_raw(ids.into_boxed_slice()) as *mut i64;

    SynsoIdResult {
        ids: if count == 0 { std::ptr::null_mut() } else { ids_ptr },
        count: count as i32,
        total: total as i64,
    }
}

#[no_mangle]
pub extern "C" fn synso_free_id_result(result: *mut SynsoIdResult) {
    if result.is_null() {
        return;
    }
    let result = unsafe { &mut *result };
    if !result.ids.is_null() && result.count > 0 {
        let n = result.count as usize;
        drop(unsafe { Vec::from_raw_parts(result.ids, n, n) });
    }
    result.ids = std::ptr::null_mut();
    result.count = 0;
    result.total = 0;
}

/// Starts live filesystem awareness on the engine's scan roots
/// (ReadDirectoryChangesW, quiet-window batched, applied incrementally to
/// the store and the hot index, then announced as event type 3). Without
/// it, files added, changed or deleted after the last scan are invisible
/// to every page until a rescan — the Qt app never called it. A watcher
/// already running makes this a no-op (restarts after a scope change are
/// the engine's own job). `0` ok, `2` engine error, `-1` bad handle.
#[no_mangle]
pub extern "C" fn synso_start_watcher(handle: *mut EngineHandle) -> i32 {
    if handle.is_null() {
        return -1;
    }
    match unsafe { &*handle }.engine.start_watcher() {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

// ── Search ──

/// `sort_key`: -1 = relevance (the default path); 0..3 = Name/Path/
/// Size/Mtime over the FULL match set (Engine::search_sorted). Hits and
/// total are shaped exactly like the relevance path. `scope_json` (反馈
/// 轮5#4) filters the match set through the browse bucket predicate —
/// the rail's current category applies to search too.
#[no_mangle]
pub extern "C" fn synso_search(
    handle: *mut EngineHandle,
    query: *const c_char,
    scope_json: *const c_char,
    sort_key: i32,
    sort_desc: i32,
    offset: i32,
    limit: i32,
) -> SynsoBrowseResult {
    let empty = SynsoBrowseResult {
        items: std::ptr::null_mut(),
        count: 0,
        total: 0,
    };
    if handle.is_null() || query.is_null() {
        return empty;
    }
    let handle = unsafe { &*handle };
    let query_str = match unsafe { CStr::from_ptr(query) }.to_str() {
        Ok(s) => s,
        Err(_) => return empty,
    };
    let scope_str: String = if scope_json.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(scope_json) }
            .to_str()
            .unwrap_or("")
            .to_string()
    };

    let result = if sort_key >= 0 && sort_key <= 4 {
        let key = match sort_key {
            0 => synso_core::BrowseSortKey::Name,
            1 => synso_core::BrowseSortKey::Path,
            2 => synso_core::BrowseSortKey::Size,
            3 => synso_core::BrowseSortKey::Mtime,
            _ => synso_core::BrowseSortKey::Ctime,
        };
        handle.engine.search_sorted_scoped(
            query_str,
            &scope_str,
            key,
            sort_desc != 0,
            offset.max(0) as u32,
            limit.max(0).max(200) as u32,
        )
    } else {
        handle
            .engine
            .search_scoped(query_str, &scope_str, offset.max(0) as u32, limit.max(0).max(200) as u32)
    };
    let count = result.hits.len();
    let mut c_items: Vec<SynsoFileItem> = result
        .hits
        .into_iter()
        .map(|h| {
            // 同上(反馈轮9#1):两种分隔符都认,Windows 反斜杠不落空。
            let dir = h
                .path
                .rsplit_once(|c| c == '/' || c == '\\')
                .map(|(d, _)| d.to_string())
                .unwrap_or_default();
            SynsoFileItem {
                id: h.id,
                name: CString::new(h.name).unwrap_or_default().into_raw(),
                dir_path: CString::new(dir).unwrap_or_default().into_raw(),
                size: h.size as i64,
                mtime: h.mtime,
                ctime: h.ctime,
            }
        })
        .collect();

    c_items.shrink_to_fit();
    let items_ptr = c_items.as_mut_ptr();
    std::mem::forget(c_items);

    SynsoBrowseResult {
        items: if count == 0 { std::ptr::null_mut() } else { items_ptr },
        count: count as i32,
        total: result.total as i64,
    }
}

// ── Rail counts (left sidebar, one call for all five) ──

#[no_mangle]
pub extern "C" fn synso_rail_counts(handle: *mut EngineHandle) -> *mut i64 {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let handle = unsafe { &*handle };
    let counts = handle.engine.rail_counts();
    let boxed: Box<[i64; 5]> = Box::new([
        counts[0] as i64,
        counts[1] as i64,
        counts[2] as i64,
        counts[3] as i64,
        counts[4] as i64,
    ]);
    Box::into_raw(boxed) as *mut i64
}

// ── Library stats (status bar) ──

/// 反馈轮8#2: the rail's five per-type counts over the SEARCH match set
/// (the badges while a query is live). Free with `synso_free_i64_array`.
#[no_mangle]
pub extern "C" fn synso_search_counts(handle: *mut EngineHandle, query: *const c_char) -> *mut i64 {
    if handle.is_null() || query.is_null() {
        return std::ptr::null_mut();
    }
    let handle = unsafe { &*handle };
    let Ok(text) = unsafe { CStr::from_ptr(query) }.to_str() else {
        return std::ptr::null_mut();
    };
    let counts = handle.engine.search_counts(text);
    let boxed: Box<[i64; 5]> = Box::new([
        counts[0] as i64,
        counts[1] as i64,
        counts[2] as i64,
        counts[3] as i64,
        counts[4] as i64,
    ]);
    Box::into_raw(boxed) as *mut i64
}

#[no_mangle]
pub extern "C" fn synso_library_stats(handle: *mut EngineHandle) -> SynsoLibraryStatsC {
    let null_stats = SynsoLibraryStatsC {
        files: 0,
        dirs: 0,
        total_bytes: 0,
        hashed_first: 0,
        hashed_full: 0,
        hash_skipped: 0,
        last_scan_at: -1,
    };
    if handle.is_null() {
        return null_stats;
    }
    let handle = unsafe { &*handle };
    let LibraryStats {
        files,
        dirs,
        total_bytes,
        hashed_first,
        hashed_full,
        hash_skipped,
        last_scan_at,
    } = handle.engine.library_stats();
    SynsoLibraryStatsC {
        files: files as i64,
        dirs: dirs as i64,
        total_bytes: total_bytes as i64,
        hashed_first: hashed_first as i64,
        hashed_full: hashed_full as i64,
        hash_skipped: hash_skipped as i64,
        last_scan_at: last_scan_at.map(|v| v as i64).unwrap_or(-1),
    }
}

// ── Event callback ──

pub type SynsoEventCallback = extern "C" fn(event_type: i32, payload_json: *const c_char);

/// Process-wide callback store: the engine-event forwarder AND the
/// double-Ctrl fire thread both read it (wave-1 Task 9). Set by
/// `synso_set_callback`; a null/unset store silently drops events.
static EVENT_CALLBACK: std::sync::RwLock<Option<SynsoEventCallback>> =
    std::sync::RwLock::new(None);

/// Fires one callback event from any thread (no-op when unset).
pub(crate) fn fire_event(type_id: i32, payload: &str) {
    let guard = EVENT_CALLBACK.read().unwrap();
    if let Some(cb) = *guard {
        if let Ok(c_payload) = CString::new(payload) {
            cb(type_id, c_payload.as_ptr());
        }
    }
}

#[no_mangle]
pub extern "C" fn synso_set_callback(handle: *mut EngineHandle, cb: SynsoEventCallback) {
    if handle.is_null() {
        return;
    }
    *EVENT_CALLBACK.write().unwrap() = Some(cb);
    let rx = unsafe { &*handle }.engine.subscribe();
    std::thread::Builder::new()
        .name("synso-ffi-event-forwarder".into())
        .spawn(move || {
            use synso_core::EngineEvent;
            while let Ok(event) = rx.recv() {
                let (type_id, payload) = match &event {
                    EngineEvent::ScanProgress { done, total } => (
                        0,
                        format!("{{\"done\":{done},\"total\":{total}}}"),
                    ),
                    EngineEvent::ScanFinished { files, dirs } => (
                        1,
                        format!("{{\"files\":{files},\"dirs\":{dirs}}}"),
                    ),
                    EngineEvent::ScanFailed { errors, message } => (
                        2,
                        format!("{{\"errors\":{errors},\"message\":\"{message}\"}}"),
                    ),
                    EngineEvent::FsChanged => (3, "{}".to_string()),
                    EngineEvent::DedupProgress { phase, done, total } => (
                        4,
                        format!("{{\"phase\":\"{phase:?}\",\"done\":{done},\"total\":{total}}}"),
                    ),
                    EngineEvent::DedupFinished { groups } => (
                        5,
                        format!("{{\"groups\":{groups}}}"),
                    ),
                };
                fire_event(type_id, &payload);
            }
        })
        .ok();
}

// ── Capacity tree (for the sunburst chart) ──

#[no_mangle]
pub extern "C" fn synso_capacity_tree(
    handle: *mut EngineHandle,
    root_path: *const c_char,
    depth: i32,
) -> *mut c_char {
    if handle.is_null() || root_path.is_null() {
        return std::ptr::null_mut();
    }
    let handle = unsafe { &*handle };
    let root = match unsafe { CStr::from_ptr(root_path) }.to_str() {
        Ok(s) => s.to_string(),
        Err(_) => return std::ptr::null_mut(),
    };

    match handle.engine.size_tree(&root, depth as u8, 2000) {
        Some(node) => {
            let json = size_node_to_json(&node);
            match CString::new(json) {
                Ok(c) => c.into_raw(),
                Err(_) => std::ptr::null_mut(),
            }
        }
        None => std::ptr::null_mut(),
    }
}

fn size_node_to_json(node: &synso_core::SizeNode) -> String {
    let mut s = format!(
        "{{\"name\":\"{}\",\"bytes\":{}",
        node.name.replace('\\', "\\\\").replace('"', "\\\""),
        node.size
    );
    if !node.children.is_empty() {
        s.push_str(",\"children\":[");
        for (i, child) in node.children.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&size_node_to_json(child));
        }
        s.push(']');
    }
    s.push('}');
    s
}

// ── Dedup groups (for the dedup view) ──

/// One JSON group row's head (`hash` or `name` + `wasted`), shared by all
/// three dedup lenses.
fn dedup_group_json_head(hash: Option<u64>, name: Option<&str>, wasted: u64, size: Option<u64>) -> String {
    let mut s = String::from("{");
    if let Some(h) = hash {
        // 反馈轮17#3:哈希改 16 位十六进制字符串——u64 当数字发,
        // JSON 到 C++ 的 qint64 会溢出归零(页面上大片 "#0")。
        s.push_str(&format!("\"hash\":\"{h:016x}\","));
    }
    if let Some(n) = name {
        s.push_str(&format!("\"name\":\"{}\",", escape_json(n)));
    }
    if let Some(sz) = size {
        s.push_str(&format!("\"size\":{sz},"));
    }
    s.push_str(&format!("\"wasted\":{wasted},\"members\":["));
    s
}

#[no_mangle]
pub extern "C" fn synso_dedup_groups(
    handle: *mut EngineHandle,
    dedup_type: i32,
    offset: i32,
    limit: i32,
) -> *mut c_char {
    use synso_core::{DedupPage, Hit, NameGroupKind, NameGroupPage};

    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let name_page: Option<NameGroupPage> = match dedup_type {
        1 | 2 => {
            let kind = if dedup_type == 1 { NameGroupKind::SameNameSameExt } else { NameGroupKind::SameNameAnyExt };
            Some(
                unsafe { &*handle }.engine.name_groups(kind, offset.max(0) as u32, limit.max(1).max(100) as u32),
            )
        }
        _ => None,
    };
    let content_page: Option<DedupPage> = if dedup_type == 0 {
        Some(unsafe { &*handle }.engine.dedup_groups(offset.max(0) as u32, limit.max(1).max(100) as u32))
    } else {
        None
    };

    // Serialize as JSON: {"total": N, "groups": [...]} — content groups
    // carry hash+size (wasted = size*(count-1)); name groups carry
    // name+wasted. Members are identical in shape:
    // {id,name,path(dir),size,mtime}.
    let total = name_page.as_ref().map(|p| p.total).or(content_page.as_ref().map(|p| p.total_alive as u64)).unwrap_or(0);
    let mut s = format!("{{\"total\":{total},\"groups\":[");

    let mut push_member = |s: &mut String, first: &mut bool, hit: &Hit| {
        if !*first {
            s.push(',');
        }
        *first = false;
        let dir = hit.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        s.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"path\":\"{}\",\"size\":{},\"mtime\":{}}}",
            hit.id,
            escape_json(&hit.name),
            escape_json(dir),
            hit.size,
            hit.mtime
        ));
    };

    if let Some(page) = &name_page {
        for (gi, group) in page.groups.iter().enumerate() {
            if gi > 0 {
                s.push(',');
            }
            s.push_str(&dedup_group_json_head(None, Some(&group.name), group.wasted, None));
            let mut first = true;
            for m in &group.members {
                push_member(&mut s, &mut first, m);
            }
            s.push_str("]}");
        }
    }
    if let Some(page) = &content_page {
        for (gi, group) in page.groups.iter().enumerate() {
            if gi > 0 {
                s.push(',');
            }
            let wasted = group.size * group.members.len().saturating_sub(1) as u64;
            s.push_str(&dedup_group_json_head(Some(group.hash), None, wasted, Some(group.size)));
            let mut first = true;
            for m in &group.members {
                push_member(&mut s, &mut first, m);
            }
            s.push_str("]}");
        }
    }
    s.push_str("]}");

    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

// ── Scan / dedup control ──

#[no_mangle]
pub extern "C" fn synso_scan_start(handle: *mut EngineHandle) {
    if !handle.is_null() {
        unsafe { &*handle }.engine.start_full_scan();
    }
}

#[no_mangle]
pub extern "C" fn synso_dedup_start(handle: *mut EngineHandle) {
    if !handle.is_null() {
        unsafe { &*handle }.engine.dedup_start();
    }
}

// ── Recycle-bin deletion (the dedup decision flow) ──

/// Moves the given file ids to the OS recycle bin and updates the index
/// in the same step. Returns the count actually deleted; unknown or
/// already-gone ids are skipped (the engine's rule), `-1` marks a
/// parameter/engine error. An empty list is a plain `0`.
#[no_mangle]
pub extern "C" fn synso_delete_to_trash(handle: *mut EngineHandle, ids: *const i64, ids_len: i32) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let ids: Vec<synso_core::model::FileId> = if ids.is_null() || ids_len <= 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(ids, ids_len as usize) }.to_vec()
    };
    match unsafe { &*handle }.engine.delete_to_trash(&ids) {
        Ok(n) => n as i32,
        Err(_) => -1,
    }
}

// ── Settings (persisted in the store's meta table) ──

/// The full [`synso_core::Settings`] as JSON (serde field names). Null on
/// a null handle or serialization failure; free with `synso_free_string`.
#[no_mangle]
pub extern "C" fn synso_settings_get(handle: *mut EngineHandle) -> *mut c_char {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    match serde_json::to_string(&unsafe { &*handle }.engine.settings()) {
        Ok(s) => CString::new(s).unwrap_or_default().into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Persists settings parsed from `settings_json` (missing fields read as
/// their defaults — send the full object from a read-modify-write).
/// `0` ok, `1` bad JSON, `2` store error, `-1` bad handle.
#[no_mangle]
pub extern "C" fn synso_settings_set(handle: *mut EngineHandle, settings_json: *const c_char) -> i32 {
    if handle.is_null() {
        return -1;
    }
    if settings_json.is_null() {
        return 1;
    }
    let Ok(json) = unsafe { CStr::from_ptr(settings_json) }.to_str() else {
        return 1;
    };
    let Ok(settings) = serde_json::from_str::<synso_core::Settings>(json) else {
        return 1;
    };
    match unsafe { &*handle }.engine.set_settings(&settings) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// Live-applies the scan scope: newline-separated volume mount paths,
/// exclusion globs and whitelist globs (empty volumes list = all fixed
/// volumes). Takes effect on the NEXT scan. `0` ok, `2` engine error,
/// `-1` bad handle.
#[no_mangle]
pub extern "C" fn synso_set_scan_options(
    handle: *mut EngineHandle,
    volumes_nl: *const c_char,
    exclusions_nl: *const c_char,
    inclusions_nl: *const c_char,
) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let split_nl = |p: *const c_char| -> Vec<String> {
        if p.is_null() {
            return Vec::new();
        }
        unsafe { CStr::from_ptr(p) }
            .to_string_lossy()
            .split('\n')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    match unsafe { &*handle }.engine.set_scan_options(
        split_nl(volumes_nl),
        split_nl(exclusions_nl),
        split_nl(inclusions_nl),
    ) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

// ── Volume list (status-bar detail popup, capacity map) ──

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// All fixed local volumes with index coverage, as a JSON array of
/// `{path,label,total_bytes,available_bytes,used_bytes,indexed_bytes,
/// unindexed_bytes}`. The overlay fields come from the engine's hot
/// index (0 when the volume is not indexed); free with
/// `synso_free_string`.
#[no_mangle]
pub extern "C" fn synso_volume_list(handle: *mut EngineHandle) -> *mut c_char {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let handle = unsafe { &*handle };
    let mut s = String::from("[");
    for (i, v) in synso_core::list_volumes().iter().enumerate() {
        let (used, indexed, unindexed) = match handle.engine.volume_overlay(&v.path) {
            Some(o) => (o.used_bytes, o.indexed_bytes, o.unindexed_bytes),
            None => (v.total_bytes.saturating_sub(v.available_bytes), 0, 0),
        };
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"path\":\"{}\",\"label\":\"{}\",\"total_bytes\":{},\"available_bytes\":{},\"used_bytes\":{},\"indexed_bytes\":{},\"unindexed_bytes\":{}}}",
            escape_json(&v.path),
            escape_json(&v.label),
            v.total_bytes,
            v.available_bytes,
            used,
            indexed,
            unindexed
        ));
    }
    s.push(']');
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

mod doublectrl;

// ── Quick-search helpers (wave-1 Task 9) ──

/// The engine's own parse of a query, for the quick window's modifier
/// chips: `{"ext":...,"min_size":...,"max_size":...,"path_prefix":...}`
/// with absent fields omitted. Free with `synso_free_string`.
#[no_mangle]
pub extern "C" fn synso_parse_preview(handle: *mut EngineHandle, query: *const c_char) -> *mut c_char {
    if handle.is_null() || query.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(q) = unsafe { CStr::from_ptr(query) }.to_str() else {
        return std::ptr::null_mut();
    };
    let parsed = synso_core::parse_query(q);
    let mut s = String::from("{");
    let mut first = true;
    let mut field = |s: &mut String, first: &mut bool, name: &str, val: String| {
        if !*first {
            s.push(',');
        }
        *first = false;
        s.push_str(&format!("\"{name}\":{val}"));
    };
    if let Some(ext) = &parsed.ext {
        field(&mut s, &mut first, "ext", format!("\"{}\"", escape_json(ext)));
    }
    if let Some(min) = parsed.min_size {
        field(&mut s, &mut first, "min_size", min.to_string());
    }
    if let Some(max) = parsed.max_size {
        field(&mut s, &mut first, "max_size", max.to_string());
    }
    if let Some(path) = &parsed.path_prefix {
        field(&mut s, &mut first, "path_prefix", format!("\"{}\"", escape_json(path)));
    }
    s.push('}');
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// The absolute disk path of a file id (for open/reveal/copy), or null
/// when the id is dead or no scan root resolves it. Free with
/// `synso_free_string`.
#[no_mangle]
pub extern "C" fn synso_file_abs_path(handle: *mut EngineHandle, id: i64) -> *mut c_char {
    if handle.is_null() {
        return std::ptr::null_mut();
    }
    let engine = &unsafe { &*handle }.engine;
    let Some(hit) = engine.hit_by_id(id) else {
        return std::ptr::null_mut();
    };
    let Some(abs) = engine.resolve_absolute(&hit.path) else {
        return std::ptr::null_mut();
    };
    match CString::new(abs.to_string_lossy().into_owned()) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests;

// ── Misc helpers ──

#[no_mangle]
pub extern "C" fn synso_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe { drop(CString::from_raw(s)) };
    }
}

#[no_mangle]
pub extern "C" fn synso_free_i64_array(p: *mut i64) {
    if !p.is_null() {
        unsafe { drop(Box::from_raw(p as *mut [i64; 5])) };
    }
}
