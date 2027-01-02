//! Bridge tests: DTO conversions, the event projection, the attach stream and one end-to-end
//! engine run.
//!
//! `azurose-core` resolves the app dir process-globally and `engine_init_with` keeps a process
//! `OnceLock`, so tests that start the global engine are serialised by [`APP_DIR_LOCK`] and never
//! touch `~/.azurose`. Tests that need a second engine use `engine_start_in_dir` and the lock too.
//! They are unit tests so the internal `engine()` handle, the `pub(crate)` helpers and the stream
//! forwarder are reachable; an integration binary only sees the Dart-facing API.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azurose_engine::protocol::event::EventKind as EngineEventKind;
use azurose_engine::Engine;

use crate::api::stream::{StartedAttach, start_attach};

mod backup_ui_state;
mod end_to_end;
mod end_to_end_scopes;
mod end_to_end_ytm;
mod online;
mod projection;
mod stream;
mod ytm;

static SEQ: AtomicU64 = AtomicU64::new(0);
static APP_DIR_LOCK: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("azurose-bridge-{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create bridge test dir");
        let path = azurose_core::paths::canonicalize_clean(&path).unwrap_or(path);
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes a two-album `library.json` (three tracks) plus a 600-track album into the app dir.
///
/// The big album makes the bridge's 500-row page cap observable without a synthetic query.
fn seed_library(dir: &Path) {
    let big_tracks: Vec<serde_json::Value> = (0..600)
        .map(|i| {
            serde_json::json!({
                "id": format!("/m/big/{i:03}.flac"),
                "title": format!("Big {i:03}"),
                "artist": "Various",
                "filePath": format!("/m/big/{i:03}.flac"),
                "duration": 60.0,
                "codec": "FLAC",
                "sampleRate": 44100,
                "bitsPerSample": 16,
                "channels": 2
            })
        })
        .collect();
    let json = serde_json::json!({
        "Album One": {
            "name": "Album One",
            "artist": "Ado",
            "year": 2001,
            "addedAt": 1,
            "tracks": [
                {
                    "id": "/m/one/01.flac",
                    "title": "Zebra",
                    "artist": "Ado",
                    "filePath": "/m/one/01.flac",
                    "duration": 180.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                },
                {
                    "id": "/m/one/02.flac",
                    "title": "Alpha",
                    "artist": "Ado",
                    "filePath": "/m/one/02.flac",
                    "duration": 200.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                }
            ]
        },
        "Album Two": {
            "name": "Album Two",
            "artist": "Miles",
            "year": 1959,
            "addedAt": 2,
            "tracks": [
                {
                    "id": "/m/two/01.flac",
                    "title": "So What",
                    "artist": "Miles",
                    "filePath": "/m/two/01.flac",
                    "duration": 540.0,
                    "codec": "FLAC",
                    "sampleRate": 44100,
                    "bitsPerSample": 16,
                    "channels": 2
                }
            ]
        },
        "Big Album": {
            "name": "Big Album",
            "artist": "Various",
            "year": 2020,
            "addedAt": 3,
            "tracks": big_tracks
        }
    });
    std::fs::write(
        dir.join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("write library.json");
}

/// Settings written before `init`: a newer build's unknown keys and a custom PEQ profile must
/// survive a save from this build.
fn seed_settings(dir: &Path) {
    let json = serde_json::json!({
        "Volume": 0.6,
        "FutureKey": {"nested": [1, 2, 3]},
        "FutureFlag": true,
        "PeqProfiles": [{
            "Name": "My room",
            "Preamp": -2.0,
            "AutoPreamp": false,
            "Bands": [{
                "Enabled": true,
                "FilterType": "PK",
                "Freq": 100.0,
                "Gain": 3.0,
                "Q": 1.0
            }]
        }]
    });
    std::fs::write(
        dir.join("native-settings.json"),
        serde_json::to_vec(&json).expect("settings json"),
    )
    .expect("write native-settings.json");
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(future)
}

/// Waits for the next event matching `pred`, with a 5 s bound.
fn wait_for_event(
    stream: &mut azurose_engine::EventStream,
    pred: impl Fn(&EngineEventKind) -> bool,
) -> azurose_engine::protocol::Event {
    block_on(async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let event = stream.recv().await.expect("event stream open");
                if pred(&event.kind) {
                    return event;
                }
            }
        })
        .await
        .expect("event within 5 s")
    })
}

