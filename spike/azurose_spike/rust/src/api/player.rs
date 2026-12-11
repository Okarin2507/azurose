//! P1 spike bridge (WP1.2): the existing desktop crates behind a tiny flutter_rust_bridge API.
//!
//! Throwaway code. It links `azurose-core` (library.json) and `azurose-audio` (libmpv) unmodified;
//! the real bridge is designed in P4. Nothing here blocks the Dart UI thread: the sync calls only
//! read in-memory data, and everything that touches mpv or disk runs on the frb worker pool.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use azurose_audio::{
    EngineEvent, LibMpvClient, MpvEngine, MpvEventMsg, PeqFilterKind, PeqFilterSpec,
};
use azurose_core::{Album, LibraryStore};
use flutter_rust_bridge::frb;
use tokio::sync::mpsc;

use crate::frb_generated::StreamSink;

/// Position ticks reach Dart at this rate; Dart interpolates between them.
const TICK: Duration = Duration::from_millis(250);

pub struct SpikeInfo {
    pub album_count: u32,
    pub track_count: u32,
    pub app_dir: String,
    pub load_ms: f64,
}

pub struct AlbumRow {
    pub index: u32,
    pub name: String,
    pub artist: String,
    pub year: i32,
    pub thumb_path: Option<String>,
    pub track_count: u32,
}

pub enum PlayerEvent {
    Position { secs: f64 },
    Duration { secs: f64 },
    Paused { paused: bool },
    Track {
        album_index: u32,
        track_index: u32,
        title: String,
        artist: String,
        album: String,
        thumb_path: Option<String>,
        format: String,
    },
    Ended,
    Error { message: String },
    /// Tray or MPRIS asked for a window action: "show", "toggle" or "quit".
    Window { action: String },
}

struct Queue {
    album: Option<usize>,
    track: usize,
    peq_on: bool,
}

struct Spike {
    rt: tokio::runtime::Runtime,
    albums: Vec<Album>,
    engine: Mutex<MpvEngine>,
    queue: Mutex<Queue>,
    sink: Mutex<Option<StreamSink<PlayerEvent>>>,
}

static SPIKE: OnceLock<Spike> = OnceLock::new();

pub(crate) fn spike_runtime() -> Option<&'static tokio::runtime::Runtime> {
    SPIKE.get().map(|s| &s.rt)
}

fn spike() -> anyhow::Result<&'static Spike> {
    SPIKE.get().ok_or_else(|| anyhow!("init_spike was not called"))
}

fn emit(ev: PlayerEvent) {
    crate::api::desktop::observe(&ev);
    if let Some(s) = SPIKE.get()
        && let Ok(guard) = s.sink.lock()
        && let Some(sink) = guard.as_ref()
    {
        let _ = sink.add(ev);
    }
}

