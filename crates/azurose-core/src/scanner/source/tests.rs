use std::fs;
use std::sync::Arc;

#[cfg(unix)]
use super::dirs::{is_unmounted_mountpoint_from, parse_fstab, parse_mountinfo};
use super::*;
use crate::settings::{AppSettings, KEY_KNOWN_VOLUME_ROOTS};
use crate::test_util::{DirOpener, TempDir, TestEnv, write_flac};

fn walker(roots: Vec<std::path::PathBuf>) -> DirectoryWalker {
    DirectoryWalker::with_key_case(roots, KeyCase::Sensitive)
}

#[cfg(unix)]
#[test]
fn parse_mountinfo_and_fstab_handle_escapes_comments_and_trailing_slashes() {
    let mountinfo = "\
22 1 8:1 / / rw,relatime - ext4 /dev/sda1 rw
23 22 8:2 / /mnt/My\\040Drive/ rw - exfat /dev/sdb1 rw
24 22 0:19 / /media/usb\\011tab rw - vfat /dev/sdc1 rw
";
    assert_eq!(
        parse_mountinfo(mountinfo),
        vec![
            std::path::PathBuf::from("/"),
            std::path::PathBuf::from("/mnt/My Drive"),
            std::path::PathBuf::from("/media/usb\ttab"),
        ]
    );

    let fstab = "\
# comment line
UUID=1234 / ext4 defaults 0 1
UUID=5678 none swap sw 0 0
UUID=90ab /srv/music\\040lib/ ext4 noauto,user 0 0
//nas/share /mnt/Nas\\134Share cifs noauto 0 0
badline
";
    assert_eq!(
        parse_fstab(fstab),
        vec![
            std::path::PathBuf::from("/"),
            std::path::PathBuf::from("/srv/music lib"),
            std::path::PathBuf::from("/mnt/Nas\\Share"),
        ]
    );
}

#[cfg(unix)]
#[test]
fn unmounted_mountpoint_detection_covers_local_mounts_roots_and_fstab() {
    use std::path::PathBuf;

    let active_none = vec![PathBuf::from("/")];
    let active_usb = vec![
        PathBuf::from("/"),
        PathBuf::from("/home"),
        PathBuf::from("/mnt/usb"),
    ];
    let fstab = vec![
        PathBuf::from("/"),
        PathBuf::from("/home"),
        PathBuf::from("/media/nas"),
        PathBuf::from("/srv/cold"),
    ];

    for (dir, active, want) in [
        ("/home/okarin/Music", &active_usb, false),
        ("/mnt/usb", &active_usb, false),
        ("/mnt/usb/Music", &active_usb, false),
        ("/mnt", &active_usb, false),
        ("/mnt", &active_none, true),
        ("/media", &active_none, true),
        ("/run/media", &active_none, true),
        ("/mnt/other", &active_usb, true),
        ("/run/media/okarin/DISK", &active_usb, true),
        ("/media/nas", &active_usb, true),
        ("/media/nas/Music", &active_usb, true),
        ("/srv/cold", &active_usb, true),
        ("/srv/cold/Jazz", &active_usb, true),
    ] {
        assert_eq!(
            is_unmounted_mountpoint_from(std::path::Path::new(dir), active, &fstab),
            want,
            "dir={dir}"
        );
    }
}

#[test]
fn directory_walker_reports_complete_and_absent_roots_with_stamps() {
    let base = TempDir::new("walker-roots");
    let healthy = base.join("healthy");
    fs::create_dir_all(&healthy).unwrap();
    let present = healthy.join("01.flac");
    fs::write(&present, b"stamp").unwrap();
    let absent = base.join("gone-parent/music");

    let found = walker(vec![healthy.clone(), absent.clone()]).walk(&|| false);

    assert_eq!(found.entries.len(), 1);
    assert_eq!(found.entries[0].id, present.to_string_lossy());
    assert_eq!(
        found.entries[0].stamp,
        walker(vec![]).stamp(&present.to_string_lossy())
    );
    let status = |root: &std::path::Path| {
        found
            .roots
            .iter()
            .find(|evidence| std::path::Path::new(&evidence.root) == root)
            .map(|evidence| evidence.status)
    };
    assert_eq!(status(&healthy), Some(RootStatus::Complete));
    assert_eq!(status(&absent), Some(RootStatus::Absent));
}