fn wait_for(
    stream: &mut azurose_engine::EventStream,
    pred: impl Fn(&EngineEventKind) -> bool,
) -> EngineEventKind {
    wait_for_event(stream, pred).kind
}

/// An attach whose subscription is taken synchronously, driven to completion here.
fn attach_now(engine: &Arc<Engine>) -> azurose_engine::Attached {
    match start_attach(Arc::clone(engine)) {
        StartedAttach::Ready(attached) => *attached,
        StartedAttach::Pending(future) => block_on(future).expect("attach"),
        StartedAttach::Failed(err) => panic!("attach failed: {err}"),
    }
}

/// The engine's current snapshot, for tests that only need the raw protocol type.
fn running_snapshot(engine: &Arc<Engine>) -> azurose_engine::protocol::Snapshot {
    block_on(engine.snapshot()).expect("snapshot")
}

/// WP4.3: the pre-GTK startup pieces that can be tested without a display or a real app dir.
///
/// `run()` and the C ABI are never called from tests: they resolve `CoverPaths::app_dir()` and
/// mutate the process environment. The helpers are exercised against a scratch directory.
#[cfg(target_os = "linux")]
mod preinit_tests {
    use std::ffi::CString;
    use std::os::raw::c_char;
    use std::thread;
    use std::time::Duration;

    use azurose_core::settings::ColorSchemePref;

    use super::TempDir;
    use crate::preinit::{
        Claim, absolute_forward_args, collect_launch_args, dark_from, first_frame_dark,
    };

    #[test]
    fn launch_args_skip_the_binary_empties_and_nulls() {
        let binary = CString::new("/usr/bin/azurose").expect("binary name");
        let first = CString::new("/music/one.flac").expect("path");
        let empty = CString::new("").expect("empty");
        let pointers: Vec<*const c_char> = vec![
            binary.as_ptr(),
            first.as_ptr(),
            std::ptr::null(),
            empty.as_ptr(),
        ];

        let args = collect_launch_args(pointers.len() as i32, pointers.as_ptr());
        assert_eq!(args, vec!["/music/one.flac".to_owned()]);
        assert!(collect_launch_args(0, std::ptr::null()).is_empty());
        assert!(collect_launch_args(1, std::ptr::null()).is_empty());
    }

    #[test]
    fn a_secondary_launch_forwards_its_paths_and_raise_to_the_primary() {
        use azurose_platform_linux::SingleInstanceCommand;

        let dir = TempDir::new("preinit");
        let Claim::Primary { guard, forwarded } = crate::preinit::claim(dir.path(), &[]) else {
            panic!("first launch must own the instance");
        };

        let second = crate::preinit::claim(dir.path(), &["/music/two.flac".to_owned()]);
        assert!(matches!(second, Claim::Secondary));
        // A bare second launch is a Raise, not an empty open (WP5.8).
        let third = crate::preinit::claim(dir.path(), &[]);
        assert!(matches!(third, Claim::Secondary));

        let mut commands = Vec::new();
        for _ in 0..200 {
            commands = forwarded.drain_commands();
            if commands.len() >= 2 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            commands,
            vec![
                SingleInstanceCommand::OpenUris(vec!["/music/two.flac".to_owned()]),
                SingleInstanceCommand::Raise,
            ]
        );
        drop(guard);
    }

    #[test]
    fn no_portal_answer_means_a_light_first_frame() {
        assert!(!dark_from(None));
        assert!(!dark_from(Some(false)));
        assert!(dark_from(Some(true)));
    }

    #[test]
    fn a_stored_dark_or_light_choice_wins_over_the_portal() {
        assert!(first_frame_dark(ColorSchemePref::Dark, Some(false)));
        assert!(first_frame_dark(ColorSchemePref::Dark, None));
        assert!(!first_frame_dark(ColorSchemePref::Light, Some(true)));
        assert!(!first_frame_dark(ColorSchemePref::Light, None));
        // `System` is the only preference that asks the portal.
        assert!(first_frame_dark(ColorSchemePref::System, Some(true)));
        assert!(!first_frame_dark(ColorSchemePref::System, None));
    }

