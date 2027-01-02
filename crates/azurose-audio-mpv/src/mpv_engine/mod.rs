use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};

use azurose_core::backend::AudioFormatInfo;
use crate::libmpv::{LibMpvClient, LibMpvError, MpvValue};
use crate::video::VideoFrameSlot;

mod equalizer;
mod events;

pub use equalizer::{EqualizerConfig, PeqFilterKind, PeqFilterSpec};
use events::handle_raw_message;

/// The input and output formats of the active path (shared with the engine's backend contract).
pub type AudioPath = azurose_core::backend::AudioPathInfo;

/// Direct ALSA ids are opened exclusively on Linux; the prefix is shared with
/// `azurose-audio-linux` and `azurose-core`.
pub(crate) fn is_direct_device(device: &str) -> bool {
    device.starts_with(azurose_core::backend::DIRECT_OUTPUT_PREFIX)
}

/// Windows WASAPI Exclusive ids (`wasapi-exclusive/{endpoint-guid}`).
pub(crate) fn is_wasapi_exclusive(device: &str) -> bool {
    device.starts_with(azurose_core::backend::WASAPI_EXCLUSIVE_OUTPUT_PREFIX)
}

/// Maps an Azurose output setting to `(mpv_audio_device, audio_exclusive)`.
pub(crate) fn mpv_device_and_exclusive(device: &str) -> (String, bool) {
    if let Some(endpoint_id) =
        device.strip_prefix(azurose_core::backend::WASAPI_EXCLUSIVE_OUTPUT_PREFIX)
    {
        if endpoint_id.is_empty() || endpoint_id == "auto" {
            ("auto".to_owned(), true)
        } else {
            (format!("wasapi/{endpoint_id}"), true)
        }
    } else {
        (device.to_owned(), false)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub description: String,
}

const FIXED_YTM_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Matches `WEB_USER_AGENT` in `azurose-online/src/ytm/stream.rs` and Android `GooglevideoDataSource`.
const WEB_REMIX_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";
/// Matches `VISIONOS_UA` in `azurose-online/src/ytm/stream.rs` and Android `GooglevideoDataSource`.
const VISIONOS_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const YTM_MUSIC_ORIGIN_HEADER: &str = "Origin: https://music.youtube.com";
const YTM_MUSIC_REFERER: &str = "https://music.youtube.com/";

const MAX_HTTP_STREAM_URL_LEN: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayTarget {
    LocalFile(PathBuf),
    HttpStream { url: String },
    /// A video-only stream with its audio as a separate stream (YouTube adaptive formats).
    HttpStreamWithVideo { video_url: String, audio_url: String },
}

impl PlayTarget {
    pub fn is_http(&self) -> bool {
        matches!(
            self,
            Self::HttpStream { .. } | Self::HttpStreamWithVideo { .. }
        )
    }

    /// The URL or path handed to `loadfile`.
    pub fn validate(&self) -> Result<&str, &'static str> {
        match self {
            Self::LocalFile(path) => {
                if !path.is_absolute() {
                    return Err("not a local file");
                }
                path.to_str().ok_or("non-UTF-8 path")
            }
            Self::HttpStream { url } => validate_http_stream_url(url),
            Self::HttpStreamWithVideo {
                video_url,
                audio_url,
            } => {
                validate_http_stream_url(audio_url)?;
                validate_http_stream_url(video_url)
            }
        }
    }

    /// Per-file `loadfile` options: client-matched HTTP headers for `googlevideo.com` URLs,
    /// plus the separate audio stream and start position for a video target (opening there
    /// directly saves a seek, i.e. a second network round trip on both streams, before the
    /// first frame).
    fn loadfile_options(&self, start_seconds: f64) -> Option<String> {
        match self {
            Self::LocalFile(_) => None,
            Self::HttpStream { url } => {
                let mut options = format!(
                    "demuxer-readahead-secs=1800,demuxer-max-bytes=24MiB,demuxer-max-back-bytes=8MiB,demuxer-lavf-probesize=131072,demuxer-lavf-analyzeduration=0.5,cache-pause-wait=0.25,{}",
                    http_header_options(url)
                );
                if start_seconds.is_finite() && start_seconds > 0.0 {
                    options.push_str(&format!(",start={start_seconds:.3}"));
                }
                Some(options)
            }
            Self::HttpStreamWithVideo {
                video_url,
                audio_url,
            } => {
                let mut options = format!(
                    "audio-files-append={},demuxer-readahead-secs=30,demuxer-max-bytes=20MiB,demuxer-max-back-bytes=4MiB,demuxer-lavf-probesize=262144,demuxer-lavf-analyzeduration=1.0,cache-pause-wait=0.35,{}",
                    quote_option_value(audio_url),
                    http_header_options(video_url)
                );
                if start_seconds.is_finite() && start_seconds > 0.0 {
                    options.push_str(&format!(",start={start_seconds:.3}"));
                }
                Some(options)
            }
        }
    }

    /// Whether `loadfile_options` already carries the start position.
    fn starts_in_options(&self) -> bool {
        matches!(self, Self::HttpStream { .. } | Self::HttpStreamWithVideo { .. })
    }
}

/// Sends `loadfile <validated> replace` with per-target options. Shared between
/// `play_target_with_pause` and the fallback path when an explicit `playlist-next` promotion
/// fails.
pub(super) fn send_loadfile_replace(
    lib: &LibMpvClient,
    request_id: u64,
    validated: &str,
    target: &PlayTarget,
    start_seconds: f64,
) {
    match target.loadfile_options(start_seconds) {
        Some(options) if lib.loadfile_takes_index() => {
            lib.command(request_id, &["loadfile", validated, "replace", "-1", &options]);
        }
        Some(options) => {
            lib.command(request_id, &["loadfile", validated, "replace", &options]);
        }
        None => {
            lib.command(request_id, &["loadfile", validated, "replace"]);
        }
    }
}

/// mpv's `%len%value` quoting for a value inside a `key=value,...` option list, so commas and
/// colons in URLs (e.g. `mn=sn-a,sn-b`) are not taken as separators.
fn quote_option_value(value: &str) -> String {
    format!("%{}%{value}", value.len())
}

/// Extracts the `c=` Innertube client query parameter from a `googlevideo.com` URL.
fn googlevideo_client_param(url: &str) -> Option<&str> {
    let (_, query_and_frag) = url.split_once('?')?;
    let query = query_and_frag
        .split_once('#')
        .map_or(query_and_frag, |(q, _)| q);
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix("c=")
            && !value.is_empty()
        {
            return Some(value);
        }
    }
    None
}

