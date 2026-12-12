//! Contract tests over the on-disk fixtures written by the frozen 1.x apps (WP2.1).
//!
//! Fixtures live in `contracts/fixtures/{desktop-1.0.0,android-1.0.1}/` (see the README there). Each
//! test reads a fixture with the current core, writes it back, and diffs the result semantically:
//! every key and value of the input must come back unchanged (numbers compare by value, object
//! key order is ignored). Keys the core *adds* (typed defaults) are allowed and only reported.
//!
//! Tests that fail because today's core cannot yet read what the other app wrote are marked
//! `#[ignore = "WP2.x: …"]`: they are the work list for the merge WPs. `cargo test -- --ignored`
//! runs them; each one is expected to fail until its WP lands, then its `ignore` is removed.

use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Once;

use azurose_core::library::{LibraryMap, map_album};
use azurose_core::listens::{Listen, ListenStore};
use azurose_core::{
    AppSettings, BackupBundle, BackupImportOptions, BackupImportReport, CollectionsData,
    MapOutcome, PlayStats, SessionState, TrackPathMapper, export_backup_bundle, parse_m3u,
    prepare_backup_import, read_backup_zip, write_backup_zip,
};
use serde_json::{Map, Value};

const DESKTOP: &str = "desktop-1.0.0";
const ANDROID: &str = "android-1.0.1";

/// Neutral roots the fixtures were scrubbed to (README).
const DESKTOP_MUSIC: &str = "/home/user/Music";
const ANDROID_MUSIC: &str = "/storage/emulated/0/Music";

/// A key no 1.x app writes; injected to prove unknown keys survive through `extra`.
const UNKNOWN_KEY: &str = "ZzContractUnknownKey";

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

fn fixture(set: &str, rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures")
        .join(set)
        .join(rel)
}

