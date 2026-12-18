//! WP10.2b engine tests: YouTube Music queue helpers and strict local-library isolation,
//! StartRadio queue isolation, and auth state/expiry reporting through the snapshot and events.

#![cfg(feature = "ytm")]

#[path = "support/mock.rs"]
mod mock;
#[path = "support/query_fixture.rs"]
mod fixture;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_core::{AppSettings, YtmTrack};
use azurose_engine::Engine;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::ytm as ytm_command;
use azurose_engine::protocol::event::transport as transport_event;
use azurose_engine::protocol::event::{EventKind, ytm as ytm_event};
use azurose_engine::protocol::query::{
    LibrarySort, QueueSection, TrackFilter, TrackScope,
};
use azurose_engine::protocol::types::SourceKind;

use fixture::{app_dir, block_on, seed_library, wait_after};

fn ytm_track(video_id: &str, title: &str) -> YtmTrack {
    YtmTrack::new(
        video_id,
        title,
        "Artist",
        "Album",
        180.0,
        None,
        None,
        None,
        None,
    )
}

fn start_with_settings(dir: &Path, settings: AppSettings) -> Arc<Engine> {
    azurose_core::CoverPaths::set_app_dir(dir.to_path_buf());
    settings.save();
    let (backend, _handle) = mock::MockBackend::new();
    azurose_engine::engine_start_in_dir(dir.to_path_buf(), Box::new(backend))
}

fn shutdown_engine(engine: &Engine) {
    let event = wait_after(
        engine,
        || assert!(engine.shutdown()),
        |kind| {
            matches!(
                kind,
                EventKind::Engine(
                    azurose_engine::protocol::event::engine::Event::ShutdownComplete
                )
            )
        },
    );
    assert!(matches!(
        event,
        EventKind::Engine(azurose_engine::protocol::event::engine::Event::ShutdownComplete)
    ));
}

fn wait_queue_changed(stream: &mut azurose_engine::EventStream) {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match stream.recv().await {
                    Ok(event)
                        if matches!(
                            event.kind,
                            EventKind::Transport(transport_event::Event::QueueChanged { .. })
                        ) => break,
                    Ok(_) => {}
                    Err(err) => panic!("event stream failed: {err}"),
                }
            }
        })
        .await
        .expect("QueueChanged within 5 s");
    });
}

