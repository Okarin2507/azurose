//! Tests for the ReplayGain apply pipeline (ADR 0003 R4).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
#[cfg(feature = "fd-io")]
use std::sync::Arc;

use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;

use super::*;
use crate::library::{
    LibraryStore, REPLAY_GAIN_KEY, REPLAY_GAIN_WRITE_FAILED_KEY, SCAN_SCHEMA_KEY, TrackDto,
};
use crate::models::Track;
use crate::r128::{R128TrackResult, album_gain_with_clip_prevention};
use crate::scanner::{PrunePolicy, ScanOptions, ScanResult, Scanner, file_stamp};
#[cfg(feature = "fd-io")]
use crate::scanner::{ExternalFeed, RootStatus, SafFile, is_saf_path};
use crate::tag_writer::fault::{self, Point};
#[cfg(feature = "fd-io")]
use crate::test_util::DirOpener;
use crate::test_util::{Fixture, TestEnv, write_flac};

// ---- helpers -------------------------------------------------------------------------------

fn quick() -> ScanOptions {
    ScanOptions {
        prune: PrunePolicy::Safe,
        max_threads: Some(1),
        ..Default::default()
    }
}

fn scan(env: &TestEnv, force: bool) -> ScanResult {
    Scanner::scan(
        std::slice::from_ref(&env.music),
        ScanOptions { force, ..quick() },
        None,
        None,
    )
    .unwrap()
}

fn track_by_path(path: &Path) -> Track {
    LibraryStore::load()
        .unwrap()
        .into_iter()
        .flat_map(|album| album.tracks)
        .find(|track| Path::new(&track.file_path) == path)
        .unwrap_or_else(|| panic!("track not in library: {}", path.display()))
}

fn raw_track(path: &Path) -> TrackDto {
    LibraryStore::load_raw()
        .unwrap()
        .into_values()
        .flat_map(|album| album.tracks.unwrap_or_default())
        .find(|track| track.file_path.as_deref() == Some(path.to_string_lossy().as_ref()))
        .unwrap_or_else(|| panic!("track not in library.json: {}", path.display()))
}

fn result(gain_db: f32, peak: f32, energy: f64) -> R128TrackResult {
    R128TrackResult {
        gain_db,
        peak,
        integrated_lufs: -18.0 - gain_db,
        block_energies: vec![energy],
    }
}

/// What `R128Analyzer::finish` returns for a track shorter than one 400 ms block, or one whose
/// every block falls below the absolute gate.
fn silent_result() -> R128TrackResult {
    R128TrackResult {
        gain_db: 0.0,
        peak: 0.0,
        integrated_lufs: f32::NEG_INFINITY,
        block_energies: Vec::new(),
    }
}

#[cfg(feature = "fd-io")]
fn only_raw_track() -> TrackDto {
    LibraryStore::load_raw()
        .unwrap()
        .into_values()
        .flat_map(|album| album.tracks.unwrap_or_default())
        .next()
        .expect("one track in library.json")
}

#[cfg(feature = "fd-io")]
fn saf_file(document_id: &str, name: &str, stamp: (i64, i64)) -> SafFile {
    SafFile {
        document_id: document_id.to_owned(),
        uri: format!("test://{name}"),
        mtime_ms: stamp.0,
        size: stamp.1,
    }
}

#[cfg(feature = "fd-io")]
fn saf_feed(env: &TestEnv, document_id: &str, name: &str, stamp: (i64, i64)) -> ExternalFeed {
    let mut feed = ExternalFeed::new();
    feed.set_opener(Arc::new(DirOpener(env.music.clone())));
    feed.add_saf_file(saf_file(document_id, name, stamp));
    feed.add_saf_root("primary:Music", RootStatus::Complete);
    feed
}

/// The default [`RgWriteAccess::stamp_after_write`] cannot stat `/saf/<doc>`; the fd backend must
/// fall back to the written descriptor's metadata.
#[cfg(feature = "fd-io")]
struct LogicalGate {
    id: String,
    file: PathBuf,
    scratch: PathBuf,
}

#[cfg(feature = "fd-io")]
impl RgWriteAccess for LogicalGate {
    fn check(&self, id: &str) -> RgAccess {
        if id == self.id {
            RgAccess::Writable
        } else {
            RgAccess::ReadOnly
        }
    }

