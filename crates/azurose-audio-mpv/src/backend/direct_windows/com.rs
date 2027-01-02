//! Win32 Core Audio COM helpers for WASAPI endpoint enumeration and `IAudioEndpointVolume`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use azurose_core::backend::WASAPI_EXCLUSIVE_OUTPUT_PREFIX;
use tracing::warn;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{BOOL, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, ENDPOINT_HARDWARE_SUPPORT_MUTE, ENDPOINT_HARDWARE_SUPPORT_VOLUME,
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{HSTRING, PCWSTR};

/// RAII COM multithreaded initializer that only uninitializes when this guard initialized COM.
pub(super) struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    pub(super) fn init() -> Result<Self, windows::core::Error> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(windows::core::Error::from(hr))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct EndpointCaps {
    pub(super) friendly_name: String,
    pub(super) has_hw_volume: bool,
    pub(super) has_hw_mute: bool,
    pub(super) min_db: f64,
    pub(super) max_db: f64,
    pub(super) saved_db: Option<f64>,
    pub(super) saved_muted: Option<bool>,
}

type StateReply = tokio::sync::oneshot::Sender<(Option<f64>, Option<bool>)>;

#[derive(Default)]
struct WriterState {
    endpoint_id: Option<String>,
    pending_db: Option<f32>,
    pending_mute: Option<bool>,
    pending_read: Option<StateReply>,
    flush_waiters: u64,
    flushed_seq: u64,
    shutdown: bool,
}

/// Coalesced background worker for `IAudioEndpointVolume` writes and reads, keeping a single
/// COM MTA apartment and cached endpoint interface instead of re-initializing COM per tick.
/// The worker thread is spawned lazily on the first `set_endpoint(Some(_))` call so Shared
/// WASAPI playback pays zero extra thread or COM overhead.
pub(super) struct EndpointHwWriter {
    state: Arc<(Mutex<WriterState>, Condvar)>,
    generation: Arc<AtomicU64>,
    last_write: Arc<Mutex<Option<Instant>>>,
    vol_failed: Arc<AtomicBool>,
    mute_failed: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl EndpointHwWriter {
    pub(super) fn new() -> Self {
        Self {
            state: Arc::new((Mutex::new(WriterState::default()), Condvar::new())),
            generation: Arc::new(AtomicU64::new(0)),
            last_write: Arc::new(Mutex::new(None)),
            vol_failed: Arc::new(AtomicBool::new(false)),
            mute_failed: Arc::new(AtomicBool::new(false)),
            thread: Mutex::new(None),
        }
    }

    fn has_thread(&self) -> bool {
        self.thread
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    fn ensure_started(&self) {
        let mut slot = self.thread.lock().unwrap_or_else(|p| p.into_inner());
        if slot.is_some() {
            return;
        }
        {
            let (lock, _) = &*self.state;
            let guard = lock.lock().unwrap_or_else(|p| p.into_inner());
            if guard.shutdown {
                return;
            }
        }
        let st = Arc::clone(&self.state);
        let gen_bg = Arc::clone(&self.generation);
        let lw_bg = Arc::clone(&self.last_write);
        let vf_bg = Arc::clone(&self.vol_failed);
        let mf_bg = Arc::clone(&self.mute_failed);
        match std::thread::Builder::new()
            .name("azurose-wasapi-vol".to_owned())
            .spawn(move || {
                let _com = match ComGuard::init() {
                    Ok(guard) => Some(guard),
                    Err(err) => {
                        warn!(error = %err, "Failed to initialize COM on WASAPI volume thread");
                        None
                    }
                };
                let mut cached: Option<(String, IAudioEndpointVolume)> = None;
                loop {
                    let (endpoint_id, db, mute, read_reply, flush_target) = {
                        let (lock, cv) = &*st;
                        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                        while !guard.shutdown
                            && guard.pending_db.is_none()
                            && guard.pending_mute.is_none()
                            && guard.pending_read.is_none()
                            && guard.flush_waiters == guard.flushed_seq
                        {
                            guard = cv.wait(guard).unwrap_or_else(|p| p.into_inner());
                        }
                        if guard.shutdown
                            && guard.pending_db.is_none()
                            && guard.pending_mute.is_none()
                            && guard.pending_read.is_none()
                        {
                            break;
                        }
                        (
                            guard.endpoint_id.clone(),
                            guard.pending_db.take(),
                            guard.pending_mute.take(),
                            guard.pending_read.take(),
                            guard.flush_waiters,
                        )
                    };

                    if let Some(ref ep_id) = endpoint_id {
                        let needs_com = db.is_some() || mute.is_some() || read_reply.is_some();
                        if needs_com && cached.as_ref().is_none_or(|(id, _)| id != ep_id) {
                            cached = open_endpoint_volume(ep_id).map(|vol| (ep_id.clone(), vol));
                        }
                        if let Some((_, ref vol)) = cached {
                            let mut wrote = false;
                            let mut drop_cache = false;
                            if let Some(target_db) = db {
                                if let Err(err) =
                                    unsafe { vol.SetMasterVolumeLevel(target_db, std::ptr::null()) }
                                {
                                    warn!(error = %err, "WASAPI SetMasterVolumeLevel failed");
                                    vf_bg.store(true, Ordering::Release);
                                    drop_cache = true;
                                } else {
                                    wrote = true;
                                }
                            }
                            if let Some(muted) = mute {
                                if let Err(err) =
                                    unsafe { vol.SetMute(BOOL::from(muted), std::ptr::null()) }
                                {
                                    warn!(error = %err, "WASAPI SetMute failed");
                                    mf_bg.store(true, Ordering::Release);
                                    drop_cache = true;
                                } else {
                                    wrote = true;
                                }
                            }
                            if drop_cache {
                                cached = None;
                            }
                            if wrote {
                                gen_bg.fetch_add(1, Ordering::AcqRel);
                                if let Ok(mut lw) = lw_bg.lock() {
                                    *lw = Some(Instant::now());
                                }
                            }
                        } else if db.is_some() || mute.is_some() {
                            if db.is_some() {
                                vf_bg.store(true, Ordering::Release);
                            }
                            if mute.is_some() {
                                mf_bg.store(true, Ordering::Release);
                            }
                        }

                        if let Some(reply) = read_reply {
                            let state = match cached.as_ref() {
                                Some((_, vol)) => {
                                    let cur_db = unsafe { vol.GetMasterVolumeLevel() }
                                        .map(f64::from)
                                        .ok()
                                        .filter(|v| v.is_finite());
                                    let cur_mute =
                                        unsafe { vol.GetMute() }.map(|b| b.as_bool()).ok();
                                    (cur_db, cur_mute)
                                }
                                None => (None, None),
                            };
                            let _ = reply.send(state);
                        }
                    } else {
                        cached = None;
                        if let Some(reply) = read_reply {
                            let _ = reply.send((None, None));
                        }
                    }

                    let (lock, cv) = &*st;
                    let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                    if guard.flushed_seq < flush_target {
                        guard.flushed_seq = flush_target;
                        cv.notify_all();
                    }
                }
            }) {
            Ok(handle) => *slot = Some(handle),
            Err(err) => {
                warn!(error = %err, "Failed to spawn WASAPI hardware volume thread");
                self.vol_failed.store(true, Ordering::Release);
                self.mute_failed.store(true, Ordering::Release);
            }
        }
    }

    pub(super) fn set_endpoint(&self, endpoint_id: Option<String>) {
        self.vol_failed.store(false, Ordering::Release);
        self.mute_failed.store(false, Ordering::Release);
        if endpoint_id.is_some() {
            self.ensure_started();
        }
        let (lock, cv) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.endpoint_id = endpoint_id;
        guard.pending_db = None;
        guard.pending_mute = None;
        if let Some(reply) = guard.pending_read.take() {
            let _ = reply.send((None, None));
        }
        cv.notify_one();
    }

    pub(super) fn push_db(&self, db: f64) {
        let (lock, cv) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.pending_db = Some(db as f32);
        cv.notify_one();
    }

    pub(super) fn push_mute(&self, muted: bool) {
        let (lock, cv) = &*self.state;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.pending_mute = Some(muted);
        cv.notify_one();
    }

    pub(super) fn vol_failed(&self) -> bool {
        self.vol_failed.load(Ordering::Acquire)
    }

    pub(super) fn mute_failed(&self) -> bool {
        self.mute_failed.load(Ordering::Acquire)
    }

    pub(super) fn write_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub(super) fn recently_wrote(&self, window: Duration) -> bool {
        self.last_write
            .lock()
            .ok()
            .and_then(|lw| *lw)
            .is_some_and(|t| t.elapsed() < window)
    }

    pub(super) async fn read_state(&self) -> (Option<f64>, Option<bool>) {
        if !self.has_thread() {
            return (None, None);
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        {
            let (lock, cv) = &*self.state;
            let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
            if guard.shutdown {
                return (None, None);
            }
            guard.pending_read = Some(tx);
            cv.notify_one();
        }
        tokio::time::timeout(Duration::from_secs(1), rx)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or((None, None))
    }

    pub(super) async fn flush_timeout(&self, timeout: Duration) {
        if !self.has_thread() {
            return;
        }
        let state = Arc::clone(&self.state);
        let _ = tokio::task::spawn_blocking(move || {
            let (lock, cv) = &*state;
            let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
            guard.flush_waiters += 1;
            let target = guard.flush_waiters;
            cv.notify_one();
            let deadline = Instant::now() + timeout;
            while guard.flushed_seq < target && !guard.shutdown {
                let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let (next, res) = cv.wait_timeout(guard, rem).unwrap_or_else(|p| p.into_inner());
                guard = next;
                if res.timed_out() {
                    break;
                }
            }
        })
        .await;
    }
}

impl Drop for EndpointHwWriter {
    fn drop(&mut self) {
        {
            let (lock, cv) = &*self.state;
            let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
            guard.shutdown = true;
            if let Some(reply) = guard.pending_read.take() {
                let _ = reply.send((None, None));
            }
            cv.notify_all();
        }
        let thread = self.thread.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}

pub(super) fn enumerate_wasapi_endpoints() -> Vec<(String, String)> {
    let Ok(_com) = ComGuard::init() else {
        return Vec::new();
    };
    let Ok(enumerator) = (unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }) else {
        return Vec::new();
    };
    let Ok(collection) = (unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) })
    else {
        return Vec::new();
    };
    let Ok(count) = (unsafe { collection.GetCount() }) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let Ok(device) = (unsafe { collection.Item(idx) }) else {
            continue;
        };
        let Ok(id_pwstr) = (unsafe { device.GetId() }) else {
            continue;
        };
        let id = unsafe { id_pwstr.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(id_pwstr.0 as *const c_void)) };
        if id.is_empty() {
            continue;
        }
        let label = read_friendly_name(&device).unwrap_or_else(|| id.clone());
        out.push((format!("{WASAPI_EXCLUSIVE_OUTPUT_PREFIX}{id}"), label));
    }
    out
}

