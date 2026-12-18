//! Tests for `ForeignBackend` (split from `backend.rs` for the 600-line file rule):
//! forwarding, event conversion, and panicking-foreign-code survival.

use super::*;
use crate::uniffi_api::backend_event::BackendEventU;
use azurose_core::backend::BackendEvent;
use std::sync::Mutex as StdMutex;

/// A foreign backend implemented in Rust: proves the trait is implementable and drivable
/// from the wrapper without a JVM (the identity test in `tests/uniffi_engine_identity.rs` uses the same
/// shape against the real engine).
struct MockBackend {
    events: StdMutex<Vec<String>>,
    paused: StdMutex<bool>,
    /// When true, the guarded methods panic (a Kotlin throw crossing uniffi).
    panics: bool,
    /// Whether the mock claims video support and enables it successfully.
    video: bool,
}

impl MockBackend {
    fn new() -> Self {
        Self {
            events: StdMutex::new(Vec::new()),
            paused: StdMutex::new(false),
            panics: false,
            video: false,
        }
    }

    fn with_video() -> Self {
        Self {
            video: true,
            ..Self::new()
        }
    }

    fn panicking() -> Self {
        Self {
            panics: true,
            ..Self::new()
        }
    }

    fn boom(&self, what: &str) {
        if self.panics {
            panic!("foreign {what} boom");
        }
    }
}

impl MobilePlaybackBackend for MockBackend {
    fn caps(&self) -> BackendCapsU {
        self.boom("caps");
        minimal_caps()
    }
    fn start(&self, sink: Arc<dyn EngineBackendEventSink>) {
        self.boom("start");
        let mut e = BackendEventU::new("pause");
        e.paused = Some(false);
        sink.on_event(e);
        self.events.lock().unwrap().push("start".to_owned());
    }
    fn is_running(&self) -> bool {
        self.boom("is_running");
        true
    }
    fn ensure_running(&self) -> bool {
        self.boom("ensure_running");
        true
    }
    fn select_output(&self, _request: OutputRequestU) -> Result<OutputChangeU, OutputErrorU> {
        Err(OutputErrorU::Busy {
            holders: vec!["other-app".to_owned()],
        })
    }
    fn outputs(&self) -> Vec<OutputInfoU> {
        Vec::new()
    }
    fn status(&self) -> OutputStatusU {
        OutputStatusU {
            direct_active: false,
            bit_perfect_kind: super::super::backend_output::BitPerfectKindU::Unknown,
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
        self.boom("saved_output_replacement");
        None
    }
    fn wait_for_card_free(&self) -> Result<UnitU, OutputErrorU> {
        Err(OutputErrorU::Busy {
            holders: vec!["other-app".to_owned()],
        })
    }
    fn load(&self, item: MediaItemU, _start_ms: u64, _autoplay: bool) {
        self.boom("load");
        self.events
            .lock()
            .unwrap()
            .push(format!("load:{}", item.key));
    }
    fn set_next(&self, _item: Option<MediaItemU>) {
        self.boom("set_next");
    }
    fn is_stream(&self) -> bool {
        self.boom("is_stream");
        false
    }
    fn set_paused(&self, paused: bool) {
        self.boom("set_paused");
        *self.paused.lock().unwrap() = paused;
    }
    fn toggle_pause(&self) {
        self.boom("toggle_pause");
    }
    fn seek(&self, _position_ms: u64) {
        self.boom("seek");
    }
    fn stop(&self) {
        self.boom("stop");
    }
    fn set_volume(&self, _linear: f64) -> VolumeApplyU {
        self.boom("set_volume");
        VolumeApplyU::Applied
    }
    fn set_mute(&self, _muted: bool) {
        self.boom("set_mute");
    }
    fn set_dsp(&self, _chain: DspChainU) {
        self.boom("set_dsp");
    }
    fn set_poll_interval(&self, _interval_ms: u64) {
        self.boom("set_poll_interval");
    }
    fn begin_crossfade(
        &self,
        _next: MediaItemU,
        _duration_ms: u64,
    ) -> Result<UnitU, ForeignCallErrorU> {
        Ok(UnitU {})
    }
    fn step_crossfade(&self, _base_vol: f64) -> FadeStepU {
        self.boom("step_crossfade");
        FadeStepU::Inactive
    }
    fn complete_crossfade(&self, _base_vol: f64, _muted: bool) -> Option<CrossfadeSwapU> {
        self.boom("complete_crossfade");
        None
    }
    fn cancel_crossfade(&self, _restore_vol: f64, _muted: bool) {
        self.boom("cancel_crossfade");
    }
    fn tick(&self) {
        self.boom("tick");
    }
    fn shutdown(&self) {
        self.boom("shutdown");
    }
    fn supports_video(&self) -> bool {
        self.boom("supports_video");
        self.video
    }
    fn enable_video(&self, max_height: u32) -> Result<bool, ForeignCallErrorU> {
        self.boom("enable_video");
        self.events
            .lock()
            .unwrap()
            .push(format!("enable_video:{max_height}"));
        Ok(self.video)
    }
    fn disable_video(&self) {
        self.boom("disable_video");
        self.events.lock().unwrap().push("disable_video".to_owned());
    }
}

#[test]
fn wrapper_forwards_calls_and_events() {
    use azurose_core::backend::MediaItem as CoreItem;
    let mock = Arc::new(MockBackend::new());
    let mut backend = ForeignBackend::new(mock.clone());
    let seen = Arc::new(StdMutex::new(Vec::new()));
    let seen2 = Arc::clone(&seen);
    backend.start(Arc::new(move |event: BackendEvent| {
        seen2.lock().unwrap().push(format!("{event:?}"));
    }));
    assert_eq!(mock.events.lock().unwrap().as_slice(), ["start"]);
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "start pushed one event to the engine"
    );
    assert!(seen.lock().unwrap()[0].contains("Pause(false)"));

