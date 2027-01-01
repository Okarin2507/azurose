use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use libloading::Library;
use thiserror::Error;
use tokio::sync::mpsc;
use tracing::warn;

use crate::video::{VideoFrame, VideoFrameSlot};

#[derive(Debug, Error)]
pub enum LibMpvError {
    #[cfg(target_os = "windows")]
    #[error(
        "libmpv-2.dll not found: place libmpv-2.dll beside azurose.exe (bundled in Windows releases)"
    )]
    LibraryNotFound,
    #[cfg(not(target_os = "windows"))]
    #[error(
        "libmpv.so.2 not found: install mpv (Arch: sudo pacman -S mpv, Debian/Ubuntu: sudo apt install libmpv2, Fedora: sudo dnf install mpv-libs)"
    )]
    LibraryNotFound,
    #[error("libmpv missing symbol {0}")]
    MissingSymbol(String),
    #[error("libmpv: {0}")]
    Mpv(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MpvValue {
    None,
    String(String),
    Bool(bool),
    Int(i64),
    Double(f64),
    Array(Vec<MpvValue>),
    Map(BTreeMap<String, MpvValue>),
}

impl MpvValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Double(d) => Some(*d),
            Self::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            Self::Double(d) => Some(*d as i64),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&BTreeMap<String, MpvValue>> {
        match self {
            Self::Map(m) => Some(m),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum MpvEventMsg {
    CommandReply {
        request_id: u64,
        error: Option<String>,
        data: MpvValue,
    },
    GetPropertyReply {
        request_id: u64,
        error: Option<String>,
        data: MpvValue,
    },
    PropertyChange {
        name: String,
        data: MpvValue,
    },
    StartFile {
        playlist_entry_id: i64,
    },
    EndFile {
        reason: String,
        playlist_entry_id: i64,
        file_error: Option<String>,
    },
    FileLoaded,
    Shutdown {
        unexpected: bool,
    },
}

mod format {
    pub const STRING: i32 = 1;
    pub const OSD_STRING: i32 = 2;
    pub const FLAG: i32 = 3;
    pub const INT64: i32 = 4;
    pub const DOUBLE: i32 = 5;
    pub const NODE: i32 = 6;
    pub const NODE_ARRAY: i32 = 7;
    pub const NODE_MAP: i32 = 8;
}

mod event_id {
    pub const NONE: i32 = 0;
    pub const SHUTDOWN: i32 = 1;
    pub const GET_PROPERTY_REPLY: i32 = 3;
    pub const COMMAND_REPLY: i32 = 5;
    pub const START_FILE: i32 = 6;
    pub const END_FILE: i32 = 7;
    pub const FILE_LOADED: i32 = 8;
    pub const PROPERTY_CHANGE: i32 = 22;
}

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventStartFile {
    playlist_entry_id: i64,
}

#[repr(C)]
struct MpvEventEndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

#[repr(C)]
union MpvNodeUnion {
    string: *mut c_char,
    flag: c_int,
    int64: i64,
    double_: c_double,
    list: *mut MpvNodeList,
    ba: *mut c_void,
}

#[repr(C)]
struct MpvNode {
    u: MpvNodeUnion,
    format: c_int,
}

#[repr(C)]
struct MpvNodeList {
    num: c_int,
    values: *mut MpvNode,
    keys: *mut *mut c_char,
}

#[repr(C)]
struct MpvEventCommand {
    result: MpvNode,
}

struct MpvVtable {
    _lib: Library,
    create: unsafe extern "C" fn() -> *mut c_void,
    initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    terminate_destroy: unsafe extern "C" fn(*mut c_void),
    wakeup: unsafe extern "C" fn(*mut c_void),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    wait_event: unsafe extern "C" fn(*mut c_void, c_double) -> *mut MpvEvent,
    set_option_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(*mut c_void, u64, *mut *const c_char) -> c_int,
    get_property_async: unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int,
    set_property_async:
        unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int, *mut c_void) -> c_int,
    observe_property: unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int,
    /// The render API (`mpv_render_*`), optional: without it only video is unavailable.
    render: Option<MpvRenderFns>,
    /// `mpv_client_api_version()`, read once at load.
    client_api_version: std::ffi::c_ulong,
}

/// Client API 2.3 (mpv 0.38) inserted `<index>` before `<options>` in `loadfile`.
const LOADFILE_INDEX_API: std::ffi::c_ulong = (2 << 16) | 3;

/// `mpv_render_param` (`render.h`).
#[repr(C)]
struct MpvRenderParam {
    kind: c_int,
    data: *mut c_void,
}

mod render_param {
    pub const INVALID: i32 = 0;
    pub const API_TYPE: i32 = 1;
    pub const SW_SIZE: i32 = 17;
    pub const SW_FORMAT: i32 = 18;
    pub const SW_STRIDE: i32 = 19;
    pub const SW_POINTER: i32 = 20;
}

/// `MPV_RENDER_UPDATE_FRAME`.
const RENDER_UPDATE_FRAME: u64 = 1;

type RenderUpdateFn = unsafe extern "C" fn(*mut c_void);

struct MpvRenderFns {
    create: unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut MpvRenderParam) -> c_int,
    set_update_callback: unsafe extern "C" fn(*mut c_void, Option<RenderUpdateFn>, *mut c_void),
    update: unsafe extern "C" fn(*mut c_void) -> u64,
    render: unsafe extern "C" fn(*mut c_void, *mut MpvRenderParam) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
}

unsafe impl Send for MpvVtable {}
unsafe impl Sync for MpvVtable {}

static MPV_VTABLE: OnceLock<Result<MpvVtable, LibMpvError>> = OnceLock::new();

#[cfg(target_os = "windows")]
unsafe fn open_libmpv_library() -> Result<Library, LibMpvError> {
    // Prefer the DLL bundled next to azurose.exe before falling back to system DLL search.
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for name in ["libmpv-2.dll", "mpv-2.dll"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                match unsafe { Library::new(&candidate) } {
                    Ok(lib) => return Ok(lib),
                    Err(err) => warn!(
                        path = %candidate.display(),
                        error = %err,
                        "Failed to load bundled libmpv DLL beside executable"
                    ),
                }
            }
        }
    }
    unsafe { Library::new("libmpv-2.dll") }
        .or_else(|_| unsafe { Library::new("mpv-2.dll") })
        .map_err(|_| LibMpvError::LibraryNotFound)
}

