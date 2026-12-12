use azurose_core::{PlayableTrack, Track, YtmTrack};

use super::PlaybackQueue;

fn local(id: &str) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Artist".to_owned(),
        album: "Album".to_owned(),
        duration: 180.0,
        file_path: id.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
        ..Track::default()
    })
}

fn ytm(vid: &str) -> PlayableTrack {
    PlayableTrack::YouTubeMusic(YtmTrack::new(
        vid, "YTM", "Artist", "Album", 200.0, None, None, None, None,
    ))
}

#[test]
fn session_serialization_strips_ytm_and_zeros_position_when_ytm_current() {
    let mut q = PlaybackQueue::default();
    q.set_queue(
        vec![local("/m/1.flac"), ytm("dQw4w9WgXcQ"), local("/m/2.flac")],
        Some(1),
    );

    assert!(q.all_track_ids().iter().all(|id| !id.starts_with("ytm:")));
    assert_eq!(q.all_track_ids().len(), 2);

    let (state, active, orig) = q.to_session(87.5);
    assert_eq!(state.current_id, None);
    assert_eq!(state.index, -1);
    assert_eq!(state.position, 0.0);
    assert_eq!(active, vec!["/m/1.flac", "/m/2.flac"]);
    assert!(orig.is_empty());

    // Switching to the second local track stores local-only index (1, not 2).
    q.jump_to(2);
    let state_local = q.session_state(42.0);
    assert_eq!(state_local.current_id.as_deref(), Some("/m/2.flac"));
    assert_eq!(state_local.index, 1);
    assert_eq!(state_local.position, 42.0);
}

#[test]
fn remove_ytm_tracks_preserves_local_current_or_reports_removed() {
    let mut q = PlaybackQueue::default();
    q.set_queue(
        vec![
            ytm("aaaaaaaaaaa"),
            local("/m/1.flac"),
            ytm("bbbbbbbbbbb"),
            local("/m/2.flac"),
        ],
        Some(3),
    );
    let (changed, cur_removed) = q.remove_ytm_tracks();
    assert!(changed && !cur_removed);
    assert_eq!(q.tracks().len(), 2);
    assert_eq!(q.index(), Some(1));
    assert_eq!(q.current().unwrap().local_id(), Some("/m/2.flac"));

    let mut q2 = PlaybackQueue::default();
    q2.set_queue(vec![local("/m/1.flac"), ytm("aaaaaaaaaaa")], Some(1));
    let (changed2, cur_removed2) = q2.remove_ytm_tracks();
    assert!(changed2 && cur_removed2);
    assert_eq!(q2.tracks().len(), 1);
    assert_eq!(q2.index(), None);
}

#[test]
fn append_auto_adds_at_tail_without_marking_hand_queued() {
    let mut q = PlaybackQueue::default();
    q.set_queue(
        vec![ytm("aaaaaaaaaaa"), ytm("bbbbbbbbbbb"), ytm("ccccccccccc")],
        Some(1),
    );
    assert!(!q.append_auto(vec![ytm("ddddddddddd"), ytm("eeeeeeeeeee")]));
    assert_eq!(q.hand_len(), 0);
    let vids: Vec<&str> = q
        .tracks()
        .iter()
        .map(|t| t.ytm_track().unwrap().video_id.as_str())
        .collect();
    assert_eq!(
        vids,
        vec![
            "aaaaaaaaaaa",
            "bbbbbbbbbbb",
            "ccccccccccc",
            "ddddddddddd",
            "eeeeeeeeeee"
        ]
    );
}