#[cfg(unix)]
#[test]
fn directory_walker_marks_a_root_with_an_unreadable_subdir_partial() {
    use std::os::unix::fs::PermissionsExt;

    let base = TempDir::new("walker-partial");
    let root = base.join("music");
    let locked = root.join("LockedAlbum");
    fs::create_dir_all(&locked).unwrap();
    fs::write(root.join("01.flac"), b"").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = fs::read_dir(&locked).is_err();

    let found = walker(vec![root.clone()]).walk(&|| false);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if !unreadable {
        // Running as root: the folder is readable, so the root is complete.
        return;
    }

    let status = |path: &std::path::Path| {
        found
            .roots
            .iter()
            .find(|evidence| std::path::Path::new(&evidence.root) == path)
            .map(|evidence| evidence.status)
    };
    assert_eq!(status(&root), Some(RootStatus::Partial));
    assert_eq!(status(&locked), Some(RootStatus::Unreadable));
}

#[cfg(unix)]
#[test]
fn directory_walker_keeps_the_ids_of_a_symlinked_root() {
    let base = TempDir::new("walker-alias");
    let real = base.join("real");
    fs::create_dir_all(real.join("Album")).unwrap();
    fs::write(real.join("Album/01.flac"), b"").unwrap();
    let link = base.join("link_music");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let found = walker(vec![link.clone()]).walk(&|| false);

    assert_eq!(found.aliases.len(), 1);
    assert_eq!(
        found.aliases[0].0,
        fs::canonicalize(&real).unwrap().to_string_lossy()
    );
    assert_eq!(found.aliases[0].1, link.to_string_lossy());
    assert!(
        found.entries[0]
            .id
            .starts_with(&*fs::canonicalize(&real).unwrap().to_string_lossy()),
        "the walker itself reports the canonical path: {}",
        found.entries[0].id
    );
}

#[cfg(unix)]
#[test]
fn directory_walker_skips_symlink_cycles_and_keeps_hidden_files() {
    let base = TempDir::new("walker-symlink");
    let root = base.join("music");
    let album = root.join(".hidden-album");
    fs::create_dir_all(&album).unwrap();
    fs::write(album.join("track.flac"), b"").unwrap();
    std::os::unix::fs::symlink(&root, album.join("loop")).unwrap();

    let found = walker(vec![root]).walk(&|| false);
    assert_eq!(found.entries.len(), 1);
    assert!(found.entries[0].id.ends_with("track.flac"));
}

#[test]
fn directory_walker_is_cancellable_and_marks_the_roots_partial() {
    let base = TempDir::new("walker-cancel");
    let root = base.join("music");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("01.flac"), b"").unwrap();

    let found = walker(vec![root.clone()]).walk(&|| true);
    assert!(found.entries.is_empty());
    assert_eq!(
        found
            .roots
            .iter()
            .find(|evidence| evidence.root == root.to_string_lossy())
            .map(|evidence| evidence.status),
        Some(RootStatus::Partial)
    );
}

fn saf_file(doc_id: &str, uri: &str, mtime_ms: i64, size: i64) -> SafFile {
    SafFile {
        document_id: doc_id.to_owned(),
        uri: uri.to_owned(),
        mtime_ms,
        size,
    }
}

#[test]
fn external_feed_walks_documents_once_with_logical_ids_and_stamps() {
    let mut feed = ExternalFeed::new();
    let doc = saf_file(
        "primary:Music/A/01.flac",
        "test://one.flac",
        1_700_000_000_000,
        42,
    );
    feed.add_saf_file(doc.clone());
    feed.add_saf_file(doc);
    feed.add_saf_file(saf_file("primary:Music/A/notes.txt", "test://notes", 0, 1));

    let found = feed.walk(&|| false);
    assert_eq!(found.entries.len(), 1);
    assert_eq!(found.entries[0].id, "/saf/primary:Music/A/01.flac");
    assert_eq!(found.entries[0].stamp, Some((1_700_000_000_000, 42)));
}

