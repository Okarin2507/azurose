//! Data safety and failure paths: the real app dir is refused, kept settings survive, output
//! failures exit 1 and a closed stdout is a clean shutdown.

mod common;

use common::*;
use std::fs;
use std::io::Read;
use std::process::Stdio;

#[test]
fn the_real_app_dir_is_refused_unless_allowed() {
    let tmp = TempDir::new("realappdir");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 0.6);

    let mut command = cli(&home);
    command
        .args(["play", "--backend", "silent", "--app-dir"])
        .arg(home.join(".azurose"))
        .arg(&album);
    let refused = run(command);
    assert_eq!(refused.code(), 2, "stderr: {}", refused.stderr);
    assert!(refused.stderr.contains("refusing"), "{}", refused.stderr);
    assert_home_untouched(&home);

    let mut command = cli(&home);
    command
        .env("AZUROSE_APPDIR", home.join(".azurose"))
        .args(["play", "--backend", "silent"])
        .arg(&album);
    let env_refused = run(command);
    assert_eq!(env_refused.code(), 2, "stderr: {}", env_refused.stderr);
    assert!(
        env_refused.stderr.contains("refusing"),
        "{}",
        env_refused.stderr
    );
    assert_home_untouched(&home);

    #[cfg(unix)]
    {
        let link = tmp.join("home-link");
        std::os::unix::fs::symlink(home.join(".azurose"), &link).unwrap();
        let mut command = cli(&home);
        command
            .args(["play", "--backend", "silent", "--app-dir"])
            .arg(&link)
            .arg(&album);
        let linked = run(command);
        assert_eq!(linked.code(), 2, "stderr: {}", linked.stderr);
        assert!(linked.stderr.contains("refusing"), "{}", linked.stderr);
        assert_home_untouched(&home);
    }

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--allow-real-app-dir",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(home.join(".azurose"))
        .arg(&album);
    let allowed = run(command);
    assert_eq!(allowed.code(), 0, "stderr: {}", allowed.stderr);
    assert!(home.join(".azurose").join("library.json").is_file());
}

#[test]
fn a_kept_dir_keeps_its_settings_and_only_overlays_cli_fields() {
    let tmp = TempDir::new("keptsettings");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("one.wav"), 30.0);
    let app = tmp.join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(
        app.join("native-settings.json"),
        br#"{"theme":"marker","library_folders":["/keep/me"]}"#,
    )
    .unwrap();

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--volume",
            "30",
            "--duration",
            "3",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);

    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(app.join("native-settings.json")).expect("settings"))
            .expect("settings json");
    assert_eq!(
        saved.get("theme"),
        Some(&serde_json::Value::String("marker".into())),
        "unknown keys must survive: {saved}"
    );
    // The fixture uses the lowercase key, so it lives in `AppSettings::extra`; it must survive.
    assert_eq!(saved["library_folders"][0], "/keep/me", "{saved}");
    let volume = saved["Volume"].as_f64().expect("volume");
    assert!((volume - 0.3).abs() < 0.01, "{saved}");
    // A kept dir keeps its own harness-touching toggles; the CLI must not force them off.
    assert_eq!(saved["EnableTray"], true, "{saved}");
    assert_eq!(saved["WatchFolders"], true, "{saved}");
}

#[test]
fn a_closed_stdout_ends_the_run_cleanly() {
    let tmp = TempDir::new("brokenpipe");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("long.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "30",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn azurose-cli");
    // Close the read end before the first event: the first write gets EPIPE.
    drop(child.stdout.take());
    let mut stderr = child.stderr.take().expect("stderr");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let status = wait_status(&mut child, TIMEOUT);
    let stderr = reader.join().unwrap_or_default();
    assert_eq!(status.code(), Some(0), "stderr: {stderr}");
}

#[test]
fn an_output_failure_exits_one() {
    let tmp = TempDir::new("outputfail");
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
            "fail-me",
            "--duration",
            "5",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 1, "stderr: {}", run.stderr);
    assert!(
        run.stderr.contains("simulated output failure"),
        "{}",
        run.stderr
    );
    assert!(
        current_keys(&run.stdout).is_empty(),
        "stdout:\n{}",
        run.stdout
    );
}

#[test]
fn direct_becomes_active_on_the_simulated_card() {
    let tmp = TempDir::new("directok");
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
            "--direct",
            "alsa/hw:sim",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        events(&run.stdout, "audio.DirectStatus")
            .iter()
            .any(|event| event.get("direct_active") == Some(&serde_json::Value::Bool(true))),
        "no active DirectStatus:\n{}",
        run.stdout
    );
    assert_eq!(status_value(&run.stdout, "direct").as_deref(), Some("yes"));
}

#[test]
fn direct_that_did_not_become_active_exits_one() {
    let tmp = TempDir::new("directinactive");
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
            "--direct",
            "alsa/hw:inactive",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 1, "stderr: {}", run.stderr);
    assert!(
        run.stderr.contains("did not become active"),
        "{}",
        run.stderr
    );
    assert!(
        current_keys(&run.stdout).is_empty(),
        "stdout:\n{}",
        run.stdout
    );
}

#[test]
fn a_direct_switch_failure_exits_one() {
    let tmp = TempDir::new("directfail");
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
            "--direct",
            "alsa/hw:fail",
            "--duration",
            "2",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 1, "stderr: {}", run.stderr);
    assert!(
        run.stderr.contains("simulated output failure"),
        "{}",
        run.stderr
    );
}
