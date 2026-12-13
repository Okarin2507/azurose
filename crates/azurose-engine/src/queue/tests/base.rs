//! Fixtures shared by the queue tests.

use azurose_core::{PlayableTrack, Track, YtmTrack};

use crate::protocol::types::SourceDescriptor;
use crate::queue::PlaybackQueue;
use crate::queue::model::Current;

pub(crate) fn mk_track(id: &str, album: &str, duration: f64) -> PlayableTrack {
    PlayableTrack::Local(Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration,
        file_path: id.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: Some(std::path::PathBuf::from("/tmp/a.jpg")),
        cover_full_path: None,
        ..Track::default()
    })
}

pub(crate) fn ytm(vid: &str) -> PlayableTrack {
    PlayableTrack::YouTubeMusic(YtmTrack::new(
        vid, "YTM", "Artist", "Album", 200.0, None, None, None, None,
    ))
}

/// A queue whose source is `n` tracks named `t1..tn`, starting at `start`.
pub(crate) fn queue_of(n: usize, start: usize) -> PlaybackQueue {
    let mut q = PlaybackQueue::default();
    let tracks = (1..=n)
        .map(|i| mk_track(&format!("t{i}"), "A", 200.0))
        .collect();
    q.set_source(SourceDescriptor::default(), tracks, Some(start), None);
    q
}

pub(crate) fn ids(q: &PlaybackQueue) -> Vec<&str> {
    q.source_tracks()
        .iter()
        .map(PlayableTrack::runtime_key)
        .collect()
}

pub(crate) fn user_ids(q: &PlaybackQueue) -> Vec<&str> {
    q.play_next.iter().map(PlayableTrack::runtime_key).collect()
}

/// What plays after the current track, user items first.
pub(crate) fn upcoming(q: &PlaybackQueue) -> Vec<&str> {
    let mut out: Vec<&str> = q.play_next[q.play_next_pos.min(q.play_next.len())..]
        .iter()
        .map(PlayableTrack::runtime_key)
        .collect();
    let from = match q.current {
        // A user item ends the source line at the gap (`user_boundary`), not at the cursor.
        Some(Current::PlayNext(_)) => q.source.user_boundary,
        Some(Current::Source(i)) => i + 1,
        None => 0,
    };
    if from < q.source.order.len() {
        out.extend(
            q.source.order[from..]
                .iter()
                .map(PlayableTrack::runtime_key),
        );
    }
    out
}

/// The actual playback order from the current track, stepping through the queue as an
/// end-of-track advance does. `RepeatMode` must be `Off` for a finite list.
pub(crate) fn play_order(mut q: PlaybackQueue) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(track) = q.current() {
        out.push(track.runtime_key().to_owned());
    }
    while let Some(track) = q.step_next(true) {
        out.push(track.runtime_key().to_owned());
    }
    out
}

pub(crate) fn order(q: &PlaybackQueue) -> String {
    ids(q).join(" ")
}
