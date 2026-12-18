//! WP10.2b YouTube Music bridge API smoke run inside the shared end-to-end engine.

use azurose_engine::EventStream;
use azurose_engine::protocol::event::EventKind as EngineEventKind;

use super::{block_on, wait_for};
use crate::api::engine::{self, BridgeErrorCode};
use crate::api::library;
use crate::api::player::QueueSectionDto;
use crate::api::ytm;

fn track(video_id: &str, title: &str, duration_s: f64) -> ytm::YtmTrackDto {
    ytm::YtmTrackDto {
        video_id: video_id.to_owned(),
        title: title.to_owned(),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration_s,
        ..ytm::YtmTrackDto::default()
    }
}

fn wait_queue(stream: &mut EventStream) {
    wait_for(stream, |kind| {
        matches!(
            kind,
            EngineEventKind::Transport(
                azurose_engine::protocol::event::transport::Event::QueueChanged { .. }
            )
        )
    });
}

pub(super) fn exercise(stream: &mut EventStream) {
    assert!(ytm::ytm_compiled());

    // Tool probing uses the pure-Rust resolver's built-in status.
    ytm::ytm_probe_tools().expect("probe tools");
    let tool_event = wait_for(stream, |kind| {
        matches!(kind, EngineEventKind::Ytm(azurose_engine::protocol::event::ytm::Event::ToolStatus { .. }))
    });
    let EngineEventKind::Ytm(azurose_engine::protocol::event::ytm::Event::ToolStatus {
        ytdlp_version,
        js_runtime,
    }) = tool_event
    else {
        unreachable!()
    };
    assert_eq!(ytdlp_version.as_deref(), Some("pure-rust"));
    assert_eq!(js_runtime.as_deref(), Some("embedded"));

    let one = track("dQw4w9WgXcQ", "One", 180.0);
    let two = track("Qp3b-RXtz4w", "Two", 200.0);
    let three = track("oHg5SJYRHA0", "Three", 210.0);

    block_on(ytm::ytm_play_tracks(vec![one, two], 1, "YT Mix".to_owned()))
        .expect("play tracks");
    wait_queue(stream);
    block_on(ytm::ytm_play_next(three.clone())).expect("play next");
    wait_queue(stream);
    block_on(ytm::ytm_add_to_queue(three)).expect("add to queue");
    wait_queue(stream);

    let source = block_on(library::queue_page(QueueSectionDto::Source, 0, 10))
        .expect("source page");
    assert_eq!(source.total, 2);
    assert_eq!(source.items[0].track.key, "ytm:dQw4w9WgXcQ");
    assert_eq!(source.items[1].track.key, "ytm:Qp3b-RXtz4w");
    let user = block_on(library::queue_page(QueueSectionDto::PlayNext, 0, 10))
        .expect("play-next page");
    let keys: Vec<&str> = user.items.iter().map(|row| row.track.key.as_str()).collect();
    assert!(keys.contains(&"ytm:oHg5SJYRHA0"));

    let snapshot = block_on(engine::snapshot()).expect("snapshot");
    assert_eq!(
        snapshot.queue.source.descriptor.kind,
        azurose_engine::protocol::types::SourceKind::Ytm
    );
    assert_eq!(
        snapshot.queue.source.descriptor.title.as_deref(),
        Some("YT Mix")
    );
    assert!(snapshot.ytm_compiled);
    assert!(!snapshot.ytm_auth.signed_in);
    assert_eq!(snapshot.library_meta.album_count, 3);
    assert_eq!(snapshot.library_meta.track_count, 603);

    // Signed-in-only actions fail cleanly before touching the network.
    let like = block_on(ytm::ytm_set_like_status("dQw4w9WgXcQ".to_owned(), true))
        .expect_err("guest cannot like");
    assert_eq!(like.code, BridgeErrorCode::YtmNotSignedIn);
    let library = block_on(ytm::ytm_library()).expect_err("guest has no library");
    assert_eq!(library.code, BridgeErrorCode::YtmNotSignedIn);

    // Validation errors are stable.
    assert_eq!(
        block_on(ytm::ytm_album_detail(String::new()))
            .expect_err("empty album id")
            .code,
        BridgeErrorCode::InvalidArgument
    );
    assert_eq!(
        block_on(ytm::ytm_open_in_browser("bad".to_owned()))
            .expect_err("bad video id")
            .code,
        BridgeErrorCode::InvalidArgument
    );
    assert_eq!(
        ytm::ytm_import_cookies_browser(Vec::new())
            .expect_err("empty browser sources")
            .code,
        BridgeErrorCode::InvalidArgument
    );

    // Browser detection never opens cookies, and is empty off Linux.
    let browsers = block_on(ytm::ytm_detect_browsers()).expect("detect browsers");
    if cfg!(target_os = "linux") {
        let _ = browsers;
    } else {
        assert!(browsers.is_empty());
    }

    // Video commands are accepted by the running engine.
    ytm::ytm_set_video_view(true).expect("video view");
    ytm::ytm_set_video_active(false).expect("video active");
    ytm::ytm_start_radio(track("dQw4w9WgXcQ", "One", 180.0)).expect("radio");
}
