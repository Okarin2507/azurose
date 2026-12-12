//! End-to-end tests: run the real binary with `--backend silent` over generated WAV files.
//!
//! No audio hardware and no libmpv are needed: the silent backend is part of the CLI. Every child
//! process gets its own app dir and a throwaway `HOME`, so the suite can never touch `~/.azurose`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(60);

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-cli-test-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Run {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

impl Run {
    fn code(&self) -> i32 {
        self.status.code().unwrap_or(-1)
    }
}

fn cli(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_azurose-cli"));
    command
        .env_remove("AZUROSE_APPDIR")
        .env_remove("XDG_RUNTIME_DIR")
        .env("HOME", home);
    command
}

fn run(mut command: Command) -> Run {
    let (child, out, err) = spawn(&mut command);
    wait(child, out, err, TIMEOUT)
}

fn spawn(
    command: &mut Command,
) -> (
    Child,
    std::thread::JoinHandle<String>,
    std::thread::JoinHandle<String>,
) {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn azurose-cli");
    let mut stdout = child.stdout.take().expect("stdout pipe");
    let mut stderr = child.stderr.take().expect("stderr pipe");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    (child, out, err)
}

fn wait(
    mut child: Child,
    out: std::thread::JoinHandle<String>,
    err: std::thread::JoinHandle<String>,
    timeout: Duration,
) -> Run {
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for azurose-cli") {
            break status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let status = child.wait().expect("reap azurose-cli");
            let stdout = out.join().unwrap_or_default();
            let stderr = err.join().unwrap_or_default();
            panic!(
                "azurose-cli timed out after {timeout:?}\nstdout:\n{stdout}\nstderr:\n{stderr}\nstatus: {status}"
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    Run {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    }
}

/// Writes a PCM 16-bit mono WAV of `seconds` at 8 kHz (silence; the silent backend never decodes).
fn write_wav(path: &Path, seconds: f64) {
    const RATE: u32 = 8_000;
    let frames = (f64::from(RATE) * seconds) as u32;
    let data_len = frames * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + data_len as usize, 0);
    fs::write(path, bytes).expect("write WAV fixture");
}

fn album_with(tracks: &[(&PathBuf, &str, f64)]) {
    for (path, name, seconds) in tracks {
        write_wav(&path.join(name), *seconds);
    }
}

/// Values of `domain.Variant` event payloads, parsed from `--events` stdout.
fn events(stdout: &str, name: &str) -> Vec<serde_json::Value> {
    let mut values = Vec::new();
    for line in stdout.lines() {
        let Some(rest) = line.strip_prefix("seq=") else {
            continue;
        };
        let Some((_, rest)) = rest.split_once(' ') else {
            continue;
        };
        let Some((event, payload)) = rest.split_once(' ') else {
            continue;
        };
        if event != name {
            continue;
        }
        if let Ok(value) = serde_json::from_str(payload) {
            values.push(value);
        }
    }
    values
}

fn current_keys(stdout: &str) -> Vec<String> {
    events(stdout, "transport.CurrentChanged")
        .into_iter()
        .filter_map(|value| value.get("track")?.get("key")?.as_str().map(str::to_owned))
        .collect()
}

fn positions(stdout: &str) -> Vec<f64> {
    events(stdout, "transport.Position")
        .into_iter()
        .filter_map(|value| value.get("position_s")?.as_f64())
        .collect()
}

fn status_value(stdout: &str, key: &str) -> Option<String> {
    let prefix = format!("  {key}: ");
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
}

fn status_seconds(stdout: &str, key: &str) -> Option<f64> {
    status_value(stdout, key)?.split(' ').next()?.parse().ok()
}

fn canonical(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn make_home(root: &Path) -> PathBuf {
    let home = root.join("home");
    fs::create_dir_all(home.join(".azurose")).expect("create fake home");
    fs::write(home.join(".azurose").join("sentinel"), b"keep").expect("sentinel");
    home
}

fn assert_home_untouched(home: &Path) {
    let entries: Vec<_> = fs::read_dir(home.join(".azurose"))
        .expect("fake home exists")
        .map(|entry| entry.expect("dir entry").file_name())
        .collect();
    assert_eq!(
        entries,
        vec![std::ffi::OsString::from("sentinel")],
        "the CLI must never write under $HOME/.azurose"
    );
}

#[test]
fn plays_a_folder_in_path_order_and_shuts_down_cleanly() {
    let tmp = TempDir::new("order");
    let home = make_home(tmp.path());
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[
        (&album, "03-three.wav", 0.6),
        (&album, "01-one.wav", 0.6),
        (&album, "02-two.wav", 0.6),
    ]);
    let app = tmp.path().join("app");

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
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "01-one.wav", 30.0), (&album, "02-two.wav", 30.0)]);
    let app = tmp.path().join("app");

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
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "long.wav", 30.0)]);
    let app = tmp.path().join("app");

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
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[
        (&album, "01-one.wav", 30.0),
        (&album, "02-two.wav", 30.0),
        (&album, "03-three.wav", 30.0),
    ]);
    let app = tmp.path().join("app");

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
    let runtime = tmp.path().join("runtime");
    fs::create_dir_all(&runtime).unwrap();
    let album = tmp.path().join("album");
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
    let app_dir = PathBuf::from(app_dir);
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
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "one.wav", 0.6)]);
    let app = tmp.path().join("env-app");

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
    let album = tmp.path().join("empty");
    fs::create_dir_all(&album).unwrap();
    let app = tmp.path().join("app");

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
fn ctrl_c_shuts_down_cleanly_and_exits_zero() {
    let tmp = TempDir::new("sigint");
    let home = make_home(tmp.path());
    let album = tmp.path().join("album");
    fs::create_dir_all(&album).unwrap();
    album_with(&[(&album, "long.wav", 30.0)]);
    let app = tmp.path().join("app");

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
    let (child, out, err) = spawn(&mut command);
    // Give the engine time to scan and start the track, then interrupt it.
    std::thread::sleep(Duration::from_millis(1200));
    let signal = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("send SIGINT");
    assert!(signal.success(), "kill -INT failed: {signal:?}");
    let run = wait(child, out, err, TIMEOUT);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains("engine.ShutdownComplete"),
        "stdout:\n{}",
        run.stdout
    );
    assert_eq!(
        status_value(&run.stdout, "state").as_deref(),
        Some("stopped")
    );
    assert_home_untouched(&home);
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
}

#[test]
fn a_missing_path_exits_two() {
    let tmp = TempDir::new("missing");
    let home = make_home(tmp.path());
    let app = tmp.path().join("app");
    let mut command = cli(&home);
    command
        .args(["play", "--backend", "silent", "--app-dir"])
        .arg(&app)
        .arg(tmp.path().join("does-not-exist"));
    let run = run(command);
    assert_eq!(run.code(), 2, "stderr: {}", run.stderr);
    assert_home_untouched(&home);
}

#[test]
fn help_lists_the_backend_and_app_dir_contract() {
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
