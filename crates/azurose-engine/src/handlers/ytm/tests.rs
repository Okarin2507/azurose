use std::sync::Arc;
use std::time::{Duration, SystemTime};

use azurose_core::YtmQuality;

use super::state::*;
use crate::handlers::playback::track_key_is_ytm;
use crate::protocol::types::RedactedString;
use crate::queue::PlayTracker;

fn ytm_track(video_id: &str, title: &str) -> azurose_core::YtmTrack {
    azurose_core::YtmTrack::new(video_id, title, "Artist", "", 180.0, None, None, None, None)
}

#[test]
fn stale_resolve_dropped_after_queue_navigation() {
    let ytm1 = ytm_track("dQw4w9WgXcQ", "Track 1");
    let ytm2 = ytm_track("Qp3b-RXtz4w", "Track 2");
    let pending = YtmPendingResolve {
        track: ytm1.clone(),
        start_pos: 0.0,
        start_paused: false,
        retried_transient: false,
        resume_tracker: None,
        auth_epoch: 1,
    };
    let ok_stream = Ok(azurose_online::ytm::ResolvedStream {
        video_id: ytm1.video_id.clone(),
        url: "https://r1.googlevideo.com/v".to_owned(),
        format_id: "251".to_owned(),
        acodec: "opus".to_owned(),
        abr_kbps: 140,
        asr_hz: 48000,
        duration_s: Some(180.0),
        quality: YtmQuality::High,
        auth_epoch: 0,
        expires_at: SystemTime::now() + Duration::from_secs(600),
    });

    // Generation advanced by Next/Previous -> old result MUST be dropped.
    assert_eq!(
        classify_resolve_outcome(1, 2, &pending, Some(&ytm1.key), &ok_stream),
        ResolveOutcomeAction::StaleDrop
    );
    // Even with matching generation, if queue moved away -> dropped.
    assert_eq!(
        classify_resolve_outcome(2, 2, &pending, Some(&ytm2.key), &ok_stream),
        ResolveOutcomeAction::StaleDrop
    );
    // Current track + matching generation + paused toggle -> caches without playing.
    let mut paused = pending;
    paused.start_paused = true;
    assert_eq!(
        classify_resolve_outcome(2, 2, &paused, Some(&ytm1.key), &ok_stream),
        ResolveOutcomeAction::CacheAndPause
    );
}

#[test]
fn resolving_state_isolation_never_records_play_stats_and_classifies_errors() {
    let mut tracker = PlayTracker::default();
    tracker.reset(None);
    assert!(tracker.on_time_pos(50.0, 100.0, true).is_none());

    tracker.reset_at(Some("ytm:dQw4w9WgXcQ".to_owned()), 0.0, 0.0);
    let mut returned_key = None;
    for s in 1..=80 {
        if let Some(k) = tracker.on_time_pos(s as f64, 100.0, true) {
            returned_key = Some(k);
        }
    }
    assert!(returned_key.as_deref().is_some_and(track_key_is_ytm));

    let ytm = ytm_track("dQw4w9WgXcQ", "Track");
    let pending = YtmPendingResolve {
        track: ytm.clone(),
        start_pos: 0.0,
        start_paused: false,
        retried_transient: false,
        resume_tracker: None,
        auth_epoch: 1,
    };
    assert_eq!(
        classify_resolve_outcome(
            1,
            1,
            &pending,
            Some(&ytm.key),
            &Err(azurose_online::ytm::YtmError::Offline("dns".into()))
        ),
        ResolveOutcomeAction::StopOffline
    );
    assert_eq!(
        classify_resolve_outcome(
            1,
            1,
            &pending,
            Some(&ytm.key),
            &Err(azurose_online::ytm::YtmError::Transient("429".into()))
        ),
        ResolveOutcomeAction::RetryTransient
    );
    let mut retried = pending;
    retried.retried_transient = true;
    assert_eq!(
        classify_resolve_outcome(
            1,
            1,
            &retried,
            Some(&ytm.key),
            &Err(azurose_online::ytm::YtmError::Transient("429".into()))
        ),
        ResolveOutcomeAction::SkipPermanent
    );
}

#[test]
fn premature_http_eof_retries_once_instead_of_stepping_queue() {
    let key = "ytm:dQw4w9WgXcQ";
    assert!(is_premature_http_eof(true, 45.0, 180.0, key, None));
    assert!(!is_premature_http_eof(true, 45.0, 180.0, key, Some(key)));
    assert!(!is_premature_http_eof(true, 178.5, 180.0, key, None));
    assert!(!is_premature_http_eof(false, 45.0, 180.0, key, None));
}

#[test]
fn radio_dedup_skips_existing_and_caps_batch() {
    let existing = ytm_track("dQw4w9WgXcQ", "A");
    let cand1 = existing.clone();
    let cand2 = ytm_track("Qp3b-RXtz4w", "B");
    let cand3 = cand2.clone();
    let cand4 = ytm_track("oHg5SJYRHA0", "C");
    let out = dedup_radio_tracks(
        &[azurose_core::PlayableTrack::YouTubeMusic(existing)],
        vec![cand1, cand2, cand3, cand4],
        1,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].ytm_track().unwrap().video_id, "Qp3b-RXtz4w");
}

