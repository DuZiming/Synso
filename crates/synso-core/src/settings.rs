//! User settings persisted in the store's `meta` table (key/value TEXT).
//!
//! One meta row per field, under `settings.*` keys. A missing key means
//! "use the default" — a fresh database simply yields [`Settings::default`].
//! List fields (`volumes`, `exclusions`) are stored newline-joined: LF
//! cannot appear in a Windows path, and a glob pattern containing a line
//! break is pathological enough to document away (both list kinds are
//! edited by the settings UI, not typed by hand).
//!
//! Reads degrade to defaults on store errors: settings are UI
//! convenience, never worth failing a startup over. Writes surface errors
//! to the caller (`Engine::set_settings`).

use std::path::Path;

use crate::store::Store;
use crate::Result;

/// Meta-table key prefix for every settings field.
const KEY_PREFIX: &str = "settings.";

/// `settings.lang` default: follow the OS locale until the user picks.
pub const DEFAULT_LANG: &str = "auto";

/// `settings.shortcut` default: the design's global hotkey spelling.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+;";

/// How aggressively a dedup run may use the machine (Task 7): the engine
/// maps the gear onto the gates' worker-pool size ([`DedupGear::workers`])
/// and, for [`DedupGear::Gentle`], drops the dedup thread below normal
/// priority (Windows) so hashing stays out of everything else's way.
/// Persisted as the string `settings.dedup_gear` ("gentle"/"standard"/
/// "turbo"); an unreadable or unknown spelling falls back to
/// [`DedupGear::Standard`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum DedupGear {
    /// One worker; the dedup thread itself runs below normal priority —
    /// dedup must never make the rest of the app (or the user's work)
    /// perceptibly slower.
    Gentle,
    /// Two workers at normal priority — the default.
    #[default]
    Standard,
    /// Four workers at normal priority — the machine is ours while the
    /// run lasts.
    Turbo,
}

impl DedupGear {
    /// The meta-row spelling ([`DedupGear`] stored under
    /// `settings.dedup_gear`).
    pub fn as_str(self) -> &'static str {
        match self {
            DedupGear::Gentle => "gentle",
            DedupGear::Standard => "standard",
            DedupGear::Turbo => "turbo",
        }
    }

    /// Parses the meta-row spelling; anything else (a hand-edited row or a
    /// spelling a newer schema retired) falls back to
    /// [`DedupGear::Standard`].
    fn parse(value: &str) -> DedupGear {
        match value {
            "gentle" => DedupGear::Gentle,
            "turbo" => DedupGear::Turbo,
            _ => DedupGear::Standard,
        }
    }

    /// The gate worker-pool size the gear maps onto (the plan's pinned
    /// table: Gentle=1 / Standard=2 / Turbo=4).
    pub fn workers(self) -> usize {
        match self {
            DedupGear::Gentle => 1,
            DedupGear::Standard => 2,
            DedupGear::Turbo => 4,
        }
    }
}

