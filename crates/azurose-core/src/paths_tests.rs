use super::*;

#[test]
fn hash_name_matches_real_library_and_utf16_surrogates() {
    assert_eq!(
        CoverPaths::hash_name("Ado 1st Live Kigeki (Live At Zepp DiverCity, 2022)"),
        "oy1a16"
    );
    assert_eq!(CoverPaths::hash_name(""), "0");
    assert_eq!(CoverPaths::hash_name("🎵"), "120ah");
    assert_eq!(CoverPaths::hash_name("残夢"), "is53");
}

#[test]
fn to_local_path_handles_file_urls_and_queries() {
    let p =
        CoverPaths::to_local_path(Some("file:///home/okarin/.azurose/covers/a%20b.jpg?t=123"))
            .unwrap();
    assert_eq!(p, PathBuf::from("/home/okarin/.azurose/covers/a b.jpg"));
    assert_eq!(
        CoverPaths::to_local_path(Some("/music/What?/01.flac")),
        Some(PathBuf::from("/music/What?/01.flac"))
    );
    let url = CoverPaths::to_file_url(Path::new("/home/okarin/My Covers/a #1?.jpg"));
    assert_eq!(url, "file:///home/okarin/My%20Covers/a%20%231%3F.jpg");
    assert_eq!(
        CoverPaths::to_local_path(Some(&url)),
        Some(PathBuf::from("/home/okarin/My Covers/a #1?.jpg"))
    );
    assert_eq!(CoverPaths::to_local_path(Some("   ")), None);
    assert_eq!(CoverPaths::to_local_path(None), None);
}

#[test]
fn to_local_path_never_panics_on_non_ascii_input() {
    // Byte 7 falls inside a multi-byte character in each of these.
    for raw in [
        "音楽/カバー.jpg",
        "あいう",
        "é音楽音楽",
        "日本語のパス/トラック.flac",
        "ファイル",
    ] {
        assert_eq!(
            CoverPaths::to_local_path(Some(raw)),
            Some(PathBuf::from(raw))
        );
    }
    assert_eq!(
        CoverPaths::to_local_path(Some("FILE:///music/%E9%9F%B3%E6%A5%BD.flac")),
        Some(PathBuf::from("/music/音楽.flac"))
    );
    assert_eq!(
        CoverPaths::to_local_path(Some("file:///音楽/カバー.jpg?t=1")),
        Some(PathBuf::from("/音楽/カバー.jpg"))
    );
}

#[test]
fn to_local_path_follows_the_app_dir_into_a_new_ios_container() {
    let old = "/var/mobile/Containers/Data/Application/AAAA/Library/Application Support/azurose";
    let new = "/var/mobile/Containers/Data/Application/BBBB/Library/Application Support/azurose";
    let cover = |dir: &str| Path::new(dir).join("covers/c_1.jpg");
    with_test_app_dir(Path::new(new), || {
        let stored = CoverPaths::to_file_url(&cover(old));
        assert_eq!(CoverPaths::to_local_path(Some(&stored)), Some(cover(new)));
        let aliased = format!("/private{}", cover(old).display());
        assert_eq!(CoverPaths::to_local_path(Some(&aliased)), Some(cover(new)));
        // Only the app dir moved along: a path to somewhere else in a container stays.
        let music = "/var/mobile/Containers/Data/Application/AAAA/Documents/a.flac";
        assert_eq!(
            CoverPaths::to_local_path(Some(music)),
            Some(PathBuf::from(music))
        );
    });
    with_test_app_dir(Path::new("/home/u/.azurose"), || {
        assert_eq!(
            CoverPaths::to_local_path(Some(&cover(old).to_string_lossy())),
            Some(cover(old))
        );
    });
}

#[test]
fn windows_app_dir_prefers_appdata_and_keeps_an_existing_legacy_dir() {
    let appdata = PathBuf::from("/appdata");
    let profile = PathBuf::from("/home/u");
    let preferred = appdata.join("Azurose");
    let legacy = profile.join(".azurose");

    // New install: APPDATA\Azurose wins.
    assert_eq!(
        windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |_| false),
        preferred
    );
    // A library made by an earlier Windows build is still found, not orphaned.
    assert_eq!(
        windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |p| {
            p == legacy.as_path()
        }),
        legacy
    );
    // Once both exist, the new dir is used.
    assert_eq!(
        windows_app_dir(Some(appdata.clone()), Some(profile.clone()), |p| {
            p == preferred.as_path() || p == legacy.as_path()
        }),
        preferred
    );
}