fn read_text(set: &str, rel: &str) -> String {
    let path = fixture(set, rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn read_json(set: &str, rel: &str) -> Value {
    serde_json::from_str(&read_text(set, rel)).expect("fixture is valid JSON")
}

/// Every path in `orig` must exist in `out` with an equal value. Returns the lost/changed paths.
fn lost_paths(orig: &Value, out: &Value) -> Vec<String> {
    fn walk(orig: &Value, out: &Value, path: &str, diffs: &mut Vec<String>) {
        match (orig, out) {
            (Value::Object(a), Value::Object(b)) => {
                for (k, v) in a {
                    let p = format!("{path}/{k}");
                    match b.get(k) {
                        Some(w) => walk(v, w, &p, diffs),
                        None => diffs.push(format!("{p}: missing (was {v})")),
                    }
                }
            }
            (Value::Array(a), Value::Array(b)) => {
                if a.len() != b.len() {
                    diffs.push(format!("{path}: array length {} -> {}", a.len(), b.len()));
                    return;
                }
                for (i, (v, w)) in a.iter().zip(b).enumerate() {
                    walk(v, w, &format!("{path}[{i}]"), diffs);
                }
            }
            (Value::Number(a), Value::Number(b)) => {
                // Integers compare exactly (timestamps, IDs); only mixed or float values go through f64.
                let same = match (a.as_i64(), b.as_i64(), a.as_u64(), b.as_u64()) {
                    (Some(x), Some(y), _, _) => x == y,
                    (_, _, Some(x), Some(y)) => x == y,
                    _ => a.as_f64() == b.as_f64(),
                };
                if !same {
                    diffs.push(format!("{path}: {a} -> {b}"));
                }
            }
            (a, b) => {
                if a != b {
                    diffs.push(format!("{path}: {a} -> {b}"));
                }
            }
        }
    }
    let mut diffs = Vec::new();
    walk(orig, out, "", &mut diffs);
    diffs
}

/// Keys present in `out` but not in `orig` (top level and one level down); informational only.
fn added_keys(orig: &Value, out: &Value) -> BTreeSet<String> {
    let mut added = BTreeSet::new();
    if let (Value::Object(a), Value::Object(b)) = (orig, out) {
        for k in b.keys() {
            if !a.contains_key(k) {
                added.insert(k.clone());
            }
        }
    }
    added
}

fn assert_round_trip(what: &str, orig: &Value, out: &Value) {
    let lost = lost_paths(orig, out);
    let added = added_keys(orig, out);
    if !added.is_empty() {
        eprintln!("{what}: keys added on write (allowed): {added:?}");
    }
    assert!(
        lost.is_empty(),
        "{what}: {} value(s) lost or changed on round-trip:\n  {}",
        lost.len(),
        lost.join("\n  ")
    );
}

/// `library.json` is a map of album name -> album: inject into albums and tracks, not the map.
fn inject_unknown_library(v: &mut Value) {
    for album in v
        .as_object_mut()
        .expect("library is an object")
        .values_mut()
    {
        inject_unknown(album, 0);
    }
}

/// Inserts `UNKNOWN_KEY` into `v` itself and into every object directly inside its arrays or
/// object values (playlists, smart playlists, albums, tracks), so `extra` is exercised at each level.
fn inject_unknown(v: &mut Value, depth: usize) {
    if let Value::Object(map) = v {
        if depth < 3 {
            for child in map.values_mut() {
                inject_unknown(child, depth + 1);
            }
        }
        map.insert(UNKNOWN_KEY.to_owned(), Value::from(format!("kept-{depth}")));
    } else if let Value::Array(items) = v
        && depth < 3
    {
        for child in items {
            inject_unknown(child, depth + 1);
        }
    }
}

fn settings_round_trip(orig: &Value) -> Value {
    let parsed = AppSettings::parse_lenient(&orig.to_string()).expect("settings parse");
    serde_json::to_value(&parsed).expect("settings serialize")
}

fn collections_round_trip(orig: &Value) -> Value {
    let parsed: CollectionsData = serde_json::from_value(orig.clone()).expect("collections parse");
    serde_json::to_value(&parsed).expect("collections serialize")
}

fn stats_round_trip(orig: &Value) -> Value {
    let parsed: PlayStats = serde_json::from_value(orig.clone()).expect("stats parse");
    serde_json::to_value(&parsed).expect("stats serialize")
}

fn session_round_trip(orig: &Value) -> Value {
    let parsed: SessionState = serde_json::from_value(orig.clone()).expect("session parse");
    serde_json::to_value(&parsed).expect("session serialize")
}

fn library_round_trip(orig: &Value) -> Value {
    let parsed: LibraryMap = serde_json::from_value(orig.clone()).expect("library parse");
    serde_json::to_value(&parsed).expect("library serialize")
}

fn albums(set: &str) -> Vec<azurose_core::Album> {
    let lib: LibraryMap = serde_json::from_str(&read_text(set, "app/library.json")).unwrap();
    lib.into_values().map(map_album).collect()
}

fn listen_lines(set: &str) -> Vec<(String, Value)> {
    let dir = fixture(set, "app/listens");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{set}: no listens/*.jsonl");
    let mut out = Vec::new();
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        for (i, line) in fs::read_to_string(&f).unwrap().lines().enumerate() {
            if !line.trim().is_empty() {
                out.push((
                    format!("{name}:{}", i + 1),
                    serde_json::from_str(line).unwrap(),
                ));
            }
        }
    }
    out
}

fn check_listens(set: &str) {
    let lines = listen_lines(set);
    let mut failures = Vec::new();
    for (at, orig) in &lines {
        match serde_json::from_value::<Listen>(orig.clone()) {
            Ok(l) => {
                let out = serde_json::to_value(&l).unwrap();
                for d in lost_paths(orig, &out) {
                    failures.push(format!("{at}{d}"));
                }
            }
            Err(e) => failures.push(format!("{at}: parse error {e}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{set}: {} listen value(s) lost:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

fn read_zip(set: &str, rel: &str) -> BackupBundle {
    let bytes = fs::read(fixture(set, rel)).unwrap();
    read_backup_zip(Cursor::new(bytes)).unwrap_or_else(|e| panic!("{set}/{rel}: {e:?}"))
}

/// Names of every entry in a ZIP's central directory (stored names, in order).
fn zip_entry_names(bytes: &[u8]) -> Vec<String> {
    // End of central directory record: signature 0x06054b50, then the CD offset at +16.
    let eocd = bytes
        .windows(4)
        .rposition(|w| w == [0x50, 0x4b, 0x05, 0x06])
        .expect("EOCD");
    let count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let mut pos = u32::from_le_bytes(bytes[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        assert_eq!(
            &bytes[pos..pos + 4],
            &[0x50, 0x4b, 0x01, 0x02],
            "central header"
        );
        let n = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let m = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let k = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        names.push(String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + n]).into_owned());
        pos += 46 + n + m + k;
    }
    names
}

fn json_opt(s: &Option<String>) -> Option<Value> {
    s.as_deref().map(|t| serde_json::from_str(t).unwrap())
}

/// `read → write → read` of a backup ZIP keeps every JSON entry and every cover byte-identical.
fn check_backup_zip_round_trip(set: &str, rel: &str) {
    let first = read_zip(set, rel);
    let written = write_backup_zip(Cursor::new(Vec::new()), &first)
        .expect("write zip")
        .into_inner();
    let second = read_backup_zip(Cursor::new(written)).expect("re-read zip");
    for (what, a, b) in [
        (
            "native-collections.json",
            &first.collections_json,
            &second.collections_json,
        ),
        ("native-stats.json", &first.stats_json, &second.stats_json),
        (
            "native-settings.json",
            &first.settings_json,
            &second.settings_json,
        ),
    ] {
        assert_eq!(json_opt(a), json_opt(b), "{set}/{rel}: {what} changed");
    }
    let names = |b: &BackupBundle| -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = b
            .playlist_covers
            .iter()
            .map(|c| (c.name.clone(), c.bytes.clone()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(names(&first), names(&second), "{set}/{rel}: covers changed");
    let listens = |b: &BackupBundle| -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = b
            .listen_files
            .iter()
            .map(|f| (f.name.clone(), f.bytes.clone()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        listens(&first),
        listens(&second),
        "{set}/{rel}: listen files changed"
    );
}

/// Every entry of the original ZIP must be represented in what the core reads from it.
fn check_backup_zip_entries_read(set: &str, rel: &str) {
    let bytes = fs::read(fixture(set, rel)).unwrap();
    let bundle = read_backup_zip(Cursor::new(bytes.clone())).unwrap();
    let covers: BTreeSet<String> = bundle
        .playlist_covers
        .iter()
        .map(|c| c.name.clone())
        .collect();
    let listens: BTreeSet<String> = bundle
        .listen_files
        .iter()
        .map(|f| f.name.clone())
        .collect();
    let mut dropped = Vec::new();
    for name in zip_entry_names(&bytes) {
        let kept = match name.as_str() {
            "native-collections.json" => bundle.collections_json.is_some(),
            "native-stats.json" => bundle.stats_json.is_some(),
            "native-settings.json" => bundle.settings_json.is_some(),
            other => other.rsplit('/').next().is_some_and(|base| {
                covers.contains(base) || listens.contains(base)
            }),
        };
        if !kept {
            dropped.push(name);
        }
    }
    assert!(
        dropped.is_empty(),
        "{set}/{rel}: entries dropped on read: {dropped:?}"
    );
}

static APP_DIR: Once = Once::new();

/// Points `AZUROSE_APPDIR` at a scratch directory once per test binary, before any test that can
/// touch the app dir (cover ingestion). Every such test calls this first; tests that do not call it
/// never read `AZUROSE_APPDIR`, so the one-time write cannot race a reader. Tests never touch
/// `~/.azurose` (AGENTS.md rule 5). The folder is emptied when first used and left in the temp
/// directory afterwards so a failed run can be inspected.
fn scratch_app_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("azurose-contracts-{}", std::process::id()));
    APP_DIR.call_once(|| {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // SAFETY: runs once, inside `Once`; no other code in this test binary reads or writes
        // `AZUROSE_APPDIR` except through this function, and `std::env` serializes access.
        unsafe { std::env::set_var("AZUROSE_APPDIR", &dir) };
    });
    dir
}

/// Imports `bundle` into an empty collection on a device whose library is `target`, as the ZIP
/// import does, and returns the resulting collections and stats plus the mapping counts.
fn import_into(
    bundle: BackupBundle,
    target: &[azurose_core::Album],
) -> (CollectionsData, PlayStats, BackupImportReport) {
    scratch_app_dir();
    let options = BackupImportOptions {
        replace: true,
        source_root_override: None,
    };
    let mut prepared = prepare_backup_import(bundle, target, &options).expect("prepare import");
    prepared.write_covers(None, None).expect("write covers");
    let mut col = CollectionsData::default();
    prepared.apply_collections(&mut col);
    let mut stats = PlayStats::default();
    prepared.apply_stats(&mut stats);
    let mut settings = AppSettings::default();
    prepared.apply_settings(&mut settings);
    let report = prepared.report(&col, &stats);
    (col, stats, report)
}

fn rel_under<'a>(id: &'a str, root: &str) -> Option<&'a str> {
    id.strip_prefix(root)?.strip_prefix('/')
}

fn all_track_ids(col: &CollectionsData) -> Vec<String> {
    let mut ids = col.liked.clone();
    for p in &col.playlists {
        ids.extend(p.track_ids.iter().cloned());
    }
    ids
}

// ---------------------------------------------------------------------------------------------
// Desktop 1.0.0 fixtures
// ---------------------------------------------------------------------------------------------

#[test]
fn desktop_settings_round_trip() {
    let orig = read_json(DESKTOP, "app/native-settings.json");
    assert_round_trip("desktop settings", &orig, &settings_round_trip(&orig));
}

#[test]
fn desktop_collections_round_trip() {
    let orig = read_json(DESKTOP, "app/native-collections.json");
    assert_round_trip("desktop collections", &orig, &collections_round_trip(&orig));
}

#[test]
fn desktop_stats_round_trip() {
    let orig = read_json(DESKTOP, "app/native-stats.json");
    assert_round_trip("desktop stats", &orig, &stats_round_trip(&orig));
}

#[test]
fn desktop_session_round_trip() {
    let orig = read_json(DESKTOP, "app/native-session.json");
    assert_round_trip("desktop session", &orig, &session_round_trip(&orig));
    for q in ["app/native-queue.json", "app/native-queue-original.json"] {
        let orig = read_json(DESKTOP, q);
        let ids: Vec<String> = serde_json::from_value(orig.clone()).expect("queue parse");
        assert_round_trip(q, &orig, &serde_json::to_value(ids).unwrap());
    }
}

#[test]
fn desktop_library_round_trip() {
    let orig = read_json(DESKTOP, "app/library.json");
    assert_round_trip("desktop library", &orig, &library_round_trip(&orig));
}

#[test]
fn desktop_listens_round_trip() {
    check_listens(DESKTOP);
}

#[test]
fn desktop_backup_zip_round_trip() {
    check_backup_zip_round_trip(DESKTOP, "exports/backup.zip");
    check_backup_zip_entries_read(DESKTOP, "exports/backup.zip");
}

#[test]
fn desktop_playlist_zip_round_trip() {
    check_backup_zip_round_trip(DESKTOP, "exports/playlist-fixture-mix.zip");
    check_backup_zip_entries_read(DESKTOP, "exports/playlist-fixture-mix.zip");
}

#[test]
fn desktop_m3u8_parses_every_entry() {
    let text = read_text(DESKTOP, "exports/playlist-fixture-mix.m3u8");
    let parsed = parse_m3u(&text);
    let paths = text.lines().filter(|l| l.starts_with('/')).count();
    assert!(paths > 0);
    assert_eq!(parsed.entries.len(), paths);
}

#[test]
fn desktop_unknown_keys_survive() {
    for (rel, f) in [
        (
            "app/native-settings.json",
            settings_round_trip as fn(&Value) -> Value,
        ),
        ("app/native-collections.json", collections_round_trip),
    ] {
        let mut orig = read_json(DESKTOP, rel);
        inject_unknown(&mut orig, 0);
        // PEQ objects are covered on their own by `desktop_unknown_keys_survive_in_peq`.
        for key in PEQ_OBJECT_KEYS {
            if let Some(peq) = orig.get_mut(key) {
                remove_unknown(peq);
            }
        }
        assert_round_trip(&format!("desktop {rel} + unknown keys"), &orig, &f(&orig));
    }
    let mut orig = read_json(DESKTOP, "app/library.json");
    inject_unknown_library(&mut orig);
    assert_round_trip(
        "desktop library + unknown keys",
        &orig,
        &library_round_trip(&orig),
    );
}

/// Settings keys whose values are PEQ objects (`PeqProfile`, `PeqBand`).
const PEQ_OBJECT_KEYS: [&str; 2] = ["PeqProfile", "PeqProfiles"];

fn remove_unknown(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.remove(UNKNOWN_KEY);
            map.values_mut().for_each(remove_unknown);
        }
        Value::Array(items) => items.iter_mut().for_each(remove_unknown),
        _ => {}
    }
}

#[test]
fn desktop_unknown_keys_survive_in_peq() {
    let mut orig = read_json(DESKTOP, "app/native-settings.json");
    for key in PEQ_OBJECT_KEYS {
        inject_unknown(orig.get_mut(key).expect("fixture has PEQ data"), 1);
    }
    assert_round_trip(
        "desktop PEQ + unknown keys",
        &orig,
        &settings_round_trip(&orig),
    );
}

#[test]
fn desktop_unknown_keys_survive_stats() {
    // `Tracks` maps track IDs to `PlayStat`, so the unknown key goes into the top level and into
    // each `PlayStat`, never into the ID map itself.
    let mut stats = read_json(DESKTOP, "app/native-stats.json");
    let tracks = stats["Tracks"]
        .as_object_mut()
        .expect("stats Tracks is an object");
    for stat in tracks.values_mut() {
        inject_unknown(stat, 2);
    }
    inject_unknown(&mut stats, 3);
    assert_round_trip(
        "desktop stats + unknown keys",
        &stats,
        &stats_round_trip(&stats),
    );
}

#[test]
fn desktop_unknown_keys_survive_session() {
    let mut session = read_json(DESKTOP, "app/native-session.json");
    inject_unknown(&mut session, 0);
    assert_round_trip(
        "desktop session + unknown keys",
        &session,
        &session_round_trip(&session),
    );
}

// ---------------------------------------------------------------------------------------------
// Android 1.0.1 fixtures
// ---------------------------------------------------------------------------------------------

/// The PEQ keys only Android 1.0.1 writes; dropped on load per ADR 0001 C1.
const ANDROID_PEQ_KEYS: [&str; 5] = [
    "PeqEnabled",
    "PeqPreampDb",
    "PeqAutoPreamp",
    "PeqActiveProfile",
    "PeqBands",
];

fn without_peq(v: &Value) -> Value {
    let mut m: Map<String, Value> = v.as_object().unwrap().clone();
    for k in ANDROID_PEQ_KEYS {
        m.remove(k);
    }
    m.remove("PeqProfiles");
    Value::Object(m)
}

#[test]
fn android_settings_non_peq_keys_round_trip() {
    let orig = read_json(ANDROID, "app/native-settings.json");
    let out = settings_round_trip(&orig);
    assert_round_trip(
        "android settings (non-PEQ)",
        &without_peq(&orig),
        &without_peq(&out),
    );
}

#[test]
fn android_settings_peq_comes_back_as_default() {
    // ADR 0001 C1: Android-shaped PeqProfiles are discarded, the load does not fail.
    let orig = read_json(ANDROID, "app/native-settings.json");
    assert!(
        orig["PeqProfiles"]
            .as_array()
            .is_some_and(|p| !p.is_empty()),
        "fixture must contain Android PEQ profiles"
    );
    let parsed = AppSettings::parse_lenient(&orig.to_string()).expect("settings load");
    let default = AppSettings::default();
    assert_eq!(
        serde_json::to_value(&parsed.peq_profiles).unwrap(),
        serde_json::to_value(&default.peq_profiles).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&parsed.peq_profile).unwrap(),
        serde_json::to_value(&default.peq_profile).unwrap()
    );
}

#[test]
fn android_settings_peq_keys_not_written_back() {
    let orig = read_json(ANDROID, "app/native-settings.json");
    let out = settings_round_trip(&orig);
    let kept: Vec<_> = ANDROID_PEQ_KEYS
        .iter()
        .filter(|k| out.get(**k).is_some())
        .collect();
    assert!(kept.is_empty(), "Android PEQ keys written back: {kept:?}");
}

#[test]
fn android_collections_round_trip() {
    let orig = read_json(ANDROID, "app/native-collections.json");
    assert_round_trip("android collections", &orig, &collections_round_trip(&orig));
}

#[test]
fn android_stats_round_trip() {
    let orig = read_json(ANDROID, "app/native-stats.json");
    assert_round_trip("android stats", &orig, &stats_round_trip(&orig));
}

#[test]
fn android_session_round_trip() {
    let orig = read_json(ANDROID, "app/native-session.json");
    assert_round_trip("android session", &orig, &session_round_trip(&orig));
    for q in ["app/native-queue.json", "app/native-queue-original.json"] {
        let orig = read_json(ANDROID, q);
        let ids: Vec<String> = serde_json::from_value(orig.clone()).expect("queue parse");
        assert_round_trip(q, &orig, &serde_json::to_value(ids).unwrap());
    }
}

#[test]
fn android_library_round_trip() {
    let orig = read_json(ANDROID, "app/library.json");
    assert_round_trip("android library", &orig, &library_round_trip(&orig));
}

#[test]
fn android_library_keeps_saf_ids() {
    let ids: Vec<String> = albums(ANDROID)
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    assert!(
        ids.iter().any(|id| id.starts_with("/saf/primary:")),
        "{ids:?}"
    );
    assert!(
        ids.iter().any(|id| id.starts_with(ANDROID_MUSIC)),
        "{ids:?}"
    );
}

#[test]
fn android_listens_round_trip() {
    check_listens(ANDROID);
}

#[test]
fn android_backup_zip_round_trip() {
    check_backup_zip_round_trip(ANDROID, "exports/backup.zip");
}

#[test]
fn android_backup_zip_entries_read() {
    check_backup_zip_entries_read(ANDROID, "exports/backup.zip");
}

#[test]
fn android_playlist_zip_reads() {
    check_backup_zip_entries_read(ANDROID, "exports/playlist-fixture-mix.zip");
}

#[test]
fn android_playlist_zip_round_trip() {
    check_backup_zip_round_trip(ANDROID, "exports/playlist-fixture-mix.zip");
}

#[test]
fn android_m3u8_parses_every_entry() {
    let text = read_text(ANDROID, "exports/playlist-fixture-mix.m3u8");
    let parsed = parse_m3u(&text);
    let paths = text.lines().filter(|l| l.starts_with('/')).count();
    assert!(paths > 0);
    assert_eq!(parsed.entries.len(), paths);
}

#[test]
fn android_unknown_keys_survive() {
    let mut orig = read_json(ANDROID, "app/native-collections.json");
    inject_unknown(&mut orig, 0);
    assert_round_trip(
        "android collections + unknown keys",
        &orig,
        &collections_round_trip(&orig),
    );
    let mut orig = read_json(ANDROID, "app/library.json");
    inject_unknown_library(&mut orig);
    assert_round_trip(
        "android library + unknown keys",
        &orig,
        &library_round_trip(&orig),
    );
    let mut orig = without_peq(&read_json(ANDROID, "app/native-settings.json"));
    inject_unknown(&mut orig, 0);
    let out = settings_round_trip(&orig);
    assert_round_trip("android settings + unknown keys", &orig, &without_peq(&out));
}

// ---------------------------------------------------------------------------------------------
// Cross-import (path_mapper): desktop backup -> Android library, and back
// ---------------------------------------------------------------------------------------------

#[test]
fn cross_import_desktop_backup_into_android_library() {
    let android = albums(ANDROID);
    let bundle = read_zip(DESKTOP, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let (col, _, report) = import_into(bundle, &android);
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    // Every desktop ID maps to the Android file with the same path below the music root.
    let src_ids = all_track_ids(&src);
    let dst_ids = all_track_ids(&col);
    assert!(!src_ids.is_empty());
    assert_eq!(src_ids.len(), dst_ids.len());
    for (s, d) in src_ids.iter().zip(&dst_ids) {
        let rel = rel_under(s, DESKTOP_MUSIC).unwrap_or_else(|| panic!("desktop id {s}"));
        assert_eq!(d, &format!("{ANDROID_MUSIC}/{rel}"), "{s}");
    }
    assert_eq!(col.playlists.len(), src.playlists.len());
    for p in &col.playlists {
        if src
            .playlists
            .iter()
            .any(|q| q.name == p.name && q.cover_art.is_some())
        {
            assert!(p.cover_art.is_some(), "playlist {} lost its cover", p.name);
        }
    }
    // Smart playlists hold rules, not track IDs: they must arrive unchanged.
    assert!(src.smart.as_ref().is_some_and(|s| !s.is_empty()));
    assert_eq!(
        serde_json::to_value(&col.smart).unwrap(),
        serde_json::to_value(&src.smart).unwrap()
    );
}

#[test]
fn cross_import_android_backup_into_desktop_library() {
    let desktop = albums(DESKTOP);
    let bundle = read_zip(ANDROID, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let src_stats: PlayStats = serde_json::from_str(
        bundle
            .stats_json
            .as_deref()
            .expect("Android backup has stats"),
    )
    .unwrap();
    let (col, stats, _) = import_into(bundle, &desktop);
    let mapper = TrackPathMapper::from_albums(&desktop, &[]);
    let src_ids = all_track_ids(&src);
    let dst_ids = all_track_ids(&col);
    assert!(!src_ids.is_empty());
    assert_eq!(src_ids.len(), dst_ids.len());
    for (s, d) in src_ids.iter().zip(&dst_ids) {
        match rel_under(s, ANDROID_MUSIC) {
            // MediaStore files exist on the desktop under the same relative path.
            Some(rel) => assert_eq!(d, &format!("{DESKTOP_MUSIC}/{rel}"), "{s}"),
            // `/saf/` tracks (SAF Corner) exist only on the phone: they stay unmatched.
            None => {
                assert!(s.starts_with("/saf/"), "{s}");
                assert!(matches!(mapper.map_id(s), MapOutcome::Unmatched(_)), "{s}");
                assert_eq!(d, s);
            }
        }
    }
    for id in stats.tracks.keys() {
        assert!(
            id.starts_with(DESKTOP_MUSIC) || id.starts_with("/saf/"),
            "stats id not remapped: {id}"
        );
    }
    // Play counts and last-played times move with the ID; nothing is lost or merged.
    assert!(!src_stats.tracks.is_empty());
    assert_eq!(stats.tracks.len(), src_stats.tracks.len());
    for (id, stat) in &src_stats.tracks {
        let mapped = match rel_under(id, ANDROID_MUSIC) {
            Some(rel) => format!("{DESKTOP_MUSIC}/{rel}"),
            None => id.clone(),
        };
        let got = stats
            .tracks
            .get(&mapped)
            .unwrap_or_else(|| panic!("stats lost for {id}"));
        assert_eq!((got.count, got.last), (stat.count, stat.last), "{id}");
    }
}

#[test]
fn cross_import_desktop_to_android_and_back() {
    let android = albums(ANDROID);
    let desktop = albums(DESKTOP);
    let bundle = read_zip(DESKTOP, "exports/backup.zip");
    let src: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    let (on_android, _, _) = import_into(bundle, &android);
    // Export again from the "Android" side and import on the desktop.
    let exported = export_backup_bundle(
        &on_android,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .expect("export bundle");
    let zip = write_backup_zip(Cursor::new(Vec::new()), &exported)
        .unwrap()
        .into_inner();
    let back_bundle = read_backup_zip(Cursor::new(zip)).unwrap();
    let (back, _, report) = import_into(back_bundle, &desktop);
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    assert!(!all_track_ids(&src).is_empty());
    assert_eq!(all_track_ids(&back), all_track_ids(&src));
    assert_eq!(
        serde_json::to_value(&back.smart).unwrap(),
        serde_json::to_value(&src.smart).unwrap()
    );
    let names = |c: &CollectionsData| {
        c.playlists
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&back), names(&src));
}
