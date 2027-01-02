//! Windows light/dark theme detection and live Registry change watcher.
//!
//! Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`
//! (`0` = dark, non-zero = light) and watches the key with `RegNotifyChangeKeyValue` on a
//! cancellable background thread.

use std::ffi::c_void;
use std::thread::{self, JoinHandle};

use azurose_core::platform::{PlatformEvent, PlatformEventSender};
use tracing::warn;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
    RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects,
};
use windows::core::{HSTRING, PCWSTR};

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_USE_LIGHT_THEME: &str = "AppsUseLightTheme";

/// Reads Windows' current light/dark app preference from the Registry (`None` if unreadable).
pub fn prefers_dark_from_registry() -> Option<bool> {
    let subkey = HSTRING::from(PERSONALIZE_SUBKEY);
    let value = HSTRING::from(APPS_USE_LIGHT_THEME);
    let mut light_mode: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light_mode as *mut u32).cast::<c_void>()),
            Some(&mut size),
        )
    };
    if status == ERROR_SUCCESS {
        Some(light_mode == 0)
    } else {
        None
    }
}

/// Watches `AppsUseLightTheme` for live changes and pushes `PlatformEvent::SystemColorScheme`.
pub(crate) struct ThemeWatcher {
    stop_event: isize,
    thread: Option<JoinHandle<()>>,
}

impl ThemeWatcher {
    pub(crate) fn start(events: PlatformEventSender) -> Self {
        let initial = prefers_dark_from_registry().unwrap_or(false);
        events.send(PlatformEvent::SystemColorScheme { dark: initial });

        let Ok(stop_handle) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
            return Self {
                stop_event: 0,
                thread: None,
            };
        };
        let stop_raw = stop_handle.0 as isize;
        let thread = thread::Builder::new()
            .name("azurose-win-theme".to_owned())
            .spawn(move || watch_loop(stop_raw, initial, events))
            .ok();

        if thread.is_none() {
            unsafe {
                let _ = CloseHandle(stop_handle);
            }
            return Self {
                stop_event: 0,
                thread: None,
            };
        }

        Self {
            stop_event: stop_raw,
            thread,
        }
    }

    pub(crate) fn shutdown(&mut self) {
        if self.stop_event != 0 {
            let h = HANDLE(self.stop_event as *mut c_void);
            unsafe {
                let _ = SetEvent(h);
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if self.stop_event != 0 {
            let h = HANDLE(self.stop_event as *mut c_void);
            unsafe {
                let _ = CloseHandle(h);
            }
            self.stop_event = 0;
        }
    }
}

impl Drop for ThemeWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn watch_loop(stop_raw: isize, mut last_dark: bool, events: PlatformEventSender) {
    let subkey = HSTRING::from(PERSONALIZE_SUBKEY);
    let mut key = HKEY::default();
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_NOTIFY | KEY_READ,
            &mut key,
        )
    };
    if open_status != ERROR_SUCCESS {
        warn!(status = ?open_status, "Could not open Personalize registry key for theme watch");
        return;
    }

    let Ok(reg_event) = (unsafe { CreateEventW(None, false, false, PCWSTR::null()) }) else {
        unsafe {
            let _ = RegCloseKey(key);
        }
        return;
    };

    let stop_handle = HANDLE(stop_raw as *mut c_void);
    let handles = [stop_handle, reg_event];

    loop {
        // Arm notification before reading so a change racing with the read still wakes us.
        let notify_status = unsafe {
            RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, reg_event, true)
        };
        if notify_status != ERROR_SUCCESS {
            break;
        }
        if let Some(dark) = prefers_dark_from_registry()
            && dark != last_dark
        {
            last_dark = dark;
            events.send(PlatformEvent::SystemColorScheme { dark });
        }
        let wait = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if wait == WAIT_OBJECT_0 {
            // Stop event signaled.
            break;
        }
        if wait.0 != WAIT_OBJECT_0.0 + 1 {
            break;
        }
    }

    unsafe {
        let _ = CloseHandle(reg_event);
        let _ = RegCloseKey(key);
    }
}