/// User-visible settings (the brief's five fields plus the first-run
/// wizard's completion flag), backed by the `meta` table via
/// [`Engine::settings`] / [`Engine::set_settings`].
///
/// [`Engine::settings`]: crate::Engine::settings
/// [`Engine::set_settings`]: crate::Engine::set_settings
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(default)
)]
pub struct Settings {
    /// UI language: `"auto"` (follow the OS locale), `"zh"` or `"en"`.
    pub lang: String,
    /// Launch Synso on system startup.
    pub autostart: bool,
    /// Globset exclusion patterns (see `crate::scanner::ScanOptions`).
    pub exclusions: Vec<String>,
    /// 反馈轮19#3:白名单(包含优先)——命中即压过黑名单与云目录
    /// 内置规则(回收站除外,永不放行)。
    pub inclusions: Vec<String>,
    /// Volumes to index (mount paths); empty = all fixed local volumes.
    pub volumes: Vec<String>,
    /// Global hotkey spelling, e.g. `"Ctrl+;"`.
    pub shortcut: String,
    /// The first-run wizard has completed: the app opens on the dashboard
    /// instead of the wizard (the wizard writes `true` on its final step).
    pub first_run_done: bool,
    // ---- v1.2 memory policy (all live-appliable; defaults = design doc) ----
    /// Hot-tier value budget in MiB (dimension data only, never the
    /// search core).
    pub mem_hot_budget_mb: u32,
    /// Staging-tier value budget in MiB.
    pub mem_staging_budget_mb: u32,
    /// Staging TTL in seconds (no-hit expiry).
    pub mem_staging_ttl_secs: u32,
    /// Hits inside `mem_promote_window_min` that keep an entry alive and
    /// building heat.
    pub mem_promote_hits: u32,
    /// The promotion window in minutes.
    pub mem_promote_window_min: u32,
    /// Decayed hit count needed for staging → hot.
    pub mem_hot_threshold: u32,
    /// Heat half-life in hours.
    pub mem_decay_half_life_h: u32,
    /// Preload the hot tier from persisted heat at startup / after scans.
    pub mem_preload_on_start: bool,
    // ---- Task 7: dedup gear ----
    /// How aggressively dedup runs ([`DedupGear`]: worker count + a
    /// below-normal-priority hint for [`DedupGear::Gentle`]).
    pub dedup_gear: DedupGear,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: DEFAULT_LANG.to_owned(),
            autostart: true,
            exclusions: Vec::new(),
            inclusions: Vec::new(),
            volumes: Vec::new(),
            shortcut: DEFAULT_SHORTCUT.to_owned(),
            first_run_done: false,
            mem_hot_budget_mb: 64,
            mem_staging_budget_mb: 32,
            mem_staging_ttl_secs: 300,
            mem_promote_hits: 3,
            mem_promote_window_min: 10,
            mem_hot_threshold: 8,
            mem_decay_half_life_h: 24,
            mem_preload_on_start: true,
            dedup_gear: DedupGear::Standard,
        }
    }
}

impl Settings {
    /// The memory policy these settings spell (the tier cache's knobs).
    pub fn memory_policy(&self) -> crate::tiers::MemoryPolicy {
        crate::tiers::MemoryPolicy {
            hot_budget_bytes: self.mem_hot_budget_mb as u64 * 1024 * 1024,
            staging_budget_bytes: self.mem_staging_budget_mb as u64 * 1024 * 1024,
            staging_ttl: std::time::Duration::from_secs(self.mem_staging_ttl_secs.max(1) as u64),
            promote_hits: self.mem_promote_hits.max(1),
            promote_window: std::time::Duration::from_secs(
                self.mem_promote_window_min.max(1) as u64 * 60,
            ),
            hot_threshold: self.mem_hot_threshold,
            decay_half_life: std::time::Duration::from_secs(
                self.mem_decay_half_life_h.max(1) as u64 * 3600,
            ),
            preload_on_start: self.mem_preload_on_start,
        }
    }
}

/// Reads the settings from `store`; every missing (or unreadable) field
/// falls back to its default, so a fresh database yields
/// [`Settings::default`].
pub fn load(store: &Store) -> Settings {
    Settings {
        lang: read(store, "lang").unwrap_or_else(|| DEFAULT_LANG.to_owned()),
        autostart: read(store, "autostart")
            .and_then(|v| match v.as_str() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            })
            .unwrap_or(true),
        exclusions: read_list(store, "exclusions"),
        inclusions: read_list(store, "inclusions"),
        volumes: read_list(store, "volumes"),
        shortcut: read(store, "shortcut").unwrap_or_else(|| DEFAULT_SHORTCUT.to_owned()),
        first_run_done: read(store, "first_run_done")
            .and_then(|v| match v.as_str() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            })
            .unwrap_or(false),
        mem_hot_budget_mb: read(store, "mem_hot_budget_mb")
            .and_then(|v| v.parse().ok())
            .unwrap_or(64),
        mem_staging_budget_mb: read(store, "mem_staging_budget_mb")
            .and_then(|v| v.parse().ok())
            .unwrap_or(32),
        mem_staging_ttl_secs: read(store, "mem_staging_ttl_secs")
            .and_then(|v| v.parse().ok())
            .unwrap_or(300),
        mem_promote_hits: read(store, "mem_promote_hits")
            .and_then(|v| v.parse().ok())
            .unwrap_or(3),
        mem_promote_window_min: read(store, "mem_promote_window_min")
            .and_then(|v| v.parse().ok())
            .unwrap_or(10),
        mem_hot_threshold: read(store, "mem_hot_threshold")
            .and_then(|v| v.parse().ok())
            .unwrap_or(8),
        mem_decay_half_life_h: read(store, "mem_decay_half_life_h")
            .and_then(|v| v.parse().ok())
            .unwrap_or(24),
        mem_preload_on_start: read(store, "mem_preload_on_start")
            .and_then(|v| match v.as_str() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            })
            .unwrap_or(true),
        dedup_gear: read(store, "dedup_gear")
            .map(|v| DedupGear::parse(&v))
            .unwrap_or_default(),
    }
}