fn wait_for_auth_state(
    engine: &Engine,
    pred: impl Fn(&azurose_engine::protocol::types::YtmAuthUiState) -> bool,
) -> azurose_engine::protocol::types::YtmAuthUiState {
    let start = Instant::now();
    loop {
        let snapshot = block_on(engine.snapshot()).expect("snapshot");
        if pred(&snapshot.ytm_auth) {
            return snapshot.ytm_auth;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "auth state did not reach the expected snapshot state"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn ytm_queue_helpers_keep_tracks_out_of_library_collections_and_persistence() {
    let (_guard, dir) = app_dir("ytm-isolation");
    seed_library(&dir);
    let library_before =
        std::fs::read(dir.path().join("library.json")).expect("seeded library.json");
    let engine = start_with_settings(
        dir.path(),
        AppSettings {
            enable_tray: false,
            enable_discord_rpc: false,
            watch_folders: false,
            scan_on_startup: false,
            ..AppSettings::default()
        },
    );
    let initial = block_on(engine.snapshot()).expect("snapshot");
    assert!(initial.ytm_compiled, "test engine enables the ytm feature");
    assert!(!initial.ytm_auth.signed_in);
    assert_eq!(initial.ytm_resolving, None);
    assert!(initial.ytm_video.key.is_none());

    let one = ytm_track("dQw4w9WgXcQ", "One");
    let two = ytm_track("Qp3b-RXtz4w", "Two");
    let three = ytm_track("oHg5SJYRHA0", "Three");
    let four = ytm_track("9bZkp7q19f0", "Four");

    let mut stream = engine.subscribe();
    block_on(engine.ytm_play_tracks(vec![one.clone(), two.clone()], 1, "YT Mix".into()))
        .expect("play tracks");
    wait_queue_changed(&mut stream);
    block_on(engine.ytm_play_next(three.clone())).expect("play next");
    wait_queue_changed(&mut stream);
    block_on(engine.ytm_add_to_queue(four.clone())).expect("add to queue");
    wait_queue_changed(&mut stream);

    let source = block_on(engine.queue_page(QueueSection::Source, 0, 10)).expect("source page");
    assert_eq!(source.total, 2);
    assert_eq!(
        source
            .items
            .iter()
            .map(|row| row.track.key.as_str())
            .collect::<Vec<_>>(),
        ["ytm:dQw4w9WgXcQ", "ytm:Qp3b-RXtz4w"]
    );
    let user = block_on(engine.queue_page(QueueSection::PlayNext, 0, 10))
        .expect("play-next page");
    assert_eq!(user.total, 2);
    assert_eq!(
        user.items
            .iter()
            .map(|row| row.track.key.as_str())
            .collect::<Vec<_>>(),
        ["ytm:oHg5SJYRHA0", "ytm:9bZkp7q19f0"]
    );

    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.source.descriptor.kind, SourceKind::Ytm);
    assert_eq!(snapshot.queue.source.descriptor.title.as_deref(), Some("YT Mix"));
    assert_eq!(snapshot.queue.source.len, 2);

    // The local library, collections and generated pages never see YTM items.
    let tracks = block_on(engine.tracks_page(
        TrackScope::All,
        LibrarySort::NameAsc,
        TrackFilter::all(),
        0,
        100,
    ))
    .expect("all tracks");
    assert_eq!(tracks.total, 3);
    assert!(tracks.items.iter().all(|track| !track.key.starts_with("ytm:")));
    let albums = block_on(engine.albums_page(
        LibrarySort::NameAsc,
        azurose_engine::protocol::query::AlbumFilter::all(),
        0,
        100,
    ))
    .expect("albums");
    assert_eq!(albums.total, 2);
    let artists = block_on(engine.artists_page(
        LibrarySort::NameAsc,
        azurose_engine::protocol::query::ArtistFilter::all(),
        0,
        100,
    ))
    .expect("artists");
    assert_eq!(artists.total, 2);
    assert_eq!(
        std::fs::read(dir.path().join("library.json")).expect("library.json"),
        library_before
    );
    let collections = block_on(engine.collections()).expect("collections");
    assert!(
        collections
            .data
            .liked
            .iter()
            .all(|id| !id.starts_with("ytm:"))
    );

    // Invalid input is rejected before anything reaches the queue.
    assert!(block_on(engine.ytm_play_tracks(Vec::new(), 0, "empty".into())).is_err());
    assert!(block_on(engine.ytm_play_tracks(vec![one.clone()], 1, "bad".into())).is_err());
    assert!(block_on(engine.ytm_play_next(ytm_track("bad", "bad"))).is_err());

    shutdown_engine(&engine);

    // Session/queue persistence only serializes local ids: no `ytm:` key appears anywhere.
    for entry in std::fs::read_dir(dir.path()).expect("app dir") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                !text.contains("ytm:dQw4w9WgXcQ")
                    && !text.contains("ytm:Qp3b-RXtz4w")
                    && !text.contains("ytm:oHg5SJYRHA0")
                    && !text.contains("ytm:9bZkp7q19f0"),
                "{} leaked a YouTube Music track",
                path.display()
            );
        }
    }
    assert_eq!(
        std::fs::read(dir.path().join("library.json")).expect("library.json after shutdown"),
        library_before
    );
}

#[test]
fn start_radio_uses_the_queue_without_touching_the_local_library() {
    let (_guard, dir) = app_dir("ytm-radio");
    seed_library(&dir);
    let library_before =
        std::fs::read(dir.path().join("library.json")).expect("seeded library.json");
    let engine = start_with_settings(
        dir.path(),
        AppSettings {
            enable_tray: false,
            enable_discord_rpc: false,
            watch_folders: false,
            scan_on_startup: false,
            ytm_enabled: true,
            ..AppSettings::default()
        },
    );
    let _ = block_on(engine.snapshot()).expect("snapshot");

    // An invalid seed makes the resolver and the radio fetch fail fast without any network call,
    // while still exercising `StartRadio`'s queue setup.
    let seed = ytm_track("bad", "Radio Seed");
    wait_after(
        &engine,
        || {
            assert!(engine.send(Command::Ytm(ytm_command::Command::StartRadio(
                seed.clone()
            ))));
        },
        |kind| matches!(kind, EventKind::Transport(transport_event::Event::QueueChanged { .. })),
    );

    let snapshot = block_on(engine.snapshot()).expect("snapshot");
    assert_eq!(snapshot.queue.source.descriptor.kind, SourceKind::Radio);
    assert_eq!(snapshot.queue.source.descriptor.title.as_deref(), Some("Radio Seed"));
    assert_eq!(snapshot.queue.source.descriptor.key.as_deref(), Some("bad"));
    let source = block_on(engine.queue_page(QueueSection::Source, 0, 10)).expect("source page");
    assert_eq!(source.total, 1);
    assert_eq!(source.items[0].track.key, "ytm:bad");

    let tracks = block_on(engine.tracks_page(
        TrackScope::All,
        LibrarySort::NameAsc,
        TrackFilter::all(),
        0,
        100,
    ))
    .expect("all tracks");
    assert_eq!(tracks.total, 3);
    assert!(tracks.items.iter().all(|track| !track.key.starts_with("ytm:")));

    shutdown_engine(&engine);
    assert_eq!(
        std::fs::read(dir.path().join("library.json")).expect("library.json after shutdown"),
        library_before
    );
}

