//! Detects Linux browsers whose cookies `yt-dlp --cookies-from-browser` can read, plus the
//! desktop default browser, so the account UI can offer one-click sign-in.
//!
//! Detection only checks that profile directories exist; it never opens cookie databases.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

#[cfg(target_os = "linux")]
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::ffi::OsString;
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::AtomicBool;
#[cfg(target_os = "linux")]
use std::io::{BufReader, Read};
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
#[cfg(target_os = "linux")]
use std::process::Stdio;
#[cfg(target_os = "linux")]
use std::sync::atomic::Ordering;
#[cfg(target_os = "linux")]
use std::time::Instant;

pub use crate::ytm::shared::{BrowserDetection, BrowserInstall, YtmBrowser, YtmBrowserSource};

#[cfg(target_os = "linux")]
const XDG_SETTINGS_TIMEOUT: Duration = Duration::from_secs(2);
#[cfg(target_os = "linux")]
const KEYRING_PROBE_TIMEOUT: Duration = Duration::from_millis(1500);
const MAX_PROFILE_SCAN_ENTRIES: usize = 512;

/// Everything known about one browser, in one place.
struct BrowserSpec {
    browser: YtmBrowser,
    /// Legacy profile roots relative to `$HOME`.
    native_home: &'static [&'static str],
    /// Native profile roots relative to `$XDG_CONFIG_HOME` (and `$HOME/.config` fallback).
    native_config: &'static [&'static str],
    /// Flatpak app id and candidate profile roots inside `~/.var/app/<id>/`.
    flatpak: &'static [(&'static str, &'static [&'static str])],
    /// Snap profile roots relative to `~/snap/` and `~/.snap/data/`.
    snap: &'static [&'static str],
    /// Lowercase substrings of a `.desktop` id that identify this browser; the longest match
    /// across all specs wins, so `google-chrome-beta` beats `chrome`.
    desktop_ids: &'static [&'static str],
    /// `yt-dlp` knows this browser's default profile folder, so a source without a profile
    /// root can be read by name alone.
    ytdlp_default_folder: bool,
}

const fn spec(
    browser: YtmBrowser,
    native_home: &'static [&'static str],
    native_config: &'static [&'static str],
    flatpak: &'static [(&'static str, &'static [&'static str])],
    snap: &'static [&'static str],
    desktop_ids: &'static [&'static str],
    ytdlp_default_folder: bool,
) -> BrowserSpec {
    BrowserSpec {
        browser,
        native_home,
        native_config,
        flatpak,
        snap,
        desktop_ids,
        ytdlp_default_folder,
    }
}

const BROWSERS: &[BrowserSpec] = &[
    spec(
        YtmBrowser::Brave,
        &[],
        &["BraveSoftware/Brave-Browser"],
        &[("com.brave.Browser", &["config/BraveSoftware/Brave-Browser"])],
        &[
            "brave/current/.config/BraveSoftware/Brave-Browser",
            "brave/common/.config/BraveSoftware/Brave-Browser",
        ],
        &["brave"],
        true,
    ),
    spec(
        YtmBrowser::BraveOrigin,
        &[],
        &["BraveSoftware/Brave-Origin"],
        &[],
        &[],
        &["brave-origin", "brave.origin"],
        false,
    ),
    spec(
        YtmBrowser::BraveBeta,
        &[],
        &["BraveSoftware/Brave-Browser-Beta"],
        &[],
        &[],
        &["brave-browser-beta", "brave-beta", "brave.browser.beta"],
        false,
    ),
    spec(
        YtmBrowser::BraveNightly,
        &[],
        &["BraveSoftware/Brave-Browser-Nightly"],
        &[],
        &[],
        &[
            "brave-browser-nightly",
            "brave-nightly",
            "brave.browser.nightly",
        ],
        false,
    ),
    spec(
        YtmBrowser::Chrome,
        &[],
        &["google-chrome"],
        &[("com.google.Chrome", &["config/google-chrome"])],
        &[],
        &["chrome"],
        true,
    ),
    spec(
        YtmBrowser::ChromeBeta,
        &[],
        &["google-chrome-beta"],
        &[],
        &[],
        &["chrome-beta"],
        false,
    ),
    spec(
        YtmBrowser::ChromeDev,
        &[],
        &["google-chrome-unstable"],
        &[("com.google.ChromeDev", &["config/google-chrome-unstable"])],
        &[],
        &["chrome-unstable", "chromedev", "chrome-dev"],
        false,
    ),
    spec(
        YtmBrowser::ChromeCanary,
        &[],
        &["google-chrome-canary"],
        &[],
        &[],
        &["chrome-canary"],
        false,
    ),
    spec(
        YtmBrowser::Chromium,
        &[],
        &["chromium"],
        &[
            ("org.chromium.Chromium", &["config/chromium"]),
            (
                "io.github.ungoogled_software.ungoogled_chromium",
                &["config/chromium"],
            ),
        ],
        &[
            "chromium/common/chromium",
            "chromium/current/.config/chromium",
        ],
        &["chromium"],
        true,
    ),
    spec(
        YtmBrowser::Edge,
        &[],
        &["microsoft-edge"],
        &[("com.microsoft.Edge", &["config/microsoft-edge"])],
        &[],
        &["microsoft-edge", "microsoft.edge"],
        true,
    ),
    spec(
        YtmBrowser::EdgeBeta,
        &[],
        &["microsoft-edge-beta"],
        &[],
        &[],
        &["microsoft-edge-beta"],
        false,
    ),
    spec(
        YtmBrowser::EdgeDev,
        &[],
        &["microsoft-edge-dev"],
        &[("com.microsoft.EdgeDev", &["config/microsoft-edge-dev"])],
        &[],
        &["microsoft-edge-dev", "microsoft.edgedev", "edgedev"],
        false,
    ),
    spec(
        YtmBrowser::Opera,
        &[],
        &["opera"],
        &[("com.opera.Opera", &["config/opera"])],
        &["opera/current/.config/opera", "opera/common/.config/opera"],
        &["opera"],
        true,
    ),
    spec(
        YtmBrowser::OperaBeta,
        &[],
        &["opera-beta"],
        &[],
        &[
            "opera-beta/current/.config/opera-beta",
            "opera-beta/common/.config/opera-beta",
        ],
        &["opera-beta"],
        false,
    ),
    spec(
        YtmBrowser::OperaDeveloper,
        &[],
        &["opera-developer"],
        &[],
        &[
            "opera-developer/current/.config/opera-developer",
            "opera-developer/common/.config/opera-developer",
        ],
        &["opera-developer"],
        false,
    ),
    spec(
        YtmBrowser::Vivaldi,
        &[],
        &["vivaldi"],
        &[("com.vivaldi.Vivaldi", &["config/vivaldi"])],
        &[
            "vivaldi/current/.config/vivaldi",
            "vivaldi/common/.config/vivaldi",
        ],
        &["vivaldi"],
        true,
    ),
    spec(
        YtmBrowser::VivaldiSnapshot,
        &[],
        &["vivaldi-snapshot"],
        &[],
        &[],
        &["vivaldi-snapshot"],
        false,
    ),
    spec(
        YtmBrowser::Whale,
        &[],
        &["naver-whale"],
        &[],
        &[],
        &["naver-whale", "whale"],
        true,
    ),
    spec(
        YtmBrowser::Firefox,
        &[".mozilla/firefox"],
        &["mozilla/firefox"],
        &[(
            "org.mozilla.firefox",
            &[".mozilla/firefox", "config/mozilla/firefox"],
        )],
        &[
            "firefox/common/.mozilla/firefox",
            "firefox/common/.config/mozilla/firefox",
        ],
        &["firefox"],
        true,
    ),
    spec(
        YtmBrowser::Zen,
        &[".zen"],
        &["zen"],
        &[("app.zen_browser.zen", &[".zen", "config/zen", "zen"])],
        &[],
        &[
            "zen.desktop",
            "zen-browser",
            "zen_browser",
            "zen-beta",
            "zen-twilight",
        ],
        false,
    ),
    spec(
        YtmBrowser::LibreWolf,
        &[".librewolf"],
        &["librewolf/librewolf", "librewolf"],
        &[(
            "io.gitlab.librewolf-community",
            &[".librewolf", "config/librewolf/librewolf", "config/librewolf"],
        )],
        &[],
        &["librewolf"],
        false,
    ),
    spec(
        YtmBrowser::Floorp,
        &[".floorp"],
        &["floorp"],
        &[("one.ablaze.floorp", &[".floorp", "config/floorp"])],
        &[],
        &["floorp"],
        false,
    ),
    spec(
        YtmBrowser::Waterfox,
        &[".waterfox"],
        &["waterfox"],
        &[("net.waterfox.waterfox", &[".waterfox", "config/waterfox"])],
        &[],
        &["waterfox"],
        false,
    ),
];

