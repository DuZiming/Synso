#[cfg(test)]
mod tests {
    use crate::*;
    use std::ffi::CString;
    use synso_core::model::FileRecord;
    use synso_core::store::Store;

    fn make_db(dir: &std::path::Path) -> std::path::PathBuf {
        let db_path = dir.join("test.db");
        {
            let mut store = Store::open(&db_path).unwrap();
            for (name, size) in [("alpha.txt", 100), ("beta.mp4", 5000), ("gamma.png", 300)] {
                let mut rec = FileRecord {
                    id: 0,
                    parent: 0,
                    name: name.to_string(),
                    size,
                    mtime: 1_700_000_000,
                    ctime: 1_700_000_000,
                    atime: 1_700_000_000,
                    ext_id: 0,
                    is_dir: false,
                    hash_first: None,
                    hash_full: None,
                    py_full: String::new(),
                    py_init: String::new(),
                };
                store.upsert_file(&["测试目录"], &mut rec).unwrap();
            }
        }
        db_path
    }

    fn wait_warm(handle: *mut EngineHandle) {
        for _ in 0..100 {
            let stats = unsafe { &*handle }.engine.stats();
            if stats.warm {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("hot index never warmed");
    }

    #[test]
    fn test_browse_basic() {
        let tmp = tempfile::tempdir().unwrap();
        let db = make_db(tmp.path());
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null(), "engine open should succeed");
        wait_warm(handle);

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let result = synso_browse(handle, scope.as_ptr(), 1, 0, 0, 50);
        assert_eq!(result.count, 3, "should return 3 files");
        assert_eq!(result.total, 3);

        // Verify items
        unsafe {
            let items = std::slice::from_raw_parts(result.items, result.count as usize);
            let names: Vec<String> = items
                .iter()
                .map(|it| CStr::from_ptr(it.name).to_string_lossy().into_owned())
                .collect();
            assert!(names.contains(&"alpha.txt".to_string()));
            assert!(names.contains(&"beta.mp4".to_string()));
            assert!(names.contains(&"gamma.png".to_string()));
        }

        synso_free_browse_result(&mut { result } as *mut SynsoBrowseResult);
        synso_engine_close(handle);
    }

    #[test]
    fn test_browse_empty_db() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("empty.db");
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null());
        wait_warm(handle);

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let result = synso_browse(handle, scope.as_ptr(), 1, 0, 0, 50);
        assert_eq!(result.count, 0);
        assert_eq!(result.total, 0);
        assert!(result.items.is_null());

