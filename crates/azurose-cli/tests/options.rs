//! Play options reach the engine and are visible in the event trace or the final status.

mod common;

use std::fs;

use common::*;

#[test]
fn shuffle_is_sent_and_plays_the_album() {
    let tmp = TempDir::new("shuffle");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    let names: Vec<String> = (1..=6).map(|n| format!("{n:02}-track.wav")).collect();
    for name in &names {
        write_wav(&album.join(name), 30.0);
    }
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--shuffle",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "transport.QueueChanged")
            .iter()
            .any(|event| event.get("shuffle") == Some(&serde_json::Value::Bool(true))),
        "shuffle never reached the engine:\n{}",
        run.stdout
    );
    let keys = current_keys(&run.stdout);
    assert!(!keys.is_empty(), "stdout:\n{}", run.stdout);
    let expected: Vec<String> = names
        .iter()
        .map(|name| canonical(&album.join(name)))
        .collect();
    assert!(keys.iter().all(|key| expected.contains(key)));
}

#[test]
fn repeat_one_restarts_the_same_track() {
    let tmp = TempDir::new("repeatone");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("only.wav"), 0.5);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--repeat",
            "one",
            "--duration",
            "3",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "transport.QueueChanged")
            .iter()
            .any(|event| event.get("repeat") == Some(&serde_json::Value::String("one".into()))),
        "repeat one never reached the engine:\n{}",
        run.stdout
    );
    let keys = current_keys(&run.stdout);
    assert!(
        keys.len() >= 3,
        "expected the track to restart, got {keys:?}\nstdout:\n{}",
        run.stdout
    );
    assert!(
        keys.iter()
            .all(|key| *key == canonical(&album.join("only.wav")))
    );
}

#[test]
fn repeat_all_wraps_to_the_first_track() {
    let tmp = TempDir::new("repeatall");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("01.wav"), 0.5);
    write_wav(&album.join("02.wav"), 0.5);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--repeat",
            "all",
            "--duration",
            "3",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "transport.QueueChanged")
            .iter()
            .any(|event| event.get("repeat") == Some(&serde_json::Value::String("all".into()))),
        "repeat all never reached the engine:\n{}",
        run.stdout
    );
    let keys = current_keys(&run.stdout);
    assert!(
        keys.len() >= 4,
        "expected the album to wrap, got {keys:?}\nstdout:\n{}",
        run.stdout
    );
    assert_eq!(keys[0], canonical(&album.join("01.wav")));
    assert_eq!(keys[2], canonical(&album.join("01.wav")));
}

#[test]
fn volume_reaches_the_engine_and_the_status() {
    let tmp = TempDir::new("volume");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--volume",
            "30",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let volumes: Vec<f64> = events(&run.stdout, "audio.VolumeChanged")
        .into_iter()
        .filter_map(|event| event.get("volume")?.as_f64())
        .collect();
    assert!(
        volumes.iter().any(|volume| (volume - 0.3).abs() < 0.01),
        "volumes: {volumes:?}\nstdout:\n{}",
        run.stdout
    );
    assert_eq!(status_value(&run.stdout, "volume").as_deref(), Some("30%"));
}

#[test]
fn replaygain_mode_reaches_the_engine() {
    let tmp = TempDir::new("replaygain");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--replaygain",
            "album",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "settings.Saved")
            .iter()
            .any(|event| event.get("replay_gain")
                == Some(&serde_json::Value::String("album".into()))),
        "replaygain never reached settings:\n{}",
        run.stdout
    );
}

#[test]
fn a_shared_device_is_selected_and_reported() {
    let tmp = TempDir::new("device");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--device",
            "sim-shared",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "settings.Saved")
            .iter()
            .any(|event| event.get("audio_device")
                == Some(&serde_json::Value::String("sim-shared".into()))),
        "the switch was not confirmed:\n{}",
        run.stdout
    );
    assert_eq!(
        status_value(&run.stdout, "output").as_deref(),
        Some("sim-shared")
    );
}

#[test]
fn start_past_the_end_is_a_usage_error() {
    let tmp = TempDir::new("startpast");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 30.0);
    write_wav(&album.join("two.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--start",
            "3",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 2, "stderr: {}", run.stderr);
    assert!(run.stderr.contains("--start 3"), "{}", run.stderr);
    assert!(
        run.stdout.contains("engine.ShutdownComplete"),
        "stdout:\n{}",
        run.stdout
    );
}