/// Builds per-file mpv HTTP header options matching the Innertube client that signed `url`.
/// `googlevideo.com` checks `User-Agent` (and `Origin`/`Referer` for `WEB_REMIX`/`WEB`)
/// against the `c=` parameter embedded in the playback URL.
fn http_header_options(url: &str) -> String {
    match googlevideo_client_param(url) {
        Some(client)
            if client.eq_ignore_ascii_case("WEB_REMIX") || client.eq_ignore_ascii_case("WEB") =>
        {
            format!(
                "user-agent={},referrer={},http-header-fields={}",
                quote_option_value(WEB_REMIX_USER_AGENT),
                quote_option_value(YTM_MUSIC_REFERER),
                quote_option_value(YTM_MUSIC_ORIGIN_HEADER),
            )
        }
        Some(client) if client.eq_ignore_ascii_case("VISIONOS") => {
            format!("user-agent={}", quote_option_value(VISIONOS_USER_AGENT))
        }
        _ => format!("user-agent={}", quote_option_value(FIXED_YTM_USER_AGENT)),
    }
}

fn validate_http_stream_url(url: &str) -> Result<&str, &'static str> {
    if url.len() > MAX_HTTP_STREAM_URL_LEN {
        return Err("stream URL too long");
    }
    if !url.starts_with("https://") {
        return Err("stream URL must use HTTPS");
    }
    if !url.bytes().all(|b| matches!(b, 0x21..=0x7e)) {
        return Err("stream URL contains invalid characters");
    }
    let after_scheme = &url["https://".len()..];
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() || authority.contains(['@', '\\', '%']) {
        return Err("invalid stream URL authority");
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if host.is_empty() {
        return Err("empty stream URL host");
    }
    if let Some(p) = port
        && (p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("invalid stream URL port");
    }
    let host_lc = host.to_ascii_lowercase();
    if host_lc != "googlevideo.com" && !host_lc.ends_with(".googlevideo.com") {
        return Err("stream host not allowed");
    }
    Ok(url)
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TimePos(f64),
    Duration(f64),
    Pause(bool),
    FileLoaded,
    Buffering(bool),
    EndOfFile,
    PlaybackFailed { path: String, reason: String },
    Exited,
    AdvancedToNext(String),
    AudioPathChanged(AudioPath),
}

#[derive(Debug, Clone)]
pub(super) struct PrefetchedNext {
    pub entry_id: i64,
    pub runtime_key: String,
    pub target: PlayTarget,
}

#[derive(Debug, Clone)]
pub(super) struct PendingPromote {
    pub request_id: u64,
    pub runtime_key: String,
    pub target: PlayTarget,
    pub paused: bool,
}

pub(super) struct SharedState {
    pub next_request_id: AtomicU64,
    pub load_request_id: AtomicU64,
    pub current_entry_id: AtomicI64,
    /// Playing = a file is loaded and mpv is not paused. Drives the time-pos poll.
    pub playing: AtomicBool,
    /// Wakes the `time-pos` poll loop on play/pause transitions so paused/spare engines park.
    pub playing_tx: watch::Sender<bool>,
    /// mpv's last reported `pause`.
    pub paused: AtomicBool,
    /// A file is loaded (`FileLoaded` seen, no `EndFile`/stop since). An idle mpv reports
    /// `pause=no` too; that is not playback.
    pub file_loaded: AtomicBool,
    pub current_is_http: AtomicBool,
    pub current_path: Mutex<Option<String>>,
    pub pending_seek: Mutex<Option<f64>>,
    pub append_requests: Mutex<HashMap<u64, String>>,
    pub append_is_http: Mutex<HashMap<u64, bool>>,
    pub append_targets: Mutex<HashMap<u64, PlayTarget>>,
    pub queued: Mutex<HashMap<i64, String>>,
    pub queued_is_http: Mutex<HashMap<i64, bool>>,
    /// The latest confirmed appended playlist entry that mpv's `prefetch-playlist` can buffer.
    /// When an explicit `load` requests this exact `(runtime_key, target)` from `start == 0`,
    /// `MpvEngine` promotes it via `playlist-next` instead of `loadfile replace` so prefetched
    /// bytes stay hot.
    pub prefetched_next: Mutex<Option<PrefetchedNext>>,
    /// In-flight explicit `playlist-next` promotion; falls back to `loadfile replace` if mpv
    /// rejects the command.
    pub pending_promote: Mutex<Option<PendingPromote>>,
    pub pending: Mutex<HashMap<u64, oneshot::Sender<MpvValue>>>,
    pub path_in: Mutex<Option<AudioFormatInfo>>,
    pub path_out: Mutex<Option<AudioFormatInfo>>,
    /// mpv's `dwidth` / `dheight` (0 without video).
    pub video_w: AtomicU64,
    pub video_h: AtomicU64,
    /// Where rendered frames go while video is on; receives size changes.
    pub video_slot: Mutex<Option<Arc<VideoFrameSlot>>>,
    /// Bumped to cancel an end-of-file that is waiting to be reported (see `EOF_SETTLE`).
    pub eof_gen: AtomicU64,
}

impl SharedState {
    pub(super) fn new() -> Self {
        let (playing_tx, _playing_rx) = watch::channel(false);
        Self {
            next_request_id: AtomicU64::new(2000),
            load_request_id: AtomicU64::new(0),
            current_entry_id: AtomicI64::new(-1),
            playing: AtomicBool::new(false),
            playing_tx,
            paused: AtomicBool::new(false),
            file_loaded: AtomicBool::new(false),
            current_is_http: AtomicBool::new(false),
            current_path: Mutex::new(None),
            pending_seek: Mutex::new(None),
            append_requests: Mutex::new(HashMap::new()),
            append_is_http: Mutex::new(HashMap::new()),
            append_targets: Mutex::new(HashMap::new()),
            queued: Mutex::new(HashMap::new()),
            queued_is_http: Mutex::new(HashMap::new()),
            prefetched_next: Mutex::new(None),
            pending_promote: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            path_in: Mutex::new(None),
            path_out: Mutex::new(None),
            video_w: AtomicU64::new(0),
            video_h: AtomicU64::new(0),
            video_slot: Mutex::new(None),
            eof_gen: AtomicU64::new(0),
        }
    }