    fn open_rw(&self, id: &str) -> Option<File> {
        (id == self.id)
            .then(|| File::options().read(true).write(true).open(&self.file).ok())
            .flatten()
    }

    fn scratch_dir(&self) -> PathBuf {
        self.scratch.clone()
    }
}

fn close(actual: f64, expected: f32) -> bool {
    (actual - f64::from(expected)).abs() <= 0.0051
}

fn write_failed(raw: &TrackDto) -> bool {
    raw.extra
        .get(REPLAY_GAIN_WRITE_FAILED_KEY)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

struct Gate {
    scratch: PathBuf,
    read_only: HashSet<String>,
    needs_permission: HashSet<String>,
    grant_on_second_check: bool,
    use_fd: bool,
    checks: RefCell<HashMap<String, usize>>,
    opens: Cell<usize>,
}

impl Gate {
    fn writable(scratch: PathBuf) -> Self {
        Self {
            scratch,
            read_only: HashSet::new(),
            needs_permission: HashSet::new(),
            grant_on_second_check: false,
            use_fd: false,
            checks: RefCell::new(HashMap::new()),
            opens: Cell::new(0),
        }
    }

    fn with_read_only(mut self, id: &str) -> Self {
        self.read_only.insert(id.to_owned());
        self
    }

    fn with_needs_permission(mut self, id: &str) -> Self {
        self.needs_permission.insert(id.to_owned());
        self
    }

    fn granting_on_second_check(mut self) -> Self {
        self.grant_on_second_check = true;
        self
    }

    #[cfg(feature = "fd-io")]
    fn with_fd(mut self) -> Self {
        self.use_fd = true;
        self
    }

    fn check_count(&self, id: &str) -> usize {
        self.checks.borrow().get(id).copied().unwrap_or(0)
    }

    fn open_count(&self) -> usize {
        self.opens.get()
    }
}

impl RgWriteAccess for Gate {
    fn check(&self, id: &str) -> RgAccess {
        let count = {
            let mut checks = self.checks.borrow_mut();
            let count = checks.entry(id.to_owned()).or_insert(0);
            *count += 1;
            *count
        };
        if self.needs_permission.contains(id) {
            if self.grant_on_second_check && count >= 2 {
                RgAccess::Writable
            } else {
                RgAccess::NeedsPermission
            }
        } else if self.read_only.contains(id) {
            RgAccess::ReadOnly
        } else {
            RgAccess::Writable
        }
    }

    fn open_rw(&self, id: &str) -> Option<File> {
        self.opens.set(self.opens.get() + 1);
        if !self.use_fd {
            return None;
        }
        File::options().read(true).write(true).open(id).ok()
    }

    fn scratch_dir(&self) -> PathBuf {
        self.scratch.clone()
    }
}

fn apply_one(id: &str, gain_db: f32, peak: f32, gate: &dyn RgWriteAccess) -> RgApplyReport {
    apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![RgTrackMeasure::measured(id, result(gain_db, peak, 0.1))],
        }],
        gate,
        false,
    )
    .unwrap()
}

// ---- tests ---------------------------------------------------------------------------------

#[test]
fn apply_writes_tags_cache_and_stamps_so_a_rescan_does_not_reparse() {
    let env = TestEnv::new("rg-apply");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    let first = scan(&env, false);
    assert_eq!(first.added_tracks, 2, "{first:?}");
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;

    let r1 = result(-6.0, 0.5, 0.1);
    let r2 = result(-3.0, 0.8, 0.2);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&r1, &r2]);
    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![
                RgTrackMeasure::measured(id_a.clone(), r1),
                RgTrackMeasure::measured(id_b.clone(), r2),
            ],
        }],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.tracks_updated, 2);
    for (path, track_gain, track_peak) in [(&a, -6.0, 0.5), (&b, -3.0, 0.8)] {
        let tags = read_replaygain_tags(path);
        assert!(close(tags.track_gain_db.unwrap(), track_gain), "{tags:?}");
        assert!(close(tags.track_peak.unwrap(), track_peak), "{tags:?}");
        assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
        assert!(close(tags.album_peak.unwrap(), album_peak), "{tags:?}");
    }

    let raw = raw_track(&a);
    let stamp = file_stamp(&a).unwrap();
    assert_eq!((raw.mtime, raw.size), (Some(stamp.0), Some(stamp.1)));
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-6.0_f32)
    );
    assert!(!write_failed(&raw));

    // The one library save refreshed the stamps, so a plain rescan has nothing to re-parse.
    let again = scan(&env, false);
    assert_eq!(again.updated_tracks, 0, "{again:?}");
    assert!(again.updated_ids.is_empty());
}