        synso_engine_close(handle);
    }

    #[test]
    fn test_browse_offset_beyond() {
        let tmp = tempfile::tempdir().unwrap();
        let db = make_db(tmp.path());
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        wait_warm(handle);

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let result = synso_browse(handle, scope.as_ptr(), 1, 0, 100, 50);
        assert_eq!(result.count, 0, "offset beyond total returns 0");
        assert_eq!(result.total, 3);

        synso_engine_close(handle);
    }

    #[test]
    fn test_browse_by_type_image() {
        let tmp = tempfile::tempdir().unwrap();
        let db = make_db(tmp.path());
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        wait_warm(handle);

        let scope = CString::new(r#"{"kind":"byType","value":{"t":"image"}}"#).unwrap();
        let result = synso_browse(handle, scope.as_ptr(), 1, 0, 0, 50);
        assert_eq!(result.count, 1, "only gamma.png is an image");
        assert_eq!(result.total, 1);

        synso_engine_close(handle);
    }

    #[test]
    fn test_rail_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let db = make_db(tmp.path());
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        wait_warm(handle);

        let counts = synso_rail_counts(handle);
        assert!(!counts.is_null());
        unsafe {
            let arr = std::slice::from_raw_parts(counts, 5);
            assert_eq!(arr[0], 3, "all");
            assert_eq!(arr[1], 1, "image (gamma.png)");
            assert_eq!(arr[2], 1, "video (beta.mp4)");
            assert_eq!(arr[3], 0, "audio");
            assert_eq!(arr[4], 1, "doc (alpha.txt is in doc set)");
        }
        synso_free_i64_array(counts);

        synso_engine_close(handle);
    }

    /// 反馈轮21#3: the live-refresh read — the page's ids and total in the
    /// same order `synso_browse` returns its rows. Freed through
    /// `synso_free_id_result`; a null handle is an empty result.
    #[test]
    fn test_browse_ids_match_browse_order() {
        let tmp = tempfile::tempdir().unwrap();
        let db = make_db(tmp.path());
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null());
        wait_warm(handle);

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let (mut epoch, mut order) = (0i64, 0i64);
        let mut rows = synso_browse(handle, scope.as_ptr(), 1, 0, 0, 50);
        let mut ids = synso_browse_ids(handle, scope.as_ptr(), 1, 0, 0, 50, 0, -1, -1, &mut epoch, &mut order);
        assert_eq!(ids.count, 3);
        assert_eq!(ids.total, 3);
        unsafe {
            let row_ids: Vec<i64> = std::slice::from_raw_parts(rows.items, 3)
                .iter()
                .map(|it| it.id)
                .collect();
            assert_eq!(std::slice::from_raw_parts(ids.ids, 3), row_ids.as_slice());
        }
        synso_free_browse_result(&mut rows);
        synso_free_id_result(&mut ids);
        assert!(ids.ids.is_null() && ids.count == 0 && ids.total == 0, "freed in place");
        assert!(epoch > 0 && order > 0, "a read reports the index stamps it was taken against");

        let empty = synso_browse_ids(std::ptr::null_mut(), scope.as_ptr(), 1, 0, 0, 50, 0, -1, -1, &mut epoch, &mut order);
        assert_eq!((empty.count, empty.total), (0, 0));
        synso_engine_close(handle);
    }

    /// 反馈轮21#1/#3: the Qt app never started the watcher, so deletions
    /// and new files went unnoticed until a rescan. The export starts it
    /// on the scan roots, a second call is a no-op, a null handle is -1 —
    /// and a file landing in a watched root reaches the fresh id read
    /// with no scan at all (the production sequence: one scan at open,
    /// then the watcher keeps the index current).
    #[test]
    fn test_start_watcher_makes_new_files_visible_without_a_scan() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("zzz.txt"), b"seed").unwrap();
        let handle = open_handle_with_root(&tmp.path().join("watch.db"), &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 1);

        assert_eq!(synso_start_watcher(std::ptr::null_mut()), -1);
        assert_eq!(synso_start_watcher(handle), 0);
        assert_eq!(synso_start_watcher(handle), 0, "already running → no-op");

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let (mut epoch, mut order) = (-1i64, -1i64);
        let mut probe = synso_browse_ids(handle, scope.as_ptr(), 1, 0, 0, 50, 1, -1, -1, &mut epoch, &mut order);
        assert_eq!(probe.total, 1, "the scan's one file");
        synso_free_id_result(&mut probe);

        std::fs::write(root.join("aaa.txt"), b"new").unwrap();
        let mut seen = false;
        for _ in 0..400 {
            let mut ids = synso_browse_ids(handle, scope.as_ptr(), 1, 0, 0, 50, 1, -1, -1, &mut epoch, &mut order);
            seen = ids.total == 2;
            synso_free_id_result(&mut ids);
            if seen {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(seen, "the watcher must land the new file without a rescan");

        std::fs::remove_file(root.join("aaa.txt")).unwrap();
        let mut gone = false;
        for _ in 0..400 {
            let mut ids = synso_browse_ids(handle, scope.as_ptr(), 1, 0, 0, 50, 1, -1, -1, &mut epoch, &mut order);
            gone = ids.total == 1;
            synso_free_id_result(&mut ids);
            if gone {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(gone, "the watcher must drop the deleted file without a rescan");
        synso_engine_close(handle);
    }

    /// 反馈轮21#3: the polling form — handing the stamps of the last read
    /// back answers `count == -1` (nothing to re-sort) until something
    /// that can move a row of that sort happens.
    #[test]
    fn test_browse_ids_since_reports_unchanged_until_the_order_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("one.txt"), b"one").unwrap();
        std::fs::write(root.join("two.txt"), b"two").unwrap();
        let handle = open_handle_with_root(&tmp.path().join("since.db"), &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 2);
        assert_eq!(synso_start_watcher(handle), 0);

        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let (mut epoch, mut order) = (-1i64, -1i64);
        // No stamp yet → a fresh read that reports its stamps.
        let mut r = synso_browse_ids(handle, scope.as_ptr(), 4, 1, 0, 50, 2, -1, -1, &mut epoch, &mut order);
        assert_eq!((r.count, r.total), (2, 2));
        assert!(epoch > 0 && order > 0, "the read carries the index stamps");
        synso_free_id_result(&mut r);
        let (stamp_epoch, stamp_order) = (epoch, order);

        // Nothing moved → unchanged, and the caller's stamps stay as they were.
        let (mut out_epoch, mut out_order) = (0i64, 0i64);
        let mut u = synso_browse_ids(handle, scope.as_ptr(), 4, 1, 0, 50, 2, stamp_epoch, stamp_order, &mut out_epoch, &mut out_order);
        assert_eq!(u.count, -1, "nothing re-seated since the stamp");
        assert!(u.ids.is_null());
        synso_free_id_result(&mut u);

        // A content rewrite: the mtime order (sort 3) re-seats, the ctime
        // order (sort 4) does not.
        std::fs::write(root.join("one.txt"), b"one rewritten longer").unwrap();
        let mut moved = false;
        for _ in 0..400 {
            let mut m = synso_browse_ids(handle, scope.as_ptr(), 3, 1, 0, 50, 2, stamp_epoch, stamp_order, &mut epoch, &mut order);
            moved = m.count == 2;
            synso_free_id_result(&mut m);
            if moved {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(moved, "a rewrite re-seats the mtime order");
        let mut c = synso_browse_ids(handle, scope.as_ptr(), 4, 1, 0, 50, 2, stamp_epoch, stamp_order, &mut out_epoch, &mut out_order);
        assert_eq!(c.count, -1, "a rewrite moves no row of the ctime order");
        synso_free_id_result(&mut c);

        // A landed file moves every order.
        std::fs::write(root.join("three.txt"), b"three").unwrap();
        let mut landed = false;
        for _ in 0..400 {
            let mut l = synso_browse_ids(handle, scope.as_ptr(), 4, 1, 0, 50, 2, stamp_epoch, stamp_order, &mut out_epoch, &mut out_order);
            landed = l.count == 3 && l.total == 3;
            synso_free_id_result(&mut l);
            if landed {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(landed, "a landed file re-seats the ctime order");
        synso_engine_close(handle);
    }

    #[test]
    fn test_null_handle_returns_empty() {
        let scope = CString::new(r#"{"kind":"all"}"#).unwrap();
        let result = synso_browse(std::ptr::null_mut(), scope.as_ptr(), 1, 0, 0, 50);
        assert_eq!(result.count, 0);
        assert_eq!(result.total, 0);
    }

    #[test]
    fn test_set_callback_no_crash() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("cb_test.db");
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null());

        // Set a no-op callback — verifies the spawn + drain machinery
        // doesn't crash or deadlock.
        extern "C" fn noop_cb(_type: i32, _payload: *const std::os::raw::c_char) {}
        synso_set_callback(handle, noop_cb);

        // Give the forwarder thread a moment, then close (which drops
        // the engine and disconnects the channel).
        std::thread::sleep(std::time::Duration::from_millis(100));
        synso_engine_close(handle);
    }

    // ---- Task 1: FFI basics — trash / settings / scan scope / volumes ----

    /// Opens an engine handle whose ONLY scan root is `root`, so
    /// `resolve_absolute` maps index paths onto the fixture (mirrors the
    /// core tests' `open_engine` helper).
    fn open_handle_with_root(db_path: &std::path::Path, root: &std::path::Path) -> *mut EngineHandle {
        let engine = synso_core::Engine::open(
            db_path,
            synso_core::EngineOptions {
                volumes: vec![root.to_string_lossy().into_owned()],
                exclusions: Vec::new(),
                inclusions: Vec::new(),
            },
        )
        .unwrap();
        Box::into_raw(Box::new(EngineHandle { engine }))
    }

    /// Polls until the engine's scan has landed at least `n` files.
    fn wait_files(handle: *mut EngineHandle, n: u64) {
        for _ in 0..200 {
            if unsafe { &*handle }.engine.stats().files >= n {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("scan never reached {n} files");
    }

    /// Frees a Rust-returned JSON string into an owned String (the one
    /// legal way to consume `*mut c_char` returns).
    fn take_json(ptr: *mut std::os::raw::c_char) -> String {
        assert!(!ptr.is_null(), "expected a JSON string, got null");
        let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
        synso_free_string(ptr);
        s
    }

    #[test]
    fn test_settings_roundtrip_and_bad_json() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("settings.db");
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null());

        // Defaults come back as valid JSON with lang=auto.
        let v: serde_json::Value = serde_json::from_str(&take_json(synso_settings_get(handle))).unwrap();
        assert_eq!(v["lang"], "auto");

        // set lang=zh -> 0; read back zh (serde defaults fill the rest).
        let payload = CString::new(r#"{"lang":"zh"}"#).unwrap();
        assert_eq!(synso_settings_set(handle, payload.as_ptr()), 0);
        let v: serde_json::Value = serde_json::from_str(&take_json(synso_settings_get(handle))).unwrap();
        assert_eq!(v["lang"], "zh");

        // Bad JSON -> 1; null handle -> -1 / null.
        let bad = CString::new("{not json").unwrap();
        assert_eq!(synso_settings_set(handle, bad.as_ptr()), 1);
        assert!(synso_settings_get(std::ptr::null_mut()).is_null());
        assert_eq!(synso_settings_set(std::ptr::null_mut(), payload.as_ptr()), -1);

        // Scan options: newline-separated lists round-trip as ok.
        let vols = CString::new("C:\\\nD:\\").unwrap();
        let excl = CString::new("").unwrap();
        let incl = CString::new("").unwrap();
        assert_eq!(
            synso_set_scan_options(handle, vols.as_ptr(), excl.as_ptr(), incl.as_ptr()),
            0
        );
        assert_eq!(
            synso_set_scan_options(std::ptr::null_mut(), vols.as_ptr(), excl.as_ptr(), incl.as_ptr()),
            -1
        );

        synso_engine_close(handle);
    }

    #[test]
    fn test_delete_to_trash_skips_unknown_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("trash.db");
        let root = tmp.path().join("fixture");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("one.txt"), b"one").unwrap();
        std::fs::write(root.join("two.txt"), b"two").unwrap();

        let handle = open_handle_with_root(&db_path, &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 2);

        // Two live ids plus one that was never indexed.
        let mut ids: Vec<i64> = unsafe { &*handle }
            .engine
            .search("txt", 0, 10)
            .hits
            .iter()
            .map(|h| h.id as i64)
            .collect();
        assert_eq!(ids.len(), 2);
        ids.push(424_242);

        let n = synso_delete_to_trash(handle, ids.as_ptr(), ids.len() as i32);
        assert_eq!(n, 2, "two real deletes; the unknown id is skipped");

        // Gone from disk (the recycle bin took them)...
        assert!(!root.join("one.txt").exists());
        assert!(!root.join("two.txt").exists());
        // ...and gone from the index.
        assert_eq!(unsafe { &*handle }.engine.search("txt", 0, 10).total, 0);

        // Guards: empty/null id list is a plain 0; null handle is -1.
        assert_eq!(synso_delete_to_trash(handle, std::ptr::null(), 0), 0);
        let one = [7_i64];
        assert_eq!(synso_delete_to_trash(std::ptr::null_mut(), one.as_ptr(), 1), -1);

        synso_engine_close(handle);
    }

    #[test]
    fn test_volume_list_json_shape() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("vols.db");
        let db_c = CString::new(db.to_str().unwrap()).unwrap();
        let handle = synso_engine_open(db_c.as_ptr());
        assert!(!handle.is_null());
        wait_warm(handle);

        let json = take_json(synso_volume_list(handle));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let arr = v.as_array().expect("volume list is a JSON array");
        assert!(!arr.is_empty(), "any dev/CI box has at least one fixed volume");
        for vol in arr {
            for key in [
                "path", "label", "total_bytes", "available_bytes",
                "used_bytes", "indexed_bytes", "unindexed_bytes",
            ] {
                assert!(vol.get(key).is_some(), "volume entry missing {key}");
            }
        }
        assert!(synso_volume_list(std::ptr::null_mut()).is_null());

        synso_engine_close(handle);
    }

    // ---- Task 2: same-name dedup types over the FFI ----

    #[test]
    fn test_dedup_groups_name_types() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("names.db");
        let root = tmp.path().join("fixture");
        std::fs::create_dir_all(root.join("d1")).unwrap();
        std::fs::create_dir_all(root.join("d2")).unwrap();
        std::fs::write(root.join("d1").join("a.txt"), vec![0u8; 100]).unwrap();
        std::fs::write(root.join("d2").join("a.txt"), vec![0u8; 300]).unwrap();
        std::fs::write(root.join("b.jpg"), vec![0u8; 50]).unwrap();
        std::fs::write(root.join("b.png"), vec![0u8; 70]).unwrap();

        let handle = open_handle_with_root(&db_path, &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 4);

        // Type 1 (same name, same ext): one a.txt group, "name" and
        // "wasted" present, "hash" absent.
        let v: serde_json::Value =
            serde_json::from_str(&take_json(synso_dedup_groups(handle, 1, 0, 50))).unwrap();
        assert_eq!(v["total"], 1);
        let g = &v["groups"][0];
        assert_eq!(g["name"], "a.txt");
        assert_eq!(g["wasted"], 100);
        assert!(g.get("hash").is_none(), "name groups carry no hash");
        assert_eq!(g["members"].as_array().unwrap().len(), 2);

        // Type 2 (same stem, distinct exts): one "b" group.
        let v: serde_json::Value =
            serde_json::from_str(&take_json(synso_dedup_groups(handle, 2, 0, 50))).unwrap();
        assert_eq!(v["total"], 1);
        let g = &v["groups"][0];
        assert_eq!(g["name"], "b");
        assert_eq!(g["wasted"], 50);
        assert_eq!(g["members"].as_array().unwrap().len(), 2);

        // Type 0 (content) keeps the hash field and gains "wasted".
        let v: serde_json::Value =
            serde_json::from_str(&take_json(synso_dedup_groups(handle, 0, 0, 50))).unwrap();
        if v["total"].as_u64().unwrap_or(0) > 0 {
            let g = &v["groups"][0];
            assert!(g.get("hash").is_some(), "content groups keep the hash");
            assert!(g.get("name").is_none(), "content groups carry no name");
            assert!(g.get("wasted").is_some());
        }
        // Empty hash pipeline on this fixture: total 0 either way.
        assert_eq!(v["total"], 0, "no content-dedup run happened");

        synso_engine_close(handle);
    }

    // ---- Task 5: sorted search over the FFI ----

    #[test]
    fn test_search_sorted_params() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("sort.db");
        let root = tmp.path().join("fixture");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("rep-a.bin"), vec![0u8; 100]).unwrap();
        std::fs::write(root.join("rep-b.bin"), vec![0u8; 300]).unwrap();
        std::fs::write(root.join("rep-c.bin"), vec![0u8; 900]).unwrap();

        let handle = open_handle_with_root(&db_path, &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 3);

        // sort_key=2 (Size), desc: biggest first.
        let q = CString::new("rep").unwrap();
        let result = synso_search(handle, q.as_ptr(), std::ptr::null(), 2, 1, 0, 50);
        assert_eq!(result.total, 3);
        unsafe {
            let items = std::slice::from_raw_parts(result.items, result.count as usize);
            assert_eq!(items[0].size, 900);
            assert_eq!(items[2].size, 100);
        }
        synso_free_browse_result(&mut { result } as *mut SynsoBrowseResult);

        // sort_key=-1 (relevance): unchanged default path, still 3 hits.
        let result = synso_search(handle, q.as_ptr(), std::ptr::null(), -1, 0, 0, 50);
        assert_eq!(result.total, 3);
        synso_free_browse_result(&mut { result } as *mut SynsoBrowseResult);

        // Null guards.
        let empty = synso_search(std::ptr::null_mut(), q.as_ptr(), std::ptr::null(), -1, 0, 0, 50);
        assert_eq!(empty.count, 0);

        synso_engine_close(handle);
    }

    // ---- Task 9: quick-search helpers ----

    #[test]
    fn test_parse_preview_and_file_abs_path() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("quick.db");
        let root = tmp.path().join("fixture");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.txt"), b"n").unwrap();

        let handle = open_handle_with_root(&db_path, &root);
        unsafe { &*handle }.engine.start_full_scan();
        wait_files(handle, 1);

        // parse_preview: ext + size bounds spelled back.
        let q = CString::new("ext:txt size:>100 report").unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&take_json(synso_parse_preview(handle, q.as_ptr()))).unwrap();
        assert_eq!(v["ext"], "txt");
        assert!(v["min_size"].as_u64().unwrap() >= 100);
        assert!(v.get("path_prefix").is_none());
        let q2 = CString::new("plain").unwrap();
        let v2: serde_json::Value =
            serde_json::from_str(&take_json(synso_parse_preview(handle, q2.as_ptr()))).unwrap();
        assert_eq!(v2.as_object().unwrap().len(), 0, "no modifiers -> empty object");

        // file_abs_path: live id resolves onto the fixture; dead id -> null.
        let id = unsafe { &*handle }.engine.search("note", 0, 1).hits[0].id;
        let path = synso_file_abs_path(handle, id);
        assert!(!path.is_null());
        let abs = take_json(path);
        assert!(std::path::Path::new(&abs).is_file(), "resolved path exists: {abs}");
        assert!(synso_file_abs_path(handle, 424_242).is_null());

        synso_engine_close(handle);
    }
}