#[test]
fn autoplay_radio_requires_off_repeat_and_near_tail_ytm() {
    let ytm = ytm_track("dQw4w9WgXcQ", "A");
    let q = [
        azurose_core::PlayableTrack::YouTubeMusic(ytm.clone()),
        azurose_core::PlayableTrack::YouTubeMusic(ytm.clone()),
        azurose_core::PlayableTrack::YouTubeMusic(ytm),
    ];
    let pending = |idx: usize| Some(q.len() - idx - 1);
    let last = q.last();
    assert!(
        should_trigger_autoplay_radio(
            true,
            true,
            crate::protocol::types::RepeatMode::Off,
            false,
            pending(0),
            last
        )
        .is_none()
    );
    assert!(
        should_trigger_autoplay_radio(
            true,
            true,
            crate::protocol::types::RepeatMode::Off,
            false,
            pending(1),
            last
        )
        .is_some()
    );
    assert!(
        should_trigger_autoplay_radio(
            true,
            true,
            crate::protocol::types::RepeatMode::All,
            false,
            pending(2),
            last
        )
        .is_none()
    );
    assert!(
        should_trigger_autoplay_radio(
            true,
            false,
            crate::protocol::types::RepeatMode::Off,
            false,
            pending(2),
            last
        )
        .is_none()
    );
    assert!(
        should_trigger_autoplay_radio(
            true,
            true,
            crate::protocol::types::RepeatMode::Off,
            true,
            pending(2),
            last
        )
        .is_none()
    );
    // Nothing is playing: no seed even at the tail.
    assert!(
        should_trigger_autoplay_radio(
            true,
            true,
            crate::protocol::types::RepeatMode::Off,
            false,
            None,
            last
        )
        .is_none()
    );
}

#[test]
fn redacted_string_debug_hides_secret_payload() {
    let s = RedactedString::new("SAPISID=very_secret_cookie".to_owned());
    let formatted = format!("{s:?}");
    assert!(!formatted.contains("very_secret_cookie"));
    assert!(formatted.contains("<redacted>"));
}

#[test]
fn guest_epoch_cache_insert_and_lookup_hits_when_auth_epoch_is_one() {
    let mut cache = azurose_online::ytm::StreamUrlCache::new();
    let raw = azurose_online::ytm::ResolvedStream {
        video_id: "dQw4w9WgXcQ".to_owned(),
        url: "https://r1.googlevideo.com/videoplayback".to_owned(),
        format_id: "251".to_owned(),
        acodec: "opus".to_owned(),
        abr_kbps: 140,
        asr_hz: 48000,
        duration_s: Some(180.0),
        quality: YtmQuality::High,
        auth_epoch: 0,
        expires_at: SystemTime::now() + Duration::from_secs(600),
    };
    // Guest startup advances auth_epoch to 1; resolver leaves stream.auth_epoch = 0.
    assert!(cache_resolved_stream_for_epoch(
        &mut cache,
        1,
        1,
        raw.clone()
    ));
    assert!(
        cache
            .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
            .is_some()
    );
    // Mismatched pending epoch (auth changed mid-flight) must not pollute new epoch.
    assert!(!cache_resolved_stream_for_epoch(&mut cache, 2, 1, raw));
    assert!(
        cache
            .get("dQw4w9WgXcQ", YtmQuality::High, 2, SystemTime::now())
            .is_none()
    );
}

#[test]
fn preresolve_failed_set_tracks_epoch_and_clears_with_ytm_state() {
    let mut ytm = YtmState::with_resolver(Arc::new(azurose_online::ytm::YtDlpResolver::new()));
    ytm.auth_epoch = 1;
    let key = ("dQw4w9WgXcQ".to_owned(), 1u64);
    ytm.preresolve_failed.insert(key.clone());
    assert!(ytm.preresolve_failed.contains(&key));
    assert!(
        !ytm.preresolve_failed
            .contains(&("dQw4w9WgXcQ".to_owned(), 2))
    );
    ytm.preresolve_failed.clear();
    assert!(ytm.preresolve_failed.is_empty());
}

#[test]
fn should_preresolve_triggers_early_after_one_point_five_seconds() {
    assert!(!should_preresolve(0.0, 240.0));
    assert!(!should_preresolve(1.4, 240.0));
    assert!(should_preresolve(1.5, 240.0));
    // Short track (< 60s remaining) is eligible immediately.
    assert!(should_preresolve(0.0, 16.0));
    assert!(!should_preresolve(0.0, 0.0));
    assert!(!should_preresolve(f64::NAN, 120.0));
}

#[test]
fn playback_failed_retry_evicts_cache_on_initial_and_final_failure() {
    let ytm = ytm_track("dQw4w9WgXcQ", "A");
    let mut cache = azurose_online::ytm::StreamUrlCache::new();
    let make_stream = || azurose_online::ytm::ResolvedStream {
        video_id: ytm.video_id.clone(),
        url: "https://r1.googlevideo.com/videoplayback".to_owned(),
        format_id: "251".to_owned(),
        acodec: "opus".to_owned(),
        abr_kbps: 130,
        asr_hz: 48000,
        duration_s: Some(180.0),
        quality: YtmQuality::High,
        auth_epoch: 1,
        expires_at: SystemTime::now() + Duration::from_secs(600),
    };
    cache.insert(make_stream());
    let mut fail_retried_key = None;

    // 1st failure: evicts cache, records retry key, and allows 1 retry.
    assert!(prepare_ytm_playback_failure_retry(
        &mut cache,
        &mut fail_retried_key,
        true,
        &ytm
    ));
    assert_eq!(fail_retried_key.as_deref(), Some(ytm.key.as_ref()));
    assert!(
        cache
            .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
            .is_none()
    );

    // 2nd (final) failure after retry cached a broken URL: refuses another retry AND evicts cache.
    cache.insert(make_stream());
    assert!(!prepare_ytm_playback_failure_retry(
        &mut cache,
        &mut fail_retried_key,
        true,
        &ytm
    ));
    assert!(
        cache
            .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
            .is_none()
    );
}