#[test]
fn a_rescan_follows_the_tag_in_the_file() {
    let env = TestEnv::new("rg-tag-wins");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);

    crate::test_util::set_replaygain(&a, ("-4.00 dB", "0.800000"), Some(("-5.50 dB", "0.900000")));
    let res = scan(&env, false);
    assert_eq!(res.updated_tracks, 1, "{res:?}");

    let track = track_by_path(&a);
    assert_eq!(track.replay_gain.track_gain_db, Some(-4.0));
    assert_eq!(track.replay_gain.track_peak, Some(0.8));
    assert_eq!(track.replay_gain.album_gain_db, Some(-5.5));
}

#[test]
fn a_failed_write_keeps_the_new_cache_over_the_stale_tag_until_a_write_succeeds() {
    let env = TestEnv::new("rg-write-failed");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let gate = Gate::writable(env.root.join("scratch"));

    // First apply puts an old value into the file and the cache.
    let report = apply_one(&id, -3.0, 0.6, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -3.0));

    // Second apply fails before the rename: the file keeps the old bytes and tag.
    let before = fs::read(&a).unwrap();
    fault::arm(Some(Point::BeforeRename));
    let report = apply_one(&id, -7.0, 0.4, &gate);
    assert_eq!(report.write_failed, 1, "{report:?}");
    assert!(
        matches!(report.files[0].outcome, RgOutcome::WriteFailed(_)),
        "{report:?}"
    );
    assert_eq!(fs::read(&a).unwrap(), before, "the file is untouched");
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -3.0));

    let raw = raw_track(&a);
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-7.0_f32),
        "the new value is cached"
    );
    assert!(write_failed(&raw), "the marker is set");

    // A forced re-parse must ignore the stale tag and keep the newer cache + marker.
    let res = scan(&env, true);
    assert_eq!(res.updated_tracks, 1, "{res:?}");
    let track = track_by_path(&a);
    assert_eq!(track.replay_gain.track_gain_db, Some(-7.0));
    let raw = raw_track(&a);
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-7.0_f32)
    );
    assert!(write_failed(&raw), "the marker survives the re-parse");

    // A later successful apply writes the file and clears the marker.
    let report = apply_one(&id, -7.0, 0.4, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -7.0));
    let raw = raw_track(&a);
    assert!(!write_failed(&raw), "the successful write clears it");
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(-7.0_f32)
    );
    let again = scan(&env, false);
    assert_eq!(again.updated_tracks, 0, "{again:?}");
}

#[test]
fn an_unattended_scan_reports_needs_permission_without_asking() {
    let env = TestEnv::new("rg-unattended");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let gate = Gate::writable(env.root.join("scratch")).with_needs_permission(&id);

    let report = apply_one(&id, -7.0, 0.4, &gate);
    assert_eq!(report.needs_permission, 1, "{report:?}");
    assert_eq!(report.files[0].outcome, RgOutcome::NeedsPermission);
    assert_eq!(gate.check_count(&id), 1, "no second check while unattended");
    assert_eq!(gate.open_count(), 0, "the file is never opened");
    assert_eq!(
        read_replaygain_tags(&a).track_gain_db,
        None,
        "no tag is written"
    );

    let track = track_by_path(&a);
    assert_eq!(track.replay_gain.track_gain_db, Some(-7.0));
    let raw = raw_track(&a);
    assert!(write_failed(&raw));
}

#[test]
fn an_attended_scan_checks_once_more_and_writes_after_the_grant() {
    let env = TestEnv::new("rg-attended");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let gate = Gate::writable(env.root.join("scratch"))
        .with_needs_permission(&id)
        .granting_on_second_check();

    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![RgTrackMeasure::measured(id.clone(), result(-6.0, 0.5, 0.1))],
        }],
        &gate,
        true,
    )
    .unwrap();

    assert_eq!(report.written, 1, "{report:?}");
    assert_eq!(
        gate.check_count(&id),
        2,
        "the platform gets its second chance"
    );
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -6.0));
    assert!(!write_failed(&raw_track(&a)));
}