    backend.load(
        CoreItem::local("/m/a.flac", "/m/a.flac"),
        Duration::from_millis(250),
        true,
    );
    assert_eq!(
        mock.events.lock().unwrap().last().map(String::as_str),
        Some("load:/m/a.flac")
    );
    backend.set_paused(true);
    assert!(*mock.paused.lock().unwrap());

    // The async surface rejects with the structured busy holders intact.
    let result = futures_block_on(backend.select_output(OutputRequest {
        id: azurose_core::backend::OutputId::SystemDefault,
        mode: azurose_core::backend::OutputMode::Shared,
        live: false,
        playing: false,
        volume: 1.0,
        muted: false,
        follow_system_volume: false,
    }));
    assert_eq!(
        result.unwrap_err(),
        OutputError::Busy {
            holders: vec!["other-app".to_owned()]
        }
    );
}

#[test]
fn sync_calls_survive_a_panicking_foreign_backend() {
    use azurose_core::backend::{BackendCaps, FadeStep, MediaItem as CoreItem, VolumeApply};
    let mut backend = ForeignBackend::new(Arc::new(MockBackend::panicking()));
    // Every sync call returns its safe default instead of unwinding the coordinator.
    assert_eq!(backend.caps(), BackendCaps::SILENT);
    assert!(!backend.is_running());
    assert!(!backend.ensure_running());
    assert_eq!(backend.saved_output_replacement("usb"), None);
    backend.load(
        CoreItem::local("/m/a.flac", "/m/a.flac"),
        Duration::from_millis(10),
        true,
    );
    backend.set_next(None);
    assert!(!backend.is_stream());
    backend.set_paused(true);
    backend.toggle_pause();
    backend.seek(Duration::from_secs(3));
    backend.stop();
    assert_eq!(backend.set_volume(0.5), VolumeApply::Locked);
    backend.set_mute(true);
    backend.set_dsp(azurose_core::backend::DspChain::flat());
    backend.set_poll_interval(Duration::from_millis(250));
    assert_eq!(backend.step_crossfade(0.5), FadeStep::Inactive);
    assert_eq!(backend.complete_crossfade(0.5, false), None);
    backend.cancel_crossfade(0.5, false);
    assert!(!backend.supports_video());
    assert!(backend.enable_video(720).is_err());
    backend.disable_video();
    let sink: BackendEventSink = Arc::new(|_| {});
    backend.start(sink); // panicking start is swallowed (no unwind out of start)
}

#[test]
fn wrapper_forwards_video_surface_lifecycle() {
    let mock = Arc::new(MockBackend::with_video());
    let mut backend = ForeignBackend::new(mock.clone());
    assert!(backend.supports_video());
    let surface = backend.enable_video(720).expect("video enabled");
    // Android/iOS render into their own surface: the engine handle is a safe no-op.
    surface.set_hidden(true);
    surface.set_surface_size(1280, 720);
    let mut frame = Vec::new();
    assert_eq!(surface.frame_generation(), 0);
    assert_eq!(surface.copy_rgba_frame(&mut frame), None);
    backend.disable_video();
    assert_eq!(
        mock.events.lock().unwrap().as_slice(),
        ["enable_video:720", "disable_video"]
    );
}

#[test]
fn enable_video_reports_a_foreign_refusal() {
    let mock = Arc::new(MockBackend::new());
    let mut backend = ForeignBackend::new(mock.clone());
    assert!(!backend.supports_video());
    let err = match backend.enable_video(480) {
        Ok(_) => panic!("video should be refused"),
        Err(err) => err,
    };
    assert!(err.contains("not available"), "{err}");
    assert_eq!(
        mock.events.lock().unwrap().as_slice(),
        ["enable_video:480"]
    );
}

fn futures_block_on<F: std::future::Future>(future: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    runtime.block_on(future)
}