#[test]
fn external_feed_reports_platform_root_status_and_stamps() {
    let base = TempDir::new("feed-roots");
    let file = base.join("01.flac");
    fs::write(&file, b"1234").unwrap();

    let mut feed = ExternalFeed::new();
    feed.add_file(file.clone());
    let volume = base.to_string_lossy().into_owned();
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    feed.add_volume_root("/storage/ABCD-1234", RootStatus::Absent);
    feed.add_saf_root("primary:Music", RootStatus::Unreadable);

    let found = feed.walk(&|| false);
    assert_eq!(found.entries.len(), 1);
    assert_eq!(found.entries[0].stamp, feed.stamp(&file.to_string_lossy()));
    let status = |root: &str| {
        found
            .roots
            .iter()
            .find(|evidence| evidence.root == root)
            .map(|evidence| evidence.status)
    };
    assert_eq!(status(&volume), Some(RootStatus::Complete));
    assert_eq!(status("/storage/ABCD-1234"), Some(RootStatus::Absent));
    assert_eq!(status("/saf/primary:Music"), Some(RootStatus::Unreadable));
    assert_eq!(status("/saf/primary:Music/A"), None);
}

#[test]
fn complete_volume_root_on_a_vanished_directory_is_absent_not_decisive() {
    // WP6.4 review blocker: a stored feed gathered before an SD eject must not keep
    // reporting Complete — its files fail stat() and Safe prune would remove them.
    let base = TempDir::new("feed-vanished");
    let file = base.join("01.flac");
    fs::write(&file, b"1234").unwrap();
    let volume = base.to_string_lossy().into_owned();

    let mut feed = ExternalFeed::new();
    feed.add_file(file.clone());
    feed.add_volume_root(volume.clone(), RootStatus::Complete);
    let before = feed.walk(&|| false);
    assert_eq!(
        before.roots.iter().find(|e| e.root == volume).unwrap().status,
        RootStatus::Complete
    );

    fs::remove_dir_all(base.path()).unwrap();
    let after = feed.walk(&|| false);
    assert_eq!(
        after.roots.iter().find(|e| e.root == volume).unwrap().status,
        RootStatus::Absent,
        "a Complete root whose directory vanished must never be decisive"
    );
}

#[test]
fn external_feed_saf_volume_root_contains_its_glued_children() {
    let mut feed = ExternalFeed::new();
    feed.add_saf_root("primary:", RootStatus::Complete);
    feed.add_saf_root("primary:Music", RootStatus::Complete);
    feed.add_saf_file(saf_file("primary:Music/A/01.flac", "test://one.flac", 1, 1));

    let id = "/saf/primary:Music/A/01.flac";
    assert!(feed.is_under(id, "/saf/primary:"));
    assert!(feed.is_under(id, "/saf/primary:Music"));
    assert!(!feed.is_under(id, "/saf/primary:Other"));
    assert!(!feed.is_under("/saf/primary:", "/saf/primary:"));
    assert_eq!(feed.confirm_gone(id), Gone::Present);
    assert_eq!(
        feed.confirm_gone("/saf/primary:Music/A/02.flac"),
        Gone::Gone,
        "not listed by a completely walked tree"
    );

    let mut revoked = ExternalFeed::new();
    revoked.add_saf_root("primary:Music", RootStatus::Unreadable);
    assert_eq!(
        revoked.confirm_gone("/saf/primary:Music/A/02.flac"),
        Gone::Unknown,
        "a revoked grant is unreadable, not gone"
    );
}

#[cfg(any(windows, target_os = "android"))]
#[test]
fn platform_key_case_is_insensitive_on_windows_and_android() {
    assert_eq!(KeyCase::platform_default(), KeyCase::Insensitive);
}

#[cfg(not(any(windows, target_os = "android")))]
#[test]
fn platform_key_case_is_sensitive_on_posix_desktops_and_ios() {
    assert_eq!(KeyCase::platform_default(), KeyCase::Sensitive);
}