#[test]
fn an_android_1_0_1_cache_entry_loads_and_is_replaced_by_the_next_apply() {
    let env = TestEnv::new("rg-legacy-cache");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);

    // Shape of an Android 1.0.1 entry: scanSchema 1, gain only in library.json.
    let mut raw = LibraryStore::load_raw().unwrap();
    for album in raw.values_mut() {
        for track in album.tracks.iter_mut().flatten() {
            if track
                .file_path
                .as_deref()
                .is_some_and(|path| path.ends_with("01.flac"))
            {
                track
                    .extra
                    .insert(SCAN_SCHEMA_KEY.to_owned(), serde_json::json!(1));
                track.extra.insert(
                    REPLAY_GAIN_KEY.to_owned(),
                    serde_json::json!({"trackGain": -9.0, "albumGain": -8.0}),
                );
            }
        }
    }
    {
        let _guard = LibraryStore::write_lock().lock().unwrap();
        LibraryStore::save_raw(&raw).unwrap();
    }

    let loaded = track_by_path(&a);
    assert_eq!(loaded.replay_gain.track_gain_db, Some(-9.0));
    assert_eq!(loaded.replay_gain.album_gain_db, Some(-8.0));

    let id = loaded.id;
    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_one(&id, -5.0, 0.7, &gate);
    assert_eq!(report.written, 1, "{report:?}");

    let track = track_by_path(&a);
    assert_eq!(track.replay_gain.track_gain_db, Some(-5.0));
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -5.0));
    assert!(!write_failed(&raw_track(&a)));
}

#[test]
fn an_album_pools_measured_tracks_and_isolates_failed_ones() {
    let env = TestEnv::new("rg-album-errors");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    let c = env.music.join("Album/03.flac");
    let d = env.music.join("Album/04.flac");
    for (path, title, number) in [
        (&a, "One", 1),
        (&b, "Two", 2),
        (&c, "Three", 3),
        (&d, "Four", 4),
    ] {
        write_flac(path, &Fixture::new(title, "Artist", "Album", number));
    }
    scan(&env, false);
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;
    let id_c = track_by_path(&c).id;
    let id_d = track_by_path(&d).id;

    let r_a = result(-6.0, 0.5, 0.1);
    let r_d = result(-2.0, 0.9, 0.2);
    let r_c = result(-4.0, 0.7, 0.3);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&r_a, &r_d, &r_c]);
    let gate = Gate::writable(env.root.join("scratch")).with_read_only(&id_d);

    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![
                RgTrackMeasure::measured(id_a.clone(), r_a),
                RgTrackMeasure::failed(id_b.clone(), "decoder exploded"),
                RgTrackMeasure::measured(id_c.clone(), r_c),
                RgTrackMeasure::measured(id_d.clone(), r_d),
            ],
        }],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.write_failed, 1);
    assert_eq!(report.skipped, 1);
    assert!(matches!(
        report.outcome(&id_b),
        Some(RgOutcome::Skipped(reason)) if reason.contains("decoder exploded")
    ));
    assert!(matches!(
        report.outcome(&id_d),
        Some(RgOutcome::WriteFailed(_))
    ));

    for (path, gain) in [(&a, -6.0), (&c, -4.0)] {
        let tags = read_replaygain_tags(path);
        assert!(close(tags.track_gain_db.unwrap(), gain), "{tags:?}");
        assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
        assert!(close(tags.album_peak.unwrap(), album_peak), "{tags:?}");
    }
    // The failed write keeps its new cache (pooled with all measured tracks) and the marker.
    let raw_d = raw_track(&d);
    assert!(close(
        raw_d.extra[REPLAY_GAIN_KEY]["trackGain"].as_f64().unwrap(),
        -2.0
    ));
    assert!(close(
        raw_d.extra[REPLAY_GAIN_KEY]["albumGain"].as_f64().unwrap(),
        album_gain
    ));
    assert!(write_failed(&raw_d));
    assert_eq!(read_replaygain_tags(&d).track_gain_db, None);

    // The decode failure is skipped without touching the cache or the marker.
    let raw_b = raw_track(&b);
    assert!(raw_b.extra.get(REPLAY_GAIN_KEY).is_none());
    assert!(!write_failed(&raw_b));
}

#[cfg(feature = "fd-io")]
#[test]
fn the_fd_backend_writes_tags_when_the_gate_supplies_a_descriptor() {
    let env = TestEnv::new("rg-fd-backend");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let scratch = env.root.join("fd-scratch");
    let gate = Gate::writable(scratch.clone()).with_fd();

    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert_eq!(gate.open_count(), 1);
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -6.0));
    let leftovers: Vec<_> = fs::read_dir(&scratch).unwrap().collect();
    assert!(
        leftovers.is_empty(),
        "the backup and work copies are removed"
    );
}

