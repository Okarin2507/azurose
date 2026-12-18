//! WP6.2 identity test: the uniffi (Kotlin) and frb (Dart) faces share one engine.
//!
//! This is an integration test (its own binary/process) on purpose: the bridge engine slot
//! is process-global and the unit-test binary's end-to-end test shuts that engine down, so
//! a same-process test would be order-dependent. Here the process starts fresh, the test
//! drives only the public faces exactly as the hosts do (uniffi `engine_init` with a mock
//! foreign backend, then frb `init`), and asserts both report the same instance id.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use azurose_bridge::uniffi_api::backend::{
    EngineBackendEventSink, ForeignCallErrorU, MobilePlaybackBackend, UnitU,
};
use azurose_bridge::uniffi_api::backend_event::BackendEventU;
use azurose_bridge::uniffi_api::backend_output::{
    BitPerfectKindU, CrossfadeSwapU, FadeStepU, OutputChangeU, OutputErrorU, OutputInfoU,
    OutputRequestU, OutputStatusU, VolumeApplyU,
};
use azurose_bridge::uniffi_api::backend_types::{BackendCapsU, DspChainU, MediaItemU};
use azurose_bridge::uniffi_api::engine::{
    albums_page, engine_init, engine_instance_id, engine_is_running, load_settings, snapshot,
};

/// A foreign backend implemented in Rust (no JVM): every call is a stub.
struct MockForeignBackend;

impl MobilePlaybackBackend for MockForeignBackend {
    fn caps(&self) -> BackendCapsU {
        BackendCapsU {
            bit_perfect: azurose_bridge::uniffi_api::backend_types::BitPerfectU::Unsupported,
            gapless: false,
            crossfade: azurose_bridge::uniffi_api::backend_types::CrossfadeModeU::None,
            peq_stage: azurose_bridge::uniffi_api::backend_types::PeqStageU::None,
            dsd: azurose_bridge::uniffi_api::backend_types::DsdModeU::PcmConvert,
            hw_volume: false,
            video: false,
        }
    }
    fn start(&self, sink: Arc<dyn EngineBackendEventSink>) {
        let mut event = BackendEventU::new("pause");
        event.paused = Some(false);
        sink.on_event(event);
    }
    fn is_running(&self) -> bool {
        true
    }
    fn ensure_running(&self) -> bool {
        true
    }
    fn select_output(&self, _request: OutputRequestU) -> Result<OutputChangeU, OutputErrorU> {
        Err(OutputErrorU::Backend("mock".to_owned()))
    }
    fn outputs(&self) -> Vec<OutputInfoU> {
        Vec::new()
    }
    fn status(&self) -> OutputStatusU {
        OutputStatusU {
            direct_active: false,
            bit_perfect_kind: BitPerfectKindU::Unknown,
            bit_perfect_text: String::new(),
            bit_perfect_reasons: Vec::new(),
            volume_hint: String::new(),
            mixer_control: None,
            bridge_node_id: None,
            input: None,
            output: None,
        }
    }
    fn saved_output_replacement(&self, _saved: String) -> Option<String> {
        None
    }
    fn wait_for_card_free(&self) -> Result<UnitU, OutputErrorU> {
        Ok(UnitU {})
    }
    fn load(&self, _item: MediaItemU, _start_ms: u64, _autoplay: bool) {}
    fn set_next(&self, _item: Option<MediaItemU>) {}
    fn is_stream(&self) -> bool {
        false
    }
    fn set_paused(&self, _paused: bool) {}
    fn toggle_pause(&self) {}
    fn seek(&self, _position_ms: u64) {}
    fn stop(&self) {}
    fn set_volume(&self, _linear: f64) -> VolumeApplyU {
        VolumeApplyU::Applied
    }
    fn set_mute(&self, _muted: bool) {}
    fn set_dsp(&self, _chain: DspChainU) {}
    fn set_poll_interval(&self, _interval_ms: u64) {}
    fn begin_crossfade(
        &self,
        _next: MediaItemU,
        _duration_ms: u64,
    ) -> Result<UnitU, ForeignCallErrorU> {
        Ok(UnitU {})
    }
    fn step_crossfade(&self, _base_vol: f64) -> FadeStepU {
        FadeStepU::Inactive
    }
    fn complete_crossfade(&self, _base_vol: f64, _muted: bool) -> Option<CrossfadeSwapU> {
        None
    }
    fn cancel_crossfade(&self, _restore_vol: f64, _muted: bool) {}
    fn tick(&self) {}
    fn shutdown(&self) {}
    fn supports_video(&self) -> bool {
        true
    }
    fn enable_video(&self, _max_height: u32) -> Result<bool, ForeignCallErrorU> {
        Ok(true)
    }
    fn disable_video(&self) {}
}

/// One album / one track, in the exact `library.json` shape the scanner publishes.
const SEED_LIBRARY: &str = r#"{
  "Album One": {
    "name": "Album One",
    "artist": "Ado",
    "year": 2001,
    "addedAt": 1,
    "tracks": [
      {
        "id": "/m/one/01.flac",
        "title": "Zebra",
        "artist": "Ado",
        "filePath": "/m/one/01.flac",
        "duration": 180.0,
        "codec": "FLAC",
        "sampleRate": 44100,
        "bitsPerSample": 16,
        "channels": 2
      }
    ]
  }
}"#;

fn temp_app_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("azurose-uniffi-identity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create identity test app dir");
    std::fs::write(dir.join("library.json"), SEED_LIBRARY).expect("seed library.json");
    dir
}

#[test]
fn uniffi_and_frb_share_one_engine_instance() {
    let dir = temp_app_dir();
    let app_dir = dir.to_string_lossy().into_owned();

    // Kotlin first, as when the media service starts the process.
    let first =
        engine_init(app_dir.clone(), Arc::new(MockForeignBackend)).expect("uniffi engine_init");
    assert!(!first.reused, "fresh process: uniffi init wins: {first:?}");
    assert_eq!(first.app_dir, app_dir);
    assert_eq!(first.backend, "foreign");
    let uniffi_id = engine_instance_id();
    assert_ne!(uniffi_id, 0);
    assert!(engine_is_running());

    // Dart second: adopts the same engine (pointer identity), never a second one.
    let frb_info = azurose_bridge::api::engine::init(Some(app_dir.clone()), true, Vec::new())
        .expect("frb init after uniffi init");
    assert!(frb_info.reused, "frb init must reuse: {frb_info:?}");
    assert_eq!(
        azurose_bridge::api::engine::instance_id(),
        uniffi_id,
        "Kotlin and Dart must share the one Rust Engine instance"
    );

    // And the other order inside the same process: a second uniffi init reuses it too.
    let second = engine_init(app_dir, Arc::new(MockForeignBackend)).expect("second uniffi init");
    assert!(second.reused);
    assert_eq!(engine_instance_id(), uniffi_id);

    // The service twins answer against that same engine (feed publishes asynchronously).
    let mut saw_track = false;
    for _ in 0..200 {
        if let Ok(snap) = snapshot()
            && snap.track_count >= 1
        {
            saw_track = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        saw_track,
        "seeded library becomes visible via the uniffi snapshot twin"
    );
    let page = albums_page("added_desc".to_owned(), None, 0, 10).expect("uniffi albums_page");
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].name, "Album One");
    let settings = load_settings().expect("uniffi load_settings");
    assert!(settings.extra_json.contains('{'));

    let _ = std::fs::remove_dir_all(&dir);
}