#[cfg(not(target_os = "windows"))]
unsafe fn open_libmpv_library() -> Result<Library, LibMpvError> {
    unsafe { Library::new("libmpv.so.2") }
        .or_else(|_| unsafe { Library::new("libmpv.so") })
        .map_err(|_| LibMpvError::LibraryNotFound)
}

fn load_vtable() -> Result<&'static MpvVtable, LibMpvError> {
    let res = MPV_VTABLE.get_or_init(|| unsafe {
        let lib = open_libmpv_library()?;

        macro_rules! sym {
            ($name:literal) => {
                *lib.get($name).map_err(|_| {
                    let sym_name = CStr::from_bytes_with_nul($name)
                        .ok()
                        .and_then(|s| s.to_str().ok())
                        .unwrap_or("mpv_?")
                        .to_owned();
                    LibMpvError::MissingSymbol(sym_name)
                })?
            };
        }

        let render = (|| {
            Some(MpvRenderFns {
                create: *lib.get(b"mpv_render_context_create\0").ok()?,
                set_update_callback: *lib
                    .get(b"mpv_render_context_set_update_callback\0")
                    .ok()?,
                update: *lib.get(b"mpv_render_context_update\0").ok()?,
                render: *lib.get(b"mpv_render_context_render\0").ok()?,
                free: *lib.get(b"mpv_render_context_free\0").ok()?,
            })
        })();

        let client_api_version: unsafe extern "C" fn() -> std::ffi::c_ulong =
            sym!(b"mpv_client_api_version\0");
        let vt = MpvVtable {
            client_api_version: client_api_version(),
            create: sym!(b"mpv_create\0"),
            initialize: sym!(b"mpv_initialize\0"),
            terminate_destroy: sym!(b"mpv_terminate_destroy\0"),
            wakeup: sym!(b"mpv_wakeup\0"),
            error_string: sym!(b"mpv_error_string\0"),
            wait_event: sym!(b"mpv_wait_event\0"),
            set_option_string: sym!(b"mpv_set_option_string\0"),
            command_async: sym!(b"mpv_command_async\0"),
            get_property_async: sym!(b"mpv_get_property_async\0"),
            set_property_async: sym!(b"mpv_set_property_async\0"),
            observe_property: sym!(b"mpv_observe_property\0"),
            render,
            _lib: lib,
        };
        Ok(vt)
    });

    match res {
        Ok(vt) => Ok(vt),
        Err(LibMpvError::LibraryNotFound) => Err(LibMpvError::LibraryNotFound),
        Err(LibMpvError::MissingSymbol(sym)) => Err(LibMpvError::MissingSymbol(sym.clone())),
        Err(LibMpvError::Mpv(msg)) => Err(LibMpvError::Mpv(msg.clone())),
    }
}