/// GTK (Flutter's Linux embedder) calls `setlocale(LC_ALL, "")`; libmpv refuses to start (and the
/// process crashes) unless LC_NUMERIC is "C". The iced app never hit this because a pure Rust
/// binary keeps the C locale. The runner sets it right after GTK startup, before any engine or
/// mpv thread exists (`linux/runner/my_application.cc`); here we only check, since calling
/// setlocale while other threads run is a data race. P4 must keep both.
fn check_c_numeric_locale() -> anyhow::Result<()> {
    // SAFETY: a NULL locale argument only queries; the returned C string is copied immediately.
    let current = unsafe {
        let p = libc::setlocale(libc::LC_NUMERIC, std::ptr::null());
        if p.is_null() {
            return Err(anyhow!("setlocale query failed"));
        }
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    };
    if current != "C" && current != "POSIX" {
        return Err(anyhow!(
            "LC_NUMERIC is {current:?}; libmpv needs \"C\" (the runner must set it after GTK init)"
        ));
    }
    Ok(())
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// House rule 5: the spike only ever opens a scratch copy. `LibraryStore::load` can write (it
/// restores `library.json` from its backup), so refuse a missing `AZUROSE_APPDIR` and any path
/// that is, contains or lies inside the real `~/.azurose`.
fn check_app_dir() -> anyhow::Result<()> {
    let dir = std::env::var_os("AZUROSE_APPDIR")
        .filter(|d| !d.is_empty())
        .ok_or_else(|| anyhow!("set AZUROSE_APPDIR to a scratch copy; the spike never opens ~/.azurose"))?;
    let dir = std::fs::canonicalize(&dir)
        .with_context(|| format!("AZUROSE_APPDIR {} does not exist", dir.to_string_lossy()))?;
    if let Some(home) = std::env::var_os("HOME") {
        let real = std::path::Path::new(&home).join(".azurose");
        let real = std::fs::canonicalize(&real).unwrap_or(real);
        if dir.starts_with(&real) || real.starts_with(&dir) {
            return Err(anyhow!(
                "AZUROSE_APPDIR {} overlaps ~/.azurose; use a scratch copy",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// Loads `library.json` from the scratch `AZUROSE_APPDIR` and starts libmpv.
pub fn init_spike() -> anyhow::Result<SpikeInfo> {
    if let Some(s) = SPIKE.get() {
        return Ok(info(s, 0.0));
    }
    check_app_dir()?;
    let started = Instant::now();
    let albums = LibraryStore::load().context("loading library.json")?;
    let load_ms = started.elapsed().as_secs_f64() * 1000.0;

    check_c_numeric_locale()?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("spike-rt")
        .enable_all()
        .build()?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut engine = MpvEngine::new(tx);
    {
        let _enter = rt.enter();
        engine.set_poll_interval(TICK);
        engine.start(None, None).map_err(|e| anyhow!("libmpv: {e}"))?;
    }

    let state = Spike {
        rt,
        albums,
        engine: Mutex::new(engine),
        queue: Mutex::new(Queue {
            album: None,
            track: 0,
            peq_on: false,
        }),
        sink: Mutex::new(None),
    };
    if SPIKE.set(state).is_err() {
        return Err(anyhow!("init_spike raced with itself"));
    }
    let s = spike()?;
    s.rt.spawn(async move {
        while let Some(ev) = rx.recv().await {
            match ev {
                EngineEvent::TimePos(secs) => emit(PlayerEvent::Position { secs }),
                EngineEvent::Duration(secs) => emit(PlayerEvent::Duration { secs }),
                EngineEvent::Pause(paused) => emit(PlayerEvent::Paused { paused }),
                EngineEvent::EndOfFile => {
                    if step(1).is_err() {
                        emit(PlayerEvent::Ended);
                    }
                }
                EngineEvent::PlaybackFailed { reason, .. } => {
                    emit(PlayerEvent::Error { message: reason })
                }
                _ => {}
            }
        }
    });
    Ok(info(s, load_ms))
}

fn info(s: &Spike, load_ms: f64) -> SpikeInfo {
    SpikeInfo {
        album_count: s.albums.len() as u32,
        track_count: s.albums.iter().map(|a| a.tracks.len() as u32).sum(),
        app_dir: azurose_core::CoverPaths::app_dir().display().to_string(),
        load_ms,
    }
}

pub(crate) fn emit_window(action: &str) {
    emit(PlayerEvent::Window {
        action: action.to_owned(),
    });
}

pub fn player_events(sink: StreamSink<PlayerEvent>) -> anyhow::Result<()> {
    let s = spike()?;
    *s.sink.lock().map_err(|_| anyhow!("poisoned"))? = Some(sink);
    Ok(())
}

#[frb(sync)]
pub fn album_count() -> u32 {
    SPIKE.get().map_or(0, |s| s.albums.len() as u32)
}

/// One page of the album grid. Cheap: reads the in-memory list, returns cover *paths* only.
#[frb(sync)]
pub fn albums_page(offset: u32, limit: u32) -> Vec<AlbumRow> {
    let Some(s) = SPIKE.get() else {
        return Vec::new();
    };
    s.albums
        .iter()
        .enumerate()
        .skip(offset as usize)
        .take(limit as usize)
        .map(|(i, a)| AlbumRow {
            index: i as u32,
            name: a.name.clone(),
            artist: a.artist.clone(),
            year: a.year,
            thumb_path: a
                .cover_thumb_path
                .as_ref()
                .map(|p| p.display().to_string()),
            track_count: a.tracks.len() as u32,
        })
        .collect()
}

pub fn play_album(album_index: u32, track_index: u32) -> anyhow::Result<()> {
    start_track(album_index as usize, track_index as usize)
}

fn start_track(album: usize, track: usize) -> anyhow::Result<()> {
    let s = spike()?;
    let a = s.albums.get(album).ok_or_else(|| anyhow!("no album {album}"))?;
    let t = a.tracks.get(track).ok_or_else(|| anyhow!("no track {track}"))?;
    let peq_on = {
        let mut q = s.queue.lock().map_err(|_| anyhow!("poisoned"))?;
        q.album = Some(album);
        q.track = track;
        q.peq_on
    };
    {
        let mut engine = s.engine.lock().map_err(|_| anyhow!("poisoned"))?;
        apply_peq(&mut engine, peq_on, t.sample_rate);
        engine.set_paused(false);
        engine.play(&t.file_path, 0.0);
    }
    emit(PlayerEvent::Track {
        album_index: album as u32,
        track_index: track as u32,
        title: t.title.clone(),
        artist: t.artist.clone(),
        album: a.name.clone(),
        thumb_path: a.cover_thumb_path.as_ref().map(|p| p.display().to_string()),
        format: format!(
            "{} · {}/{}",
            t.codec,
            t.bits_per_sample,
            f64::from(t.sample_rate) / 1000.0
        ),
    });
    Ok(())
}

fn step(delta: i64) -> anyhow::Result<()> {
    let s = spike()?;
    let (album, track) = {
        let q = s.queue.lock().map_err(|_| anyhow!("poisoned"))?;
        (q.album.ok_or_else(|| anyhow!("nothing playing"))?, q.track)
    };
    let len = s.albums[album].tracks.len() as i64;
    let next = track as i64 + delta;
    if next < 0 || next >= len {
        return Err(anyhow!("end of album"));
    }
    start_track(album, next as usize)
}

pub fn next() -> anyhow::Result<()> {
    step(1)
}

pub fn previous() -> anyhow::Result<()> {
    step(-1)
}

pub fn toggle_pause() -> anyhow::Result<()> {
    spike()?
        .engine
        .lock()
        .map_err(|_| anyhow!("poisoned"))?
        .toggle_pause();
    Ok(())
}

pub fn seek(secs: f64) -> anyhow::Result<()> {
    spike()?
        .engine
        .lock()
        .map_err(|_| anyhow!("poisoned"))?
        .seek(secs);
    Ok(())
}

pub fn set_volume(volume01: f64) -> anyhow::Result<()> {
    spike()?
        .engine
        .lock()
        .map_err(|_| anyhow!("poisoned"))?
        .set_volume(volume01);
    Ok(())
}

/// Toggles a fixed three-band "V" preset; enough to exercise the lavfi filter path.
pub fn set_peq(enabled: bool) -> anyhow::Result<()> {
    let s = spike()?;
    let sample_rate = {
        let mut q = s.queue.lock().map_err(|_| anyhow!("poisoned"))?;
        q.peq_on = enabled;
        q.album
            .and_then(|a| s.albums[a].tracks.get(q.track))
            .map_or(44_100, |t| t.sample_rate)
    };
    let mut engine = s.engine.lock().map_err(|_| anyhow!("poisoned"))?;
    apply_peq(&mut engine, enabled, sample_rate);
    Ok(())
}

fn apply_peq(engine: &mut MpvEngine, enabled: bool, sample_rate: i32) {
    let bands = [
        PeqFilterSpec {
            enabled: true,
            kind: PeqFilterKind::Lsq,
            freq: 105.0,
            gain: 4.0,
            q: 0.7,
        },
        PeqFilterSpec {
            enabled: true,
            kind: PeqFilterKind::Pk,
            freq: 1_000.0,
            gain: -2.5,
            q: 1.0,
        },
        PeqFilterSpec {
            enabled: true,
            kind: PeqFilterKind::Hsq,
            freq: 8_000.0,
            gain: 3.0,
            q: 0.7,
        },
    ];
    engine.set_peq_filters(enabled, false, -4.0, &bands, Some(sample_rate));
}

/// Round trip with no work, to measure the Dart → Rust → Dart hop (sync call, UI thread).
#[frb(sync)]
pub fn ping(x: u64) -> u64 {
    x
}

/// The same through the frb worker pool, which is how `seek`, `set_volume` and `set_peq` travel.
pub fn ping_async(x: u64) -> u64 {
    x
}

/// WP1.5 seek latency: a private libmpv instance plays `path`, then `count` absolute seeks are
/// timed from the command until `time-pos` advances past the target (playback restarted).
/// `ao` is the mpv audio output, e.g. "pipewire,pulse,alsa", or "null" on a machine without audio.
pub fn bench_seek(path: String, count: u32, ao: String) -> anyhow::Result<Vec<f64>> {
    // No setlocale here: init_spike already did it before any mpv thread existed, and changing
    // the locale while other threads run is a data race. A bare `cargo test` keeps the C locale.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let opts = [
            ("config", "no"),
            ("load-scripts", "no"),
            // Same as MpvEngine: no built-in Lua scripts. Under Flutter's GTK embedder a LuaJIT
            // error unwinds through libflutter_linux_gtk's exported `_Unwind_RaiseException` and
            // segfaults (seen in this spike), so no Lua may ever run in the app process.
            ("load-console", "no"),
            ("load-osd-console", "no"),
            ("load-select", "no"),
            ("load-positioning", "no"),
            ("load-commands", "no"),
            ("load-context-menu", "no"),
            ("load-stats-overlay", "no"),
            ("load-auto-profiles", "no"),
            ("osc", "no"),
            ("ytdl", "no"),
            ("idle", "yes"),
            ("ao", ao.as_str()),
            ("video", "no"),
            ("vid", "no"),
            ("terminal", "no"),
            ("keep-open", "yes"),
        ];
        let client = LibMpvClient::start(&opts, tx).map_err(|e| anyhow!("libmpv: {e}"))?;
        client.observe(1, "time-pos");
        client.observe(2, "duration");
        client.command(10, &["loadfile", &path]);

        let mut duration = 0.0_f64;
        let deadline = Instant::now() + Duration::from_secs(10);
        while duration <= 0.0 {
            let left = deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(left, rx.recv()).await {
                Ok(Some(MpvEventMsg::PropertyChange { name, data })) if name == "duration" => {
                    duration = data.as_f64().unwrap_or(0.0);
                }
                Ok(Some(_)) => {}
                _ => return Err(anyhow!("file did not load")),
            }
        }

        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            // Spread targets over the file, away from both ends.
            let target = duration * (0.1 + 0.8 * f64::from((i * 37) % 100) / 100.0);
            let started = Instant::now();
            client.command(0, &["seek", &format!("{target:.3}"), "absolute"]);
            // mpv sets `time-pos` to the target as soon as the seek is queued, and `seeking`
            // toggles too fast to be observed reliably. Playback has restarted once `time-pos`
            // moves on from the target; that is restart + at most one audio-frame update.
            let mut at_target = false;
            let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
            loop {
                match tokio::time::timeout_at(deadline, rx.recv()).await {
                    Ok(Some(MpvEventMsg::PropertyChange { name, data })) if name == "time-pos" => {
                        let Some(p) = data.as_f64() else { continue };
                        if (p - target).abs() < 0.002 {
                            at_target = true;
                        } else if at_target && p > target && p - target < 0.5 {
                            out.push(started.elapsed().as_secs_f64() * 1000.0);
                            break;
                        }
                    }
                    Ok(Some(_)) => {}
                    _ => return Err(anyhow!("seek {i} timed out")),
                }
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        client.shutdown();
        Ok(out)
    })
}

/// Unwinder check: returns an error (anyhow captures a backtrace) or panics. frb must turn both
/// into Dart exceptions; under the stock Flutter Linux runner both crashed the process.
pub fn fail_test(panic: bool) -> anyhow::Result<()> {
    if panic {
        panic!("spike fail_test panic");
    }
    Err(anyhow!("spike fail_test error"))
}
