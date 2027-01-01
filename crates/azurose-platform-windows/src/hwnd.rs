//! Process-wide registration of the main Flutter window HWND.
//!
//! `app/windows/runner` registers the top-level HWND right after `CreateWindow` via the C-ABI
//! hook in `azurose-bridge`. SMTC (`ISystemMediaTransportControlsInterop::GetForWindow`) and
//! modal COM file pickers read it from here.

use std::sync::atomic::{AtomicIsize, Ordering};

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Stores the top-level Flutter HWND (or `0` when the window is destroyed).
pub fn register_main_hwnd(hwnd: isize) {
    MAIN_HWND.store(hwnd, Ordering::Release);
}

/// Returns the registered top-level HWND, if a window is currently alive.
pub fn main_hwnd() -> Option<isize> {
    let raw = MAIN_HWND.load(Ordering::Acquire);
    (raw != 0).then_some(raw)
}