#[test]
fn external_feed_uses_lowercase_keys_and_only_the_walker_follows_its_rule() {    let base = TempDir::new("feed-key");
    let path = base.join("Artist/Album/01.flac");
    let id = path.to_string_lossy().into_owned();

    let mut feed = ExternalFeed::new();
    feed.add_file(path.clone());
    assert_eq!(feed.key(&id), id.to_lowercase());
    assert!(feed.owns(&id) && feed.owns("/saf/primary:a.flac") && feed.owns("root:r/a.flac"));
    assert!(!feed.owns("relative/a.flac"));
    assert_eq!(
        feed.play_uri("/saf/primary:Music/A/01.flac"),
        None,
        "an unlisted document has no URI"
    );

    let sensitive = DirectoryWalker::with_key_case(vec![base.to_path_buf()], KeyCase::Sensitive);
    let insensitive =
        DirectoryWalker::with_key_case(vec![base.to_path_buf()], KeyCase::Insensitive);
    assert_eq!(sensitive.key("A/01.FLAC"), "A/01.FLAC");
    assert_eq!(insensitive.key("A/01.FLAC"), "a/01.flac");
    assert!(!sensitive.owns("/saf/primary:a.flac"));
    assert!(!sensitive.owns("root:r/a.flac"));
}

#[test]
fn external_feed_real_files_use_file_urls_and_exist_checks() {
    let env = TestEnv::new("feed-real");
    let present = env.music.join("01.flac");
    fs::write(&present, b"").unwrap();
    let id = present.to_string_lossy().into_owned();
    let gone = env.music.join("02.flac").to_string_lossy().into_owned();

    let mut feed = ExternalFeed::new();
    feed.add_file(present.clone());
    let url = feed.play_uri(&id).expect("file URL");
    assert!(url.starts_with("file://"));
    assert_eq!(feed.confirm_gone(&id), Gone::Present);
    assert_eq!(feed.confirm_gone(&gone), Gone::Gone);
    assert_eq!(feed.confirm_gone("root:abc/x.flac"), Gone::Unknown);
    assert!(feed.open(&id).is_some());
    assert!(feed.folder_images("root:abc").is_none());
    assert!(feed.folder_images("/saf/primary:a.flac").is_none());
}

#[test]
fn external_feed_opens_documents_only_through_the_opener() {
    let env = TestEnv::new("feed-opener");
    write_flac(
        &env.music.join("one.flac"),
        &crate::test_util::Fixture::new("One", "A", "B", 1),
    );
    let mut feed = ExternalFeed::new();
    feed.add_saf_file(saf_file("primary:Music/one.flac", "test://one.flac", 7, 8));
    assert!(feed.open("/saf/primary:Music/one.flac").is_none());

    feed.set_opener(Arc::new(DirOpener(env.music.clone())));
    assert!(feed.open("/saf/primary:Music/one.flac").is_some());
    assert_eq!(feed.stamp("/saf/primary:Music/one.flac"), Some((7, 8)));
    assert_eq!(
        feed.play_uri("/saf/primary:Music/one.flac").as_deref(),
        Some("test://one.flac")
    );
}

#[test]
fn remember_volume_roots_keeps_vanished_volumes_as_absent() {
    let mut settings = AppSettings::default();
    settings.extra.insert(
        KEY_KNOWN_VOLUME_ROOTS.to_owned(),
        serde_json::json!(["/storage/emulated/0", "/storage/ABCD-1234"]),
    );

    let absent = remember_volume_roots(&mut settings, &["/storage/emulated/0".to_owned()]);
    assert_eq!(
        absent,
        vec![FeedRoot::new("/storage/ABCD-1234", RootStatus::Absent)]
    );
    assert_eq!(
        known_volume_roots(&settings),
        vec![
            "/storage/ABCD-1234".to_owned(),
            "/storage/emulated/0".to_owned()
        ],
        "a vanished root stays remembered, so it keeps reporting suspect tracks"
    );

    let absent = remember_volume_roots(
        &mut settings,
        &[
            "/storage/emulated/0".to_owned(),
            "/storage/ABCD-1234".to_owned(),
        ],
    );
    assert!(absent.is_empty(), "the card is back: nothing is absent");
    assert_eq!(known_volume_roots(&settings).len(), 2);
}