fn spec_of(browser: YtmBrowser) -> Option<&'static BrowserSpec> {
    BROWSERS.iter().find(|s| s.browser == browser)
}

/// Resolves `$XDG_CONFIG_HOME` per the XDG Base Directory spec (non-empty absolute path),
/// falling back to `$HOME/.config`.
pub(crate) fn xdg_config_home(home: &Path, xdg_env: Option<&OsStr>) -> PathBuf {
    if let Some(val) = xdg_env
        && !val.is_empty()
    {
        let p = Path::new(val);
        if p.is_absolute() {
            return p.to_path_buf();
        }
    }
    home.join(".config")
}

fn config_home_dir() -> Option<PathBuf> {
    let home = home_dir()?;
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    Some(xdg_config_home(&home, xdg.as_deref()))
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    let meta = std::fs::metadata(path).ok()?;
    meta.is_file()
        .then(|| meta.modified().unwrap_or(SystemTime::UNIX_EPOCH))
}

fn chromium_db_mtime(dir: &Path) -> Option<SystemTime> {
    let direct = file_mtime(&dir.join("Cookies"));
    let network = file_mtime(&dir.join("Network/Cookies"));
    match (direct, network) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}

fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for entry in rd.take(MAX_PROFILE_SCAN_ENTRIES).flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        }
    }
    dirs
}

/// Finds browser profile directories under `root` that contain a cookie database
/// (`Cookies` / `Network/Cookies` for Chromium, `cookies.sqlite` for Firefox), sorted
/// newest-first by database mtime. Stat-only: never opens cookie databases.
fn profile_cookie_dbs(root: &Path, chromium: bool) -> Vec<(PathBuf, SystemTime)> {
    let mut found: Vec<(PathBuf, SystemTime)> = Vec::new();
    let mut record = |dir: PathBuf, mtime: SystemTime| {
        if let Some((_, existing)) = found.iter_mut().find(|(d, _)| *d == dir) {
            if mtime > *existing {
                *existing = mtime;
            }
        } else {
            found.push((dir, mtime));
        }
    };

    if chromium {
        if let Some(t) = chromium_db_mtime(root) {
            record(root.to_path_buf(), t);
        }
        for sub in child_dirs(root) {
            if let Some(t) = chromium_db_mtime(&sub) {
                record(sub, t);
            }
        }
    } else {
        if let Some(t) = file_mtime(&root.join("cookies.sqlite")) {
            record(root.to_path_buf(), t);
        }
        for sub in child_dirs(root) {
            if let Some(t) = file_mtime(&sub.join("cookies.sqlite")) {
                record(sub, t);
            }
        }
        let profiles_dir = root.join("Profiles");
        if profiles_dir.is_dir() {
            for sub in child_dirs(&profiles_dir) {
                if let Some(t) = file_mtime(&sub.join("cookies.sqlite")) {
                    record(sub, t);
                }
            }
        }
    }

    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found
}

/// Returns secondary profile directories under `source.profile_root` (newest first, skipping
/// the newest one that `yt-dlp` already reads from `profile_root`).
#[cfg(target_os = "linux")]
pub(crate) fn extra_profile_dirs(source: &YtmBrowserSource) -> Vec<PathBuf> {
    let Some(root) = source.profile_root.as_deref() else {
        return Vec::new();
    };
    profile_cookie_dbs(root, source.browser.is_chromium_based())
        .into_iter()
        .skip(1)
        .map(|(dir, _)| dir)
        .filter(|dir| dir != root)
        .take(4)
        .collect()
}

/// Picks one profile root among the existing candidates. A candidate that contains another
/// existing candidate is dropped (`~/.config/librewolf` is only the parent of
/// `~/.config/librewolf/librewolf`); of the rest, candidates containing a cookie database win
/// over empty directories, ordered by newest cookie database mtime (falling back to directory
/// mtime when none has a database), ties going to the earlier (legacy) entry.
fn pick_root(candidates: &[PathBuf], chromium: bool) -> Option<PathBuf> {
    let mut existing: Vec<PathBuf> = Vec::new();
    for path in candidates {
        if path.is_dir() && !existing.contains(path) {
            existing.push(path.clone());
        }
    }
    let mut best: Option<((bool, SystemTime), PathBuf)> = None;
    for path in &existing {
        if existing.iter().any(|o| o != path && o.starts_with(path)) {
            continue;
        }
        let score =
            if let Some((_, db_mtime)) = profile_cookie_dbs(path, chromium).into_iter().next() {
                (true, db_mtime)
            } else {
                let dir_mtime = path
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                (false, dir_mtime)
            };
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, path.clone()));
        }
    }
    best.map(|(_, p)| p)
}

/// The single `--cookies-from-browser` argument: `name[+keyring][:/abs/profile]`.
pub fn cookies_from_browser_arg(
    source: &YtmBrowserSource,
    keyring: Option<&str>,
) -> Result<String, String> {
    cookies_from_browser_arg_in(
        source,
        keyring,
        home_dir().as_deref(),
        config_home_dir().as_deref(),
    )
}

fn cookies_from_browser_arg_in(
    source: &YtmBrowserSource,
    keyring: Option<&str>,
    home: Option<&Path>,
    config_home: Option<&Path>,
) -> Result<String, String> {
    let name = match keyring {
        Some(k) if source.browser.is_chromium_based() => {
            format!("{}+{k}", source.browser.ytdlp_name())
        }
        _ => source.browser.ytdlp_name().to_owned(),
    };
    let Some(root) = source.profile_root.as_deref() else {
        // Plain `brave` reads Brave-Browser, never Brave Origin's own profile, and plain
        // `firefox` never a fork's: only browsers with a yt-dlp default folder may go bare.
        if !spec_of(source.browser).is_some_and(|s| s.ytdlp_default_folder) {
            return Err(format!("{} profile folder was not found", source.browser.label()));
        }
        return Ok(name);
    };
    let Some(text) = root.to_str() else {
        return Err("Browser profile path is not valid UTF-8".to_owned());
    };
    // `::` starts a Firefox container in yt-dlp's syntax; surrounding whitespace is
    // trimmed by its parser. Reject both and parent traversal instead of passing an ambiguous argument.
    if !root.is_absolute()
        || root.components().any(|c| matches!(c, Component::ParentDir))
        || text.contains("::")
        || text.trim() != text
    {
        return Err("Browser profile path is not usable".to_owned());
    }
    let in_home = home.is_none_or(|h| root.starts_with(h));
    let in_config = config_home.is_some_and(|c| root.starts_with(c));
    if !in_home && !in_config {
        return Err("Browser profile path is outside the home directory".to_owned());
    }
    if !root.is_dir() {
        return Err(format!(
            "{} profile folder no longer exists",
            source.label()
        ));
    }
    Ok(format!("{name}:{text}"))
}

/// The parts of the desktop environment `yt-dlp` looks at to pick a keyring.
#[derive(Debug, Default, Clone)]
pub struct DesktopEnv {
    pub xdg_current_desktop: Option<String>,
    pub desktop_session: Option<String>,
    pub gnome_desktop_session_id: bool,
    pub kde_full_session: bool,
    pub kde_session_version: Option<String>,
}

#[cfg(target_os = "linux")]
impl DesktopEnv {
    fn from_env() -> Self {
        Self {
            xdg_current_desktop: std::env::var("XDG_CURRENT_DESKTOP").ok(),
            desktop_session: std::env::var("DESKTOP_SESSION").ok(),
            gnome_desktop_session_id: std::env::var_os("GNOME_DESKTOP_SESSION_ID").is_some(),
            kde_full_session: std::env::var_os("KDE_FULL_SESSION").is_some(),
            kde_session_version: std::env::var("KDE_SESSION_VERSION").ok(),
        }
    }
}

/// The keyring `yt-dlp` picks by default when no `+KEYRING` override is passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YtdlpKeyring {
    GnomeKeyring,
    KWallet6,
    KWallet5,
    KWallet4,
    BasicText,
}