#[test]
fn opus_gets_r128_tags_only_through_apply() {
    let env = TestEnv::new("rg-opus");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../contracts/fixtures/desktop-1.0.0/audio/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus",
    );
    let song = env.music.join("song.opus");
    fs::create_dir_all(&env.music).unwrap();
    fs::copy(&fixture, &song).unwrap();
    scan(&env, false);
    let id = track_by_path(&song).id;
    let gate = Gate::writable(env.root.join("scratch"));

    let measured = result(-6.5, 0.9, 0.1);
    let (album_gain, _) = album_gain_with_clip_prevention([&measured]);
    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![RgTrackMeasure::measured(id, measured)],
        }],
        &gate,
        false,
    )
    .unwrap();
    assert_eq!(report.written, 1, "{report:?}");

    let tagged = Probe::open(&song).unwrap().read().unwrap();
    let tag = tagged.primary_tag().unwrap();
    assert!(tag.get_string(ItemKey::R128TrackGain).is_some());
    assert!(tag.get_string(ItemKey::R128AlbumGain).is_some());
    for key in [
        ItemKey::ReplayGainTrackGain,
        ItemKey::ReplayGainTrackPeak,
        ItemKey::ReplayGainAlbumGain,
        ItemKey::ReplayGainAlbumPeak,
    ] {
        assert!(tag.get_string(key).is_none(), "{key:?} left in Opus");
    }

    let tags = read_replaygain_tags(&song);
    assert!(close(tags.track_gain_db.unwrap(), -6.5), "{tags:?}");
    assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
    assert_eq!(tags.track_peak, None, "R128 has no peak tag");
    assert_eq!(track_by_path(&song).replay_gain.track_gain_db, Some(-6.5));
}

#[cfg(feature = "fd-io")]
#[test]
fn a_saf_fd_write_refreshes_stamps_and_clears_the_marker() {
    let env = TestEnv::new("rg-saf-fd");
    let file = env.music.join("s1.flac");
    write_flac(&file, &Fixture::new("One", "Artist", "Saf Album", 1));
    let doc = "primary:Music/Saf Album/01.flac";
    let initial = file_stamp(&file).unwrap();
    let feed = saf_feed(&env, doc, "s1.flac", initial);
    let first = Scanner::scan_sources(&[&feed], quick(), None, None).unwrap();
    assert_eq!(first.added_tracks, 1, "{first:?}");

    let raw = only_raw_track();
    let id = raw.id.clone().expect("track id");
    assert!(is_saf_path(&id), "{id}");
    assert_eq!((raw.mtime, raw.size), (Some(initial.0), Some(initial.1)));

    let gate = LogicalGate {
        id: id.clone(),
        file: file.clone(),
        scratch: env.root.join("scratch"),
    };
    let before = fs::read(&file).unwrap();

    // The fd backend fails before writing back: bytes and stamps unchanged, marker set.
    fault::arm(Some(Point::BeforeSave));
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.write_failed, 1, "{report:?}");
    assert_eq!(fs::read(&file).unwrap(), before, "the file is untouched");
    let raw = only_raw_track();
    assert!(write_failed(&raw), "the marker is set");
    assert_eq!(
        (raw.mtime, raw.size),
        (Some(initial.0), Some(initial.1)),
        "a failed write keeps the stamps"
    );

    // A successful fd write must clear the marker and take the stamp from the descriptor, since
    // the logical `/saf/...` id has no real path to stat.
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    let raw = only_raw_track();
    assert!(!write_failed(&raw), "the successful write clears it");
    let written = file_stamp(&file).unwrap();
    assert_eq!(
        (raw.mtime, raw.size),
        (Some(written.0), Some(written.1)),
        "the stamps are refreshed from the written descriptor"
    );
    assert_ne!(written, initial, "the tag write changed the file");
    assert!(close(read_replaygain_tags(&file).track_gain_db.unwrap(), -6.0));

    // A non-forced rescan with the stored SAF stamps has nothing to re-parse.
    let feed = saf_feed(&env, doc, "s1.flac", written);
    let again = Scanner::scan_sources(&[&feed], quick(), None, None).unwrap();
    assert_eq!(again.updated_tracks, 0, "{again:?}");
    assert!(again.updated_ids.is_empty(), "{again:?}");
}

