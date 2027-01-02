//! Native Win32 system tray icon (`Shell_NotifyIconW`) with context menu and Explorer restart
//! (`TaskbarCreated`) recovery.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use azurose_core::platform::{
    MediaCommand, PlatformEvent, PlatformEventSender, TrayAction, TrayToggles,
};
use tracing::warn;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TrackPopupMenuEx, TranslateMessage, UnregisterClassW, WM_APP, WM_CONTEXTMENU,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR};

use crate::protocol::clamp_tooltip;

const TRAY_ICON_ID: u32 = 1;
const IDI_APP_ICON_RESOURCE: usize = 101;
const TRAY_CLASS_NAME: &str = "AzuroseTrayMessageWindow";

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_TRAY_SYNC: u32 = WM_APP + 2;
const WM_TRAY_SHUTDOWN: u32 = WM_APP + 3;

const CMD_SHOW: u32 = 1001;
const CMD_MINI: u32 = 1002;
const CMD_PLAY_PAUSE: u32 = 1003;
const CMD_NEXT: u32 = 1004;
const CMD_PREVIOUS: u32 = 1005;
const CMD_RESCAN: u32 = 1006;
const CMD_MINIMIZE_TO_TRAY: u32 = 1007;
const CMD_WATCH_FOLDERS: u32 = 1008;
const CMD_ACCENT_COVER: u32 = 1009;
const CMD_QUIT: u32 = 1010;

struct SharedTrayState {
    enabled: bool,
    title: String,
    toggles: TrayToggles,
}

struct ThreadTrayContext {
    hwnd: HWND,
    shared: Arc<Mutex<SharedTrayState>>,
    events: PlatformEventSender,
    taskbar_created_msg: u32,
    icon_added: bool,
}

thread_local! {
    static TRAY_CTX: RefCell<Option<ThreadTrayContext>> = const { RefCell::new(None) };
}

