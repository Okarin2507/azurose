//! Single-instance enforcement on Windows via a per-app-dir named mutex + overlapped named pipe.
//!
//! The primary instance holds the mutex and runs a cancellable overlapped accept loop on
//! `\\.\pipe\azurose-instance-<hash16>` with `PIPE_REJECT_REMOTE_CLIENTS`. A secondary launch
//! detects `ERROR_ALREADY_EXISTS`, connects to the pipe, writes the complete wire payload, and
//! exits before creating any window.

use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tracing::warn;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED,
    GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_GENERIC_WRITE, FILE_SHARE_NONE,
    FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, ReleaseMutex, ResetEvent, SetEvent,
    WaitForMultipleObjects,
};
use windows::core::{HSTRING, PCWSTR};

use crate::protocol::{
    MAX_WIRE_BYTES, SingleInstanceCommand, encode_launch_args, mutex_name, parse_wire_payload,
    pipe_name,
};

const SECONDARY_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Result of attempting to acquire single-instance ownership.
pub enum SingleInstanceOutcome {
    Primary(
        SingleInstanceGuard,
        mpsc::UnboundedReceiver<SingleInstanceCommand>,
    ),
    SecondaryNotified,
}

/// Keeps the single-instance mutex and named-pipe listener alive for the primary process.
pub struct SingleInstanceGuard {
    mutex_raw: isize,
    stop_event_raw: isize,
    stop: Arc<AtomicBool>,
    listener: Option<JoinHandle<()>>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if self.stop_event_raw != 0 {
            let ev = HANDLE(self.stop_event_raw as *mut c_void);
            unsafe {
                let _ = SetEvent(ev);
            }
        }
        if let Some(handle) = self.listener.take() {
            let _ = handle.join();
        }
        if self.stop_event_raw != 0 {
            let ev = HANDLE(self.stop_event_raw as *mut c_void);
            unsafe {
                let _ = CloseHandle(ev);
            }
            self.stop_event_raw = 0;
        }
        if self.mutex_raw != 0 {
            let h = HANDLE(self.mutex_raw as *mut c_void);
            unsafe {
                let _ = ReleaseMutex(h);
                let _ = CloseHandle(h);
            }
            self.mutex_raw = 0;
        }
    }
}

pub struct SingleInstance;

impl SingleInstance {
    /// Claims single-instance ownership for `app_dir`, or forwards `open_args` to the running
    /// primary instance.
    pub fn acquire(app_dir: &Path, open_args: &[String]) -> Result<SingleInstanceOutcome, String> {
        let mtx = mutex_name(app_dir);
        let pipe = pipe_name(app_dir);
        let wide_mtx = HSTRING::from(&mtx);

        let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide_mtx.as_ptr())) }
            .map_err(|e| format!("CreateMutexW failed: {e}"))?;
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

        if already_exists {
            unsafe {
                let _ = CloseHandle(handle);
            }
            let payload = encode_launch_args(open_args);
            send_to_primary(&pipe, &payload)?;
            return Ok(SingleInstanceOutcome::SecondaryNotified);
        }

        let stop_event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(|e| {
            unsafe {
                let _ = ReleaseMutex(handle);
                let _ = CloseHandle(handle);
            }
            format!("CreateEventW failed: {e}")
        })?;
        let stop_event_raw = stop_event.0 as isize;

        let (tx, rx) = mpsc::unbounded_channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let pipe_bg = pipe.clone();

        let listener = thread::Builder::new()
            .name("azurose-single-instance".to_owned())
            .spawn(move || serve_pipe(&pipe_bg, stop_event_raw, &stop_bg, tx))
            .map_err(|e| {
                unsafe {
                    let _ = CloseHandle(stop_event);
                    let _ = ReleaseMutex(handle);
                    let _ = CloseHandle(handle);
                }
                format!("failed to spawn single-instance pipe thread: {e}")
            })?;

        Ok(SingleInstanceOutcome::Primary(
            SingleInstanceGuard {
                mutex_raw: handle.0 as isize,
                stop_event_raw,
                stop,
                listener: Some(listener),
            },
            rx,
        ))
    }
}

fn serve_pipe(
    pipe_path: &str,
    stop_event_raw: isize,
    stop: &AtomicBool,
    tx: mpsc::UnboundedSender<SingleInstanceCommand>,
) {
    let Ok(io_event) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
        warn!("CreateEventW failed for single-instance overlapped I/O");
        return;
    };
    let stop_event = HANDLE(stop_event_raw as *mut c_void);
    let wide_pipe = HSTRING::from(pipe_path);

    while !stop.load(Ordering::Acquire) {
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide_pipe.as_ptr()),
                PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                4,
                0,
                MAX_WIRE_BYTES as u32,
                0,
                None,
            )
        };
        if pipe == INVALID_HANDLE_VALUE || pipe.is_invalid() {
            warn!("CreateNamedPipeW failed; stopping single-instance listener");
            break;
        }

        let connected = connect_overlapped(pipe, io_event, stop_event);
        if connected && !stop.load(Ordering::Acquire) {
            let payload = read_pipe_bounded(pipe, io_event, stop_event, stop);
            if let Some(cmd) = parse_wire_payload(&payload)
                && tx.send(cmd).is_err()
            {
                unsafe {
                    let _ = DisconnectNamedPipe(pipe);
                    let _ = CloseHandle(pipe);
                }
                break;
            }
        }

        unsafe {
            let _ = DisconnectNamedPipe(pipe);
            let _ = CloseHandle(pipe);
        }
    }

    unsafe {
        let _ = CloseHandle(io_event);
    }
}