    #[test]
    fn forwarded_relative_paths_are_absolute_but_flags_and_uris_are_kept() {
        let cwd = std::env::current_dir().expect("current directory");
        let resolved = absolute_forward_args(&[
            "music/rel.flac".to_owned(),
            "../sibling.flac".to_owned(),
            "/already/absolute.flac".to_owned(),
            "file:///music/uri.flac".to_owned(),
            "--flag".to_owned(),
        ]);
        assert_eq!(
            resolved[0],
            cwd.join("music/rel.flac").to_string_lossy()
        );
        assert_eq!(
            resolved[1],
            cwd.join("../sibling.flac").to_string_lossy()
        );
        assert_eq!(resolved[2], "/already/absolute.flac");
        assert_eq!(resolved[3], "file:///music/uri.flac");
        assert_eq!(resolved[4], "--flag");
    }

    #[test]
    fn queued_second_launches_reach_the_engine() {
        // Review r1: the live forwarder must be load-bearing — drain a queued OpenUris and
        // a Raise through `forward_queued_commands` and observe both WindowCommands. The
        // OpenUris path need not exist: the platform arm raises either way.
        use azurose_core::backend::SilentBackend;
        use azurose_core::platform::NullPlatform;
        use azurose_engine::protocol::event::EventKind as EngineEventKind;
        use azurose_engine::protocol::event::platform as platform_event;
        use azurose_engine::protocol::types::WindowAction;
        use azurose_engine::{EngineOptions, engine_start_in_dir_with};
        use azurose_platform_linux::SingleInstanceCommand;

        use crate::preinit::{ForwardedArgs, forward_queued_commands};

        let _guard = super::APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let dir = TempDir::new("forwarded-engine");
        let engine = engine_start_in_dir_with(
            dir.path().to_path_buf(),
            EngineOptions::new(Box::new(SilentBackend::new()))
                .with_platform(Box::new(NullPlatform)),
        );

        let queue = ForwardedArgs::default();
        queue.push(SingleInstanceCommand::OpenUris(vec![
            "/music/not-there.flac".to_owned(),
        ]));
        queue.push(SingleInstanceCommand::Raise);
        forward_queued_commands(&engine, &queue);
        assert!(
            queue.drain_commands().is_empty(),
            "the pump drains the queue it forwards"
        );

        let raises = super::block_on(async {
            let mut count = 0;
            let collect = async {
                while count < 2 {
                    match engine.next_event().await {
                        Some(event) => {
                            if matches!(
                                event.kind,
                                EngineEventKind::Platform(
                                    platform_event::Event::WindowCommand(
                                        WindowAction::Raise
                                    )
                                )
                            ) {
                                count += 1;
                            }
                        }
                        None => break,
                    }
                }
            };
            let _ = tokio::time::timeout(Duration::from_secs(10), collect).await;
            count
        });
        assert_eq!(raises, 2, "OpenUris and Raise each raise the window");

        assert!(engine.shutdown());
        super::block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(10), async {
                while let Some(event) = engine.next_event().await {
                    if matches!(
                        event.kind,
                        EngineEventKind::Engine(
                            azurose_engine::protocol::event::engine::Event::ShutdownComplete
                        )
                    ) {
                        break;
                    }
                }
            })
            .await;
        });
    }
}

/// WP4.2 I4: the first frame reads the stored colour preferences without starting the engine.
mod theme_tests {
    use azurose_core::AppSettings;
    use azurose_core::settings::ColorSchemePref;

    use crate::api::theme::startup_color_preferences_from;

    #[test]
    fn startup_colour_preferences_are_the_stored_values() {
        let settings = AppSettings {
            accent_from_cover: true,
            color_scheme: ColorSchemePref::Dark,
            ..AppSettings::default()
        };

        let preferences = startup_color_preferences_from(&settings);
        assert!(preferences.accent_from_cover);
        assert_eq!(preferences.color_scheme, ColorSchemePref::Dark);

        let defaults = startup_color_preferences_from(&AppSettings::default());
        assert!(defaults.accent_from_cover, "the shipped default accents from covers");
        assert_eq!(defaults.color_scheme, ColorSchemePref::System);
    }
}