/// Reads the persisted settings straight from the database at `db_path`
/// (a throwaway store connection). The startup hook for embedders that
/// must know the scope BEFORE [`crate::Engine::open`]: the app passes
/// `Settings.volumes` / `Settings.exclusions` into `EngineOptions`, so
/// the user's chosen scope drives the FIRST scan instead of the defaults.
/// A missing database is created (exactly what `Engine::open` would do),
/// missing fields read as defaults, and a store error is an `Err` — the
/// engine open right after would fail the same way.
pub fn load_persisted(db_path: &Path) -> Result<Settings> {
    let store = Store::open(db_path)?;
    Ok(load(&store))
}

/// Writes every field of `settings` to `store` as its `settings.*` meta
/// row. Store errors surface to the caller.
pub fn save(store: &Store, settings: &Settings) -> Result<()> {
    store.set_meta(&format!("{KEY_PREFIX}lang"), &settings.lang)?;
    store.set_meta(
        &format!("{KEY_PREFIX}autostart"),
        if settings.autostart { "1" } else { "0" },
    )?;
    write_list(store, "exclusions", &settings.exclusions)?;
    write_list(store, "inclusions", &settings.inclusions)?;
    write_list(store, "volumes", &settings.volumes)?;
    store.set_meta(&format!("{KEY_PREFIX}shortcut"), &settings.shortcut)?;
    store.set_meta(
        &format!("{KEY_PREFIX}first_run_done"),
        if settings.first_run_done { "1" } else { "0" },
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_hot_budget_mb"),
        &settings.mem_hot_budget_mb.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_staging_budget_mb"),
        &settings.mem_staging_budget_mb.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_staging_ttl_secs"),
        &settings.mem_staging_ttl_secs.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_promote_hits"),
        &settings.mem_promote_hits.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_promote_window_min"),
        &settings.mem_promote_window_min.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_hot_threshold"),
        &settings.mem_hot_threshold.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_decay_half_life_h"),
        &settings.mem_decay_half_life_h.to_string(),
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}mem_preload_on_start"),
        if settings.mem_preload_on_start {
            "1"
        } else {
            "0"
        },
    )?;
    store.set_meta(
        &format!("{KEY_PREFIX}dedup_gear"),
        settings.dedup_gear.as_str(),
    )?;
    Ok(())
}

/// One text field; a store error counts as "unset" (defaults win — see
/// the module docs).
fn read(store: &Store, field: &str) -> Option<String> {
    let key = format!("{KEY_PREFIX}{field}");
    match store.get_meta(&key) {
        Ok(value) => value.filter(|v| !v.is_empty()),
        Err(err) => {
            log::warn!("synso: reading settings.{field} failed, using the default: {err}");
            None
        }
    }
}

/// One list field, newline-joined in the meta row; missing or unreadable
/// rows read as empty.
fn read_list(store: &Store, field: &str) -> Vec<String> {
    read(store, field)
        .map(|joined| {
            if joined.is_empty() {
                Vec::new()
            } else {
                joined.split('\n').map(str::to_owned).collect()
            }
        })
        .unwrap_or_default()
}