#[test]
fn auth_import_publishes_auth_state_and_report_auth_expired_clears_it() {
    let (_guard, dir) = app_dir("ytm-auth");
    let engine = start_with_settings(
        dir.path(),
        AppSettings {
            enable_tray: false,
            enable_discord_rpc: false,
            watch_folders: false,
            scan_on_startup: false,
            ..AppSettings::default()
        },
    );
    let _ = block_on(engine.snapshot()).expect("snapshot");

    let cookies_path = dir.path().join("cookies.txt");
    std::fs::write(&cookies_path, "SAPISID=test_sap").expect("write cookies");

    // Subscribe before sending so the AuthUpdated event cannot be missed.
    let signed_in = wait_after(
        &engine,
        || {
            assert!(engine.send(Command::Ytm(ytm_command::Command::ImportCookiesFile(
                cookies_path,
            ))));
        },
        |kind| {
            matches!(
                kind,
                EventKind::Ytm(ytm_event::Event::AuthUpdated { ui }) if ui.signed_in
            )
        },
    );
    let EventKind::Ytm(ytm_event::Event::AuthUpdated { ui }) = signed_in else {
        unreachable!()
    };
    assert_eq!(ui.account_name.as_deref(), Some("Imported cookies.txt"));
    assert!(ui.needs_reauth.is_none());
    assert!(ui.auth_epoch > 0);

    let snapshot = block_on(engine.snapshot()).expect("signed-in snapshot");
    assert!(snapshot.ytm_auth.signed_in);
    assert_eq!(snapshot.ytm_auth.account_name, ui.account_name);
    assert!(!snapshot.ytm_auth_importing);
    let epoch = snapshot.ytm_auth.auth_epoch;

    // The auto-reported `ReportAuthExpired` path drops the session and announces re-auth.
    let expired = wait_after(
        &engine,
        || {
            assert!(engine.send(Command::Ytm(ytm_command::Command::ReportAuthExpired {
                auth_epoch: epoch,
                reason: "YouTube authentication rejected".to_owned(),
            })));
        },
        |kind| {
            matches!(
                kind,
                EventKind::Ytm(ytm_event::Event::AuthUpdated { ui }) if ui.needs_reauth.is_some()
            )
        },
    );
    let EventKind::Ytm(ytm_event::Event::AuthUpdated { ui }) = expired else {
        unreachable!()
    };
    assert!(!ui.signed_in);
    assert_eq!(
        ui.needs_reauth.as_deref(),
        Some("YouTube authentication rejected")
    );
    let snapshot = block_on(engine.snapshot()).expect("expired snapshot");
    assert!(!snapshot.ytm_auth.signed_in);
    assert_eq!(
        snapshot.ytm_auth.needs_reauth.as_deref(),
        Some("YouTube authentication rejected")
    );
    assert!(!snapshot.ytm_auth_importing);
    assert!(snapshot.ytm_auth.auth_epoch > epoch);

    // A stale epoch report is ignored, so an old request cannot expire a newer session.
    assert!(engine.send(Command::Ytm(ytm_command::Command::ReportAuthExpired {
        auth_epoch: epoch,
        reason: "stale".to_owned(),
    })));
    let after = wait_for_auth_state(&engine, |state| state.needs_reauth.is_some());
    assert_eq!(
        after.needs_reauth.as_deref(),
        Some("YouTube authentication rejected")
    );
    shutdown_engine(&engine);
}

fn wait_ytm_event(
    stream: &mut azurose_engine::EventStream,
    what: &str,
    pred: impl Fn(&EventKind) -> bool,
) -> EventKind {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match stream.recv().await {
                    Ok(event) if pred(&event.kind) => return event.kind,
                    Ok(_) => {}
                    Err(err) => panic!("event stream failed while waiting for {what}: {err}"),
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
    })
}

#[cfg(unix)]
fn make_fifo(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("fifo path");
    let rc = unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) };
    if rc != 0 {
        panic!("mkfifo failed: {}", std::io::Error::last_os_error());
    }
}

