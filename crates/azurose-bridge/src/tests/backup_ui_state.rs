//! WP5.16d bridge surface: `inspect_backup_zip` (GAP-B5) and UI state (GAP-U1) against the
//! process-wide engine the end-to-end test started (init is idempotent, so this test works
//! whether it runs before or after it).

use azurose_core::listens::ListenStore;
use azurose_core::{AppSettings, CollectionsData, PlayStats, PlaylistData};

use super::{APP_DIR_LOCK, TempDir, block_on};
use crate::api::engine::BridgeErrorCode;
use crate::api::playlists::inspect_backup_zip;
use crate::api::settings::{UiStatePatchDto, set_ui_state};

#[test]
fn inspect_backup_zip_reports_kind_and_counts() {
    let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = TempDir::new("wp516d-inspect");
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());

    // A full backup: one playlist, two favorites, settings + stats present.
    let collections = CollectionsData {
        liked: vec!["/music/a.flac".to_owned(), "/music/b.flac".to_owned()],
        playlists: vec![PlaylistData {
            id: 1,
            name: "Roadtrip".to_owned(),
            cover_art: None,
            track_ids: vec!["/music/a.flac".to_owned()],
            extra: Default::default(),
        }],
        ..Default::default()
    };
    let zip_path = dir.path().join("backup.zip");
    azurose_core::export_backup_zip_file(
        &zip_path,
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .expect("backup export");

    let summary = block_on(inspect_backup_zip(
        zip_path.to_string_lossy().into_owned(),
    ))
    .expect("inspect");
    assert_eq!(summary.playlists, 1);
    assert_eq!(summary.liked, 2);
    assert_eq!(summary.smart, 0);
    assert!(summary.has_collections && summary.has_stats && summary.has_settings);
    assert!(
        !summary.is_single_playlist_export,
        "a full backup (with settings/stats) is never a single-playlist export"
    );

    // A missing file is an InvalidArgument, not a panic across FFI (D-11).
    let missing = block_on(inspect_backup_zip(
        dir.path().join("missing.zip").to_string_lossy().into_owned(),
    ));
    assert_eq!(
        missing.unwrap_err().code,
        BridgeErrorCode::InvalidArgument
    );
}

#[test]
fn ui_state_rejects_bad_patches_before_touching_the_engine() {
    // Validation precedes any engine access in `set_ui_state`, so these rejections hold
    // whether or not the process-wide engine is still running (the end-to-end test shuts
    // it down). The round-trip itself is pinned in `bridge_end_to_end`, before that
    // shutdown, and at the engine level in `wp516d_coded_status`.
    let bad_key = set_ui_state(vec![UiStatePatchDto {
        key: "Volume".to_owned(),
        value_json: Some("0.9".to_owned()),
    }]);
    assert_eq!(bad_key.unwrap_err().code, BridgeErrorCode::InvalidArgument);

    let bare_prefix = set_ui_state(vec![UiStatePatchDto {
        key: "ui.".to_owned(),
        value_json: Some("1".to_owned()),
    }]);
    assert_eq!(
        bare_prefix.unwrap_err().code,
        BridgeErrorCode::InvalidArgument
    );

    let bad_json = set_ui_state(vec![UiStatePatchDto {
        key: "ui.broken".to_owned(),
        value_json: Some("not json".to_owned()),
    }]);
    assert_eq!(bad_json.unwrap_err().code, BridgeErrorCode::InvalidArgument);
}