/// Secret backends currently registered on the user's session D-Bus.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActiveKeyrings {
    pub secret_service: bool,
    pub kwallet6: bool,
    pub kwallet5: bool,
}

/// Mirrors `_get_linux_desktop_environment` + `_choose_linux_keyring` in `yt-dlp/cookies.py`:
/// exact, case-sensitive `XDG_CURRENT_DESKTOP` parts, falling through unknown entries to
/// `DESKTOP_SESSION`, `GNOME_DESKTOP_SESSION_ID`, `KDE_FULL_SESSION`, and finally `BasicText`.
pub fn ytdlp_default_keyring(env: &DesktopEnv) -> YtdlpKeyring {
    let desktop_session = env.desktop_session.as_deref().unwrap_or("");
    if let Some(xdg) = &env.xdg_current_desktop {
        for part in xdg.split(':').map(str::trim) {
            match part {
                "Unity" | "Deepin" | "GNOME" | "X-Cinnamon" | "Pantheon" | "XFCE" | "UKUI" => {
                    return YtdlpKeyring::GnomeKeyring;
                }
                "KDE" => {
                    return match env.kde_session_version.as_deref() {
                        Some("6") => YtdlpKeyring::KWallet6,
                        Some("5") => YtdlpKeyring::KWallet5,
                        _ => YtdlpKeyring::KWallet4,
                    };
                }
                "LXQt" => return YtdlpKeyring::BasicText,
                _ => {}
            }
        }
    }
    if let Some(session) = &env.desktop_session {
        let s = session.as_str();
        match s {
            "deepin" | "mate" | "gnome" | "xubuntu" | "ukui" => return YtdlpKeyring::GnomeKeyring,
            "kde4" | "kde-plasma" => return YtdlpKeyring::KWallet4,
            "kde" => {
                return if env.kde_session_version.is_some() {
                    YtdlpKeyring::KWallet4
                } else {
                    YtdlpKeyring::BasicText
                };
            }
            _ if s.contains("xfce") => return YtdlpKeyring::GnomeKeyring,
            _ => {}
        }
    }
    if env.gnome_desktop_session_id {
        return YtdlpKeyring::GnomeKeyring;
    }
    if env.kde_full_session {
        let _ = desktop_session;
        return if env.kde_session_version.is_some() {
            YtdlpKeyring::KWallet4
        } else {
            YtdlpKeyring::BasicText
        };
    }
    YtdlpKeyring::BasicText
}

/// True when `yt-dlp` would read Chromium cookies with its BASICTEXT "keyring" (no keyring),
/// which cannot decrypt the v11 cookies Chromium encrypts with the Secret Service.
pub fn ytdlp_uses_basictext(env: &DesktopEnv) -> bool {
    ytdlp_default_keyring(env) == YtdlpKeyring::BasicText
}

/// The `+KEYRING` to hand `yt-dlp`: the Secret Service when `yt-dlp` would otherwise use no
/// keyring but one runs on the session bus.
pub fn choose_keyring(env: &DesktopEnv, secret_service: bool) -> Option<&'static str> {
    (ytdlp_uses_basictext(env) && secret_service).then_some("gnomekeyring")
}

/// Ordered `+KEYRING` attempts for a Chromium-based browser on `env` given the running D-Bus
/// keyring services. `None` lets `yt-dlp` use its own desktop detection.
pub fn keyring_plan(env: &DesktopEnv, active: ActiveKeyrings) -> Vec<Option<&'static str>> {
    let mut plan = Vec::new();
    let push_unique = |plan: &mut Vec<Option<&'static str>>, item: Option<&'static str>| {
        if !plan.contains(&item) {
            plan.push(item);
        }
    };
    let push_kwallet = |plan: &mut Vec<Option<&'static str>>| {
        if active.kwallet6 {
            push_unique(plan, Some("kwallet6"));
        } else if active.kwallet5 {
            push_unique(plan, Some("kwallet5"));
        }
    };

    match ytdlp_default_keyring(env) {
        YtdlpKeyring::BasicText => {
            if active.secret_service {
                push_unique(&mut plan, Some("gnomekeyring"));
            }
            push_kwallet(&mut plan);
            push_unique(&mut plan, None);
        }
        YtdlpKeyring::GnomeKeyring => {
            push_unique(&mut plan, None);
            push_kwallet(&mut plan);
            push_unique(&mut plan, Some("basictext"));
        }
        YtdlpKeyring::KWallet6 | YtdlpKeyring::KWallet5 => {
            push_unique(&mut plan, None);
            if active.secret_service {
                push_unique(&mut plan, Some("gnomekeyring"));
            }
            push_unique(&mut plan, Some("basictext"));
        }
        YtdlpKeyring::KWallet4 => {
            push_kwallet(&mut plan);
            push_unique(&mut plan, None);
            if active.secret_service {
                push_unique(&mut plan, Some("gnomekeyring"));
            }
            push_unique(&mut plan, Some("basictext"));
        }
    }
    plan
}

#[cfg(target_os = "linux")]
async fn probe_active_keyrings_async() -> Option<ActiveKeyrings> {
    let conn = zbus::Connection::session().await.ok()?;
    let dbus = zbus::fdo::DBusProxy::new(&conn).await.ok()?;
    let has_owner = |name: &'static str| {
        let dbus = &dbus;
        async move {
            let bus_name: zbus::names::BusName<'_> = name.try_into().ok()?;
            dbus.name_has_owner(bus_name).await.ok()
        }
    };
    let (secret_service, kwallet6, kwallet5) = tokio::join!(
        has_owner("org.freedesktop.secrets"),
        has_owner("org.kde.kwalletd6"),
        has_owner("org.kde.kwalletd5"),
    );
    Some(ActiveKeyrings {
        secret_service: secret_service.unwrap_or(false),
        kwallet6: kwallet6.unwrap_or(false),
        kwallet5: kwallet5.unwrap_or(false),
    })
}

#[cfg(target_os = "linux")]
fn probe_active_keyrings_blocking() -> Option<ActiveKeyrings> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let res = rt.block_on(async {
        tokio::time::timeout(KEYRING_PROBE_TIMEOUT, probe_active_keyrings_async())
            .await
            .ok()
            .flatten()
    });
    rt.shutdown_background();
    res
}

#[cfg(target_os = "linux")]
fn probe_active_keyrings() -> ActiveKeyrings {
    let probed = if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::spawn(probe_active_keyrings_blocking)
            .join()
            .ok()
            .flatten()
    } else {
        probe_active_keyrings_blocking()
    };
    probed.unwrap_or_else(|| ActiveKeyrings {
        secret_service: std::env::var_os("XDG_RUNTIME_DIR")
            .map(|d| PathBuf::from(d).join("keyring/control").exists())
            .unwrap_or(false),
        kwallet6: false,
        kwallet5: false,
    })
}

/// Ordered `+KEYRING` plan for Chromium-based browsers on this desktop. Blocking (queries the
/// session D-Bus without activating services): call from a background thread only.
#[cfg(target_os = "linux")]
pub fn ytdlp_keyrings() -> Vec<Option<&'static str>> {
    keyring_plan(&DesktopEnv::from_env(), probe_active_keyrings())
}

/// Non-Linux platforms have no Linux desktop keyring probe; browser import is a no-op there.
#[cfg(not(target_os = "linux"))]
pub fn ytdlp_keyrings() -> Vec<Option<&'static str>> {
    vec![None]
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// Lists browser profile roots under `home`, native installs first. Every source carries
/// the profile root it was found at, which `yt-dlp` receives as `BROWSER:PATH`.
pub fn detect_browsers_in(home: &Path) -> Vec<YtmBrowserSource> {
    detect_browsers_in_env(home, &home.join(".config"))
}

