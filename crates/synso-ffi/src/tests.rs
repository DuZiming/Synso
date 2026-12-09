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
}