    /// Consumes `prefetched_next` when an explicit `load` asks for the exact same item from
    /// the start, also removing it from `queued` so the resulting `StartFile` is not mistaken
    /// for an automatic gapless advance.
    pub(super) fn take_matching_prefetch(
        &self,
        runtime_key: &str,
        target: &PlayTarget,
        start_seconds: f64,
    ) -> Option<PrefetchedNext> {
        if start_seconds.is_finite() && start_seconds > 0.0 {
            if let Ok(mut p) = self.prefetched_next.lock() {
                *p = None;
            }
            return None;
        }
        let matched = self
            .prefetched_next
            .lock()
            .ok()
            .and_then(|mut p| {
                let is_match = p
                    .as_ref()
                    .is_some_and(|n| n.runtime_key == runtime_key && &n.target == target);
                if is_match { p.take() } else { *p = None; None }
            })?;
        if let Ok(mut q) = self.queued.lock() {
            q.remove(&matched.entry_id);
        }
        if let Ok(mut qi) = self.queued_is_http.lock() {
            qi.remove(&matched.entry_id);
        }
        Some(matched)
    }

    fn video_size(&self) -> (u32, u32) {
        (
            self.video_w.load(Ordering::Acquire) as u32,
            self.video_h.load(Ordering::Acquire) as u32,
        )
    }

    /// Records a `dwidth` / `dheight` change and forwards it to the frame slot.
    pub(super) fn set_video_dim(&self, width: Option<u64>, height: Option<u64>) {
        if let Some(w) = width {
            self.video_w.store(w, Ordering::Release);
        }
        if let Some(h) = height {
            self.video_h.store(h, Ordering::Release);
        }
        let (w, h) = self.video_size();
        if let Ok(vs) = self.video_slot.lock()
            && let Some(slot) = vs.as_ref()
        {
            slot.set_video_size(w, h);
        }
    }

    pub(super) fn set_playing(&self, playing: bool) {
        self.playing_tx.send_if_modified(|cur| {
            // Serialize the AtomicBool update under the watch channel's write lock so
            // `playing` and the watch value can never diverge under concurrent callers.
            self.playing.store(playing, Ordering::Release);
            if *cur != playing {
                *cur = playing;
                true
            } else {
                false
            }
        });
    }

    pub(super) fn reset_playback(&self) {
        self.eof_gen.fetch_add(1, Ordering::AcqRel);
        self.load_request_id.store(0, Ordering::Release);
        self.current_entry_id.store(-1, Ordering::Release);
        self.set_playing(false);
        self.paused.store(false, Ordering::Release);
        self.file_loaded.store(false, Ordering::Release);
        self.current_is_http.store(false, Ordering::Release);
        if let Ok(mut cp) = self.current_path.lock() {
            *cp = None;
        }
        if let Ok(mut ps) = self.pending_seek.lock() {
            *ps = None;
        }
        if let Ok(mut ar) = self.append_requests.lock() {
            ar.clear();
        }
        if let Ok(mut ai) = self.append_is_http.lock() {
            ai.clear();
        }
        if let Ok(mut at) = self.append_targets.lock() {
            at.clear();
        }
        if let Ok(mut q) = self.queued.lock() {
            q.clear();
        }
        if let Ok(mut qi) = self.queued_is_http.lock() {
            qi.clear();
        }
        if let Ok(mut pn) = self.prefetched_next.lock() {
            *pn = None;
        }
        if let Ok(mut pp) = self.pending_promote.lock() {
            *pp = None;
        }
        if let Ok(mut pi) = self.path_in.lock() {
            *pi = None;
        }
        if let Ok(mut po) = self.path_out.lock() {
            *po = None;
        }
    }

    fn reset_all(&self) {
        self.reset_playback();
        if let Ok(mut p) = self.pending.lock() {
            p.clear();
        }
    }
}

pub(super) const TIME_POS_REQUEST_ID: u64 = 1000;

/// With `keep-open`, a file whose audio output fails to open reports `eof-reached` right before its
/// `end-file` error. The end of file waits this long so a failure is not taken for the track ending
/// (which would step the queue on and lose the position).
pub(super) const EOF_SETTLE: Duration = Duration::from_millis(80);

/// mpv's text for a failed audio output (`MPV_ERROR_AO_INIT_FAILED`): the device, not the file.
pub const AO_INIT_FAILED: &str = "audio output initialization failed";

pub struct MpvEngine {
    pub(super) lib: Option<Arc<LibMpvClient>>,
    shared: Arc<SharedState>,
    audio_device: String,
    replay_gain: String,
    pub(super) audio_filters: String,
    pub(super) peq_layout: Vec<PeqFilterKind>,
    pub(super) peq_live_state: Option<(f64, Vec<PeqFilterSpec>)>,
    poll_interval: Duration,
    poll_cfg: Option<watch::Sender<Option<Duration>>>,
    event_tx: mpsc::UnboundedSender<EngineEvent>,
    /// Test-only: the last `mute` write (unit tests run without libmpv).
    #[cfg(test)]
    pub(super) last_mute: Mutex<Option<bool>>,
    /// Test-only: ordered record of calls that matter for shutdown ordering.
    #[cfg(test)]
    pub(super) test_ops: Mutex<Vec<&'static str>>,
    /// Test-only: makes `is_running` true without libmpv, so backend paths that need a running
    /// engine can be exercised.
    #[cfg(test)]
    pub(super) force_running: AtomicBool,
}

impl MpvEngine {
    pub fn new(event_tx: mpsc::UnboundedSender<EngineEvent>) -> Self {
        Self {
            lib: None,
            shared: Arc::new(SharedState::new()),
            audio_device: "auto".to_owned(),
            replay_gain: "no".to_owned(),
            audio_filters: String::new(),
            peq_layout: Vec::new(),
            peq_live_state: None,
            poll_interval: Duration::from_millis(500),
            poll_cfg: None,
            event_tx,
            #[cfg(test)]
            last_mute: Mutex::new(None),
            #[cfg(test)]
            test_ops: Mutex::new(Vec::new()),
            #[cfg(test)]
            force_running: AtomicBool::new(false),
        }
    }

    pub fn is_running(&self) -> bool {
        #[cfg(test)]
        if self.force_running.load(Ordering::Acquire) {
            return true;
        }
        self.lib.as_ref().is_some_and(|l| l.is_alive())
    }

