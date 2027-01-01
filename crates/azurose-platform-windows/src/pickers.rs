//! Native Windows COM file and folder dialogs (`IFileOpenDialog` / `IFileSaveDialog`).
//!
//! Mirrors the Linux XDG Portal picker surface in `azurose-platform-linux` without external
//! Flutter plugins (D-34 #4 / O-06). Every dialog runs on a blocking STA thread and strips
//! `\\?\` verbatim prefixes from returned paths.

use std::ffi::c_void;
use std::fmt;
use std::path::PathBuf;

use azurose_core::paths::strip_windows_verbatim;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
    FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
    IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR};

/// Error returned by [`pick_music_folders`], matching `azurose-platform-linux::FolderPickError`.
#[derive(Debug, Clone)]
pub struct FolderPickError {
    unavailable: bool,
    message: String,
}

impl FolderPickError {
    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }
}

impl fmt::Display for FolderPickError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for FolderPickError {}

struct StaGuard {
    should_uninit: bool,
}

impl StaGuard {
    fn init() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(format!(
                "CoInitializeEx failed: {}",
                windows::core::Error::from(hr)
            ))
        }
    }
}

impl Drop for StaGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn owner_hwnd() -> HWND {
    // Pass a null owner because the dialog runs on its own STA thread; cross-thread modal
    // ownership of the Flutter UI HWND can deadlock Win32 message dispatch.
    HWND::default()
}

fn shell_item_path(item: &IShellItem) -> Option<PathBuf> {
    let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    let text = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0 as *const c_void)) };
    text.filter(|s| !s.is_empty())
        .map(|s| strip_windows_verbatim(&PathBuf::from(s)))
}

struct OwnedFilters {
    backing: Vec<(Vec<u16>, Vec<u16>)>,
}

impl OwnedFilters {
    fn new(specs: &[(&str, &str)]) -> Self {
        let backing = specs
            .iter()
            .map(|(name, pattern)| {
                let n: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
                let p: Vec<u16> = pattern.encode_utf16().chain(std::iter::once(0)).collect();
                (n, p)
            })
            .collect();
        Self { backing }
    }

    fn as_raw(&self) -> Vec<COMDLG_FILTERSPEC> {
        self.backing
            .iter()
            .map(|(n, p)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(n.as_ptr()),
                pszSpec: PCWSTR(p.as_ptr()),
            })
            .collect()
    }
}

fn open_dialog_sync(
    title: &str,
    folders: bool,
    multiple: bool,
    filters: &[(&str, &str)],
) -> Result<Vec<PathBuf>, String> {
    let _sta = StaGuard::init()?;
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("Failed to create Windows file dialog: {e}"))?;

    let mut options = unsafe { dialog.GetOptions() }
        .map_err(|e| format!("IFileOpenDialog::GetOptions failed: {e}"))?;
    options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
    if folders {
        options |= FOS_PICKFOLDERS;
    } else {
        options |= FOS_FILEMUSTEXIST;
    }
    if multiple {
        options |= FOS_ALLOWMULTISELECT;
    }
    unsafe { dialog.SetOptions(options) }
        .map_err(|e| format!("IFileOpenDialog::SetOptions failed: {e}"))?;

    let wide_title = HSTRING::from(title);
    let _ = unsafe { dialog.SetTitle(PCWSTR(wide_title.as_ptr())) };

    let owned_filters = OwnedFilters::new(filters);
    if !filters.is_empty() {
        let raw_specs = owned_filters.as_raw();
        let _ = unsafe { dialog.SetFileTypes(&raw_specs) };
    }

    match unsafe { dialog.Show(owner_hwnd()) } {
        Ok(()) => {}
        Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => return Ok(Vec::new()),
        Err(err) => return Err(format!("Windows file dialog failed: {err}")),
    }

    let mut out = Vec::new();
    if multiple {
        let items = unsafe { dialog.GetResults() }
            .map_err(|e| format!("IFileOpenDialog::GetResults failed: {e}"))?;
        let count = unsafe { items.GetCount() }.unwrap_or(0);
        for idx in 0..count {
            if let Ok(item) = unsafe { items.GetItemAt(idx) }
                && let Some(path) = shell_item_path(&item)
            {
                out.push(path);
            }
        }
    } else if let Ok(item) = unsafe { dialog.GetResult() }
        && let Some(path) = shell_item_path(&item)
    {
        out.push(path);
    }
    Ok(out)
}

fn save_dialog_sync(
    title: &str,
    suggested_name: &str,
    default_ext: &str,
    filters: &[(&str, &str)],
) -> Result<Option<PathBuf>, String> {
    let _sta = StaGuard::init()?;
    let dialog: IFileSaveDialog =
        unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("Failed to create Windows save dialog: {e}"))?;

    let mut options = unsafe { dialog.GetOptions() }
        .map_err(|e| format!("IFileSaveDialog::GetOptions failed: {e}"))?;
    options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT;
    unsafe { dialog.SetOptions(options) }
        .map_err(|e| format!("IFileSaveDialog::SetOptions failed: {e}"))?;

    let wide_title = HSTRING::from(title);
    let _ = unsafe { dialog.SetTitle(PCWSTR(wide_title.as_ptr())) };

    if !suggested_name.is_empty() {
        let wide_name = HSTRING::from(suggested_name);
        let _ = unsafe { dialog.SetFileName(PCWSTR(wide_name.as_ptr())) };
    }
    if !default_ext.is_empty() {
        let wide_ext = HSTRING::from(default_ext);
        let _ = unsafe { dialog.SetDefaultExtension(PCWSTR(wide_ext.as_ptr())) };
    }

    let owned_filters = OwnedFilters::new(filters);
    if !filters.is_empty() {
        let raw_specs = owned_filters.as_raw();
        let _ = unsafe { dialog.SetFileTypes(&raw_specs) };
    }

    match unsafe { dialog.Show(owner_hwnd()) } {
        Ok(()) => {}
        Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
        Err(err) => return Err(format!("Windows save dialog failed: {err}")),
    }

    let item = unsafe { dialog.GetResult() }
        .map_err(|e| format!("IFileSaveDialog::GetResult failed: {e}"))?;
    Ok(shell_item_path(&item))
}