#[cfg(feature = "fd-io")]
#[test]
fn an_fd_write_failure_keeps_the_file_and_sets_the_marker() {
    let env = TestEnv::new("rg-fd-fault");
    let a = env.music.join("Album/01.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    scan(&env, false);
    let id = track_by_path(&a).id;
    let gate = Gate::writable(env.root.join("scratch")).with_fd();
    let before = fs::read(&a).unwrap();

    fault::arm(Some(Point::BeforeSave));
    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.write_failed, 1, "{report:?}");
    assert_eq!(fs::read(&a).unwrap(), before, "the file is untouched");
    assert_eq!(read_replaygain_tags(&a).track_gain_db, None);
    assert!(write_failed(&raw_track(&a)), "the marker is set");

    let report = apply_one(&id, -6.0, 0.5, &gate);
    assert_eq!(report.written, 1, "{report:?}");
    assert!(!write_failed(&raw_track(&a)));
    assert!(close(read_replaygain_tags(&a).track_gain_db.unwrap(), -6.0));
}

#[test]
fn a_short_track_gets_zero_track_tags_and_the_pooled_album_tags() {
    let env = TestEnv::new("rg-short-mixed");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    scan(&env, false);
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;

    let r_a = result(-6.0, 0.5, 0.1);
    let (album_gain, album_peak) = album_gain_with_clip_prevention([&r_a]);
    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![
                RgTrackMeasure::measured(id_a, r_a),
                RgTrackMeasure::measured(id_b.clone(), silent_result()),
            ],
        }],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.skipped, 0, "{report:?}");
    let tags = read_replaygain_tags(&b);
    assert_eq!(tags.track_gain_db, Some(0.0), "{tags:?}");
    assert_eq!(tags.track_peak, Some(0.0), "{tags:?}");
    assert!(close(tags.album_gain_db.unwrap(), album_gain), "{tags:?}");
    assert!(close(tags.album_peak.unwrap(), album_peak), "{tags:?}");

    let raw = raw_track(&b);
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackGain"],
        serde_json::json!(0.0_f32)
    );
    assert_eq!(
        raw.extra[REPLAY_GAIN_KEY]["trackPeak"],
        serde_json::json!(0.0_f32)
    );
    assert!(close(
        raw.extra[REPLAY_GAIN_KEY]["albumGain"].as_f64().unwrap(),
        album_gain
    ));
    assert!(!write_failed(&raw));
}

#[test]
fn an_all_silent_album_writes_zero_track_and_album_tags() {
    let env = TestEnv::new("rg-all-silent");
    let a = env.music.join("Album/01.flac");
    let b = env.music.join("Album/02.flac");
    write_flac(&a, &Fixture::new("One", "Artist", "Album", 1));
    write_flac(&b, &Fixture::new("Two", "Artist", "Album", 2));
    scan(&env, false);
    let id_a = track_by_path(&a).id;
    let id_b = track_by_path(&b).id;

    let gate = Gate::writable(env.root.join("scratch"));
    let report = apply_replay_gain_results(
        &[RgAlbumJob {
            tracks: vec![
                RgTrackMeasure::measured(id_a, silent_result()),
                RgTrackMeasure::measured(id_b, silent_result()),
            ],
        }],
        &gate,
        false,
    )
    .unwrap();

    assert_eq!(report.written, 2, "{report:?}");
    assert_eq!(report.skipped, 0, "{report:?}");
    for path in [&a, &b] {
        let tags = read_replaygain_tags(path);
        assert_eq!(tags.track_gain_db, Some(0.0), "{tags:?}");
        assert_eq!(tags.track_peak, Some(0.0), "{tags:?}");
        assert_eq!(tags.album_gain_db, Some(0.0), "{tags:?}");
        assert_eq!(tags.album_peak, Some(0.0), "{tags:?}");
        let raw = raw_track(path);
        for (key, value) in [
            ("trackGain", 0.0),
            ("trackPeak", 0.0),
            ("albumGain", 0.0),
            ("albumPeak", 0.0),
        ] {
            assert_eq!(
                raw.extra[REPLAY_GAIN_KEY][key],
                serde_json::json!(value),
                "{key} for {}",
                path.display()
            );
        }
        assert!(!write_failed(&raw));
    }
}