    pub fn ao_for(device: &str) -> &'static str {
        if device == "null" {
            "null"
        } else if cfg!(target_os = "windows")
            || is_wasapi_exclusive(device)
            || device.starts_with("wasapi/")
        {
            "wasapi"
        } else if is_direct_device(device) {
            "alsa"
        } else {
            // Works across PipeWire, PulseAudio, and pure-ALSA Linux setups.
            "pipewire,pulse,alsa"
        }
    }

    pub fn normalize_replay_gain(mode: &str) -> &'static str {
        match mode {
            "track" => "track",
            "album" => "album",
            _ => "no",
        }
    }

    pub fn set_poll_interval(&mut self, interval: Duration) {
        let clamped = interval.max(Duration::from_millis(100));
        self.poll_interval = clamped;
        if let Some(tx) = &self.poll_cfg {
            let _ = tx.send(Some(clamped));
        }
    }

    pub fn start(
        &mut self,
        audio_device: Option<&str>,
        replay_gain: Option<&str>,
    ) -> Result<(), LibMpvError> {
        if self.is_running() {
            return Ok(());
        }
        self.stop_internal();

        self.audio_device = audio_device
            .filter(|s| !s.is_empty())
            .unwrap_or("auto")
            .to_owned();
        self.replay_gain = Self::normalize_replay_gain(replay_gain.unwrap_or("no")).to_owned();

        let ao = Self::ao_for(&self.audio_device);
        let (mpv_device, exclusive) = mpv_device_and_exclusive(&self.audio_device);
        let exclusive_opt = if exclusive { "yes" } else { "no" };
        let hwdec = if cfg!(target_os = "windows") {
            "d3d11va-copy,auto-copy-safe"
        } else {
            // VA-API first: on hybrid laptops `auto-copy-safe` skips it and wakes the
            // discrete GPU for nvdec-copy (slower to start, and costs power).
            "vaapi-copy,auto-copy-safe"
        };
        // AZUROSE_MPV_LOG=<file>: mpv's own verbose log, for output problems.
        let log_file = std::env::var("AZUROSE_MPV_LOG")
            .ok()
            .filter(|s| !s.is_empty());
        let mut options: Vec<(&str, &str)> = vec![
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("osc", "no"),
            ("load-stats-overlay", "no"),
            ("load-auto-profiles", "no"),
            // `load-scripts=no` does not cover mpv's built-in Lua scripts; each runs its own
            // LuaJIT state and thread. Older libmpv builds lack some of these options, which
            // is fine: a failed option only logs a warning.
            ("load-console", "no"),
            // Older name of `load-console` (a deprecated alias in current mpv).
            ("load-osd-console", "no"),
            ("load-select", "no"),
            ("load-positioning", "no"),
            ("load-commands", "no"),
            ("load-context-menu", "no"),
            ("idle", "yes"),
            ("ao", ao),
            ("audio-exclusive", exclusive_opt),
            ("audio-device", &mpv_device),
            ("audio-client-name", "Azurose"),
            ("input-media-keys", "no"),
            ("media-controls", "no"),
            ("video", "no"),
            ("vid", "no"),
            // Video, when turned on, is drawn by the app through the render API; no window
            // of mpv's own. Hardware decoding copies frames back for the software renderer.
            ("vo", "libmpv"),
            ("hwdec", hwdec),
            ("audio-display", "no"),
            ("force-window", "no"),
            ("keep-open", "yes"),
            ("gapless-audio", "weak"),
            ("prefetch-playlist", "yes"),
            ("cache", "auto"),
            // Keep global demuxer defaults modest (local files, video and spare engines);
            // `loadfile_options` raises readahead to 1800 s for audio-only `HttpStream` and
            // caps `HttpStreamWithVideo` at 30 s / 20 MiB to avoid 100+ MiB video peaks.
            ("demuxer-readahead-secs", "60"),
            ("demuxer-max-bytes", "24MiB"),
            ("demuxer-max-back-bytes", "8MiB"),
            ("network-timeout", "15"),
            // googlevideo throttles open-ended requests to about real time; bounded 10 MiB
            // range requests download at full speed (fast start, seeks and video switches).
            // `curl-max-request-size` is the curl stream of mpv >= 0.42 and `request_size`
            // FFmpeg's HTTP protocol; builds without either just log the unknown option.
            ("curl-max-request-size", "10MiB"),
            (
                "stream-lavf-o",
                "reconnect=1,reconnect_streamed=1,reconnect_delay_max=5,multiple_requests=1,request_size=10485760",
            ),
            ("user-agent", FIXED_YTM_USER_AGENT),
            ("replaygain", &self.replay_gain),
            ("af", &self.audio_filters),
            ("terminal", "no"),
            ("msg-level", "all=no"),
        ];
        if let Some(path) = log_file.as_deref() {
            options.push(("log-file", path));
            options.push(("msg-level", "all=v"));
        }

        let (raw_tx, mut raw_rx) = mpsc::unbounded_channel();
        let client = Arc::new(LibMpvClient::start(&options, raw_tx)?);
        client.observe(2, "pause");
        client.observe(3, "eof-reached");
        client.observe(4, "duration");
        client.observe(5, "audio-params");
        client.observe(6, "audio-out-params");
        client.observe(7, "paused-for-cache");
        client.observe(8, "dwidth");
        client.observe(9, "dheight");

        self.lib = Some(Arc::clone(&client));

        // Event dispatcher task holds a Weak reference to break the Arc<LibMpvClient> cycle.
        let shared = Arc::clone(&self.shared);
        let out_tx = self.event_tx.clone();
        let lib_for_seek = Arc::downgrade(&client);
        tokio::spawn(async move {
            while let Some(msg) = raw_rx.recv().await {
                handle_raw_message(msg, &shared, &out_tx, &lib_for_seek);
            }
        });

        let (poll_tx, mut poll_rx) = watch::channel(Some(self.poll_interval));
        self.poll_cfg = Some(poll_tx);
        let mut playing_rx = self.shared.playing_tx.subscribe();
        let shared_poll = Arc::clone(&self.shared);
        let lib_poll = Arc::clone(&client);
        tokio::spawn(async move {
            loop {
                let Some(wait) = *poll_rx.borrow_and_update() else {
                    break;
                };
                if !*playing_rx.borrow_and_update() {
                    tokio::select! {
                        res = playing_rx.changed() => {
                            if res.is_err() {
                                break;
                            }
                        }
                        res = poll_rx.changed() => {
                            if res.is_err() {
                                break;
                            }
                        }
                    }
                    continue;
                }
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {
                        if shared_poll.playing.load(Ordering::Acquire) {
                            lib_poll.get_property(TIME_POS_REQUEST_ID, "time-pos");
                        }
                    }
                    res = playing_rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                    }
                    res = poll_rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                    }
                }
            }
        });

        Ok(())
    }

    pub fn current_is_http(&self) -> bool {
        self.shared.current_is_http.load(Ordering::Acquire)
    }

    pub fn play(&self, file_path: &str, start_seconds: f64) {
        let target = PlayTarget::LocalFile(PathBuf::from(file_path));
        self.play_target(file_path, &target, start_seconds);
    }

    pub fn play_target(&self, runtime_key: &str, target: &PlayTarget, start_seconds: f64) {
        self.play_target_with_pause(runtime_key, target, start_seconds, false);
    }

    /// [`play_target`](Self::play_target) that leaves the new file paused when `paused`.
    pub fn play_target_with_pause(
        &self,
        runtime_key: &str,
        target: &PlayTarget,
        start_seconds: f64,
        paused: bool,
    ) {
        // An end of file still settling belongs to the file being replaced.
        self.shared.eof_gen.fetch_add(1, Ordering::AcqRel);
        self.shared
            .current_is_http
            .store(target.is_http(), Ordering::Release);
        if let Ok(mut cp) = self.shared.current_path.lock() {
            *cp = Some(runtime_key.to_owned());
        }
        let validated = match target.validate() {
            Ok(v) => v,
            Err(reason) => {
                self.shared.current_entry_id.store(-1, Ordering::Release);
                let _ = self.event_tx.send(EngineEvent::PlaybackFailed {
                    path: runtime_key.to_owned(),
                    reason: reason.to_owned(),
                });
                return;
            }
        };
        let matched_prefetch = self
            .shared
            .take_matching_prefetch(runtime_key, target, start_seconds);
        if let Ok(mut ar) = self.shared.append_requests.lock() {
            ar.clear();
        }
        if let Ok(mut ai) = self.shared.append_is_http.lock() {
            ai.clear();
        }
        if let Ok(mut at) = self.shared.append_targets.lock() {
            at.clear();
        }
        if let Ok(mut q) = self.shared.queued.lock() {
            q.clear();
        }
        if let Ok(mut qi) = self.shared.queued_is_http.lock() {
            qi.clear();
        }
        if let Ok(mut pp) = self.shared.pending_promote.lock() {
            *pp = None;
        }
        if let Some(prefetched) = matched_prefetch
            && let Some(lib) = &self.lib
        {
            // Fast path: the exact target is already appended as mpv's next playlist entry
            // and may already be prefetched in mpv's demuxer cache. Advance to it instead of
            // issuing `loadfile replace` (which would throw away the prefetched stream).
            if let Ok(mut ps) = self.shared.pending_seek.lock() {
                *ps = None;
            }
            self.shared.load_request_id.store(0, Ordering::Release);
            self.shared
                .current_entry_id
                .store(prefetched.entry_id, Ordering::Release);
            let promote_id = self.shared.next_request_id.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut pp) = self.shared.pending_promote.lock() {
                *pp = Some(PendingPromote {
                    request_id: promote_id,
                    runtime_key: runtime_key.to_owned(),
                    target: target.clone(),
                    paused,
                });
            }
            lib.command(promote_id, &["playlist-next", "force"]);
            lib.set_property("pause", if paused { "yes" } else { "no" });
            return;
        }
        self.shared.current_entry_id.store(-1, Ordering::Release);
        if let Ok(mut ps) = self.shared.pending_seek.lock() {
            *ps = (!target.starts_in_options()
                && start_seconds.is_finite()
                && start_seconds > 0.0)
                .then_some(start_seconds);
        }
        let id = self.shared.next_request_id.fetch_add(1, Ordering::Relaxed);
        self.shared.load_request_id.store(id, Ordering::Release);
        if let Some(lib) = &self.lib {
            send_loadfile_replace(lib, id, validated, target, start_seconds);
            lib.set_property("pause", if paused { "yes" } else { "no" });
        }
    }

    /// Whether this libmpv can draw video for the app (render API present).
    pub fn supports_video(&self) -> bool {
        self.lib.as_ref().is_some_and(|l| l.supports_video())
    }

    /// Turns video output on: frames of the current (and later) files are rendered into the
    /// returned slot at most `max_height` tall. Audio is unaffected.
    pub fn enable_video(&self, max_height: u32) -> Result<Arc<VideoFrameSlot>, LibMpvError> {
        let Some(lib) = &self.lib else {
            return Err(LibMpvError::Mpv("mpv is not running".to_owned()));
        };
        let slot = Arc::new(VideoFrameSlot::new(max_height));
        let (w, h) = self.shared.video_size();
        if w > 0 && h > 0 {
            slot.set_video_size(w, h);
        }
        if let Ok(mut vs) = self.shared.video_slot.lock() {
            *vs = Some(Arc::clone(&slot));
        }
        if let Err(e) = lib.enable_sw_video(Arc::clone(&slot)) {
            if let Ok(mut vs) = self.shared.video_slot.lock() {
                *vs = None;
            }
            return Err(e);
        }
        lib.set_property("vid", "auto");
        Ok(slot)
    }

    /// Turns video output off (`vid=no`, render context freed) without touching playback.
    /// The context is freed on a helper thread; shutdown waits for it.
    pub fn disable_video(&self) {
        let slot = self.shared.video_slot.lock().ok().and_then(|mut vs| vs.take());
        let Some(lib) = &self.lib else {
            return;
        };
        lib.set_property("vid", "no");
        let Some(slot) = slot else {
            return;
        };
        // Only this slot's renderer: a video turned on again meanwhile keeps running.
        let lib = Arc::clone(lib);
        let spawned = std::thread::Builder::new()
            .name("libmpv-video-off".to_owned())
            .spawn({
                let lib = Arc::clone(&lib);
                let slot = Arc::clone(&slot);
                move || lib.disable_sw_video_for(&slot)
            });
        if spawned.is_err() {
            lib.disable_sw_video_for(&slot);
        }
    }

    /// Caps the render size of the running video (`max_height` in pixels).
    pub fn set_video_max_height(&self, max_height: u32) {
        if let Some(slot) = self.shared.video_slot.lock().ok().and_then(|vs| vs.clone()) {
            slot.set_max_height(max_height);
        }
    }


    pub fn set_next_target(&self, next: Option<(&str, &PlayTarget)>) {
        // Keep mpv's already-prefetched next-track demuxer buffer intact when unrelated queue
        // updates (e.g. autoplay radio appends down-queue) re-announce the exact same next item.
        if let Some((runtime_key, target)) = next
            && let Ok(pn) = self.shared.prefetched_next.lock()
            && let Some(existing) = pn.as_ref()
            && existing.runtime_key == runtime_key
            && existing.target == *target
        {
            return;
        }
        if let Ok(mut ar) = self.shared.append_requests.lock() {
            ar.clear();
        }
        if let Ok(mut ai) = self.shared.append_is_http.lock() {
            ai.clear();
        }
        if let Ok(mut at) = self.shared.append_targets.lock() {
            at.clear();
        }
        if let Ok(mut pn) = self.shared.prefetched_next.lock() {
            *pn = None;
        }
        if let Some(lib) = &self.lib {
            lib.command(0, &["playlist-clear"]);
            let Some((runtime_key, target)) = next else {
                return;
            };
            let Ok(validated) = target.validate() else {
                return;
            };
            if let Ok(mut q) = self.shared.queued.lock()
                && q.len() > 64
            {
                q.clear();
                if let Ok(mut qi) = self.shared.queued_is_http.lock() {
                    qi.clear();
                }
            }
            let id = self.shared.next_request_id.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut ar) = self.shared.append_requests.lock() {
                ar.insert(id, runtime_key.to_owned());
            }
            if let Ok(mut ai) = self.shared.append_is_http.lock() {
                ai.insert(id, target.is_http());
            }
            if let Ok(mut at) = self.shared.append_targets.lock() {
                at.insert(id, target.clone());
            }
            match target.loadfile_options(0.0) {
                Some(options) if lib.loadfile_takes_index() => {
                    lib.command(id, &["loadfile", validated, "append", "-1", &options]);
                }
                Some(options) => {
                    lib.command(id, &["loadfile", validated, "append", &options]);
                }
                None => {
                    lib.command(id, &["loadfile", validated, "append"]);
                }
            }
        }
    }

    pub fn set_replay_gain(&mut self, mode: &str) {
        self.replay_gain = Self::normalize_replay_gain(mode).to_owned();
        if let Some(lib) = &self.lib {
            lib.set_property("replaygain", &self.replay_gain);
        }
    }

    pub fn set_paused(&self, paused: bool) {
        if let Some(lib) = &self.lib {
            lib.set_property("pause", if paused { "yes" } else { "no" });
        }
    }

    pub fn toggle_pause(&self) {
        if let Some(lib) = &self.lib {
            lib.command(0, &["cycle", "pause"]);
        }
    }

    pub fn seek(&self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        if let Some(lib) = &self.lib {
            let s = seconds.max(0.0).to_string();
            lib.command(0, &["seek", &s, "absolute"]);
            lib.get_property(TIME_POS_REQUEST_ID, "time-pos");
        }
    }

    pub fn set_volume(&self, volume01: f64) {
        if !volume01.is_finite() {
            return;
        }
        if let Some(lib) = &self.lib {
            let v = (volume01.clamp(0.0, 1.0) * 100.0).to_string();
            lib.set_property("volume", &v);
        }
    }

    pub fn set_mute(&self, muted: bool) {
        #[cfg(test)]
        if let Ok(mut last) = self.last_mute.lock() {
            *last = Some(muted);
        }
        if let Some(lib) = &self.lib {
            lib.set_property("mute", if muted { "yes" } else { "no" });
        }
    }

    /// The last mute written (unit tests only; without libmpv nothing else records it).
    #[cfg(test)]
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(super) fn recorded_mute(&self) -> Option<bool> {
        *self.last_mute.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Ordered test-only record of shutdown-relevant calls.
    #[cfg(test)]
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(super) fn recorded_ops(&self) -> Vec<&'static str> {
        self.test_ops
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn stop_playback(&self) {
        self.shared.reset_playback();
        if let Some(lib) = &self.lib {
            lib.command(0, &["stop"]);
        }
    }

    pub fn set_audio_filters(&mut self, filters: &str) {
        if self.audio_filters == filters {
            return;
        }
        self.audio_filters = filters.to_owned();
        self.peq_layout.clear();
        self.peq_live_state = None;
        if let Some(lib) = &self.lib {
            lib.set_property("af", filters);
        }
    }

    pub fn set_audio_device(&mut self, name: &str) {
        #[cfg(test)]
        if name == "null"
            && let Ok(mut ops) = self.test_ops.lock()
        {
            ops.push("device:null");
        }
        if self.audio_device == name {
            return;
        }
        self.audio_device = name.to_owned();
        if let Ok(mut out) = self.shared.path_out.lock() {
            *out = None;
        }
        if let Some(lib) = &self.lib {
            let (mpv_device, exclusive) = mpv_device_and_exclusive(name);
            lib.set_property("ao", Self::ao_for(name));
            lib.set_property("audio-exclusive", if exclusive { "yes" } else { "no" });
            lib.set_property("audio-device", &mpv_device);
            lib.command(0, &["ao-reload"]);
        }
    }

    pub fn reload_audio(&self) {
        if let Ok(mut out) = self.shared.path_out.lock() {
            *out = None;
        }
        if let Some(lib) = &self.lib {
            lib.command(0, &["ao-reload"]);
        }
    }

    async fn get_property_async(&self, name: &str) -> Option<MpvValue> {
        let lib = self.lib.as_ref()?;
        let id = self.shared.next_request_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        if let Ok(mut p) = self.shared.pending.lock() {
            p.insert(id, tx);
        }
        if !lib.get_property(id, name) {
            if let Ok(mut p) = self.shared.pending.lock() {
                p.remove(&id);
            }
            return None;
        }
        match tokio::time::timeout(Duration::from_secs(2), rx).await {
            Ok(Ok(val)) => Some(val),
            _ => {
                if let Ok(mut p) = self.shared.pending.lock() {
                    p.remove(&id);
                }
                None
            }
        }
    }

    /// Output devices reported by mpv for PipeWire / PulseAudio (`"auto"` included).
    pub async fn get_audio_devices(&self) -> Vec<AudioDevice> {
        let mut list = Vec::new();
        let Some(MpvValue::Array(arr)) = self.get_property_async("audio-device-list").await else {
            return list;
        };
        for item in arr {
            let Some(map) = item.as_map() else {
                continue;
            };
            let Some(name) = map.get("name").and_then(MpvValue::as_str) else {
                continue;
            };
            #[cfg(target_os = "windows")]
            let accepted = name == "auto" || name.starts_with("wasapi/");
            #[cfg(not(target_os = "windows"))]
            let accepted =
                name == "auto" || name.starts_with("pipewire/") || name.starts_with("pulse/");
            if !accepted {
                continue;
            }
            let desc = map
                .get("description")
                .and_then(MpvValue::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            list.push(AudioDevice {
                name: name.to_owned(),
                description: desc.to_owned(),
            });
        }
        list
    }

    /// Confirms that nothing inside mpv alters samples (`af`, `volume == 100`, `replaygain == no`, `speed == 1`).
    pub async fn get_sample_alteration(&self) -> Option<String> {
        let (af_val, vol_val, rg_val, speed_val) = tokio::join!(
            self.get_property_async("af"),
            self.get_property_async("volume"),
            self.get_property_async("replaygain"),
            self.get_property_async("speed"),
        );

        let Some(MpvValue::Array(af)) = af_val else {
            return Some("mpv did not confirm its settings".to_owned());
        };
        if !af.is_empty() {
            return Some("an audio filter is on".to_owned());
        }
        let Some(vol) = vol_val.and_then(|v| v.as_f64()) else {
            return Some("mpv did not confirm its settings".to_owned());
        };
        if (vol - 100.0).abs() > 0.01 {
            return Some("software volume is on".to_owned());
        }
        match rg_val {
            Some(MpvValue::Bool(false)) => {}
            Some(MpvValue::String(s)) if s == "no" => {}
            Some(MpvValue::String(_)) => return Some("ReplayGain is on".to_owned()),
            _ => return Some("mpv did not confirm its settings".to_owned()),
        }
        let Some(speed) = speed_val.and_then(|v| v.as_f64()) else {
            return Some("mpv did not confirm its settings".to_owned());
        };
        if (speed - 1.0).abs() > 0.0001 {
            return Some("playback speed is changed".to_owned());
        }
        None
    }

    fn stop_poll_and_reset(&mut self) -> Option<Arc<LibMpvClient>> {
        if let Some(tx) = self.poll_cfg.take() {
            let _ = tx.send(None);
        }
        self.shared.reset_all();
        self.lib.take()
    }

    fn stop_internal(&mut self) {
        if let Some(lib) = self.stop_poll_and_reset() {
            lib.shutdown();
        }
    }

    pub fn shutdown(&mut self) {
        self.stop_internal();
    }

    pub async fn shutdown_async(&mut self) {
        #[cfg(test)]
        if let Ok(mut ops) = self.test_ops.lock() {
            ops.push("shutdown");
        }
        if let Some(lib) = self.stop_poll_and_reset() {
            let _ = tokio::task::spawn_blocking(move || lib.shutdown()).await;
        }
    }
}

impl Drop for MpvEngine {
    fn drop(&mut self) {
        self.stop_internal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a real video file through the software render API.
    /// `AZUROSE_TEST_VIDEO=/abs/clip.mp4 cargo test -p azurose-audio-mpv -- --ignored renders_video`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs libmpv and a video file"]
    async fn renders_video_frames_into_the_slot_and_stops_cleanly() {
        let Some(path) = std::env::var_os("AZUROSE_TEST_VIDEO") else {
            return;
        };
        let path = path.to_string_lossy().into_owned();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut engine = MpvEngine::new(tx);
        engine.start(Some("null"), None).expect("mpv starts");
        assert!(engine.supports_video());
        // A file with two lines (video URL, audio URL) plays as a separate-audio stream.
        let urls = std::fs::read_to_string(&path).ok().filter(|s| s.starts_with("https://"));
        let expect = match urls.as_deref().and_then(|s| s.split_once('\n')) {
            Some((video, audio)) => {
                let target = PlayTarget::HttpStreamWithVideo {
                    video_url: video.trim().to_owned(),
                    audio_url: audio.trim().to_owned(),
                };
                engine.play_target("ytm:test", &target, 30.0);
                None
            }
            None => {
                engine.play(&path, 0.0);
                Some((852, 480))
            }
        };
        let slot = engine.enable_video(480).expect("video on");
        let started = std::time::Instant::now();
        while slot.generation() < 10 && started.elapsed() < Duration::from_secs(15) {
            tokio::time::sleep(Duration::from_millis(50)).await;
            while rx.try_recv().is_ok() {}
        }
        assert!(slot.generation() >= 10, "frames: {}", slot.generation());
        slot.with_frame(|f, _| {
            if let Some(size) = expect {
                assert_eq!((f.width(), f.height()), size);
            }
            assert!(f.height() <= 480 && f.width() > 0);
            assert!(f.bytes().iter().any(|b| *b != 0));
        });
        engine.disable_video();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!slot.is_active());
        // Turning it back on mid-file works, and shutdown frees the context first.
        let again = engine.enable_video(720).expect("video on again");
        let started = std::time::Instant::now();
        while again.generation() < 3 && started.elapsed() < Duration::from_secs(15) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(again.generation() >= 3);
        eprintln!("video back after {:?}", started.elapsed());
        engine.shutdown_async().await;
        assert!(!again.is_active());
    }

    #[test]
    fn video_target_validates_both_urls_and_quotes_the_audio_url() {
        let audio = "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251&c=VISIONOS&mn=sn-a,sn-b&ms=au,rdu";
        let video = "https://rr1---sn-a.googlevideo.com/videoplayback?itag=137&c=VISIONOS&mn=sn-a,sn-b";
        let target = PlayTarget::HttpStreamWithVideo {
            video_url: video.to_owned(),
            audio_url: audio.to_owned(),
        };
        assert!(target.is_http());
        assert_eq!(target.validate(), Ok(video));
        let expected_ua = format!("user-agent=%{}%{VISIONOS_USER_AGENT}", VISIONOS_USER_AGENT.len());
        let expected_cache =
            "demuxer-readahead-secs=30,demuxer-max-bytes=20MiB,demuxer-max-back-bytes=4MiB,demuxer-lavf-probesize=262144,demuxer-lavf-analyzeduration=1.0,cache-pause-wait=0.35";
        assert_eq!(
            target.loadfile_options(0.0).as_deref(),
            Some(
                format!(
                    "audio-files-append=%{}%{audio},{expected_cache},{expected_ua}",
                    audio.len()
                )
                .as_str()
            )
        );
        assert_eq!(
            target.loadfile_options(12.5).as_deref(),
            Some(
                format!(
                    "audio-files-append=%{}%{audio},{expected_cache},{expected_ua},start=12.500",
                    audio.len()
                )
                .as_str()
            )
        );
        let bad_audio = PlayTarget::HttpStreamWithVideo {
            video_url: video.to_owned(),
            audio_url: "https://evil.example.com/a".to_owned(),
        };
        assert!(bad_audio.validate().is_err());
        assert_eq!(
            PlayTarget::LocalFile(PathBuf::from("/music/song.flac")).loadfile_options(12.5),
            None
        );
    }

    #[test]
    fn http_stream_options_match_googlevideo_client_headers() {
        let remix = PlayTarget::HttpStream {
            url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251&c=WEB_REMIX".to_owned(),
        };
        let opts = remix.loadfile_options(0.0).expect("WEB_REMIX headers");
        assert!(opts.contains("demuxer-readahead-secs=1800"));
        assert!(opts.contains(WEB_REMIX_USER_AGENT));
        assert!(opts.contains("referrer="));
        assert!(opts.contains(YTM_MUSIC_REFERER));
        assert!(opts.contains("http-header-fields="));
        assert!(opts.contains(YTM_MUSIC_ORIGIN_HEADER));

        let visionos = PlayTarget::HttpStream {
            url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251&c=VISIONOS".to_owned(),
        };
        let opts = visionos.loadfile_options(0.0).expect("VISIONOS headers");
        assert!(opts.contains(VISIONOS_USER_AGENT));
        assert!(!opts.contains("referrer="));

        let generic = PlayTarget::HttpStream {
            url: "https://rr1---sn-a.googlevideo.com/videoplayback?itag=251".to_owned(),
        };
        let opts = generic.loadfile_options(0.0).expect("fallback headers");
        assert!(opts.contains(FIXED_YTM_USER_AGENT));
        assert!(!opts.contains("referrer="));
    }

    #[test]
    fn equalizer_builds_expected_lavfi_chain() {
        let bands = [
            PeqFilterSpec {
                enabled: true,
                kind: PeqFilterKind::Pk,
                freq: 32.0,
                gain: 6.0,
                q: 1.41,
            },
            PeqFilterSpec {
                enabled: false,
                kind: PeqFilterKind::Pk,
                freq: 250.0,
                gain: -4.0,
                q: 1.0,
            },
            PeqFilterSpec {
                enabled: true,
                kind: PeqFilterKind::Lsq,
                freq: 105.0,
                gain: 3.5,
                q: 0.71,
            },
            PeqFilterSpec {
                enabled: true,
                kind: PeqFilterKind::Hsq,
                freq: 10000.0,
                gain: -2.0,
                q: 0.71,
            },
            PeqFilterSpec {
                enabled: true,
                kind: PeqFilterKind::Lp,
                freq: 18000.0,
                gain: 0.0,
                q: 0.71,
            },
        ];
        assert_eq!(
            EqualizerConfig::build_peq_filters(false, false, -6.0, &bands, Some(48_000)),
            ""
        );
        assert_eq!(
            EqualizerConfig::build_peq_filters(true, true, -6.0, &bands, Some(48_000)),
            ""
        );
        let chain = EqualizerConfig::build_peq_filters(true, false, -6.0, &bands, Some(48_000));
        assert!(chain.starts_with(
            "@peqpre:lavfi=[volume=-6dB],@peq0:lavfi=[equalizer=f=32:t=q:w=1.41:g=6]"
        ));
        assert!(chain.contains("@peq1:lavfi=[lowshelf=f=105:t=q:w=0.71:g=3.5]"));
        assert!(chain.contains("@peq2:lavfi=[highshelf=f=10000:t=q:w=0.71:g=-2]"));
        assert!(chain.contains("@peq3:lavfi=[lowpass=f=18000:t=q:w=0.71:p=2]"));

        // Low-sample-rate files skip filters above Nyquist (0.49 * sr) so FFmpeg never drops `af`.
        let low_sr = EqualizerConfig::build_peq_filters(true, false, -6.0, &bands, Some(16_000));
        assert!(low_sr.contains("@peq0:lavfi=[equalizer=f=32"));
        assert!(low_sr.contains("@peq1:lavfi=[lowshelf=f=105"));
        assert!(!low_sr.contains("10000"));
        assert!(!low_sr.contains("18000"));

        // Zero-gain flat peaking/shelf bands emit an empty chain (zero overhead).
        let flat = [PeqFilterSpec {
            enabled: true,
            kind: PeqFilterKind::Hsq,
            freq: 10000.0,
            gain: 0.0,
            q: 0.71,
        }];
        assert_eq!(
            EqualizerConfig::build_peq_filters(true, false, 0.0, &flat, Some(16_000)),
            ""
        );
    }

    #[test]
    fn ao_selection_matches_device_type() {
        assert_eq!(MpvEngine::ao_for("null"), "null");
        assert_eq!(MpvEngine::ao_for("wasapi/{0.0.0.00000000}.{abc}"), "wasapi");
        assert_eq!(
            MpvEngine::ao_for("wasapi-exclusive/{0.0.0.00000000}.{abc}"),
            "wasapi"
        );
        if cfg!(target_os = "windows") {
            assert_eq!(MpvEngine::ao_for("auto"), "wasapi");
        } else {
            assert_eq!(MpvEngine::ao_for("alsa/hw:CARD=Pro,DEV=0"), "alsa");
            assert_eq!(MpvEngine::ao_for("auto"), "pipewire,pulse,alsa");
            assert_eq!(MpvEngine::ao_for("pipewire/foo"), "pipewire,pulse,alsa");
        }
    }

    #[test]
    fn play_target_validates_local_and_googlevideo_https_urls() {
        let local = if cfg!(windows) {
            r"C:\music\song.flac"
        } else {
            "/music/song.flac"
        };
        assert_eq!(
            PlayTarget::LocalFile(PathBuf::from(local)).validate(),
            Ok(local)
        );
        assert!(PlayTarget::LocalFile(PathBuf::from("relative/song.flac"))
            .validate()
            .is_err());

        let ok = "https://rr3---sn-4g5ednsz.googlevideo.com/videoplayback?itag=251&expire=1700000000";
        assert_eq!(
            PlayTarget::HttpStream { url: ok.to_owned() }.validate(),
            Ok(ok)
        );
        assert!(
            PlayTarget::HttpStream {
                url: "https://googlevideo.com/videoplayback".to_owned()
            }
            .validate()
            .is_ok()
        );

        for bad in [
            "http://rr1.googlevideo.com/videoplayback",
            "https://evil.example.com/audio.opus",
            "https://googlevideo.com.evil.com/audio.opus",
            "https://user@rr1.googlevideo.com/audio",
            "https://rr1.googlevideo.com/audio\nfoo",
            "https://rr1.googlevideo.com/audio\rfoo",
            "https://rr1.googlevideo.com/audio\0foo",
            "https://rr1.googlevideo.com/audio with spaces",
            &format!("https://rr1.googlevideo.com/{}", "a".repeat(8200)),
        ] {
            assert!(
                PlayTarget::HttpStream {
                    url: bad.to_owned()
                }
                .validate()
                .is_err(),
                "expected rejection for {bad}"
            );
        }
    }
}