async fn run_picker<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    // Always run COM shell dialogs on a fresh STA thread rather than a reused tokio blocking
    // thread (which may already be initialized MTA for COM/WASAPI).
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("azurose-win-picker".to_owned())
        .spawn(move || {
            let _ = tx.send(f());
        })
        .map_err(|e| format!("failed to spawn picker thread: {e}"))?;
    rx.await
        .map_err(|_| "picker thread exited without returning a result".to_owned())?
}

pub async fn pick_music_folders() -> Result<Vec<PathBuf>, FolderPickError> {
    run_picker(|| open_dialog_sync("Choose music folders", true, true, &[]))
        .await
        .map_err(|message| FolderPickError {
            unavailable: message.contains("CoCreateInstance")
                || message.contains("CoInitializeEx")
                || message.contains("Failed to create"),
            message,
        })
}

pub async fn pick_music_files() -> Result<Vec<PathBuf>, String> {
    run_picker(|| {
        open_dialog_sync(
            "Choose music files",
            false,
            true,
            &[
                (
                    "Audio files",
                    "*.flac;*.mp3;*.m4a;*.aac;*.ogg;*.oga;*.opus;*.wav;*.aiff;*.aif;*.wv;*.ape;*.mpc;*.dsf;*.dff;*.wma",
                ),
                ("All files", "*.*"),
            ],
        )
    })
    .await
}

pub async fn pick_cover_image() -> Result<Option<PathBuf>, String> {
    let mut paths = run_picker(|| {
        open_dialog_sync(
            "Choose cover image",
            false,
            false,
            &[("Images", "*.jpg;*.jpeg;*.png;*.webp"), ("All files", "*.*")],
        )
    })
    .await?;
    Ok(paths.pop())
}

pub async fn pick_playlist_import_file() -> Result<Option<PathBuf>, String> {
    let mut paths = run_picker(|| {
        open_dialog_sync(
            "Import playlist or backup",
            false,
            false,
            &[
                ("Playlists and backups", "*.m3u;*.m3u8;*.zip"),
                ("All files", "*.*"),
            ],
        )
    })
    .await?;
    Ok(paths.pop())
}

pub async fn pick_playlist_export_file(
    suggested_name: String,
    is_zip: bool,
) -> Result<Option<PathBuf>, String> {
    run_picker(move || {
        if is_zip {
            save_dialog_sync(
                "Export backup archive",
                &suggested_name,
                "zip",
                &[("ZIP archive", "*.zip"), ("All files", "*.*")],
            )
        } else {
            save_dialog_sync(
                "Export playlist",
                &suggested_name,
                "m3u8",
                &[("M3U8 playlist", "*.m3u8;*.m3u"), ("All files", "*.*")],
            )
        }
    })
    .await
}

pub async fn pick_listen_history_files() -> Result<Vec<PathBuf>, String> {
    run_picker(|| {
        open_dialog_sync(
            "Import listening history",
            false,
            true,
            &[
                ("History files", "*.json;*.csv;*.jsonl;*.zip"),
                ("All files", "*.*"),
            ],
        )
    })
    .await
}

pub async fn pick_listen_export_file(
    suggested_name: String,
    csv: bool,
) -> Result<Option<PathBuf>, String> {
    run_picker(move || {
        if csv {
            save_dialog_sync(
                "Export listening history (CSV)",
                &suggested_name,
                "csv",
                &[("CSV file", "*.csv"), ("All files", "*.*")],
            )
        } else {
            save_dialog_sync(
                "Export listening history (JSON)",
                &suggested_name,
                "json",
                &[("JSON file", "*.json"), ("All files", "*.*")],
            )
        }
    })
    .await
}

pub async fn pick_peq_import_file() -> Result<Option<PathBuf>, String> {
    let mut paths = run_picker(|| {
        open_dialog_sync(
            "Import parametric EQ profile",
            false,
            false,
            &[
                ("PEQ profiles", "*.txt;*.json"),
                ("All files", "*.*"),
            ],
        )
    })
    .await?;
    Ok(paths.pop())
}

pub async fn pick_peq_export_file(suggested_name: String) -> Result<Option<PathBuf>, String> {
    run_picker(move || {
        save_dialog_sync(
            "Export parametric EQ profile",
            &suggested_name,
            "txt",
            &[
                ("Equalizer APO profile", "*.txt"),
                ("JSON file", "*.json"),
                ("All files", "*.*"),
            ],
        )
    })
    .await
}
