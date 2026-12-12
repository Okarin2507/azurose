use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths::CoverPaths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SessionState {
    pub current_id: Option<String>,
    pub index: i32,
    pub position: f64,
    pub shuffle: bool,
    pub repeat_mode: i32,
    /// Keys this build does not know, kept so a newer build's session survives a save.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            current_id: None,
            index: -1,
            position: 0.0,
            shuffle: false,
            repeat_mode: 0,
            extra: Map::new(),
        }
    }
}

static GATE: Mutex<()> = Mutex::new(());

pub struct SessionStore;

impl SessionStore {
    pub fn state_path() -> PathBuf {
        CoverPaths::app_dir().join("native-session.json")
    }

    pub fn queue_path() -> PathBuf {
        CoverPaths::app_dir().join("native-queue.json")
    }

    pub fn original_queue_path() -> PathBuf {
        CoverPaths::app_dir().join("native-queue-original.json")
    }

    pub fn load() -> Option<(SessionState, Vec<String>)> {
        let state_text = fs::read_to_string(Self::state_path()).ok()?;
        let queue_text = fs::read_to_string(Self::queue_path()).ok()?;
        let state = serde_json::from_str::<SessionState>(&state_text).ok()?;
        let queue = serde_json::from_str::<Vec<String>>(&queue_text).ok()?;
        Some((state, queue))
    }

    pub fn load_original_queue() -> Option<Vec<String>> {
        let text = fs::read_to_string(Self::original_queue_path()).ok()?;
        serde_json::from_str::<Vec<String>>(&text).ok()
    }

    pub fn save_state(state: &SessionState) {
        match serde_json::to_string(state) {
            Ok(json) => write_atomic(&Self::state_path(), &json),
            Err(e) => crate::error_log::write(
                "session",
                &format!("could not encode the session state: {e}"),
            ),
        }
    }

    pub fn save_queue(ids: &[String]) {
        match serde_json::to_string(ids) {
            Ok(json) => write_atomic(&Self::queue_path(), &json),
            Err(e) => {
                crate::error_log::write("session", &format!("could not encode the queue: {e}"))
            }
        }
    }

    pub fn save_original_queue(ids: &[String]) {
        match serde_json::to_string(ids) {
            Ok(json) => write_atomic(&Self::original_queue_path(), &json),
            Err(e) => crate::error_log::write(
                "session",
                &format!("could not encode the original queue: {e}"),
            ),
        }
    }
}

/// Atomic write under the session gate. A failure (storage full, read-only dir) is logged: the
/// session is best-effort state, but a silent loss is impossible to diagnose.
fn write_atomic(path: &std::path::Path, json: &str) {
    let _guard = GATE.lock().unwrap_or_else(|p| p.into_inner());
    if let Err(e) = fs::create_dir_all(CoverPaths::app_dir()) {
        crate::error_log::write("session", &format!("could not create the app dir: {e}"));
        return;
    }
    if let Err(e) = crate::json_store::write_atomic(path, json.as_bytes()) {
        crate::error_log::write(
            "session",
            &format!("could not write {}: {e}", path.display()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TestEnv;

    #[test]
    fn state_and_queues_round_trip() {
        let _env = TestEnv::new("session-roundtrip");
        let state = SessionState {
            current_id: Some("/m/音楽.flac".to_owned()),
            index: 1,
            position: 12.5,
            shuffle: true,
            repeat_mode: 2,
            extra: Default::default(),
        };
        let ids = vec!["/m/a.flac".to_owned(), "/m/音楽.flac".to_owned()];
        SessionStore::save_state(&state);
        SessionStore::save_queue(&ids);
        SessionStore::save_original_queue(&["/m/z.flac".to_owned()]);
        let (loaded, queue) = SessionStore::load().expect("saved");
        assert_eq!(loaded.current_id.as_deref(), Some("/m/音楽.flac"));
        assert_eq!(
            (
                loaded.index,
                loaded.position,
                loaded.shuffle,
                loaded.repeat_mode
            ),
            (1, 12.5, true, 2)
        );
        assert_eq!(queue, ids);
        assert_eq!(
            SessionStore::load_original_queue().unwrap(),
            vec!["/m/z.flac".to_owned()]
        );
        // No temp files are left behind.
        let leftovers = fs::read_dir(CoverPaths::app_dir())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn a_damaged_session_file_loads_as_none() {
        let _env = TestEnv::new("session-damaged");
        // Nothing saved at all loads as `None` too.
        assert!(SessionStore::load().is_none());
        assert!(SessionStore::load_original_queue().is_none());
        SessionStore::save_state(&SessionState::default());
        SessionStore::save_queue(&["/a".to_owned()]);
        fs::write(SessionStore::queue_path(), "{oops").unwrap();
        assert!(SessionStore::load().is_none());
        fs::write(SessionStore::original_queue_path(), "nope").unwrap();
        assert!(SessionStore::load_original_queue().is_none());
    }

    #[test]
    fn a_poisoned_gate_does_not_stop_later_saves() {
        let _env = TestEnv::new("session-poison");
        let _ = std::thread::spawn(|| {
            let _g = GATE.lock().unwrap();
            panic!("poison the session gate");
        })
        .join();
        assert!(GATE.is_poisoned());
        SessionStore::save_queue(&["/a".to_owned()]);
        assert_eq!(
            fs::read_to_string(SessionStore::queue_path()).unwrap(),
            r#"["/a"]"#
        );
    }

    #[test]
    fn a_write_into_an_unusable_app_dir_is_skipped_without_panicking() {
        let env = TestEnv::new("session-fail");
        // Make the "app dir" a file so nothing can be created in it.
        let blocked = env.root.join("blocked");
        fs::write(&blocked, b"x").unwrap();
        {
            let _blocked_dir = crate::paths::set_test_app_dir(&blocked);
            SessionStore::save_queue(&["/a".to_owned()]);
        }
        assert!(!blocked.join("native-queue.json").exists());
    }

    #[test]
    fn unknown_keys_survive_a_load_save_round_trip() {
        let _env = TestEnv::new("session-extra");
        let on_disk = r#"{
            "CurrentId": "/m/1.flac",
            "Index": 2,
            "Position": 1.5,
            "Shuffle": true,
            "RepeatMode": 1,
            "Future": {"nested": [1, 2]},
            "FutureFlag": false
        }"#;
        fs::write(SessionStore::state_path(), on_disk).unwrap();
        fs::write(SessionStore::queue_path(), r#"["/m/1.flac"]"#).unwrap();

        let (state, queue) = SessionStore::load().expect("state and queue parse");
        assert_eq!(state.index, 2);
        assert_eq!(queue, ["/m/1.flac"]);
        assert_eq!(state.extra["Future"], serde_json::json!({"nested": [1, 2]}));
        assert_eq!(state.extra["FutureFlag"], serde_json::json!(false));

        SessionStore::save_state(&state);
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(SessionStore::state_path()).unwrap()).unwrap();
        assert_eq!(saved["Index"], serde_json::json!(2));
        assert_eq!(saved["Future"], serde_json::json!({"nested": [1, 2]}));
        assert_eq!(saved["FutureFlag"], serde_json::json!(false));

        // A second load returns the unknown keys as `extra` again.
        let (reloaded, _) = SessionStore::load().expect("re-saved state loads");
        assert_eq!(reloaded.extra["FutureFlag"], serde_json::json!(false));
    }
}
