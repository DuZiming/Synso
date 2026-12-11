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

// ── Search ──

SynsoBrowseResult synso_search(SynsoEngineHandle* handle,
                                 const char* query,
                                 int32_t offset, int32_t limit);

// ── Rail counts (left sidebar) ──

int64_t* synso_rail_counts(SynsoEngineHandle* handle);

// ── Library stats (status bar) ──

SynsoLibraryStatsC synso_library_stats(SynsoEngineHandle* handle);

// ── Event callback ──

typedef void (*SynsoEventCallback)(int32_t event_type, const char* payload_json);
void synso_set_callback(SynsoEngineHandle* handle, SynsoEventCallback cb);

// ── Capacity tree (sunburst chart) ──

char* synso_capacity_tree(SynsoEngineHandle* handle,
                            const char* root_path, int32_t depth);

// ── Dedup groups ──

char* synso_dedup_groups(SynsoEngineHandle* handle,
                           int32_t offset, int32_t limit);

// ── Scan / dedup control ──

void synso_scan_start(SynsoEngineHandle* handle);
void synso_dedup_start(SynsoEngineHandle* handle);

// ── Memory helpers ──

void synso_free_string(char* s);
void synso_free_i64_array(int64_t* p);

#ifdef __cplusplus
}
#endif