/// Safe wrapper around a running `mpv_handle`.
/// All C pointer calls happen through this type; [`LibMpvClient::shutdown`] (also called by `Drop`)
/// joins the event thread before calling `mpv_terminate_destroy` under the handle write lock.
pub struct LibMpvClient {
    vt: &'static MpvVtable,
    handle: RwLock<Option<usize>>,
    disposing: Arc<AtomicBool>,
    shut_down: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// The software video renderer while video is on; freed before the handle is destroyed.
    video: Mutex<Option<SwVideoRenderer>>,
}

impl LibMpvClient {
    pub fn start(
        options: &[(&str, &str)],
        tx: mpsc::UnboundedSender<MpvEventMsg>,
    ) -> Result<Self, LibMpvError> {
        let vt = load_vtable()?;
        let handle = unsafe { (vt.create)() };
        if handle.is_null() {
            return Err(LibMpvError::Mpv("mpv_create failed".to_owned()));
        }

        for &(name, value) in options {
            match (CString::new(name), CString::new(value)) {
                (Ok(cn), Ok(cv)) => {
                    let rc = unsafe { (vt.set_option_string)(handle, cn.as_ptr(), cv.as_ptr()) };
                    if rc < 0 {
                        let msg = unsafe { error_str(vt, rc) };
                        warn!(option = name, value, error = %msg, "mpv_set_option_string failed");
                    }
                }
                _ => warn!(option = name, "skipping mpv option containing interior NUL"),
            }
        }

        let err = unsafe { (vt.initialize)(handle) };
        if err < 0 {
            let msg = unsafe { error_str(vt, err) };
            unsafe { (vt.terminate_destroy)(handle) };
            return Err(LibMpvError::Mpv(msg));
        }

        let disposing = Arc::new(AtomicBool::new(false));
        let shut_down = Arc::new(AtomicBool::new(false));
        let h_usize = handle as usize;
        let disp_bg = Arc::clone(&disposing);
        let shut_bg = Arc::clone(&shut_down);

        let thread = match thread::Builder::new()
            .name("libmpv-events".to_owned())
            .spawn(move || {
                let h = h_usize as *mut c_void;
                loop {
                    let ev = unsafe { (vt.wait_event)(h, -1.0) };
                    if disp_bg.load(Ordering::Acquire) {
                        break;
                    }
                    if ev.is_null() {
                        continue;
                    }
                    let id = unsafe { (*ev).event_id };
                    if id == event_id::SHUTDOWN {
                        break;
                    }
                    if id == event_id::NONE {
                        continue;
                    }
                    if let Some(msg) = unsafe { parse_event(vt, ev) } {
                        let _ = tx.send(msg);
                    }
                }
                let unexpected = !disp_bg.load(Ordering::Acquire);
                shut_bg.store(true, Ordering::Release);
                // Do not call mpv_terminate_destroy here: concurrent FFI callers holding `handle`
                // check `shut_down`/`disposing` under `handle.read()`, and `shutdown()` destroys
                // the handle under `handle.write()` after joining this thread.
                if unexpected {
                    let _ = tx.send(MpvEventMsg::Shutdown { unexpected: true });
                }
            }) {
            Ok(t) => t,
            Err(e) => {
                unsafe { (vt.terminate_destroy)(handle) };
                return Err(LibMpvError::Mpv(format!("failed to spawn mpv thread: {e}")));
            }
        };

        Ok(Self {
            vt,
            handle: RwLock::new(Some(h_usize)),
            disposing,
            shut_down,
            thread: Mutex::new(Some(thread)),
            video: Mutex::new(None),
        })
    }

    /// Whether this libmpv has the render API needed for video.
    pub fn supports_video(&self) -> bool {
        self.vt.render.is_some()
    }

