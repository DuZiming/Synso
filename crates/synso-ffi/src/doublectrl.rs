//! Double-Ctrl quick-search summon, ported from the Tauri app's
//! `crates/synso-app/src/doublectrl.rs` (v1.2 user request): pressing
//! Ctrl TWICE within [`TAP_WINDOW`] fires event type 6 through the FFI
//! callback bridge — the QML quick window shows on it. The hook is
//! WINDOWS-ONLY (rdev's macOS event tap crashes on first keypress; the
//! macOS port, 2026-11-06, documented it) — non-Windows builds get a
//! silent no-op.

use std::time::{Duration, Instant};

/// Two Ctrl presses inside this window count as a double tap.
const TAP_WINDOW: Duration = Duration::from_millis(500);

/// The event type id the fire path sends (`{"}` payload).
pub(crate) const QUICK_INVOKE_EVENT: i32 = 6;

/// The double-tap state machine, pure and clock-injected for tests.
pub(crate) struct DoubleTap {
    last_ctrl: Option<Instant>,
}

/// The key classes the detector distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TapKey {
    Ctrl,
    Other,
}

impl DoubleTap {
    pub(crate) fn new() -> DoubleTap {
        DoubleTap { last_ctrl: None }
    }

    /// Feed one key PRESS; returns true when this press completes a
    /// double tap. Any other key press resets the run (Ctrl, X, Ctrl
    /// must NOT fire).
    pub(crate) fn feed(&mut self, key: TapKey, now: Instant) -> bool {
        match key {
            TapKey::Ctrl => match self.last_ctrl {
                Some(at) if now.duration_since(at) <= TAP_WINDOW => {
                    self.last_ctrl = None;
                    true
                }
                _ => {
                    self.last_ctrl = Some(now);
                    false
                }
            },
            TapKey::Other => {
                self.last_ctrl = None;
                false
            }
        }
    }
}

/// Spawns the hook + fire threads (once per process). The rdev hook
/// callback never blocks: the fire signal crosses to a normal thread
/// via a channel, which calls the static event callback.
pub(crate) fn spawn_once() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static SPAWNED: AtomicBool = AtomicBool::new(false);
    if SPAWNED.swap(true, Ordering::AcqRel) {
        return;
    }
    spawn_once_inner();
}

#[cfg(windows)]
fn spawn_once_inner() {
    use std::sync::mpsc::channel;

    let (tx, rx) = channel::<()>();
    let hook = std::thread::Builder::new().name("synso-double-ctrl".into()).spawn(move || {
        let mut detector = DoubleTap::new();
        let mut ctrl_down = false; // ignore OS auto-repeat: PRESS edges only
        if let Err(err) = rdev::listen(move |event: rdev::Event| {
            if let rdev::EventType::KeyPress(key) = event.event_type {
                let tap_key = match key {
                    rdev::Key::ControlLeft | rdev::Key::ControlRight => {
                        if ctrl_down {
                            return; // auto-repeat while held
                        }
                        ctrl_down = true;
                        TapKey::Ctrl
                    }
                    _ => {
                        ctrl_down = false;
                        TapKey::Other
                    }
                };
                if detector.feed(tap_key, Instant::now()) {
                    let _ = tx.send(());
                }
            } else if let rdev::EventType::KeyRelease(key) = event.event_type {
                if matches!(key, rdev::Key::ControlLeft | rdev::Key::ControlRight) {
                    ctrl_down = false;
                }
            }
        }) {
            eprintln!("synso-ffi: double-Ctrl hook stopped: {err:?}");
        }
    });
    if let Err(err) = hook {
        eprintln!("synso-ffi: double-Ctrl thread failed to spawn: {err}");
        return;
    }
    // The consumer: a normal thread calling the static callback (never
    // the hook thread).
    let _ = std::thread::Builder::new().name("synso-double-ctrl-fire".into()).spawn(move || {
        while rx.recv().is_ok() {
            crate::fire_event(QUICK_INVOKE_EVENT, "{}");
        }
    });
}

#[cfg(not(windows))]
fn spawn_once_inner() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_ctrl_within_window_fires() {
        let t0 = Instant::now();
        let mut d = DoubleTap::new();
        assert!(!d.feed(TapKey::Ctrl, t0));
        assert!(d.feed(TapKey::Ctrl, t0 + Duration::from_millis(300)));
    }

    #[test]
    fn slow_second_tap_does_not_fire() {
        let t0 = Instant::now();
        let mut d = DoubleTap::new();
        assert!(!d.feed(TapKey::Ctrl, t0));
        assert!(
            !d.feed(TapKey::Ctrl, t0 + Duration::from_millis(900)),
            "outside the 500ms window this is a fresh first tap"
        );
        // ...and the NEXT quick tap completes a new double.
        assert!(d.feed(TapKey::Ctrl, t0 + Duration::from_millis(1100)));
    }

    #[test]
    fn any_other_key_breaks_the_run() {
        let t0 = Instant::now();
        let mut d = DoubleTap::new();
        assert!(!d.feed(TapKey::Ctrl, t0));
        assert!(!d.feed(TapKey::Other, t0 + Duration::from_millis(100)));
        assert!(
            !d.feed(TapKey::Ctrl, t0 + Duration::from_millis(200)),
            "Ctrl, X, Ctrl is not a double tap"
        );
    }

    #[test]
    fn third_tap_after_fire_is_a_fresh_start() {
        let t0 = Instant::now();
        let mut d = DoubleTap::new();
        assert!(!d.feed(TapKey::Ctrl, t0));
        assert!(d.feed(TapKey::Ctrl, t0 + Duration::from_millis(200)));
        assert!(
            !d.feed(TapKey::Ctrl, t0 + Duration::from_millis(300)),
            "the tap that fired resets the run"
        );
    }
}
