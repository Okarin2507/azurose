//! `engine_init` is idempotent: the first host wins and later calls return the same engine.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use azurose_core::AppSettings;
use azurose_engine::engine_init;
#[path = "support/mock.rs"]
mod mock;
use mock::MockBackend;
use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::engine;
use azurose_engine::protocol::event::EventKind;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-engine-init-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn engine_init_is_idempotent_and_keeps_the_first_app_dir() {
    let first = TempDir::new("first");
    let second = TempDir::new("second");
    azurose_core::CoverPaths::set_app_dir(first.0.clone());
    AppSettings {
        enable_tray: false,
        enable_discord_rpc: false,
        ..AppSettings::default()
    }
    .save();

    let (backend, _handle) = MockBackend::new();
    let (late, _late_handle) = MockBackend::new();
    let a = engine_init(first.0.clone(), Box::new(backend));
    let b = engine_init(second.0.clone(), Box::new(late));
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    assert_eq!(a.app_dir(), first.0.as_path());
    assert_eq!(b.app_dir(), first.0.as_path());

    assert!(a.send(Command::Engine(engine::Command::Shutdown)));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(15), async {
            while let Some(event) = a.next_event().await {
                if matches!(
                    event.kind,
                    EventKind::Engine(
                        azurose_engine::protocol::event::engine::Event::ShutdownComplete
                    )
                ) {
                    return;
                }
            }
        })
        .await
        .expect("ShutdownComplete");
    });
}