/// Writes one list field newline-joined (an empty list writes the empty
/// string, not an absent row, so an explicit "cleared" survives a reload).
fn write_list(store: &Store, field: &str, list: &[String]) -> Result<()> {
    store.set_meta(&format!("{KEY_PREFIX}{field}"), &list.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Engine, EngineOptions};
    use std::path::Path;

    /// THE core-side settings contract (the brief's Step 2): a fresh
    /// database loads the documented defaults, a save followed by a reload
    /// (both through the Engine facade, i.e. through the real meta table)
    /// returns the saved values unchanged.
    #[test]
    fn settings_roundtrip_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("index.db");

        // Fresh DB: the documented defaults, verbatim.
        let first = open_engine(&db_path);
        assert_eq!(first.settings(), Settings::default());
        assert_eq!(first.settings().lang, "auto");
        assert!(first.settings().autostart);
        assert!(first.settings().exclusions.is_empty());
        assert!(first.settings().volumes.is_empty());
        assert_eq!(first.settings().shortcut, "Ctrl+;");
        assert!(!first.settings().first_run_done);
        assert_eq!(
            first.settings().dedup_gear,
            DedupGear::Standard,
            "fresh DB: the dedup gear default"
        );

        // Save a modified set.
        let mut modified = Settings {
            lang: "zh".to_owned(),
            autostart: false,
            exclusions: vec!["*.tmp".to_owned(), "**/node_modules/**".to_owned()],
            volumes: vec!["C:\\".to_owned()],
            shortcut: "Ctrl+Alt+S".to_owned(),
            first_run_done: true,
            ..Settings::default()
        };
        modified.mem_hot_budget_mb = 128;
        modified.mem_staging_ttl_secs = 60;
        modified.mem_preload_on_start = false;
        modified.dedup_gear = DedupGear::Turbo;
        first.set_settings(&modified).unwrap();
        assert_eq!(first.settings(), modified, "read-back after save");

        // Reload through a NEW engine over the SAME database: persistence,
        // not just the in-memory value.
        drop(first);
        let second = open_engine(&db_path);
        assert_eq!(second.settings(), modified);

        // Saving the defaults back restores them exactly.
        second.set_settings(&Settings::default()).unwrap();
        assert_eq!(second.settings(), Settings::default());
    }

    /// Partially-written state (only some fields present, as when a future
    /// schema adds fields) loads missing fields as defaults.
    #[test]
    fn partial_settings_fall_back_to_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("index.db")).unwrap();

        // Write ONE field through the store's raw meta accessor.
        store.set_meta("settings.lang", "en").unwrap();

        let loaded = load(&store);
        assert_eq!(loaded.lang, "en");
        assert_eq!(loaded.shortcut, "Ctrl+;", "unset field keeps its default");
        assert!(loaded.autostart, "unset boolean keeps its default");
        assert!(
            !loaded.first_run_done,
            "unset boolean keeps its default (wizard still pending)"
        );
    }

    /// An empty list round-trips as an explicit empty row (not a missing
    /// one), so clearing a list survives a reload.
    #[test]
    fn empty_lists_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("index.db")).unwrap();

        let settings = Settings {
            exclusions: Vec::new(),
            volumes: vec!["C:\\".to_owned()],
            ..Settings::default()
        };
        save(&store, &settings).unwrap();

        // Simulate a stale non-empty row being cleared: overwrite with the
        // empty list and reload.
        let mut cleared = settings.clone();
        cleared.volumes = Vec::new();
        save(&store, &cleared).unwrap();
        assert_eq!(load(&store), cleared);
    }

    /// The dedup gear's meta spelling (Task 7): each valid string loads as
    /// its variant, and a missing, empty or unknown row (a hand-edited
    /// database, a spelling a newer schema retired) falls back to
    /// [`DedupGear::Standard`].
    #[test]
    fn dedup_gear_parses_and_bad_value_falls_back_to_standard() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("index.db")).unwrap();

        // Missing row: the default.
        assert_eq!(load(&store).dedup_gear, DedupGear::Standard);

        for (spelling, gear) in [
            ("gentle", DedupGear::Gentle),
            ("standard", DedupGear::Standard),
            ("turbo", DedupGear::Turbo),
        ] {
            store.set_meta("settings.dedup_gear", spelling).unwrap();
            assert_eq!(load(&store).dedup_gear, gear, "spelling {spelling:?}");
        }

        for bad in ["warp", "GENTLE", "", "gentle "] {
            store.set_meta("settings.dedup_gear", bad).unwrap();
            assert_eq!(
                load(&store).dedup_gear,
                DedupGear::Standard,
                "bad spelling {bad:?} falls back to Standard"
            );
        }
    }

    /// The JSON spelling of every gear (the app's settings IPC): snake_case
    /// — the same convention the `settings.*` meta rows use, so one
    /// spelling travels from the store through the IPC to the frontend.
    #[cfg(feature = "serde")]
    #[test]
    fn dedup_gear_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&DedupGear::Gentle).unwrap(),
            "\"gentle\""
        );
        assert_eq!(
            serde_json::to_string(&DedupGear::Standard).unwrap(),
            "\"standard\""
        );
        assert_eq!(serde_json::to_string(&DedupGear::Turbo).unwrap(), "\"turbo\"");
        assert_eq!(
            serde_json::from_str::<DedupGear>("\"turbo\"").unwrap(),
            DedupGear::Turbo
        );
    }

    fn open_engine(db_path: &Path) -> Engine {
        Engine::open(db_path, EngineOptions::default()).unwrap()
    }
}