/// Owns the dedicated Win32 tray window thread (spawned lazily when tray is enabled).
pub(crate) struct TrayService {
    shared: Arc<Mutex<SharedTrayState>>,
    events: PlatformEventSender,
    hwnd_raw: Arc<Mutex<isize>>,
    shutdown_requested: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl TrayService {
    pub(crate) fn start(events: PlatformEventSender, enabled: bool) -> Self {
        let shared = Arc::new(Mutex::new(SharedTrayState {
            enabled,
            title: "Azurose".to_owned(),
            toggles: TrayToggles::default(),
        }));
        let mut service = Self {
            shared,
            events,
            hwnd_raw: Arc::new(Mutex::new(0isize)),
            shutdown_requested: Arc::new(AtomicBool::new(false)),
            thread: None,
        };
        if enabled {
            service.ensure_started();
        }
        service
    }

    fn ensure_started(&mut self) {
        if self.thread.is_some() || self.shutdown_requested.load(Ordering::SeqCst) {
            return;
        }
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
        let shared_bg = Arc::clone(&self.shared);
        let hwnd_bg = Arc::clone(&self.hwnd_raw);
        let shutdown_bg = Arc::clone(&self.shutdown_requested);
        let events = self.events.clone();
        let thread = thread::Builder::new()
            .name("azurose-win-tray".to_owned())
            .spawn(move || run_tray_thread(shared_bg, hwnd_bg, shutdown_bg, events, ready_tx))
            .ok();

        if thread.is_some() {
            let _ = ready_rx.recv_timeout(std::time::Duration::from_millis(500));
        }
        self.thread = thread;
    }

    pub(crate) fn set_title(&self, title: String) {
        if let Ok(mut s) = self.shared.lock() {
            s.title = title;
        }
        self.post(WM_TRAY_SYNC);
    }

    pub(crate) fn set_toggles(&self, toggles: TrayToggles) {
        if let Ok(mut s) = self.shared.lock() {
            s.toggles = toggles;
        }
        self.post(WM_TRAY_SYNC);
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        if let Ok(mut s) = self.shared.lock() {
            s.enabled = enabled;
        }
        if enabled && self.thread.is_none() {
            self.ensure_started();
            return;
        }
        self.post(WM_TRAY_SYNC);
    }

    pub(crate) fn shutdown(&mut self) {
        self.shutdown_requested.store(true, Ordering::SeqCst);
        self.post(WM_TRAY_SHUTDOWN);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn post(&self, msg: u32) {
        let raw = *self.hwnd_raw.lock().unwrap_or_else(|p| p.into_inner());
        if raw != 0 {
            let hwnd = HWND(raw as *mut c_void);
            unsafe {
                let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for TrayService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_tray_thread(
    shared: Arc<Mutex<SharedTrayState>>,
    hwnd_out: Arc<Mutex<isize>>,
    shutdown_requested: Arc<AtomicBool>,
    events: PlatformEventSender,
    ready: std::sync::mpsc::SyncSender<()>,
) {
    let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let hinstance = HINSTANCE(module.0);
    let class_name = HSTRING::from(TRAY_CLASS_NAME);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let window_title = HSTRING::from("Azurose Tray");
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
    }) else {
        warn!("Failed to create Windows tray helper window");
        unsafe {
            let _ = UnregisterClassW(PCWSTR(class_name.as_ptr()), hinstance);
        }
        let _ = ready.try_send(());
        return;
    };

    if let Ok(mut slot) = hwnd_out.lock() {
        *slot = hwnd.0 as isize;
    }

    let taskbar_msg_name = HSTRING::from("TaskbarCreated");
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr())) };

    TRAY_CTX.with(|cell| {
        *cell.borrow_mut() = Some(ThreadTrayContext {
            hwnd,
            shared: Arc::clone(&shared),
            events: events.clone(),
            taskbar_created_msg,
            icon_added: false,
        });
    });

    if !shutdown_requested.load(Ordering::SeqCst) {
        sync_tray_icon();
    }
    let _ = ready.try_send(());

    let mut msg = MSG::default();
    while !shutdown_requested.load(Ordering::SeqCst)
        && unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0
    {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    remove_tray_icon();
    TRAY_CTX.with(|cell| {
        *cell.borrow_mut() = None;
    });
    if let Ok(mut slot) = hwnd_out.lock() {
        *slot = 0;
    }
    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(PCWSTR(class_name.as_ptr()), hinstance);
    }
}

fn build_notify_icon_data(hwnd: HWND, title: &str) -> NOTIFYICONDATAW {
    let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let hinstance = HINSTANCE(module.0);
    let icon = unsafe { LoadIconW(hinstance, PCWSTR(IDI_APP_ICON_RESOURCE as *const u16)) }
        .or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION) })
        .unwrap_or_default();

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        ..Default::default()
    };

    let clamped = clamp_tooltip(title);
    for (dst, ch) in nid.szTip.iter_mut().take(127).zip(clamped.encode_utf16()) {
        *dst = ch;
    }
    nid
}

fn sync_tray_icon() {
    TRAY_CTX.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(ctx) = borrow.as_mut() else {
            return;
        };
        let (enabled, title) = {
            let guard = ctx.shared.lock().unwrap_or_else(|p| p.into_inner());
            (guard.enabled, guard.title.clone())
        };

        if enabled {
            let nid = build_notify_icon_data(ctx.hwnd, &title);
            if ctx.icon_added {
                let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
            } else {
                let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
                if ok {
                    ctx.icon_added = true;
                    ctx.events.send(PlatformEvent::TrayAvailable(true));
                }
            }
        } else if ctx.icon_added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: ctx.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            ctx.icon_added = false;
            ctx.events.send(PlatformEvent::TrayAvailable(false));
        }
    });
}

fn remove_tray_icon() {
    TRAY_CTX.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(ctx) = borrow.as_mut() else {
            return;
        };
        if ctx.icon_added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: ctx.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            ctx.icon_added = false;
        }
    });
}

