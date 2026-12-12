//! The CLI's data directory.
//!
//! House rule: tests and manual runs never touch `~/.azurose`. Precedence is `--app-dir`, then
//! `$AZUROSE_APPDIR`, then a fresh directory under `$XDG_RUNTIME_DIR` (or the system temp
//! directory) that is removed when the process exits.
//!
//! A kept directory that canonicalizes to the real app dir (`~/.azurose`, `%APPDATA%\Azurose`, the
//! `CoverPaths` platform default) is refused with exit 2 unless `--allow-real-app-dir` is given:
//! a harness run must not rescan, rewrite or relisten against the owner's real library by accident.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::CliError;

/// An app directory plus whether the CLI owns (and must delete) it.
pub(crate) struct AppDir {
    path: PathBuf,
    ephemeral: bool,
}

impl AppDir {
    /// Resolves the data directory, creating it when needed.
    ///
    /// `allow_real` is `--allow-real-app-dir`; when it is false a kept directory that is the real
    /// app dir is a usage error.
    pub(crate) fn resolve(explicit: Option<&Path>, allow_real: bool) -> Result<Self, CliError> {
        let (path, ephemeral, flag) = if let Some(path) = explicit {
            (path.to_path_buf(), false, Some("--app-dir"))
        } else if let Some(path) = env::var_os("AZUROSE_APPDIR").filter(|value| !value.is_empty()) {
            (PathBuf::from(path), false, Some("AZUROSE_APPDIR"))
        } else {
            (create_ephemeral(&runtime_base())?, true, None)
        };
        if let Some(flag) = flag {
            // Check before creating: a mistyped `--app-dir ~/.azurose` must not create or touch
            // the real dir, even when it does not exist yet.
            let preliminary = canonical_loose(&path);
            if !allow_real && is_real_app_dir(&preliminary) {
                return Err(CliError::usage(real_app_dir_message(&preliminary)));
            }
            fs::create_dir_all(&path).map_err(|e| {
                CliError::usage(format!("cannot create {flag} {}: {e}", path.display()))
            })?;
        }
        let path = canonical_dir(&path)?;
        if !ephemeral && !allow_real && is_real_app_dir(&path) {
            return Err(CliError::usage(real_app_dir_message(&path)));
        }
        if ephemeral {
            restrict_permissions(&path);
        }
        Ok(Self { path, ephemeral })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Whether this directory disappears when the guard is dropped.
    pub(crate) fn is_ephemeral(&self) -> bool {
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

fn real_app_dir_message(path: &Path) -> String {
    format!(
        "{} is the real Azurose app dir; refusing to run against it.\n\
         Pass a scratch --app-dir (or $AZUROSE_APPDIR), or --allow-real-app-dir if you really mean it.",
        path.display()
    )
}

/// Canonicalizes a directory that already exists.
fn canonical_dir(path: &Path) -> Result<PathBuf, CliError> {
    fs::canonicalize(path)
        .map_err(|e| CliError::usage(format!("cannot resolve app dir {}: {e}", path.display())))
}

/// Whether `path` (already canonical) is the platform's real app dir.
///
/// Mirrors `azurose_core::CoverPaths`' default without calling `CoverPaths::app_dir()`: that
/// function returns `$AZUROSE_APPDIR` when it is set, which is exactly the value being checked.
fn is_real_app_dir(path: &Path) -> bool {
    let home = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let appdata = env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    is_real_app_dir_of(path, home.as_deref(), appdata.as_deref())
}

/// The pure form of [`is_real_app_dir`]: `~/.azurose` on every platform, plus `%APPDATA%\Azurose`
/// (the Windows default and its earlier `%USERPROFILE%\.azurose` fallback).
fn is_real_app_dir_of(path: &Path, home: Option<&Path>, appdata: Option<&Path>) -> bool {
    let home_dir = home.map(|home| home.join(".azurose"));
    let appdata_dir = appdata.map(|appdata| appdata.join("Azurose"));
    home_dir
        .into_iter()
        .chain(appdata_dir)
        .any(|real| canonical_loose(&real) == path)
}

/// Canonicalizes as much of `path` as exists; the real app dir often does not exist yet.
fn canonical_loose(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => match fs::canonicalize(parent) {
            Ok(parent) => parent.join(name),
            Err(_) => path.to_path_buf(),
        },
        _ => path.to_path_buf(),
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
fn create_ephemeral(base: &Path) -> Result<PathBuf, CliError> {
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
                return Err(CliError::engine(format!(
                    "cannot create a temporary app dir under {}: {err}",
                    base.display()
                )));
            }
        }
    }
    Err(CliError::engine(format!(
        "cannot create a unique temporary app dir under {}",
        base.display()
    )))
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

    fn scratch(label: &str) -> PathBuf {
        let base =
            env::temp_dir().join(format!("azurose-cli-appdir-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("scratch");
        base
    }

    #[test]
    fn explicit_dirs_are_created_and_kept() {
        let base = scratch("explicit");
        let dir = base.join("nested");
        {
            let app = AppDir::resolve(Some(&dir), false).expect("resolve");
            assert_eq!(app.path(), canonical_dir(&dir).unwrap());
            assert!(!app.is_ephemeral());
            assert!(dir.is_dir());
        }
        assert!(dir.is_dir(), "explicit app dirs are never deleted");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn the_real_home_and_appdata_dirs_are_recognised() {
        let base = scratch("real");
        let home = base.join("home");
        let appdata = base.join("appdata");
        fs::create_dir_all(home.join(".azurose")).expect("home dir");
        fs::create_dir_all(appdata.join("Azurose")).expect("appdata dir");
        let real_home = fs::canonicalize(home.join(".azurose")).unwrap();
        let real_appdata = fs::canonicalize(appdata.join("Azurose")).unwrap();

        assert!(is_real_app_dir_of(&real_home, Some(&home), None));
        assert!(is_real_app_dir_of(
            &real_appdata,
            Some(&home),
            Some(&appdata)
        ));
        assert!(!is_real_app_dir_of(
            &base.join("scratch"),
            Some(&home),
            Some(&appdata)
        ));
        assert!(!is_real_app_dir_of(&real_home, None, None));
        let _ = fs::remove_dir_all(&base);
    }
}
