//! Toy engine singleton for WP1.4. Rust owns the queue (3 tracks) and the state; Kotlin owns
//! ExoPlayer and only executes what the engine asks for through the `PlaybackBackend` foreign
//! trait. Media buttons go Kotlin → Rust (`media_action`) → back to Kotlin (`load`/`set_playing`).
//! Dart observes the same singleton through frb (`crate::api::proof`).

use std::sync::{Arc, Mutex, OnceLock};

/// Implemented in Kotlin (PlaybackService). Calls may arrive on any thread; Kotlin posts them
/// to the main looper.
#[uniffi::export(with_foreign)]
pub trait PlaybackBackend: Send + Sync {
    /// Replaces the current item; starts playback only when `play` is true.
    fn load(&self, uri: String, title: String, play: bool);
    fn set_playing(&self, playing: bool);
}

pub const TRACKS: [(&str, &str); 3] = [
    ("asset:///flutter_assets/assets/t1.ogg", "Proof tone A"),
    ("asset:///flutter_assets/assets/t2.ogg", "Proof tone C"),
    ("asset:///flutter_assets/assets/t3.ogg", "Proof tone E"),
];

#[derive(Clone, Debug)]
pub struct State {
    pub seq: u64,
    pub index: u32,
    pub playing: bool,
    pub started: bool,
    pub backend_attached: bool,
    pub backend_attach_count: u32,
}

type Listener = Box<dyn Fn(&State) + Send + Sync>;

pub struct Engine {
    state: Mutex<State>,
    backend: Mutex<Option<Arc<dyn PlaybackBackend>>>,
    listener: Mutex<Option<Listener>>,
}

static ENGINE: OnceLock<Engine> = OnceLock::new();

pub fn engine() -> &'static Engine {
    ENGINE.get_or_init(|| {
        log(&format!(
            "engine created pid={} (first caller wins)",
            std::process::id()
        ));
        Engine {
            state: Mutex::new(State {
                seq: 0,
                index: 0,
                playing: false,
                started: false,
                backend_attached: false,
                backend_attach_count: 0,
            }),
            backend: Mutex::new(None),
            listener: Mutex::new(None),
        }
    })
}

/// Logs to logcat (tag `azurose-proof`) on Android, stderr elsewhere. `eprintln!` alone never
/// reaches logcat.
pub(crate) fn log(msg: &str) {
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
        }
        const ANDROID_LOG_INFO: i32 = 4;
        if let Ok(text) = std::ffi::CString::new(msg) {
            // SAFETY: both pointers are valid NUL-terminated strings for the duration of the call.
            unsafe {
                __android_log_write(ANDROID_LOG_INFO, c"azurose-proof".as_ptr(), text.as_ptr());
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    eprintln!("[azurose-proof] {msg}");
}

enum Effect {
    None,
    Load(u32),
    SetPlaying(bool),
}

impl Engine {
    pub fn instance(&self) -> u64 {
        self as *const Engine as u64
    }

    pub fn snapshot(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn set_listener(&self, l: Option<Listener>) {
        *self.listener.lock().unwrap() = l;
        let snap = self.snapshot();
        self.notify(&snap);
    }

    fn notify(&self, s: &State) {
        if let Some(l) = self.listener.lock().unwrap().as_ref() {
            l(s);
        }
    }

    /// Applies one action and performs the backend effect without holding any lock.
    pub fn act(&self, action: &str) {
        let (effect, snap) = {
            let mut s = self.state.lock().unwrap();
            let n = TRACKS.len() as u32;
            let effect = match action {
                "play" if !s.started => {
                    s.started = true;
                    s.playing = true;
                    Effect::Load(s.index)
                }
                "play" => {
                    s.playing = true;
                    Effect::SetPlaying(true)
                }
                "pause" => {
                    s.playing = false;
                    Effect::SetPlaying(false)
                }
                "toggle" if s.playing => {
                    s.playing = false;
                    Effect::SetPlaying(false)
                }
                "toggle" if !s.started => {
                    s.started = true;
                    s.playing = true;
                    Effect::Load(s.index)
                }
                "toggle" => {
                    s.playing = true;
                    Effect::SetPlaying(true)
                }
                "next" | "ended" => {
                    s.index = (s.index + 1) % n;
                    s.started = true;
                    s.playing = true;
                    Effect::Load(s.index)
                }
                "prev" => {
                    s.index = (s.index + n - 1) % n;
                    s.started = true;
                    s.playing = true;
                    Effect::Load(s.index)
                }
                _ => Effect::None,
            };
            s.seq += 1;
            (effect, s.clone())
        };
        log(&format!(
            "act {action} -> seq={} index={} playing={}",
            snap.seq, snap.index, snap.playing
        ));
        let backend = self.backend.lock().unwrap().clone();
        if let Some(b) = backend {
            match effect {
                Effect::Load(i) => {
                    let (uri, title) = TRACKS[i as usize];
                    b.load(uri.to_owned(), title.to_owned(), true);
                }
                Effect::SetPlaying(p) => b.set_playing(p),
                Effect::None => {}
            }
        }
        self.notify(&snap);
    }

    /// The real playing flag as ExoPlayer reports it (audio focus loss, becoming noisy, …).
    pub fn backend_playing(&self, playing: bool) {
        let snap = {
            let mut s = self.state.lock().unwrap();
            if s.playing == playing {
                return;
            }
            s.playing = playing;
            s.seq += 1;
            s.clone()
        };
        self.notify(&snap);
    }

    pub fn attach_backend(&self, b: Option<Arc<dyn PlaybackBackend>>) {
        let attached = b.is_some();
        *self.backend.lock().unwrap() = b.clone();
        let snap = {
            let mut s = self.state.lock().unwrap();
            s.backend_attached = attached;
            if attached {
                s.backend_attach_count += 1;
            }
            s.seq += 1;
            s.clone()
        };
        // A new service has an empty ExoPlayer: whenever a track was started, load it again and
        // apply the current play/pause state (a request that arrived before the service existed,
        // or a service recreated while paused).
        if let Some(b) = b
            && snap.started
        {
            let (uri, title) = TRACKS[snap.index as usize];
            b.load(uri.to_owned(), title.to_owned(), snap.playing);
        }
        self.notify(&snap);
    }
}

// ---- uniffi surface (Kotlin) ----

#[uniffi::export]
pub fn register_backend(backend: Arc<dyn PlaybackBackend>) {
    log("backend registered from Kotlin");
    engine().attach_backend(Some(backend));
}

#[uniffi::export]
pub fn unregister_backend() {
    log("backend unregistered");
    engine().attach_backend(None);
}

/// Media-session commands from Kotlin: "play", "pause", "next", "prev", "ended".
#[uniffi::export]
pub fn media_action(action: String) {
    engine().act(&action);
}

#[uniffi::export]
pub fn report_playing(playing: bool) {
    engine().backend_playing(playing);
}

#[uniffi::export]
pub fn engine_instance() -> u64 {
    engine().instance()
}