    /// `loadfile <url> <flags> <index> <options>` (mpv >= 0.38) rather than
    /// `loadfile <url> <flags> <options>`.
    pub fn loadfile_takes_index(&self) -> bool {
        self.vt.client_api_version >= LOADFILE_INDEX_API
    }

    /// Creates a software render context (`vo=libmpv` must be set at start) and a render
    /// thread that draws every new frame into `slot`. Replaces a previous renderer.
    pub fn enable_sw_video(&self, slot: Arc<VideoFrameSlot>) -> Result<(), LibMpvError> {
        let Some(fns) = self.vt.render.as_ref() else {
            return Err(LibMpvError::Mpv("libmpv has no render API".to_owned()));
        };
        // Held across stop + create, so a concurrent disable or shutdown waits for us.
        let mut video = self.video.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(previous) = video.take() {
            previous.stop();
        }
        let guard = match self.handle.read() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !self.is_alive() {
            return Err(LibMpvError::Mpv("mpv is not running".to_owned()));
        }
        let Some(h) = *guard else {
            return Err(LibMpvError::Mpv("mpv is not running".to_owned()));
        };
        let renderer = SwVideoRenderer::start(self.vt, fns, h as *mut c_void, slot)?;
        drop(guard);
        *video = Some(renderer);
        Ok(())
    }

    /// Stops the render thread and frees the render context (mpv disables video output).
    /// Set `vid=no` first so mpv stops decoding. Blocks until the context is freed.
    pub fn disable_sw_video(&self) {
        let mut video = self.video.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(renderer) = video.take() {
            renderer.stop();
        }
    }

    /// Like [`disable_sw_video`](Self::disable_sw_video), but only when the running renderer
    /// still draws into `slot`: a deferred disable never stops a renderer enabled after it.
    pub fn disable_sw_video_for(&self, slot: &Arc<VideoFrameSlot>) {
        let mut video = self.video.lock().unwrap_or_else(|p| p.into_inner());
        if video.as_ref().is_some_and(|r| Arc::ptr_eq(&r.slot, slot))
            && let Some(renderer) = video.take()
        {
            renderer.stop();
        }
    }

    pub fn is_alive(&self) -> bool {
        !self.shut_down.load(Ordering::Acquire) && !self.disposing.load(Ordering::Acquire)
    }

    fn with_live_handle<F>(&self, op: &str, f: F) -> bool
    where
        F: FnOnce(*mut c_void) -> c_int,
    {
        let guard = match self.handle.read() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !self.is_alive() {
            return false;
        }
        let Some(h) = *guard else {
            return false;
        };
        let rc = f(h as *mut c_void);
        if rc < 0 {
            let msg = unsafe { error_str(self.vt, rc) };
            warn!(op, code = rc, error = %msg, "libmpv FFI call failed");
            return false;
        }
        true
    }

    pub fn command(&self, user_data: u64, args: &[&str]) -> bool {
        let Ok(cstrings) = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<Result<Vec<_>, _>>()
        else {
            warn!(cmd = ?args.first(), "libmpv command rejected due to interior NUL");
            return false;
        };
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        self.with_live_handle("mpv_command_async", |h| unsafe {
            (self.vt.command_async)(h, user_data, ptrs.as_mut_ptr())
        })
    }

    pub fn get_property(&self, user_data: u64, name: &str) -> bool {
        let Ok(cn) = CString::new(name) else {
            warn!(
                property = name,
                "libmpv get_property rejected due to interior NUL"
            );
            return false;
        };
        self.with_live_handle("mpv_get_property_async", |h| unsafe {
            (self.vt.get_property_async)(h, user_data, cn.as_ptr(), format::NODE)
        })
    }

    pub fn set_property(&self, name: &str, value: &str) -> bool {
        let (Ok(cn), Ok(cv)) = (CString::new(name), CString::new(value)) else {
            warn!(
                property = name,
                "libmpv set_property rejected due to interior NUL"
            );
            return false;
        };
        let mut ptr = cv.as_ptr();
        self.with_live_handle("mpv_set_property_async", |h| unsafe {
            (self.vt.set_property_async)(
                h,
                0,
                cn.as_ptr(),
                format::STRING,
                (&raw mut ptr).cast::<c_void>(),
            )
        })
    }

    pub fn observe(&self, user_data: u64, name: &str) -> bool {
        let Ok(cn) = CString::new(name) else {
            warn!(
                property = name,
                "libmpv observe rejected due to interior NUL"
            );
            return false;
        };
        self.with_live_handle("mpv_observe_property", |h| unsafe {
            (self.vt.observe_property)(h, user_data, cn.as_ptr(), format::NODE)
        })
    }