pub(crate) fn detect_browsers_in_env(home: &Path, config_home: &Path) -> Vec<YtmBrowserSource> {
    let default_config = home.join(".config");
    let custom_config = config_home != default_config;
    let mut found = Vec::new();
    for spec in BROWSERS {
        let chromium = spec.browser.is_chromium_based();
        let mut candidates = Vec::new();
        for rel in spec.native_home {
            candidates.push(home.join(rel));
        }
        for rel in spec.native_config {
            candidates.push(config_home.join(rel));
        }
        if custom_config {
            for rel in spec.native_config {
                candidates.push(default_config.join(rel));
            }
        }
        if let Some(root) = pick_root(&candidates, chromium) {
            found.push(YtmBrowserSource {
                browser: spec.browser,
                install: BrowserInstall::Native,
                profile_root: Some(root),
            });
        }
    }
    for spec in BROWSERS {
        let chromium = spec.browser.is_chromium_based();
        for (app_id, rels) in spec.flatpak {
            let base = home.join(".var/app").join(app_id);
            let candidates: Vec<PathBuf> = rels.iter().map(|rel| base.join(rel)).collect();
            if let Some(root) = pick_root(&candidates, chromium) {
                found.push(YtmBrowserSource {
                    browser: spec.browser,
                    install: BrowserInstall::Flatpak,
                    profile_root: Some(root),
                });
            }
        }
    }
    for spec in BROWSERS {
        let chromium = spec.browser.is_chromium_based();
        let mut candidates = Vec::new();
        for rel in spec.snap {
            candidates.push(home.join("snap").join(rel));
        }
        for rel in spec.snap {
            candidates.push(home.join(".snap/data").join(rel));
        }
        if let Some(root) = pick_root(&candidates, chromium) {
            found.push(YtmBrowserSource {
                browser: spec.browser,
                install: BrowserInstall::Snap,
                profile_root: Some(root),
            });
        }
    }
    found
}

/// Maps a desktop file id (`brave-browser.desktop`, `com.brave.Browser.desktop`,
/// `zen.desktop`, ...) to a supported browser: the spec with the longest matching substring
/// wins (most specific first), ties go to table order.
pub fn map_desktop_id(desktop_id: &str) -> Option<YtmBrowser> {
    let id = desktop_id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return None;
    }
    let mut best: Option<(usize, YtmBrowser)> = None;
    for spec in BROWSERS {
        for needle in spec.desktop_ids {
            if id.contains(needle) && best.is_none_or(|(len, _)| needle.len() > len) {
                best = Some((needle.len(), spec.browser));
            }
        }
    }
    best.map(|(_, b)| b)
}

/// Picks the index of the default browser in `sources`, preferring a native install and
/// the install kind the desktop id points at (`com.brave.Browser` -> Flatpak).
pub fn default_index_for(sources: &[YtmBrowserSource], desktop_id: &str) -> Option<usize> {
    let browser = map_desktop_id(desktop_id)?;
    let lower = desktop_id.to_ascii_lowercase();
    let wants_flatpak = spec_of(browser).is_some_and(|s| {
        s.flatpak
            .iter()
            .any(|(app_id, _)| lower.starts_with(&app_id.to_ascii_lowercase()))
    });
    // Snap desktop ids look like `chromium_chromium`; some Flatpak ids contain `_` too.
    let wants_snap = !wants_flatpak && lower.contains('_');
    let rank = |s: &YtmBrowserSource| match (&s.install, wants_flatpak, wants_snap) {
        (BrowserInstall::Flatpak, true, _) | (BrowserInstall::Snap, _, true) => 0,
        (BrowserInstall::Native, _, _) => 1,
        _ => 2,
    };
    sources
        .iter()
        .enumerate()
        .filter(|(_, s)| s.browser == browser)
        .min_by_key(|(_, s)| rank(s))
        .map(|(i, _)| i)
}

#[cfg(target_os = "linux")]
fn run_desktop_query(bin: &str, args: &[&str]) -> Option<String> {
    let cancel = AtomicBool::new(false);
    let mut cmd = Command::new(bin);
    cmd.args(args);
    let out = run_command_with_pgid_timeout(&mut cmd, XDG_SETTINGS_TIMEOUT, &cancel).ok()?;
    if out.timed_out || out.cancelled || out.status_code != Some(0) {
        return None;
    }
    out.stdout
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_owned)
}

#[cfg(any(target_os = "linux", test))]
fn desktop_prefixes(xdg_current_desktop: Option<&str>) -> Vec<String> {
    let Some(raw) = xdg_current_desktop else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for part in raw.split(':').map(str::trim) {
        let lower = part.to_ascii_lowercase();
        if !lower.is_empty()
            && !lower.contains('/')
            && !lower.contains('\\')
            && !lower.contains("..")
            && !out.contains(&lower)
        {
            out.push(lower);
        }
    }
    out
}

#[cfg(any(target_os = "linux", test))]
fn push_mimeapps_pair(out: &mut Vec<PathBuf>, dir: &Path, desktops: &[String]) {
    for d in desktops {
        out.push(dir.join(format!("{d}-mimeapps.list")));
    }
    out.push(dir.join("mimeapps.list"));
}

#[cfg(any(target_os = "linux", test))]
fn mimeapps_search_paths_from(
    home: Option<&Path>,
    xdg_config_home_env: Option<&OsStr>,
    xdg_data_home_env: Option<&OsStr>,
    xdg_config_dirs_env: Option<&OsStr>,
    xdg_data_dirs_env: Option<&OsStr>,
    xdg_current_desktop: Option<&str>,
) -> Vec<PathBuf> {
    let desktops = desktop_prefixes(xdg_current_desktop);
    let mut paths = Vec::new();

    if let Some(home) = home {
        let cfg = xdg_config_home(home, xdg_config_home_env);
        push_mimeapps_pair(&mut paths, &cfg, &desktops);

        let data_home = xdg_data_home_env
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        push_mimeapps_pair(&mut paths, &data_home.join("applications"), &desktops);
    }

    let config_dirs: Vec<PathBuf> = xdg_config_dirs_env
        .filter(|v| !v.is_empty())
        .map(|v| std::env::split_paths(v).filter(|p| p.is_absolute()).collect())
        .filter(|v: &Vec<PathBuf>| !v.is_empty())
        .unwrap_or_else(|| vec![PathBuf::from("/etc/xdg")]);
    for dir in config_dirs {
        push_mimeapps_pair(&mut paths, &dir, &desktops);
    }

    let data_dirs: Vec<PathBuf> = xdg_data_dirs_env
        .filter(|v| !v.is_empty())
        .map(|v| std::env::split_paths(v).filter(|p| p.is_absolute()).collect())
        .filter(|v: &Vec<PathBuf>| !v.is_empty())
        .unwrap_or_else(|| {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        });
    for dir in data_dirs {
        push_mimeapps_pair(&mut paths, &dir.join("applications"), &desktops);
    }

    paths
}

#[cfg(target_os = "linux")]
fn mimeapps_search_paths() -> Vec<PathBuf> {
    let home = home_dir();
    let cfg = std::env::var_os("XDG_CONFIG_HOME");
    let data = std::env::var_os("XDG_DATA_HOME");
    let cfg_dirs = std::env::var_os("XDG_CONFIG_DIRS");
    let data_dirs = std::env::var_os("XDG_DATA_DIRS");
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    mimeapps_search_paths_from(
        home.as_deref(),
        cfg.as_deref(),
        data.as_deref(),
        cfg_dirs.as_deref(),
        data_dirs.as_deref(),
        desktop.as_deref(),
    )
}

