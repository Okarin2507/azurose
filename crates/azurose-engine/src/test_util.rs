//! Test-only scratch app directory shared by engine unit tests.
//!
//! `azurose-core` resolves every store through one process-global app dir, so unit tests that
//! write persistence serialise on [`lock_app_dir`] and point it at a tempdir — never
//! `~/.azurose`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-unit-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create engine test temp dir");
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn lock_app_dir() -> MutexGuard<'static, ()> {
    APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Locks the process app dir and points it at a fresh tempdir. Hold the returned guard for the
/// whole test.
pub(crate) fn app_dir(label: &str) -> (MutexGuard<'static, ()>, TempDir) {
    let guard = lock_app_dir();
    let dir = TempDir::new(label);
    azurose_core::CoverPaths::set_app_dir(dir.path().to_path_buf());
    (guard, dir)
}