    pub fn shutdown(&self) {
        // `render.h`: the render context must be freed before the core is destroyed.
        self.disable_sw_video();
        if self.disposing.swap(true, Ordering::AcqRel) {
            return;
        }
        if !self.shut_down.load(Ordering::Acquire) {
            let guard = match self.handle.read() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if let Some(h) = *guard {
                unsafe { (self.vt.wakeup)(h as *mut c_void) };
            }
        }
        let thread = {
            let mut g = match self.thread.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            g.take()
        };
        let mut joined = true;
        if let Some(handle) = thread {
            let start = std::time::Instant::now();
            while !handle.is_finished() && start.elapsed() < Duration::from_secs(2) {
                thread::sleep(Duration::from_millis(10));
            }
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                joined = false;
                warn!("libmpv event thread did not finish within 2s; leaking handle to avoid UB");
            }
        }
        self.shut_down.store(true, Ordering::Release);
        let maybe_h = {
            let mut guard = match self.handle.write() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard.take()
        };
        if joined && let Some(h) = maybe_h {
            unsafe { (self.vt.terminate_destroy)(h as *mut c_void) };
        }
    }
}

impl Drop for LibMpvClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Wakes the render thread from mpv's update callback (which must not call into libmpv).
#[derive(Default)]
struct RenderSignal {
    state: Mutex<RenderWake>,
    cv: Condvar,
}

#[derive(Default)]
struct RenderWake {
    dirty: bool,
    stop: bool,
}

unsafe extern "C" fn on_render_update(data: *mut c_void) {
    // SAFETY: `data` is the `RenderSignal` the render thread keeps alive until the context is
    // freed, after which mpv no longer calls this.
    let signal = unsafe { &*(data as *const RenderSignal) };
    let mut state = signal.state.lock().unwrap_or_else(|p| p.into_inner());
    state.dirty = true;
    signal.cv.notify_one();
}

/// A `MPV_RENDER_API_TYPE_SW` context plus the thread that renders into a [`VideoFrameSlot`].
///
/// All `mpv_render_*` calls after creation (update, render, free) happen on that thread, which
/// calls no other libmpv function, as `render.h` requires.
struct SwVideoRenderer {
    signal: Arc<RenderSignal>,
    thread: Option<JoinHandle<()>>,
    slot: Arc<VideoFrameSlot>,
}

impl SwVideoRenderer {
    fn start(
        vt: &'static MpvVtable,
        fns: &'static MpvRenderFns,
        handle: *mut c_void,
        slot: Arc<VideoFrameSlot>,
    ) -> Result<Self, LibMpvError> {
        let mut api = *b"sw\0";
        let mut params = [
            MpvRenderParam {
                kind: render_param::API_TYPE,
                data: api.as_mut_ptr().cast(),
            },
            MpvRenderParam {
                kind: render_param::INVALID,
                data: ptr::null_mut(),
            },
        ];
        let mut ctx: *mut c_void = ptr::null_mut();
        let rc = unsafe { (fns.create)(&raw mut ctx, handle, params.as_mut_ptr()) };
        if rc < 0 || ctx.is_null() {
            return Err(LibMpvError::Mpv(format!(
                "mpv_render_context_create failed: {}",
                unsafe { error_str(vt, rc) }
            )));
        }
        let signal = Arc::new(RenderSignal::default());
        unsafe {
            (fns.set_update_callback)(
                ctx,
                Some(on_render_update),
                Arc::as_ptr(&signal).cast_mut().cast(),
            );
        }
        let ctx_addr = ctx as usize;
        let thread_signal = Arc::clone(&signal);
        let thread_slot = Arc::clone(&slot);
        let spawned = thread::Builder::new()
            .name("libmpv-video".to_owned())
            .spawn(move || render_loop(fns, ctx_addr as *mut c_void, &thread_signal, &thread_slot));
        match spawned {
            Ok(thread) => Ok(Self {
                signal,
                thread: Some(thread),
                slot,
            }),
            Err(e) => {
                unsafe { (fns.free)(ctx) };
                Err(LibMpvError::Mpv(format!("failed to spawn video thread: {e}")))
            }
        }
    }

