//! The CLI's data directory.
//!
//! House rule: tests and manual runs never touch `~/.azurose`. The CLI therefore never uses the
//! platform default. Precedence is `--app-dir`, then `$AZUROSE_APPDIR`, then a fresh directory
//! under `$XDG_RUNTIME_DIR` (or the system temp directory) that is removed when the process exits.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// An app directory plus whether the CLI owns (and must delete) it.
pub struct AppDir {
    path: PathBuf,
    ephemeral: bool,
}

impl AppDir {
    /// Resolves the data directory, creating it when needed.
    pub fn resolve(explicit: Option<&Path>) -> Result<Self, String> {
        if let Some(path) = explicit {
            fs::create_dir_all(path)
                .map_err(|e| format!("cannot create --app-dir {}: {e}", path.display()))?;
            return Ok(Self {
                path: path.to_path_buf(),
                ephemeral: false,
            });
        }
        if let Some(path) = env::var_os("AZUROSE_APPDIR").filter(|value| !value.is_empty()) {
            let path = PathBuf::from(path);
            fs::create_dir_all(&path)
                .map_err(|e| format!("cannot create AZUROSE_APPDIR {}: {e}", path.display()))?;
            return Ok(Self {
                path,
                ephemeral: false,
            });
        }
        let base = runtime_base();
        let path = create_ephemeral(&base)?;
        Ok(Self {
            path,
            ephemeral: true,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether this directory disappears when the guard is dropped.
    pub fn is_ephemeral(&self) -> bool {
        self.ephemeral
    }
}

impl Drop for AppDir {
    fn drop(&mut self) {
        if self.ephemeral {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// `$XDG_RUNTIME_DIR` when it is a usable directory, else the system temp directory.
fn runtime_base() -> PathBuf {
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return path;
        }
    }
    env::temp_dir()
}

/// Creates a unique `azurose-cli-<pid>-<nanos>-<n>` directory under `base`.
///
/// `create_dir` (not `create_dir_all`) makes the naming race-free: a collision is retried instead
/// of reusing somebody else's directory.
fn create_ephemeral(base: &Path) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for attempt in 0..64 {
        let candidate = base.join(format!(
            "azurose-cli-{}-{nanos}-{attempt}",
            std::process::id()
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => {
                restrict_permissions(&candidate);
                return Ok(candidate);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(format!(
                    "cannot create a temporary app dir under {}: {err}",
                    base.display()
                ));
            }
        }
    }
    Err(format!(
        "cannot create a unique temporary app dir under {}",
        base.display()
    ))
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_dirs_are_created_and_kept() {
        let base = env::temp_dir().join(format!("azurose-cli-appdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("nested");
        {
            let app = AppDir::resolve(Some(&dir)).expect("resolve");
            assert_eq!(app.path(), dir);
            assert!(!app.is_ephemeral());
            assert!(dir.is_dir());
        }
        assert!(dir.is_dir(), "explicit app dirs are never deleted");
        let _ = fs::remove_dir_all(&base);
    }
}