pub(super) fn inspect_endpoint(endpoint_id: &str) -> Option<EndpointCaps> {
    let _com = ComGuard::init().ok()?;
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
    let wide = HSTRING::from(endpoint_id);
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }.ok()?;
    let state = unsafe { device.GetState() }.ok()?;
    if state != DEVICE_STATE_ACTIVE {
        return None;
    }
    let friendly_name = read_friendly_name(&device).unwrap_or_else(|| endpoint_id.to_owned());

    let (has_hw_volume, has_hw_mute, min_db, max_db, saved_db, saved_muted) =
        match unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
            Ok(vol) => {
                let mask = unsafe { vol.QueryHardwareSupport() }.unwrap_or(0);
                let has_vol = (mask & ENDPOINT_HARDWARE_SUPPORT_VOLUME) != 0;
                let has_mute = (mask & ENDPOINT_HARDWARE_SUPPORT_MUTE) != 0;
                let mut min_db = -60.0_f32;
                let mut max_db = 0.0_f32;
                let mut inc_db = 0.5_f32;
                let range_ok =
                    unsafe { vol.GetVolumeRange(&mut min_db, &mut max_db, &mut inc_db) }.is_ok()
                        && min_db.is_finite()
                        && max_db.is_finite()
                        && min_db < max_db;
                // Only enable hardware volume/mute when the initial state can be read cleanly,
                // so we never push a guessed 0 dB (full scale) or accidentally unmute the DAC.
                let saved_db = unsafe { vol.GetMasterVolumeLevel() }
                    .map(f64::from)
                    .ok()
                    .filter(|v| v.is_finite());
                let saved_muted = unsafe { vol.GetMute() }.map(|b| b.as_bool()).ok();
                (
                    has_vol && range_ok && saved_db.is_some(),
                    has_mute && saved_muted.is_some(),
                    f64::from(min_db),
                    f64::from(max_db),
                    saved_db,
                    saved_muted,
                )
            }
            Err(_) => (false, false, -60.0, 0.0, None, None),
        };

    Some(EndpointCaps {
        friendly_name,
        has_hw_volume,
        has_hw_mute,
        min_db,
        max_db,
        saved_db,
        saved_muted,
    })
}

fn open_endpoint_volume(endpoint_id: &str) -> Option<IAudioEndpointVolume> {
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
    let wide = HSTRING::from(endpoint_id);
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }.ok()?;
    unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }.ok()
}

fn read_friendly_name(device: &IMMDevice) -> Option<String> {
    let store: IPropertyStore = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    let prop = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }.ok()?;
    let name = prop.to_string();
    (!name.trim().is_empty()).then_some(name)
}