    /// Stops the render thread, which frees the context before it exits.
    fn stop(self) {
        drop(self);
    }
}

impl Drop for SwVideoRenderer {
    fn drop(&mut self) {
        {
            let mut state = self.signal.state.lock().unwrap_or_else(|p| p.into_inner());
            state.stop = true;
            self.signal.cv.notify_one();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.slot.deactivate();
    }
}

fn render_loop(
    fns: &MpvRenderFns,
    ctx: *mut c_void,
    signal: &RenderSignal,
    slot: &VideoFrameSlot,
) {
    let mut back = VideoFrame::new();
    let mut format = *b"rgb0\0";
    let mut frames: u32 = 0;
    // The last frame was a hidden-time thumbnail: once the video is shown again it must be
    // redrawn at full size even if mpv has no new frame (paused).
    let mut last_hidden = false;
    loop {
        let unhidden = || last_hidden && !slot.is_hidden();
        {
            let mut state = signal.state.lock().unwrap_or_else(|p| p.into_inner());
            while !state.dirty && !state.stop && !unhidden() {
                // Poll quickly while a thumbnail is up so Video → shown is redrawn at once.
                let wait = if last_hidden { 30 } else { 250 };
                state = signal
                    .cv
                    .wait_timeout(state, Duration::from_millis(wait))
                    .map(|(g, _)| g)
                    .unwrap_or_else(|p| p.into_inner().0);
            }
            if state.stop {
                break;
            }
            state.dirty = false;
        }
        let redraw = unhidden();
        let flags = unsafe { (fns.update)(ctx) };
        if flags & RENDER_UPDATE_FRAME == 0 && !redraw {
            continue;
        }
        let hidden = slot.is_hidden();
        let (w, h) = slot.target_size_for(hidden);
        back.reshape(w, h);
        back.set_rendered_hidden(hidden);
        let mut size: [c_int; 2] = [w as c_int, h as c_int];
        let mut stride: usize = back.stride();
        let mut params = [
            MpvRenderParam {
                kind: render_param::SW_SIZE,
                data: size.as_mut_ptr().cast(),
            },
            MpvRenderParam {
                kind: render_param::SW_FORMAT,
                data: format.as_mut_ptr().cast(),
            },
            MpvRenderParam {
                kind: render_param::SW_STRIDE,
                data: (&raw mut stride).cast(),
            },
            MpvRenderParam {
                kind: render_param::SW_POINTER,
                data: back.as_mut_ptr().cast(),
            },
            MpvRenderParam {
                kind: render_param::INVALID,
                data: ptr::null_mut(),
            },
        ];
        let rc = unsafe { (fns.render)(ctx, params.as_mut_ptr()) };
        if rc >= 0 {
            frames = frames.wrapping_add(1);
            // Bar detection on every shown frame until it settles (the picture waits for
            // it), then on every 4th: plenty, and it costs a few µs.
            if !hidden && (frames.is_multiple_of(4) || !slot.crop_settled()) {
                slot.observe_frame(&back);
            }
            slot.publish(&mut back);
            last_hidden = hidden;
        }
    }
    unsafe {
        (fns.set_update_callback)(ctx, None, ptr::null_mut());
        (fns.free)(ctx);
    }
}

unsafe fn error_str(vt: &MpvVtable, code: c_int) -> String {
    let ptr = unsafe { (vt.error_string)(code) };
    if ptr.is_null() {
        code.to_string()
    } else {
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

unsafe fn parse_event(vt: &MpvVtable, ev: *mut MpvEvent) -> Option<MpvEventMsg> {
    let ev_ref = unsafe { &*ev };
    match ev_ref.event_id {
        event_id::COMMAND_REPLY => {
            if ev_ref.reply_userdata == 0 {
                return None;
            }
            let error = (ev_ref.error < 0).then(|| unsafe { error_str(vt, ev_ref.error) });
            let data = if ev_ref.error >= 0 && !ev_ref.data.is_null() {
                let cmd = unsafe { &*(ev_ref.data as *const MpvEventCommand) };
                unsafe { read_node(&cmd.result) }
            } else {
                MpvValue::None
            };
            Some(MpvEventMsg::CommandReply {
                request_id: ev_ref.reply_userdata,
                error,
                data,
            })
        }
        event_id::GET_PROPERTY_REPLY => {
            if ev_ref.reply_userdata == 0 {
                return None;
            }
            let error = (ev_ref.error < 0).then(|| unsafe { error_str(vt, ev_ref.error) });
            let data = if ev_ref.error >= 0 && !ev_ref.data.is_null() {
                let prop = unsafe { &*(ev_ref.data as *const MpvEventProperty) };
                unsafe { read_property(prop) }
            } else {
                MpvValue::None
            };
            Some(MpvEventMsg::GetPropertyReply {
                request_id: ev_ref.reply_userdata,
                error,
                data,
            })
        }
        event_id::PROPERTY_CHANGE => {
            if ev_ref.data.is_null() {
                return None;
            }
            let prop = unsafe { &*(ev_ref.data as *const MpvEventProperty) };
            let name = if prop.name.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(prop.name) }
                    .to_string_lossy()
                    .into_owned()
            };
            let data = unsafe { read_property(prop) };
            Some(MpvEventMsg::PropertyChange { name, data })
        }
        event_id::START_FILE => {
            if ev_ref.data.is_null() {
                return None;
            }
            let sf = unsafe { &*(ev_ref.data as *const MpvEventStartFile) };
            Some(MpvEventMsg::StartFile {
                playlist_entry_id: sf.playlist_entry_id,
            })
        }
        event_id::END_FILE => {
            if ev_ref.data.is_null() {
                return None;
            }
            let ef = unsafe { &*(ev_ref.data as *const MpvEventEndFile) };
            let reason = match ef.reason {
                0 => "eof",
                2 => "stop",
                3 => "quit",
                4 => "error",
                5 => "redirect",
                _ => "unknown",
            }
            .to_owned();
            let file_error = (ef.reason == 4).then(|| unsafe { error_str(vt, ef.error) });
            Some(MpvEventMsg::EndFile {
                reason,
                playlist_entry_id: ef.playlist_entry_id,
                file_error,
            })
        }
        event_id::FILE_LOADED => Some(MpvEventMsg::FileLoaded),
        _ => None,
    }
}

unsafe fn read_property(prop: &MpvEventProperty) -> MpvValue {
    if prop.data.is_null() || prop.format != format::NODE {
        return MpvValue::None;
    }
    let node = unsafe { &*(prop.data as *const MpvNode) };
    unsafe { read_node(node) }
}

unsafe fn read_node(node: &MpvNode) -> MpvValue {
    match node.format {
        format::STRING | format::OSD_STRING => {
            let ptr = unsafe { node.u.string };
            if ptr.is_null() {
                MpvValue::None
            } else {
                MpvValue::String(
                    unsafe { CStr::from_ptr(ptr) }
                        .to_string_lossy()
                        .into_owned(),
                )
            }
        }
        format::FLAG => MpvValue::Bool(unsafe { node.u.flag } != 0),
        format::INT64 => MpvValue::Int(unsafe { node.u.int64 }),
        format::DOUBLE => {
            let d = unsafe { node.u.double_ };
            if d.is_finite() {
                MpvValue::Double(d)
            } else {
                MpvValue::None
            }
        }
        format::NODE_ARRAY => {
            let list_ptr = unsafe { node.u.list };
            if list_ptr.is_null() {
                return MpvValue::Array(Vec::new());
            }
            let list = unsafe { &*list_ptr };
            let len = list.num.max(0) as usize;
            let mut out = Vec::with_capacity(len);
            if !list.values.is_null() {
                for i in 0..len {
                    out.push(unsafe { read_node(&*list.values.add(i)) });
                }
            }
            MpvValue::Array(out)
        }
        format::NODE_MAP => {
            let list_ptr = unsafe { node.u.list };
            if list_ptr.is_null() {
                return MpvValue::Map(BTreeMap::new());
            }
            let list = unsafe { &*list_ptr };
            let len = list.num.max(0) as usize;
            let mut map = BTreeMap::new();
            if !list.values.is_null() && !list.keys.is_null() {
                for i in 0..len {
                    let key_ptr = unsafe { *list.keys.add(i) };
                    let key = if key_ptr.is_null() {
                        String::new()
                    } else {
                        unsafe { CStr::from_ptr(key_ptr) }
                            .to_string_lossy()
                            .into_owned()
                    };
                    let val = unsafe { read_node(&*list.values.add(i)) };
                    map.insert(key, val);
                }
            }
            MpvValue::Map(map)
        }
        _ => MpvValue::None,
    }
}
