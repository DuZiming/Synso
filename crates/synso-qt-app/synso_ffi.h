// C declarations for the synso-ffi Rust library.
// Hand-written from crates/synso-ffi/src/lib.rs signatures.

#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// ── Types ──

typedef struct SynsoEngineHandle SynsoEngineHandle;

typedef struct SynsoFileItem {
    int64_t id;
    char* name;
    char* dir_path;
    int64_t size;
    int64_t mtime;
    int64_t ctime;   // 反馈轮17#2:创建时间(Unix 秒)
} SynsoFileItem;

typedef struct SynsoBrowseResult {
    SynsoFileItem* items;
    int32_t count;
    int64_t total;
} SynsoBrowseResult;

typedef struct SynsoLibraryStatsC {
    int64_t files;
    int64_t dirs;
    int64_t total_bytes;
    int64_t hashed_first;
    int64_t hashed_full;
    int64_t hash_skipped;
    int64_t last_scan_at; // epoch sec, -1 = never
} SynsoLibraryStatsC;

// ── Engine lifecycle ──

SynsoEngineHandle* synso_engine_open(const char* db_path);
void synso_engine_close(SynsoEngineHandle* handle);

// ── Browse (virtual-scrolling core data path) ──

SynsoBrowseResult synso_browse(SynsoEngineHandle* handle,
                                 const char* scope_json,
                                 int32_t sort_key, int32_t sort_desc,
                                 int32_t offset, int32_t limit);
void synso_free_browse_result(SynsoBrowseResult* result);

// ── Live refresh (反馈轮21#1/#3) ──
// synso_browse_ids: the page's row ids + scope total in synso_browse's
// order — the live-refresh read the UI diffs against the ids it shows.
// mode 0 = plain cached path (cheap; may lag by the sort cache's grace
// window — fine for appending rows while scrolling). 1 = fresh: rebuilds
// when the epoch moved (~100-200ms at 1.8M files — drive it off the GUI
// thread). 2 = poll: hand the stamps of the last read back
// (since_epoch/since_order; negative = no stamp yet) and get
// count == -1 when nothing that can move a row of this sort happened —
// no re-sort at all. out_epoch/out_order (nullable) receive the stamps
// of a real read. Free with synso_free_id_result.
// synso_start_watcher: live filesystem awareness on the scan roots
// (add / change / delete applied to the index without a rescan; each
// batch arrives as event type 3). 0=ok, 2=engine error, -1=bad handle.

typedef struct SynsoIdResult {
    int64_t* ids;
    int32_t count;   // -1 = unchanged since the handed-back stamps (mode 2)
    int64_t total;
} SynsoIdResult;

SynsoIdResult synso_browse_ids(SynsoEngineHandle* handle,
                               const char* scope_json,
                               int32_t sort_key, int32_t sort_desc,
                               int32_t offset, int32_t limit, int32_t mode,
                               int64_t since_epoch, int64_t since_order,
                               int64_t* out_epoch, int64_t* out_order);
void synso_free_id_result(SynsoIdResult* result);
int32_t synso_start_watcher(SynsoEngineHandle* handle);

// ── Search ──
// sort_key: -1 = relevance (default); 0..3 = Name/Path/Size/Mtime over
// the full match set. scope_json filters through the browse bucket
// predicate (the rail's current category; "" = all).

SynsoBrowseResult synso_search(SynsoEngineHandle* handle,
                                 const char* query,
                                 const char* scope_json,
                                 int32_t sort_key, int32_t sort_desc,
                                 int32_t offset, int32_t limit);

// ── Rail counts (left sidebar) ──

int64_t* synso_rail_counts(SynsoEngineHandle* handle);

// 反馈轮8#2: the rail's five per-type counts over the SEARCH match set
// (the badges while a query is live). Free with synso_free_i64_array.
int64_t* synso_search_counts(SynsoEngineHandle* handle, const char* query);

// ── Library stats (status bar) ──

SynsoLibraryStatsC synso_library_stats(SynsoEngineHandle* handle);

// ── Event callback ──

typedef void (*SynsoEventCallback)(int32_t event_type, const char* payload_json);
void synso_set_callback(SynsoEngineHandle* handle, SynsoEventCallback cb);

// ── Capacity tree (sunburst chart) ──

char* synso_capacity_tree(SynsoEngineHandle* handle,
                            const char* root_path, int32_t depth);

// ── Dedup groups ──
// dedup_type: 0=content-identical (hash pipeline; carries hash+size),
// 1=same name same extension, 2=same stem distinct extensions (both
// query-time; carry name). All groups carry wasted + members
// {id,name,path(dir),size,mtime}. Free with synso_free_string.

char* synso_dedup_groups(SynsoEngineHandle* handle, int32_t dedup_type,
                           int32_t offset, int32_t limit);

// ── Scan / dedup control ──

void synso_scan_start(SynsoEngineHandle* handle);
void synso_dedup_start(SynsoEngineHandle* handle);

// ── Recycle-bin deletion (dedup decision flow) ──
// Returns the count actually deleted (unknown/absent ids are skipped),
// or -1 on a parameter/engine error.

int32_t synso_delete_to_trash(SynsoEngineHandle* handle,
                              const int64_t* ids, int32_t ids_len);

// ── Settings (store meta table) ──
// get: full Settings JSON (free with synso_free_string; null on failure)
// set: 0=ok, 1=bad JSON, 2=store error, -1=bad handle

char* synso_settings_get(SynsoEngineHandle* handle);
int32_t synso_settings_set(SynsoEngineHandle* handle, const char* settings_json);

// ── Scan scope (live; applies on the next scan) ──
// volumes/exclusions/inclusions are newline-separated lists; empty
// volumes = all fixed volumes. inclusions (whitelist) overrides the
// exclusions and the built-in cloud-dir rules. 0=ok, 2=engine error,
// -1=bad handle.

int32_t synso_set_scan_options(SynsoEngineHandle* handle,
                               const char* volumes_nl, const char* exclusions_nl,
                               const char* inclusions_nl);

// ── Volume list (status-bar popup / capacity map) ──
// JSON array of {path,label,total_bytes,available_bytes,used_bytes,
// indexed_bytes,unindexed_bytes}; free with synso_free_string.

char* synso_volume_list(SynsoEngineHandle* handle);

// ── Memory helpers ──

void synso_free_string(char* s);
void synso_free_i64_array(int64_t* p);

// ── Quick-search helpers (double-Ctrl window) ──
// Event type 6 = quick-invoke (payload "{}"): fired by the double-Ctrl
// hook through the callback set by synso_set_callback. parse_preview:
// the engine's parse for modifier chips ({"ext","min_size","max_size",
// "path_prefix"}, absent fields omitted). file_abs_path: absolute disk
// path of an id, null when dead/unresolvable. Both free with
// synso_free_string.

char* synso_parse_preview(SynsoEngineHandle* handle, const char* query);
char* synso_file_abs_path(SynsoEngineHandle* handle, int64_t id);

#ifdef __cplusplus
}
#endif