fn show_context_menu() {
    let Some((hwnd, toggles, events)) = TRAY_CTX.with(|cell| {
        let borrow = cell.borrow();
        let ctx = borrow.as_ref()?;
        let toggles = ctx.shared.lock().unwrap_or_else(|p| p.into_inner()).toggles;
        Some((ctx.hwnd, toggles, ctx.events.clone()))
    }) else {
        return;
    };

    if hwnd.0.is_null() {
        return;
    }

    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };

    let append = |id: u32, text: &str, checked: Option<bool>| {
        let wide = HSTRING::from(text);
        let mut flags = MF_STRING;
        if let Some(is_checked) = checked {
            flags |= if is_checked { MF_CHECKED } else { MF_UNCHECKED };
        }
        let _ = unsafe { AppendMenuW(menu, flags, id as usize, PCWSTR(wide.as_ptr())) };
    };
    let separator = || {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    };

    append(CMD_SHOW, "Show Player", None);
    append(CMD_MINI, "Mini player (Ctrl+M)", None);
    separator();
    append(CMD_PLAY_PAUSE, "Play / Pause", None);
    append(CMD_NEXT, "Next", None);
    append(CMD_PREVIOUS, "Previous", None);
    separator();
    append(CMD_RESCAN, "Rescan library", None);
    append(
        CMD_MINIMIZE_TO_TRAY,
        "Minimize to tray on close",
        Some(toggles.minimize_to_tray),
    );
    append(
        CMD_WATCH_FOLDERS,
        "Watch library folders",
        Some(toggles.watch_folders),
    );
    append(
        CMD_ACCENT_COVER,
        "Accent colour from cover",
        Some(toggles.accent_from_cover),
    );
    separator();
    append(CMD_QUIT, "Exit", None);

    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let selected = unsafe {
        TrackPopupMenuEx(
            menu,
            (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        )
    };
    let _ = unsafe { PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0)) };
    let _ = unsafe { DestroyMenu(menu) };

    match selected.0 as u32 {
        CMD_SHOW => events.send(PlatformEvent::TrayAction(TrayAction::ShowWindow)),
        CMD_MINI => events.send(PlatformEvent::TrayAction(TrayAction::ToggleMiniPlayer)),
        CMD_PLAY_PAUSE => events.send(PlatformEvent::MediaCommand(MediaCommand::PlayPause)),
        CMD_NEXT => events.send(PlatformEvent::MediaCommand(MediaCommand::Next)),
        CMD_PREVIOUS => events.send(PlatformEvent::MediaCommand(MediaCommand::Previous)),
        CMD_RESCAN => events.send(PlatformEvent::TrayAction(TrayAction::RescanLibrary)),
        CMD_MINIMIZE_TO_TRAY => {
            events.send(PlatformEvent::TrayAction(TrayAction::ToggleMinimizeToTray));
        }
        CMD_WATCH_FOLDERS => {
            events.send(PlatformEvent::TrayAction(TrayAction::ToggleWatchFolders));
        }
        CMD_ACCENT_COVER => {
            events.send(PlatformEvent::TrayAction(TrayAction::ToggleAccentFromCover));
        }
        CMD_QUIT => events.send(PlatformEvent::TrayAction(TrayAction::Quit)),
        _ => {}
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY_SYNC {
        sync_tray_icon();
        return LRESULT(0);
    }
    if msg == WM_TRAY_SHUTDOWN {
        remove_tray_icon();
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    if msg == WM_TRAY_CALLBACK {
        let evt = (lparam.0 as u32) & 0xFFFF;
        if evt == WM_LBUTTONUP {
            TRAY_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow().as_ref() {
                    ctx.events
                        .send(PlatformEvent::TrayAction(TrayAction::ToggleWindow));
                }
            });
            return LRESULT(0);
        }
        if evt == WM_RBUTTONUP || evt == WM_CONTEXTMENU {
            show_context_menu();
            return LRESULT(0);
        }
    }

    let is_taskbar_created = TRAY_CTX.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(ctx) = borrow.as_mut() else {
            return false;
        };
        if ctx.taskbar_created_msg != 0 && msg == ctx.taskbar_created_msg {
            ctx.icon_added = false;
            true
        } else {
            false
        }
    });
    if is_taskbar_created {
        sync_tray_icon();
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
