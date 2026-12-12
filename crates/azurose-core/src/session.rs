use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths::CoverPaths;

/// `native-session.json`: the 1.0 keys plus the optional 2.0 split-session keys.
///
/// Every 2.0 key is `Option` and skipped when absent, so a 1.0 session loaded and saved again is
/// byte-identical to the file the old apps wrote. Readers that do not know a key keep it in
/// [`SessionState::extra`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SessionState {
    pub current_id: Option<String>,
    /// 1.0 meaning: the number of non-YouTube-Music source tracks before the current one. New
    /// readers prefer [`SessionState::source_cursor`] when it is present.
    pub index: i32,
    pub position: f64,
    pub shuffle: bool,
    pub repeat_mode: i32,
    /// Which section holds the current track: `"user"` or `"source"`; absent = source (1.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_section: Option<String>,
    /// Index of the current source track in the saved `native-queue.json` order; absent = `index`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_cursor: Option<i32>,
    /// How many user-section items have already played, the current one included.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_pos: Option<u32>,
    /// Source kind of the descriptor (`album`, `playlist`, `artist`, `liked`, `smart-playlist`,
    /// `search`, `library`, `radio`, `ytm`, `unknown`); absent = `unknown` (1.0 has no source).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    /// Display title of the playback source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_title: Option<String>,
    /// Stable key of the playback source within its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_key: Option<String>,
    /// Position in the source order where the user section sits; absent = `source_cursor + 1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_boundary: Option<i32>,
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
            current_section: None,
            source_cursor: None,
            user_pos: None,
            source_kind: None,
            source_title: None,
            source_key: None,
            source_boundary: None,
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

    /// The user "Play next" section: local track ids in play order. Missing on a 1.0 install.
    pub fn user_queue_path() -> PathBuf {
        CoverPaths::app_dir().join("native-queue-user.json")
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

    /// `None` when the file is missing (a 1.0 session) or damaged; callers treat it as empty.
    pub fn load_user_queue() -> Option<Vec<String>> {
        let text = fs::read_to_string(Self::user_queue_path()).ok()?;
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

    pub fn save_user_queue(ids: &[String]) {
        match serde_json::to_string(ids) {
            Ok(json) => write_atomic(&Self::user_queue_path(), &json),
            Err(e) => crate::error_log::write(
                "session",
                &format!("could not encode the user queue: {e}"),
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
            ..SessionState::default()
        };
        let ids = vec!["/m/a.flac".to_owned(), "/m/音楽.flac".to_owned()];
        SessionStore::save_state(&state);
        SessionStore::save_queue(&ids);
        SessionStore::save_original_queue(&["/m/z.flac".to_owned()]);
        SessionStore::save_user_queue(&["/m/u.flac".to_owned()]);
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
        assert_eq!(
            SessionStore::load_user_queue().unwrap(),
            vec!["/m/u.flac".to_owned()]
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
    fn a_missing_user_queue_file_is_none() {
        let _env = TestEnv::new("session-user-missing");
        assert!(SessionStore::load_user_queue().is_none());
        SessionStore::save_user_queue(&[]);
        assert_eq!(
            fs::read_to_string(SessionStore::user_queue_path()).unwrap(),
            "[]"
        );
        assert_eq!(SessionStore::load_user_queue(), Some(Vec::new()));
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

    #[test]
    fn a_1_0_state_writes_exactly_the_1_0_keys() {
        let _env = TestEnv::new("session-1-0-keys");
        let state = SessionState {
            current_id: Some("/m/1.flac".to_owned()),
            index: 2,
            position: 1.5,
            shuffle: true,
            repeat_mode: 1,
            ..SessionState::default()
        };
        SessionStore::save_state(&state);
        assert_eq!(
            fs::read_to_string(SessionStore::state_path()).unwrap(),
            r#"{"CurrentId":"/m/1.flac","Index":2,"Position":1.5,"Shuffle":true,"RepeatMode":1}"#
        );
    }

    #[test]
    fn the_split_session_keys_round_trip_and_default_when_absent() {
        let _env = TestEnv::new("session-v2-keys");
        let state = SessionState {
            current_id: Some("/m/u2.flac".to_owned()),
            index: 1,
            position: 37.5,
            shuffle: true,
            repeat_mode: 2,
            current_section: Some("user".to_owned()),
            source_cursor: Some(1),
            user_pos: Some(2),
            source_kind: Some("album".to_owned()),
            source_title: Some("Square Roots".to_owned()),
            source_key: Some("square-roots".to_owned()),
            source_boundary: Some(2),
            extra: Default::default(),
        };
        SessionStore::save_state(&state);
        SessionStore::save_queue(&[]);
        let raw = fs::read_to_string(SessionStore::state_path()).unwrap();
        assert_eq!(
            raw,
            concat!(
                r#"{"CurrentId":"/m/u2.flac","Index":1,"Position":37.5,"Shuffle":true,"#,
                r#""RepeatMode":2,"CurrentSection":"user","SourceCursor":1,"UserPos":2,"#,
                r#""SourceKind":"album","SourceTitle":"Square Roots","SourceKey":"square-roots","#,
                r#""SourceBoundary":2}"#
            )
        );

        let (loaded, _) = SessionStore::load().expect("v2 state loads");
        assert_eq!(loaded.current_section.as_deref(), Some("user"));
        assert_eq!(loaded.source_cursor, Some(1));
        assert_eq!(loaded.user_pos, Some(2));
        assert_eq!(loaded.source_kind.as_deref(), Some("album"));
        assert_eq!(loaded.source_title.as_deref(), Some("Square Roots"));
        assert_eq!(loaded.source_key.as_deref(), Some("square-roots"));
        assert_eq!(loaded.source_boundary, Some(2));

        // The old keys alone leave every split key at its 1.0 default.
        fs::write(
            SessionStore::state_path(),
            r#"{"CurrentId":"/m/1.flac","Index":0,"Position":0.0,"Shuffle":false,"RepeatMode":0}"#,
        )
        .unwrap();
        let (old, _) = SessionStore::load().expect("1.0 state loads");
        assert_eq!(old.current_section, None);
        assert_eq!(old.source_cursor, None);
        assert_eq!(old.user_pos, None);
        assert_eq!(old.source_kind, None);
        assert_eq!(old.source_title, None);
        assert_eq!(old.source_key, None);
        assert_eq!(old.source_boundary, None);
    }
}