/// Reads `[Default Applications]` entries for HTTP(S) / HTML handlers from `mimeapps.list` files.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn mimeapps_default_browsers(paths: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let mut in_default = false;
        let mut https = Vec::new();
        let mut http = Vec::new();
        let mut html = Vec::new();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                in_default = line == "[Default Applications]";
                continue;
            }
            if !in_default {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let target = match k.trim() {
                "x-scheme-handler/https" => &mut https,
                "x-scheme-handler/http" => &mut http,
                "text/html" => &mut html,
                _ => continue,
            };
            for item in v.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                target.push(item.to_owned());
            }
        }
        for item in https.into_iter().chain(http).chain(html) {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

/// Extracts the browser command basename from `$BROWSER` (colon-separated command templates).
#[cfg(any(target_os = "linux", test))]
pub(crate) fn browser_env_candidate(raw: &str) -> Option<String> {
    for entry in raw.split(':') {
        let trimmed = entry.trim().trim_matches(|c| c == '\'' || c == '"');
        if trimmed.is_empty() {
            continue;
        }
        let token = trimmed
            .split_whitespace()
            .next()?
            .trim_matches(|c| c == '\'' || c == '"');
        if let Some(name) = Path::new(token).file_name().and_then(|s| s.to_str())
            && !name.is_empty()
        {
            return Some(name.to_owned());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn find_default_index(sources: &[YtmBrowserSource]) -> Option<usize> {
    for (bin, args) in [
        ("xdg-settings", &["get", "default-web-browser"][..]),
        ("xdg-mime", &["query", "default", "x-scheme-handler/https"][..]),
        ("xdg-mime", &["query", "default", "x-scheme-handler/http"][..]),
    ] {
        if let Some(id) = run_desktop_query(bin, args)
            && let Some(idx) = default_index_for(sources, &id)
        {
            return Some(idx);
        }
    }

    for id in mimeapps_default_browsers(&mimeapps_search_paths()) {
        if let Some(idx) = default_index_for(sources, &id) {
            return Some(idx);
        }
    }

    if let Some(id) = std::env::var("BROWSER")
        .ok()
        .and_then(|v| browser_env_candidate(&v))
        && let Some(idx) = default_index_for(sources, &id)
    {
        return Some(idx);
    }

    None
}

/// Detects installed browsers and the desktop default. Blocking (spawns desktop queries /
/// probes session D-Bus): call from a background thread only.
#[cfg(target_os = "linux")]
pub fn detect_browsers() -> BrowserDetection {
    let Some(home) = home_dir() else {
        return BrowserDetection::default();
    };
    let config_home = config_home_dir().unwrap_or_else(|| home.join(".config"));
    let sources = detect_browsers_in_env(&home, &config_home);
    let default_index = if sources.is_empty() {
        None
    } else {
        find_default_index(&sources)
    };
    BrowserDetection {
        sources,
        default_index,
    }
}

/// Browser cookie import is Linux-only; other platforms use cookies.txt / pasted headers.
#[cfg(not(target_os = "linux"))]
pub fn detect_browsers() -> BrowserDetection {
    BrowserDetection::default()
}


// ---------------------------------------------------------------------------------------------
// Linux process helpers (browser cookie import / desktop queries)
// ---------------------------------------------------------------------------------------------

#[cfg(target_os = "linux")]
pub(crate) const MAX_YTDLP_STDOUT_BYTES: usize = 8 * 1024 * 1024;
#[cfg(target_os = "linux")]
pub(crate) const MAX_YTDLP_STDERR_BYTES: usize = 256 * 1024;
#[cfg(target_os = "linux")]
const MAX_COMMAND_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
#[cfg(target_os = "linux")]
const CANCEL_POLL_STEP: Duration = Duration::from_millis(50);

#[cfg(target_os = "linux")]
fn read_capped<R: Read>(reader: R, limit: usize) -> Vec<u8> {
    let mut br = BufReader::new(reader);
    let mut out = Vec::new();
    let _ = br.by_ref().take(limit as u64).read_to_end(&mut out);
    // Drain excess bytes so child processes never block on a full stdout/stderr pipe.
    let _ = std::io::copy(&mut br, &mut std::io::sink());
    out
}

#[cfg(target_os = "linux")]
pub(crate) struct CappedOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

/// Runs a child in its own process group, capturing capped stdout/stderr, and kills the group
/// on timeout or cancellation.
#[cfg(target_os = "linux")]
pub(crate) fn run_command_with_pgid_timeout(
    cmd: &mut Command,
    timeout: Duration,
    cancel: &AtomicBool,
) -> std::io::Result<CappedOutput> {
    let _ = MAX_COMMAND_OUTPUT_BYTES;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = cmd.spawn()?;
    let pgid = child.id() as libc::pid_t;

    let stdout_handle = child
        .stdout
        .take()
        .map(|out| std::thread::spawn(move || read_capped(out, MAX_YTDLP_STDOUT_BYTES)));
    let stderr_handle = child
        .stderr
        .take()
        .map(|err| std::thread::spawn(move || read_capped(err, MAX_YTDLP_STDERR_BYTES)));

    let started = Instant::now();
    let mut timed_out = false;
    let mut cancelled = false;
    let status = loop {
        match child.try_wait()? {
            Some(st) => break st,
            None => {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    unsafe {
                        libc::killpg(pgid, libc::SIGKILL);
                    }
                    break child.wait()?;
                }
                if started.elapsed() >= timeout {
                    timed_out = true;
                    unsafe {
                        libc::killpg(pgid, libc::SIGKILL);
                    }
                    break child.wait()?;
                }
                std::thread::sleep(CANCEL_POLL_STEP);
            }
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    Ok(CappedOutput {
        status_code: status.code(),
        stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        timed_out,
        cancelled,
    })
}

#[cfg(target_os = "linux")]
fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
}

/// Resolves the `yt-dlp` executable: uses `"yt-dlp"` when present on `PATH`, else falls back to
/// common user-local / distro locations missing from minimal GUI `.desktop` session `PATH`s.
#[cfg(target_os = "linux")]
pub(crate) fn resolve_ytdlp_program_in(path_env: Option<&OsStr>, home: Option<&Path>) -> OsString {
    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            if is_executable_file(&dir.join("yt-dlp")) {
                return OsString::from("yt-dlp");
            }
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::with_capacity(4);
    if let Some(home) = home {
        candidates.push(home.join(".local/bin/yt-dlp"));
        candidates.push(home.join(".nix-profile/bin/yt-dlp"));
    }
    candidates.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin/yt-dlp"));
    candidates.push(PathBuf::from("/snap/bin/yt-dlp"));
    for cand in candidates {
        if is_executable_file(&cand) {
            return cand.into_os_string();
        }
    }
    OsString::from("yt-dlp")
}

#[cfg(target_os = "linux")]
pub(crate) fn ytdlp_program() -> OsString {
    let path_env = std::env::var_os("PATH");
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    resolve_ytdlp_program_in(path_env.as_deref(), home.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "azurose-browser-detect-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn desktop_ids_map_by_substring() {
        assert_eq!(
            map_desktop_id("brave-origin.desktop"),
            Some(YtmBrowser::BraveOrigin)
        );
        assert_eq!(
            map_desktop_id("brave-browser.desktop"),
            Some(YtmBrowser::Brave)
        );
        assert_eq!(
            map_desktop_id("com.brave.Browser.desktop"),
            Some(YtmBrowser::Brave)
        );
        assert_eq!(
            map_desktop_id("chromium.desktop"),
            Some(YtmBrowser::Chromium)
        );
        assert_eq!(
            map_desktop_id("google-chrome.desktop"),
            Some(YtmBrowser::Chrome)
        );
        assert_eq!(
            map_desktop_id("microsoft-edge.desktop"),
            Some(YtmBrowser::Edge)
        );
        assert_eq!(
            map_desktop_id("firefox_firefox.desktop"),
            Some(YtmBrowser::Firefox)
        );
        assert_eq!(
            map_desktop_id("vivaldi-stable.desktop"),
            Some(YtmBrowser::Vivaldi)
        );
        for (id, want) in [
            ("brave-browser-beta.desktop", YtmBrowser::BraveBeta),
            ("brave-browser-nightly.desktop", YtmBrowser::BraveNightly),
            ("google-chrome-beta.desktop", YtmBrowser::ChromeBeta),
            ("google-chrome-unstable.desktop", YtmBrowser::ChromeDev),
            ("google-chrome-canary.desktop", YtmBrowser::ChromeCanary),
            ("chromium-browser.desktop", YtmBrowser::Chromium),
            ("io.github.ungoogled_software.ungoogled_chromium.desktop", YtmBrowser::Chromium),
            ("microsoft-edge-beta.desktop", YtmBrowser::EdgeBeta),
            ("microsoft-edge-dev.desktop", YtmBrowser::EdgeDev),
            ("vivaldi-snapshot.desktop", YtmBrowser::VivaldiSnapshot),
            ("opera-beta.desktop", YtmBrowser::OperaBeta),
            ("opera-developer.desktop", YtmBrowser::OperaDeveloper),
            ("zen.desktop", YtmBrowser::Zen),
            ("zen-browser.desktop", YtmBrowser::Zen),
            ("app.zen_browser.zen.desktop", YtmBrowser::Zen),
            ("librewolf.desktop", YtmBrowser::LibreWolf),
            ("floorp.desktop", YtmBrowser::Floorp),
            ("waterfox.desktop", YtmBrowser::Waterfox),
            ("naver-whale.desktop", YtmBrowser::Whale),
            ("org.mozilla.firefox.desktop", YtmBrowser::Firefox),
        ] {
            assert_eq!(map_desktop_id(id), Some(want), "{id}");
        }
        assert_eq!(map_desktop_id("org.gnome.Zenity.desktop"), None);
        assert_eq!(map_desktop_id("org.gnome.Epiphany.desktop"), None);
        assert_eq!(map_desktop_id(""), None);
    }

    #[test]
    fn detects_native_flatpak_and_snap_roots() {
        let home = temp_home("roots");
        std::fs::create_dir_all(home.join(".config/BraveSoftware/Brave-Browser")).unwrap();
        std::fs::create_dir_all(home.join(".config/BraveSoftware/Brave-Origin")).unwrap();
        std::fs::create_dir_all(home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"))
            .unwrap();
        std::fs::create_dir_all(home.join("snap/chromium/common/chromium")).unwrap();
        // A Flatpak app that is not a browser is ignored.
        std::fs::create_dir_all(home.join(".var/app/io.example.Tool/config")).unwrap();

        let found = detect_browsers_in(&home);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].browser, YtmBrowser::Brave);
        assert_eq!(
            found[0].profile_root.as_deref(),
            Some(home.join(".config/BraveSoftware/Brave-Browser").as_path())
        );
        // Brave Origin has no yt-dlp default folder: its profile path is passed along.
        assert_eq!(found[1].browser, YtmBrowser::BraveOrigin);
        assert_eq!(found[1].label(), "Brave Origin");
        assert_eq!(
            found[1].profile_root.as_deref(),
            Some(home.join(".config/BraveSoftware/Brave-Origin").as_path())
        );
        assert_eq!(found[2].browser, YtmBrowser::Firefox);
        assert_eq!(found[2].install, BrowserInstall::Flatpak);
        assert_eq!(found[2].label(), "Firefox (Flatpak)");
        assert_eq!(found[3].browser, YtmBrowser::Chromium);
        assert_eq!(found[3].install, BrowserInstall::Snap);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn default_index_prefers_matching_install() {
        let sources = vec![
            YtmBrowserSource::native(YtmBrowser::Firefox),
            YtmBrowserSource::native(YtmBrowser::Brave),
            YtmBrowserSource {
                browser: YtmBrowser::Brave,
                install: BrowserInstall::Flatpak,
                profile_root: Some(PathBuf::from("/home/u/.var/app/com.brave.Browser")),
            },
        ];
        assert_eq!(
            default_index_for(&sources, "brave-browser.desktop"),
            Some(1)
        );
        assert_eq!(
            default_index_for(&sources, "com.brave.Browser.desktop"),
            Some(2)
        );
        assert_eq!(default_index_for(&sources, "chromium.desktop"), None);
        let detection = BrowserDetection {
            sources: sources.clone(),
            default_index: Some(2),
        };
        assert_eq!(detection.preferred(), Some(&sources[2]));
        let none = BrowserDetection {
            sources: sources.clone(),
            default_index: None,
        };
        assert_eq!(none.preferred(), Some(&sources[0]));
    }

    #[test]
    fn keyring_is_forced_only_where_ytdlp_would_use_none() {
        let xdg = |d: &str| DesktopEnv {
            xdg_current_desktop: Some(d.to_owned()),
            ..DesktopEnv::default()
        };
        assert_eq!(choose_keyring(&xdg("umbriel"), true), Some("gnomekeyring"));
        assert_eq!(choose_keyring(&xdg("Hyprland"), true), Some("gnomekeyring"));
        assert_eq!(choose_keyring(&xdg("Hyprland"), false), None);
        assert_eq!(choose_keyring(&xdg("LXQt"), true), Some("gnomekeyring"));
        assert_eq!(choose_keyring(&xdg("Budgie:GNOME"), true), None);
        assert_eq!(choose_keyring(&xdg("ubuntu:GNOME"), true), None);
        assert_eq!(choose_keyring(&xdg("KDE"), true), None);
        assert_eq!(choose_keyring(&xdg("X-Cinnamon"), true), None);
        // yt-dlp matches exact, case-sensitive parts only.
        assert_eq!(choose_keyring(&xdg("community"), true), Some("gnomekeyring"));
        assert_eq!(choose_keyring(&xdg("gnome"), true), Some("gnomekeyring"));
        // DESKTOP_SESSION only counts when XDG_CURRENT_DESKTOP is unset.
        let session = |s: &str| DesktopEnv {
            desktop_session: Some(s.to_owned()),
            ..DesktopEnv::default()
        };
        assert_eq!(choose_keyring(&session("kde-plasma"), true), None);
        assert_eq!(choose_keyring(&session("xfce4"), true), None);
        assert_eq!(choose_keyring(&session("sway"), true), Some("gnomekeyring"));
        let kde = DesktopEnv {
            kde_full_session: true,
            kde_session_version: Some("6".to_owned()),
            ..DesktopEnv::default()
        };
        assert_eq!(choose_keyring(&kde, true), None);
        let kde3 = DesktopEnv {
            kde_full_session: true,
            ..DesktopEnv::default()
        };
        // In yt-dlp, KDE_FULL_SESSION without KDE_SESSION_VERSION maps to KDE3 (BASICTEXT).
        assert_eq!(choose_keyring(&kde3, true), Some("gnomekeyring"));
        assert_eq!(choose_keyring(&DesktopEnv::default(), true), Some("gnomekeyring"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ytdlp_arg_is_single_validated_element() {
        assert_eq!(
            cookies_from_browser_arg(&YtmBrowserSource::native(YtmBrowser::Brave), None).unwrap(),
            "brave"
        );
        assert_eq!(
            cookies_from_browser_arg(
                &YtmBrowserSource::native(YtmBrowser::Brave),
                Some("gnomekeyring")
            )
            .unwrap(),
            "brave+gnomekeyring"
        );
        // Firefox has no keyring-encrypted cookies: the keyring is never added.
        assert_eq!(
            cookies_from_browser_arg(
                &YtmBrowserSource::native(YtmBrowser::Firefox),
                Some("gnomekeyring")
            )
            .unwrap(),
            "firefox"
        );
        let relative = YtmBrowserSource {
            browser: YtmBrowser::Firefox,
            install: BrowserInstall::Flatpak,
            profile_root: Some(PathBuf::from("relative/path")),
        };
        assert!(cookies_from_browser_arg(&relative, None).is_err());
        let container = YtmBrowserSource {
            browser: YtmBrowser::Firefox,
            install: BrowserInstall::Flatpak,
            profile_root: Some(PathBuf::from("/tmp/a::b")),
        };
        assert!(cookies_from_browser_arg(&container, None).is_err());
        let missing = YtmBrowserSource {
            browser: YtmBrowser::Chromium,
            install: BrowserInstall::Snap,
            profile_root: home_dir().map(|h| h.join("azurose-definitely-missing-profile")),
        };
        assert!(cookies_from_browser_arg(&missing, None).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn detects_new_browsers_and_xdg_firefox() {
        let home = temp_home("new");
        for rel in [
            ".config/mozilla/firefox",
            ".config/zen",
            ".config/librewolf/librewolf",
            ".config/google-chrome-beta",
            ".config/naver-whale",
            ".var/app/app.zen_browser.zen/.zen",
            ".var/app/org.mozilla.firefox/config/mozilla/firefox",
            ".var/app/io.github.ungoogled_software.ungoogled_chromium/config/chromium",
            ".var/app/net.waterfox.waterfox/.waterfox",
        ] {
            std::fs::create_dir_all(home.join(rel)).unwrap();
        }
        let found = detect_browsers_in(&home);
        let get = |b: YtmBrowser, i: BrowserInstall| {
            found
                .iter()
                .find(|s| s.browser == b && s.install == i)
                .unwrap_or_else(|| panic!("{b:?} {i:?} missing"))
        };
        assert_eq!(found.len(), 9);
        assert_eq!(
            get(YtmBrowser::Firefox, BrowserInstall::Native).profile_root,
            Some(home.join(".config/mozilla/firefox"))
        );
        assert_eq!(
            get(YtmBrowser::Zen, BrowserInstall::Native).profile_root,
            Some(home.join(".config/zen"))
        );
        // The nested LibreWolf folder wins over its parent `.config/librewolf`.
        assert_eq!(
            get(YtmBrowser::LibreWolf, BrowserInstall::Native).profile_root,
            Some(home.join(".config/librewolf/librewolf"))
        );
        assert_eq!(get(YtmBrowser::ChromeBeta, BrowserInstall::Native).label(), "Chrome Beta");
        get(YtmBrowser::Whale, BrowserInstall::Native);
        get(YtmBrowser::Zen, BrowserInstall::Flatpak);
        get(YtmBrowser::Firefox, BrowserInstall::Flatpak);
        get(YtmBrowser::Chromium, BrowserInstall::Flatpak);
        get(YtmBrowser::Waterfox, BrowserInstall::Flatpak);
        // Every detected source yields `name:/abs/path`, never a bare name; Firefox-family
        // sources never get the keyring suffix, Chromium ones do.
        for s in &found {
            let arg = cookies_from_browser_arg_in(s, Some("gnomekeyring"), Some(home.as_path()), None).unwrap();
            assert!(arg.starts_with(s.browser.ytdlp_name()), "{arg}");
            assert!(arg.contains(":/"), "{arg}");
            assert_eq!(arg.contains("+gnomekeyring"), s.browser.is_chromium_based(), "{arg}");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn newest_candidate_root_wins_and_ties_prefer_legacy() {
        let home = temp_home("pick");
        let legacy = home.join(".mozilla/firefox");
        let xdg = home.join(".config/mozilla/firefox");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::create_dir_all(&xdg).unwrap();
        let t = std::time::SystemTime::now();
        let set = |p: &Path, when: std::time::SystemTime| {
            std::fs::File::open(p).unwrap().set_modified(when).unwrap();
        };
        set(&legacy, t - Duration::from_secs(100));
        set(&xdg, t);
        assert_eq!(pick_root(&[legacy.clone(), xdg.clone()], false), Some(xdg.clone()));
        set(&legacy, t);
        assert_eq!(pick_root(&[legacy.clone(), xdg], false), Some(legacy));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn bare_name_is_only_allowed_with_a_ytdlp_default_folder() {
        assert!(cookies_from_browser_arg(&YtmBrowserSource::native(YtmBrowser::Zen), None).is_err());
        assert!(
            cookies_from_browser_arg(&YtmBrowserSource::native(YtmBrowser::ChromeBeta), None)
                .is_err()
        );
        assert!(
            cookies_from_browser_arg(&YtmBrowserSource::native(YtmBrowser::Firefox), None).is_ok()
        );
        for b in YtmBrowser::ALL {
            assert!(spec_of(b).is_some(), "{b:?} has no spec");
        }
    }

    #[test]
    fn xdg_config_home_respects_custom_and_rejects_parent_dir() {
        let root = temp_home("xdg-cfg");
        let home = root.join("home");
        let custom_cfg = root.join("custom-config");
        std::fs::create_dir_all(home.join(".config/google-chrome")).unwrap();
        std::fs::create_dir_all(custom_cfg.join("BraveSoftware/Brave-Browser")).unwrap();
        std::fs::create_dir_all(custom_cfg.join("mozilla/firefox")).unwrap();

        assert_eq!(xdg_config_home(&home, None), home.join(".config"));
        assert_eq!(
            xdg_config_home(&home, Some(OsStr::new("relative/path"))),
            home.join(".config")
        );
        assert_eq!(
            xdg_config_home(&home, Some(custom_cfg.as_os_str())),
            custom_cfg
        );

        let found = detect_browsers_in_env(&home, &custom_cfg);
        assert!(found.iter().any(|s| {
            s.browser == YtmBrowser::Brave
                && s.profile_root.as_deref() == Some(custom_cfg.join("BraveSoftware/Brave-Browser").as_path())
        }));
        // Native fallback to `$HOME/.config` still picks up Chrome even when `$XDG_CONFIG_HOME` moved.
        assert!(found.iter().any(|s| {
            s.browser == YtmBrowser::Chrome
                && s.profile_root.as_deref() == Some(home.join(".config/google-chrome").as_path())
        }));

        // Profile inside external `$XDG_CONFIG_HOME` is accepted; `..` traversal is rejected.
        let external_brave = YtmBrowserSource {
            browser: YtmBrowser::Brave,
            install: BrowserInstall::Native,
            profile_root: Some(custom_cfg.join("BraveSoftware/Brave-Browser")),
        };
        assert!(
            cookies_from_browser_arg_in(&external_brave, None, Some(&home), Some(&custom_cfg))
                .is_ok()
        );
        let traversal = YtmBrowserSource {
            browser: YtmBrowser::Brave,
            install: BrowserInstall::Native,
            profile_root: Some(home.join(".config/../.config/google-chrome")),
        };
        assert!(
            cookies_from_browser_arg_in(&traversal, None, Some(&home), Some(&custom_cfg)).is_err()
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_expanded_snap_and_flatpak_layouts_across_distros() {
        let home = temp_home("expanded-pkg");
        for rel in [
            ".snap/data/vivaldi/common/.config/vivaldi",
            "snap/brave/common/.config/BraveSoftware/Brave-Browser",
            "snap/opera/current/.config/opera",
            "snap/chromium/current/.config/chromium",
            "snap/firefox/common/.config/mozilla/firefox",
            ".var/app/com.google.ChromeDev/config/google-chrome-unstable",
            ".var/app/com.microsoft.EdgeDev/config/microsoft-edge-dev",
            ".var/app/app.zen_browser.zen/config/zen",
            ".var/app/io.gitlab.librewolf-community/config/librewolf/librewolf",
            ".var/app/one.ablaze.floorp/config/floorp",
            ".var/app/net.waterfox.waterfox/config/waterfox",
        ] {
            std::fs::create_dir_all(home.join(rel)).unwrap();
        }
        let found = detect_browsers_in(&home);
        let has = |b: YtmBrowser, i: BrowserInstall| {
            found.iter().any(|s| s.browser == b && s.install == i)
        };
        assert!(has(YtmBrowser::Vivaldi, BrowserInstall::Snap));
        assert!(has(YtmBrowser::Brave, BrowserInstall::Snap));
        assert!(has(YtmBrowser::Opera, BrowserInstall::Snap));
        assert!(has(YtmBrowser::Chromium, BrowserInstall::Snap));
        assert!(has(YtmBrowser::Firefox, BrowserInstall::Snap));
        assert!(has(YtmBrowser::ChromeDev, BrowserInstall::Flatpak));
        assert!(has(YtmBrowser::EdgeDev, BrowserInstall::Flatpak));
        assert!(has(YtmBrowser::Zen, BrowserInstall::Flatpak));
        assert!(has(YtmBrowser::LibreWolf, BrowserInstall::Flatpak));
        assert!(has(YtmBrowser::Floorp, BrowserInstall::Flatpak));
        assert!(has(YtmBrowser::Waterfox, BrowserInstall::Flatpak));

        assert_eq!(map_desktop_id("com.google.ChromeDev.desktop"), Some(YtmBrowser::ChromeDev));
        assert_eq!(map_desktop_id("com.microsoft.EdgeDev.desktop"), Some(YtmBrowser::EdgeDev));
        assert_eq!(map_desktop_id("zen-twilight.desktop"), Some(YtmBrowser::Zen));
        assert_eq!(map_desktop_id("brave_brave.desktop"), Some(YtmBrowser::Brave));

        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pick_root_prefers_cookie_db_and_extra_profile_dirs_lists_secondary_profiles() {
        let home = temp_home("cookie-db-pick");
        let legacy = home.join(".mozilla/firefox");
        let xdg = home.join(".config/mozilla/firefox");
        let legacy_prof_a = legacy.join("aaa.default-release");
        let legacy_prof_b = legacy.join("Profiles/bbb.work");
        let legacy_prof_c = legacy.join("ccc.alt");
        std::fs::create_dir_all(&legacy_prof_a).unwrap();
        std::fs::create_dir_all(&legacy_prof_b).unwrap();
        std::fs::create_dir_all(&legacy_prof_c).unwrap();
        std::fs::create_dir_all(&xdg).unwrap();

        let t = SystemTime::now();
        let set_mtime = |p: &Path, when: SystemTime| {
            std::fs::File::open(p).unwrap().set_modified(when).unwrap();
        };
        std::fs::write(legacy_prof_a.join("cookies.sqlite"), b"db").unwrap();
        std::fs::write(legacy_prof_b.join("cookies.sqlite"), b"db").unwrap();
        std::fs::write(legacy_prof_c.join("cookies.sqlite"), b"db").unwrap();
        set_mtime(&legacy_prof_a.join("cookies.sqlite"), t - Duration::from_secs(10));
        set_mtime(&legacy_prof_b.join("cookies.sqlite"), t - Duration::from_secs(30));
        set_mtime(&legacy_prof_c.join("cookies.sqlite"), t - Duration::from_secs(50));
        // Empty `xdg` directory has a newer mtime than `legacy`, but `legacy` has a cookie DB.
        set_mtime(&legacy, t - Duration::from_secs(200));
        set_mtime(&xdg, t);

        assert_eq!(
            pick_root(&[legacy.clone(), xdg.clone()], false),
            Some(legacy.clone())
        );

        let ff_src = YtmBrowserSource {
            browser: YtmBrowser::Firefox,
            install: BrowserInstall::Native,
            profile_root: Some(legacy.clone()),
        };
        // Skips newest `legacy_prof_a`, returns `legacy_prof_b` then `legacy_prof_c`.
        assert_eq!(extra_profile_dirs(&ff_src), vec![legacy_prof_b, legacy_prof_c]);

        // Chromium `Network/Cookies` & `Cookies` across `Default` and `Profile 1`.
        let chrome = home.join(".config/google-chrome");
        let def = chrome.join("Default");
        let p1 = chrome.join("Profile 1/Network");
        std::fs::create_dir_all(&def).unwrap();
        std::fs::create_dir_all(&p1).unwrap();
        std::fs::write(def.join("Cookies"), b"db").unwrap();
        std::fs::write(p1.join("Cookies"), b"db").unwrap();
        set_mtime(&def.join("Cookies"), t - Duration::from_secs(20));
        set_mtime(&p1.join("Cookies"), t - Duration::from_secs(5));
        let ch_src = YtmBrowserSource {
            browser: YtmBrowser::Chrome,
            install: BrowserInstall::Native,
            profile_root: Some(chrome.clone()),
        };
        assert_eq!(extra_profile_dirs(&ch_src), vec![def]);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn mimeapps_and_browser_env_resolve_default_browsers() {
        let root = temp_home("mimeapps");
        let cfg = root.join("config");
        let data = root.join("data");
        std::fs::create_dir_all(data.join("applications")).unwrap();
        std::fs::create_dir_all(&cfg).unwrap();

        let desktop_file = cfg.join("sway-mimeapps.list");
        let generic_file = cfg.join("mimeapps.list");
        std::fs::write(
            &desktop_file,
            "\
# comment
[Added Associations]
x-scheme-handler/https=chromium.desktop;

[Default Applications]
text/html=firefox.desktop
x-scheme-handler/https=unknown.desktop;brave-browser.desktop;
",
        )
        .unwrap();
        std::fs::write(
            &generic_file,
            "\
[Default Applications]
x-scheme-handler/https=vivaldi-stable.desktop
",
        )
        .unwrap();

        let paths = mimeapps_search_paths_from(
            Some(&root),
            Some(cfg.as_os_str()),
            Some(data.as_os_str()),
            None,
            None,
            Some("sway:wlroots"),
        );
        assert_eq!(paths[0], desktop_file);
        assert_eq!(paths[2], generic_file);

        let ids = mimeapps_default_browsers(&[desktop_file, generic_file]);
        assert_eq!(
            ids,
            vec![
                "unknown.desktop",
                "brave-browser.desktop",
                "firefox.desktop",
                "vivaldi-stable.desktop",
            ]
        );

        assert_eq!(
            browser_env_candidate("'/opt/t3code-bin/t3code' '-e' 'foo' '--' '%s'"),
            Some("t3code".to_owned())
        );
        assert_eq!(map_desktop_id("t3code"), None);
        assert_eq!(
            browser_env_candidate("/usr/bin/google-chrome-stable %u:firefox"),
            Some("google-chrome-stable".to_owned())
        );
        assert_eq!(
            map_desktop_id("google-chrome-stable"),
            Some(YtmBrowser::Chrome)
        );
        assert_eq!(browser_env_candidate("   "), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn distro_desktop_keyring_plans_match_ytdlp_and_fall_back_safely() {
        let mk = |xdg: Option<&str>, sess: Option<&str>, kde_ver: Option<&str>| DesktopEnv {
            xdg_current_desktop: xdg.map(str::to_owned),
            desktop_session: sess.map(str::to_owned),
            kde_session_version: kde_ver.map(str::to_owned),
            ..DesktopEnv::default()
        };
        let ss_only = ActiveKeyrings {
            secret_service: true,
            ..ActiveKeyrings::default()
        };
        let kw6_and_ss = ActiveKeyrings {
            secret_service: true,
            kwallet6: true,
            kwallet5: false,
        };
        let kw5_only = ActiveKeyrings {
            secret_service: false,
            kwallet6: false,
            kwallet5: true,
        };

        // Ubuntu GNOME
        let ubuntu = mk(Some("ubuntu:GNOME"), Some("ubuntu"), None);
        assert_eq!(ytdlp_default_keyring(&ubuntu), YtdlpKeyring::GnomeKeyring);
        assert_eq!(keyring_plan(&ubuntu, ss_only), vec![None, Some("basictext")]);

        // Fedora KDE Plasma 6 (both kwalletd6 and Secret Service compat or gnome-keyring)
        let fedora_kde = mk(Some("KDE"), Some("plasma"), Some("6"));
        assert_eq!(ytdlp_default_keyring(&fedora_kde), YtdlpKeyring::KWallet6);
        assert_eq!(
            keyring_plan(&fedora_kde, kw6_and_ss),
            vec![None, Some("gnomekeyring"), Some("basictext")]
        );

        // Kubuntu / Debian KDE Plasma 5
        let kde5 = mk(Some("KDE"), Some("plasma"), Some("5"));
        assert_eq!(ytdlp_default_keyring(&kde5), YtdlpKeyring::KWallet5);
        assert_eq!(keyring_plan(&kde5, kw5_only), vec![None, Some("basictext")]);

        // KDE missing KDE_SESSION_VERSION (yt-dlp defaults to KWallet4; we try active kwallet6 first)
        let kde_no_ver = mk(Some("KDE"), None, None);
        assert_eq!(ytdlp_default_keyring(&kde_no_ver), YtdlpKeyring::KWallet4);
        assert_eq!(
            keyring_plan(&kde_no_ver, kw6_and_ss),
            vec![Some("kwallet6"), None, Some("gnomekeyring"), Some("basictext")]
        );

        // Linux Mint Cinnamon
        let mint = mk(Some("X-Cinnamon"), Some("cinnamon"), None);
        assert_eq!(ytdlp_default_keyring(&mint), YtdlpKeyring::GnomeKeyring);

        // Ubuntu MATE (`XDG_CURRENT_DESKTOP=MATE` falls through to `DESKTOP_SESSION=mate`)
        let ubuntu_mate = mk(Some("MATE"), Some("mate"), None);
        assert_eq!(ytdlp_default_keyring(&ubuntu_mate), YtdlpKeyring::GnomeKeyring);
        assert!(!ytdlp_uses_basictext(&ubuntu_mate));

        // Fedora/Mint MATE (`DESKTOP_SESSION=lightdm-xsession` stays BasicText -> uses Secret Service)
        let fedora_mate = mk(Some("MATE"), Some("lightdm-xsession"), None);
        assert_eq!(ytdlp_default_keyring(&fedora_mate), YtdlpKeyring::BasicText);
        assert_eq!(
            keyring_plan(&fedora_mate, ss_only),
            vec![Some("gnomekeyring"), None]
        );

        // Pop!_OS COSMIC, Hyprland, Sway, LXQt
        for desktop in ["COSMIC", "Hyprland", "sway", "LXQt"] {
            let env = mk(Some(desktop), None, None);
            assert_eq!(ytdlp_default_keyring(&env), YtdlpKeyring::BasicText, "{desktop}");
            assert_eq!(
                keyring_plan(&env, ss_only),
                vec![Some("gnomekeyring"), None],
                "{desktop}"
            );
            assert_eq!(
                keyring_plan(&env, ActiveKeyrings { kwallet6: true, ..ActiveKeyrings::default() }),
                vec![Some("kwallet6"), None],
                "{desktop}"
            );
            assert_eq!(
                keyring_plan(&env, ActiveKeyrings::default()),
                vec![None],
                "{desktop}"
            );
        }
    }
}