#[test]
fn windows_app_dir_falls_back_to_the_profile_without_appdata() {
    let profile = PathBuf::from("/home/u");
    let legacy = profile.join(".azurose");
    assert_eq!(
        windows_app_dir(None, Some(profile.clone()), |_| true),
        legacy
    );
    // An empty APPDATA counts as unset.
    assert_eq!(
        windows_app_dir(Some(PathBuf::new()), Some(profile), |_| true),
        legacy
    );
    assert_eq!(
        windows_app_dir(None, None, |_| true),
        PathBuf::from(".azurose")
    );
}

#[test]
fn app_dir_in_unit_tests_stays_in_the_temp_dir() {
    let dir = CoverPaths::app_dir();
    assert!(
        dir.starts_with(std::env::temp_dir()),
        "{dir:?} is outside the temp dir"
    );
    if let Some(home) = std::env::var_os("HOME") {
        assert_ne!(dir, PathBuf::from(home).join(".azurose"));
    }
}

/// Port of Android `set_app_dir_overrides_resolution`, on the pure precedence function (the
/// real override is process-global and would redirect parallel tests).
#[test]
fn app_dir_precedence_is_host_then_env_then_default() {
    let set = PathBuf::from("/host/files");
    let env = PathBuf::from("/env/dir");
    let default = || PathBuf::from("/home/u/.azurose");
    assert_eq!(
        resolve_app_dir(Some(set.clone()), Some(env.clone()), default),
        set
    );
    assert_eq!(resolve_app_dir(None, Some(env.clone()), default), env);
    assert_eq!(
        resolve_app_dir(None, Some(PathBuf::new()), default),
        default()
    );
    assert_eq!(resolve_app_dir(None, None, default), default());
}

#[test]
fn windows_verbatim_and_long_paths_normalize_cleanly() {
    assert_eq!(
        strip_windows_verbatim_str(r"\\?\C:\Users\u\Music\01.flac").as_ref(),
        r"C:\Users\u\Music\01.flac"
    );
    assert_eq!(
        strip_windows_verbatim_str(r"\\?\c:\Users\u\Music\01.flac").as_ref(),
        r"C:\Users\u\Music\01.flac"
    );
    assert_eq!(
        strip_windows_verbatim_str(r"\\?\UNC\nas\Music\01.flac").as_ref(),
        r"\\nas\Music\01.flac"
    );

    // Short paths stay unprefixed.
    assert_eq!(
        to_windows_long_path_str(r"C:\Users\u\Music\01.flac").as_ref(),
        r"C:\Users\u\Music\01.flac"
    );
    // Paths at/above 248 UTF-16 code units get `\\?\`, normalized separators, and `.`/`..`
    // resolved lexically so Win32 APIs accept them even when LongPathsEnabled=0.
    let deep = format!(
        "c:/Music/{}/./sub/../01.flac",
        ["VeryLongFolderSegmentName"; 12].join("/")
    );
    let extended = to_windows_long_path_str(&deep);
    assert!(extended.starts_with(r"\\?\C:\Music\"), "{extended}");
    assert!(!extended.contains('/'), "{extended}");
    assert!(!extended.contains(r"\..\"), "{extended}");
    assert!(!extended.contains(r"\.\"), "{extended}");
    assert!(extended.ends_with(r"\01.flac"), "{extended}");
    // Already verbatim stays verbatim.
    assert_eq!(
        to_windows_long_path_str(&extended).as_ref(),
        extended.as_ref()
    );

    // Long UNC path -> `\\?\UNC\server\share\...`.
    let deep_unc = format!(
        r"\\nas\Media\{}\01.flac",
        ["VeryLongFolderSegmentName"; 12].join(r"\")
    );
    let extended_unc = to_windows_long_path_str(&deep_unc);
    assert!(
        extended_unc.starts_with(r"\\?\UNC\nas\Media\"),
        "{extended_unc}"
    );
    // Stripping round-trips back to canonical path without `\\?\`.
    assert_eq!(
        strip_windows_verbatim_str(&extended_unc).as_ref(),
        deep_unc
    );
}

#[test]
fn windows_path_compare_is_case_and_separator_insensitive() {
    assert!(windows_paths_equal(
        r"C:\Users\Okarin\Music\Album",
        r"\\?\c:/users/okarin/music/album/"
    ));
    assert!(windows_paths_equal(
        r"\\?\UNC\NAS\Music\A",
        r"\\nas\music\a"
    ));
    assert!(windows_path_starts_with(
        r"\\?\c:\Users\Okarin\Music\Album\01.flac",
        r"C:\users\okarin\music"
    ));
    assert!(!windows_path_starts_with(
        r"C:\Users\Okarin\Music2\01.flac",
        r"C:\Users\Okarin\Music"
    ));
}
