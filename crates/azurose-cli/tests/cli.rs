//! Core end-to-end flows: play a folder, next, seek, start, app-dir isolation and usage errors.
//!
//! No audio hardware and no libmpv are needed: the silent backend is part of the CLI.

mod common;

use std::fs;

use common::*;

#[test]
fn plays_a_folder_in_path_order_and_shuts_down_cleanly() {
    let tmp = TempDir::new("order");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[
        (&album, "03-three.wav", 0.6),
        (&album, "01-one.wav", 0.6),
        (&album, "02-two.wav", 0.6),
    ]);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "10",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);

    let keys = current_keys(&run.stdout);
    let expected: Vec<String> = ["01-one.wav", "02-two.wav", "03-three.wav"]
        .iter()
        .map(|name| canonical(&album.join(name)))
        .collect();
    assert_eq!(keys, expected, "stdout:\n{}", run.stdout);
    assert!(
        run.stdout.contains("engine.ShutdownComplete"),
        "stdout:\n{}",
        run.stdout
    );
    assert_eq!(status_value(&run.stdout, "state").as_deref(), Some("ended"));
    assert!(status_value(&run.stdout, "track").is_some_and(|track| track.contains("03-three")));
    assert!(status_value(&run.stdout, "bit-perfect").is_some());
    assert!(status_value(&run.stdout, "audio-path").is_some());
    assert!(app.join("library.json").is_file(), "scan wrote its library");
    assert_home_untouched(&home);
}

#[test]
fn next_after_moves_to_the_next_track() {
    let tmp = TempDir::new("next");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "01-one.wav", 30.0), (&album, "02-two.wav", 30.0)]);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "3",
            "--next-after",
            "0.4",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let keys = current_keys(&run.stdout);
    assert!(keys.len() >= 2, "stdout:\n{}", run.stdout);
    assert_eq!(keys[0], canonical(&album.join("01-one.wav")));
    assert_eq!(keys[1], canonical(&album.join("02-two.wav")));
}

#[test]
fn seek_is_reflected_in_position_events() {
    let tmp = TempDir::new("seek");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "long.wav", 30.0)]);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "4",
            "--seek",
            "5",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let positions = positions(&run.stdout);
    assert!(
        positions.iter().any(|pos| (5.0..8.0).contains(pos)),
        "positions: {positions:?}\nstdout:\n{}",
        run.stdout
    );
    let position = status_seconds(&run.stdout, "position").expect("status position");
    assert!((5.0..10.0).contains(&position), "{position}");
}

#[test]
fn start_selects_the_requested_track() {
    let tmp = TempDir::new("start");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[
        (&album, "01-one.wav", 30.0),
        (&album, "02-two.wav", 30.0),
        (&album, "03-three.wav", 30.0),
    ]);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "3",
            "--start",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let keys = current_keys(&run.stdout);
    assert_eq!(
        keys.first().map(String::as_str),
        Some(canonical(&album.join("02-two.wav")).as_str())
    );
}

#[test]
fn default_app_dir_is_a_temp_dir_and_is_removed() {
    let tmp = TempDir::new("tempdir");
    let home = make_home(tmp.path());
    let runtime = tmp.join("runtime");
    fs::create_dir_all(&runtime).unwrap();
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "one.wav", 0.6)]);

    let mut command = cli(&home);
    command
        .env("XDG_RUNTIME_DIR", &runtime)
        .args(["play", "--backend", "silent", "--duration", "5"])
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let app_dir = status_value(&run.stdout, "app-dir").expect("app-dir status");
    let app_dir = app_dir.split(" (").next().unwrap();
    let app_dir = std::path::PathBuf::from(app_dir);
    assert!(app_dir.starts_with(&runtime), "{}", app_dir.display());
    assert!(
        status_value(&run.stdout, "app-dir")
            .unwrap()
            .contains("temporary")
    );
    assert!(
        !app_dir.exists(),
        "temporary app dir must be removed on exit"
    );
    assert_home_untouched(&home);
}

#[test]
fn azurose_appdir_environment_is_honoured_and_kept() {
    let tmp = TempDir::new("envdir");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "one.wav", 0.6)]);
    let app = tmp.join("env-app");

    let mut command = cli(&home);
    command
        .env("AZUROSE_APPDIR", &app)
        .args(["play", "--backend", "silent", "--duration", "5"])
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let reported = status_value(&run.stdout, "app-dir").expect("app-dir status");
    assert!(reported.contains(&app.display().to_string()), "{reported}");
    assert!(reported.contains("kept"), "{reported}");
    assert!(app.join("library.json").is_file());
    assert_home_untouched(&home);
}

#[test]
fn an_empty_folder_exits_three_after_a_clean_shutdown() {
    let tmp = TempDir::new("empty");
    let home = make_home(tmp.path());
    let album = tmp.join("empty");
    fs::create_dir_all(&album).unwrap();
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "5",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 3, "stderr: {}", run.stderr);
    assert!(run.stderr.contains("nothing playable"), "{}", run.stderr);
    assert!(run.stdout.contains("engine.ShutdownComplete"));
}

#[test]
fn invalid_command_lines_exit_two() {
    let tmp = TempDir::new("usage");
    let home = make_home(tmp.path());

    let mut command = cli(&home);
    command.args(["play", "--nope", "somewhere"]);
    let first = run(command);
    assert_eq!(first.code(), 2, "stderr: {}", first.stderr);
    assert!(first.stderr.contains("unknown option"), "{}", first.stderr);

    let mut command = cli(&home);
    command.args(["play", "--crossfade", "3", "somewhere"]);
    let second = run(command);
    assert_eq!(second.code(), 2, "stderr: {}", second.stderr);
    assert!(second.stderr.contains("--crossfade"), "{}", second.stderr);

    let mut command = cli(&home);
    command.args(["play", "--duration", "1e300", "somewhere"]);
    let third = run(command);
    assert_eq!(third.code(), 2, "stderr: {}", third.stderr);
    assert!(third.stderr.contains("too large"), "{}", third.stderr);
}

#[test]
fn a_missing_path_exits_two() {
    let tmp = TempDir::new("missing");
    let home = make_home(tmp.path());
    let app = tmp.join("app");
    let mut command = cli(&home);
    command
        .args(["play", "--backend", "silent", "--app-dir"])
        .arg(&app)
        .arg(tmp.join("does-not-exist"));
    let run = run(command);
    assert_eq!(run.code(), 2, "stderr: {}", run.stderr);
    assert_home_untouched(&home);
}

#[test]
fn help_lists_the_app_dir_and_output_contract() {
    let tmp = TempDir::new("help");
    let home = make_home(tmp.path());
    let mut command = cli(&home);
    command.arg("--help");
    let run = run(command);
    assert_eq!(run.code(), 0);
    for needle in [
        "--direct",
        "--backend",
        "--app-dir",
        "--allow-real-app-dir",
        "--scan-timeout",
        "EXIT CODES",
        "AZUROSE_APPDIR",
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing {needle}:\n{}",
            run.stdout
        );
    }
}
