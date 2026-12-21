//! synso-core: the Synso file-indexing engine as one embeddable facade —
//! SQLite store, scanner, in-memory hot index, query execution, watcher,
//! dedup, trash and directory-size aggregation, glued behind
//! a single entry point.
//!
//! The crate stays UI-free and dependency-light (never depend on tauri) so
//! the app layer and future embedders (P2P layer, MCP server) program
//! against ONE clean surface. Implementation modules are `pub(crate)`;
//! everything an embedder needs is re-exported here:
//!
//! - Engine plumbing: [`Engine`], [`EngineOptions`], [`EngineEvent`],
//!   [`EngineStats`]
//! - Settings: [`Settings`] (persisted in the store's meta table via
//!   [`Engine::settings`] / [`Engine::set_settings`]), [`list_volumes`]
//! - Query data: [`parse_query`], [`ParsedQuery`], [`SearchResult`], [`Hit`]
//! - Hot index: [`HotIndex`] (with the deterministic [`HotIndex::synthetic`]
//!   fixture constructor) and [`search_index`], the standalone query
//!   pipeline over it
//! - Feature data: [`SizeNode`], [`DedupPhase`], [`DedupState`],
//!   [`DupeGroup`], [`FileId`], [`VolumeInfo`], [`pinyin_keys`]
//! - Errors: [`SynsoError`], [`Result`]
//!
//! With the optional `serde` feature enabled, the facade DATA types
//! (`Hit`, `SearchResult`, `ParsedQuery`, `SizeNode`, `DedupPhase`,
//! `DedupState`, `DupeGroup`, `EngineStats`,
//! `EngineEvent`, `VolumeInfo`, `VolumeOverlay`, `Settings`) derive `Serialize` /
//! `Deserialize` — the app layer and JSON bridges turn that on; core
//! itself stays dependency-lean without it.
//!
//! # Example
//!
//! Open an engine over a scratch directory, scan it, search it:
//!
//! ```no_run
//! use std::time::Duration;
//!
//! use synso_core::{Engine, EngineEvent, EngineOptions};
//!
//! let tmp = tempfile::tempdir()?;
//! let engine = Engine::open(&tmp.path().join("index.db"), EngineOptions::default())?;
//!
//! // Subscribe BEFORE scanning so no event is missed.
//! let events = engine.subscribe();
//! engine.start_full_scan();
//! loop {
//!     match events
//!         .recv_timeout(Duration::from_secs(60))
//!         .expect("event channel alive")
//!     {
//!         EngineEvent::ScanFinished { files, .. } => {
//!             println!("indexed {files} files");
//!             break;
//!         }
//!         EngineEvent::ScanFailed { message, .. } => panic!("scan failed: {message}"),
//!         _ => {}
//!     }
//! }
//!
//! // Case-insensitive substring search over names and pinyin keys.
//! let result = engine.search("report", 0, 50);
//! for hit in &result.hits {
//!     println!("{} ({} bytes)", hit.path, hit.size);
//! }
//!
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub(crate) mod browse;
pub(crate) mod dedup;
pub(crate) mod dimensions;
pub(crate) mod engine;
pub(crate) mod hotindex;
pub mod model;
pub(crate) mod pinyin;
pub(crate) mod query;
pub(crate) mod scanner;
pub(crate) mod settings;
pub(crate) mod sizeagg;
pub mod store;
pub(crate) mod tiers;
pub(crate) mod trash;
pub(crate) mod volumes;
pub(crate) mod watcher;

// The public facade: the ONLY surface embedders program against.
pub use browse::{
    BrowseItem, BrowsePage, BrowseScope, BrowseSort, BrowseSortKey, ExtKind, IdsStamp,
};
pub use dedup::{DedupPage, DedupState, DupeGroup};
/// The fixed local volumes, under the name the first-run wizard consumes
/// (`Task 13` facade ruling): a thin re-export of
/// [`crate::volumes::fixed_volumes`].
pub use dimensions::FileDetail;
pub use engine::{DedupPhase, Engine, EngineEvent, EngineOptions, EngineStats, LibraryStats, NameGroup, NameGroupKind, NameGroupPage, VolumeOverlay};
pub use hotindex::HotIndex;
pub use model::{FileId, ParsedQuery};
pub use pinyin::pinyin_keys;
pub use query::{parse_query, Hit, SearchResult};
pub use settings::{load_persisted, Settings};
pub use sizeagg::SizeNode;
pub use tiers::{MemoryPolicy, TierCache, TierStats};
pub use volumes::fixed_volumes as list_volumes;
pub use volumes::VolumeInfo;

/// Runs [`parse_query`] plus the full query pipeline over a STANDALONE hot
/// index — the same path [`Engine::search`] executes (parse, dimension
/// filters, rank, page), minus only the engine's RwLock snapshot. Exposed
/// for embedders that hold a hot index directly and for the Task 20 perf
/// harness (`benches/search.rs`, `tests/perf.rs`), which times this over
/// [`HotIndex::synthetic`].
pub fn search_index(hot: &HotIndex, text: &str, offset: u32, limit: u32) -> SearchResult {
    let parsed = parse_query(text);
    query::run_parsed(hot, &parsed, None, offset, limit, engine::unix_now())
}

/// [`search_index`], column-sorted (wave-1 Task 5): the full match set
/// totally ordered by `key` before paging, for the search view's
/// size/mtime/name header sorts. Exposed for the same callers as
/// [`search_index`] (embedders plus the perf harness).
pub fn search_index_sorted(
    hot: &HotIndex,
    text: &str,
    key: BrowseSortKey,
    desc: bool,
    offset: u32,
    limit: u32,
) -> SearchResult {
    let parsed = parse_query(text);
    query::run_sorted(hot, &parsed, None, key, desc, offset, limit, engine::unix_now())
}

/// Error type for all synso-core operations.
#[derive(Debug, thiserror::Error)]
pub enum SynsoError {
    /// Filesystem / OS I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite failure (open, execute, query).
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    /// Target row does not exist.
    #[error("not found")]
    NotFound,
    /// Requested state conflicts with what already exists.
    #[error("conflict: {0}")]
    Conflict(String),
    /// Malformed input from the caller (e.g. a path-segment resolution
    /// error in the store).
    #[error("bad query: {0}")]
    BadQuery(String),
    /// A glob/exclusion pattern failed to compile.
    #[error("invalid pattern: {0}")]
    InvalidPattern(String),
}

/// Result alias used across synso-core.
pub type Result<T> = std::result::Result<T, SynsoError>;