/// Releases a FIFO reader blocked in `import_cookies_file`: opens and closes the write end so
/// the stale import finishes with an empty (invalid) file and leaves no auth files behind.
/// Drops release it too so a failed assertion cannot leave the worker blocked forever.
#[cfg(unix)]
struct FifoRelease {
    path: std::path::PathBuf,
    armed: bool,
}

#[cfg(unix)]
impl FifoRelease {
    fn new(path: std::path::PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn release(mut self) {
        self.armed = false;
        release_fifo(&self.path);
    }
}

#[cfg(unix)]
impl Drop for FifoRelease {
    fn drop(&mut self) {
        if self.armed {
            let path = self.path.clone();
            std::thread::spawn(move || release_fifo(&path));
        }
    }
}

#[cfg(unix)]
fn release_fifo(path: &Path) {
    let _ = std::fs::OpenOptions::new().write(true).open(path);
}

#[cfg(unix)]
#[test]
fn in_flight_import_superseded_by_sign_out_or_dismiss_clears_importing() {
    let (_guard, dir) = app_dir("ytm-auth-supersede");
    let engine = start_with_settings(
        dir.path(),
        AppSettings {
            enable_tray: false,
            enable_discord_rpc: false,
            watch_folders: false,
            scan_on_startup: false,
            ..AppSettings::default()
        },
    );
    let _ = block_on(engine.snapshot()).expect("snapshot");
    let mut stream = engine.subscribe();

    for (round, op) in [
        (1, ytm_command::Command::SignOut),
        (2, ytm_command::Command::DismissReauthNotice),
    ] {
        let fifo = dir.path().join(format!("cookies-{round}.fifo"));
        make_fifo(&fifo);
        let releaser = FifoRelease::new(fifo.clone());

        // The import blocks opening/reading the FIFO, so it is genuinely in flight when the
        // non-import auth operation arrives.
        assert!(engine.send(Command::Ytm(ytm_command::Command::ImportCookiesFile(
            fifo,
        ))));
        wait_ytm_event(&mut stream, "AuthImporting(true)", |kind| {
            matches!(
                kind,
                EventKind::Ytm(ytm_event::Event::AuthImporting(true))
            )
        });
        assert!(
            block_on(engine.snapshot()).expect("snapshot").ytm_auth_importing,
            "the import must be in flight before it is superseded"
        );

        assert!(engine.send(Command::Ytm(op)));
        wait_ytm_event(&mut stream, "AuthImporting(false)", |kind| {
            matches!(
                kind,
                EventKind::Ytm(ytm_event::Event::AuthImporting(false))
            )
        });
        wait_ytm_event(&mut stream, "AuthUpdated(signed_out)", |kind| {
            matches!(
                kind,
                EventKind::Ytm(ytm_event::Event::AuthUpdated { ui }) if !ui.signed_in
            )
        });
        let superseded = block_on(engine.snapshot()).expect("snapshot");
        assert!(!superseded.ytm_auth_importing);
        assert!(!superseded.ytm_auth.signed_in);

        // Let the stale import finish: its generation is no longer current, so its completion
        // must be ignored instead of touching the importing flag or the auth state.
        releaser.release();
        std::thread::sleep(Duration::from_millis(150));
        let after = block_on(engine.snapshot()).expect("snapshot");
        assert!(!after.ytm_auth_importing);
        assert!(!after.ytm_auth.signed_in);
    }
    shutdown_engine(&engine);
}

#[test]
fn ytm_library_auth_expired_takes_precedence_over_other_failures() {
    use azurose_engine::merge_ytm_library_results;
    use azurose_online::ytm::YtmError;

    // The liked-songs branch fails first with a transient error; the playlist branch's
    // AuthExpired must still win so ReportAuthExpired is never swallowed.
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Transient("429".to_owned())),
            Err(YtmError::AuthExpired),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::AuthExpired),
            Err(YtmError::Offline("dns".to_owned())),
        ),
        Err(YtmError::AuthExpired)
    );
    assert_eq!(
        merge_ytm_library_results(
            Err(YtmError::Offline("dns".to_owned())),
            Err(YtmError::Transient("429".to_owned())),
        ),
        Err(YtmError::Offline("dns".to_owned()))
    );

    let merged = merge_ytm_library_results(Ok((Vec::new(), None)), Ok(Vec::new()))
        .expect("empty library");
    assert!(merged.playlists.is_empty());
    assert!(merged.albums.is_empty());
    assert!(merged.artists.is_empty());
    assert!(merged.liked_songs.is_empty());
    assert!(merged.liked_continuation.is_none());
}