fn cancel_and_wait_overlapped(pipe: HANDLE, ov: &OVERLAPPED) {
    unsafe {
        let _ = CancelIoEx(pipe, Some(ov));
        let mut transferred = 0u32;
        let _ = GetOverlappedResult(pipe, ov, &mut transferred, true);
    }
}

fn connect_overlapped(pipe: HANDLE, io_event: HANDLE, stop_event: HANDLE) -> bool {
    let _ = unsafe { ResetEvent(io_event) };
    let mut ov = OVERLAPPED {
        hEvent: io_event,
        ..Default::default()
    };
    match unsafe { ConnectNamedPipe(pipe, Some(&mut ov)) } {
        Ok(()) => true,
        Err(_) => {
            let err = unsafe { GetLastError() };
            if err == ERROR_PIPE_CONNECTED {
                return true;
            }
            if err != ERROR_IO_PENDING {
                return false;
            }
            let handles = [stop_event, io_event];
            let wait = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            if wait.0 == WAIT_OBJECT_0.0 + 1 {
                let mut transferred = 0u32;
                unsafe { GetOverlappedResult(pipe, &ov, &mut transferred, false) }.is_ok()
            } else {
                // Stop signaled or WaitForMultipleObjects failed: cancel and wait before
                // popping stack `ov`.
                cancel_and_wait_overlapped(pipe, &ov);
                false
            }
        }
    }
}

fn read_pipe_bounded(
    pipe: HANDLE,
    io_event: HANDLE,
    stop_event: HANDLE,
    stop: &AtomicBool,
) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let handles = [stop_event, io_event];
    while buf.len() < MAX_WIRE_BYTES && !stop.load(Ordering::Acquire) {
        let remaining = (MAX_WIRE_BYTES - buf.len()).min(chunk.len());
        let _ = unsafe { ResetEvent(io_event) };
        let mut ov = OVERLAPPED {
            hEvent: io_event,
            ..Default::default()
        };
        // Per Win32 overlapped ReadFile rules, pass None for lpNumberOfBytesRead and obtain the
        // transferred byte count via GetOverlappedResult.
        match unsafe { ReadFile(pipe, Some(&mut chunk[..remaining]), None, Some(&mut ov)) } {
            Ok(()) => {
                let mut transferred = 0u32;
                if unsafe { GetOverlappedResult(pipe, &ov, &mut transferred, false) }.is_err()
                    || transferred == 0
                {
                    break;
                }
                buf.extend_from_slice(&chunk[..transferred as usize]);
            }
            Err(_) => {
                let err = unsafe { GetLastError() };
                if err == ERROR_BROKEN_PIPE || err != ERROR_IO_PENDING {
                    break;
                }
                let wait = unsafe { WaitForMultipleObjects(&handles, false, 2_000) };
                if wait.0 != WAIT_OBJECT_0.0 + 1 {
                    cancel_and_wait_overlapped(pipe, &ov);
                    break;
                }
                let mut transferred = 0u32;
                if unsafe { GetOverlappedResult(pipe, &ov, &mut transferred, false) }.is_err()
                    || transferred == 0
                {
                    break;
                }
                buf.extend_from_slice(&chunk[..transferred as usize]);
            }
        }
    }
    buf
}

fn send_to_primary(pipe_path: &str, payload: &[u8]) -> Result<(), String> {
    let wide = HSTRING::from(pipe_path);
    let deadline = Instant::now() + SECONDARY_CONNECT_TIMEOUT;
    loop {
        match unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        } {
            Ok(handle) => {
                let write_res = write_all_pipe(handle, payload);
                unsafe {
                    let _ = FlushFileBuffers(handle);
                    let _ = CloseHandle(handle);
                }
                return write_res;
            }
            Err(err) => {
                let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                    return Err(format!("timed out connecting to primary pipe: {err}"));
                };
                let wait_ms = rem.as_millis().clamp(50, 500) as u32;
                let waited = unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), wait_ms) }.as_bool();
                if !waited {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }
}

fn write_all_pipe(handle: HANDLE, mut remaining: &[u8]) -> Result<(), String> {
    while !remaining.is_empty() {
        let mut written = 0u32;
        unsafe { WriteFile(handle, Some(remaining), Some(&mut written), None) }
            .map_err(|e| format!("WriteFile to primary pipe failed: {e}"))?;
        if written == 0 {
            return Err("WriteFile to primary pipe wrote 0 bytes".to_owned());
        }
        remaining = &remaining[written as usize..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_receives_forwarded_uris_from_secondary() {
        let dir = std::env::temp_dir().join(format!(
            "azurose-si-win-test-{}",
            std::process::id()
        ));
        let outcome = SingleInstance::acquire(&dir, &[]).expect("primary acquire");
        let SingleInstanceOutcome::Primary(_guard, mut rx) = outcome else {
            panic!("expected primary");
        };

        let second = SingleInstance::acquire(
            &dir,
            &[r"C:\Music\track1.flac".to_owned(), r"D:\a.mp3".to_owned()],
        )
        .expect("secondary acquire");
        assert!(matches!(second, SingleInstanceOutcome::SecondaryNotified));

        let cmd = rx.blocking_recv().expect("forwarded command");
        assert_eq!(
            cmd,
            SingleInstanceCommand::OpenUris(vec![
                r"C:\Music\track1.flac".to_owned(),
                r"D:\a.mp3".to_owned(),
            ])
        );
    }
}
