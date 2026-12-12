//! Shared helpers for the `azurose-cli` integration tests.
//!
//! Every test runs the real binary with `--backend silent` over generated WAV fixtures, its own
//! app dir and a throwaway `HOME`, so the suite never touches `~/.azurose`.

#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const TIMEOUT: Duration = Duration::from_secs(60);

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "azurose-cli-test-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Run {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn code(&self) -> i32 {
        self.status.code().unwrap_or(-1)
    }
}

/// The CLI binary with a clean environment: no inherited app dir, a throwaway HOME.
pub fn cli(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_azurose-cli"));
    command
        .env_remove("AZUROSE_APPDIR")
        .env_remove("XDG_RUNTIME_DIR")
        .env("HOME", home);
    command
}

pub fn run(mut command: Command) -> Run {
    let (child, out, err) = spawn(&mut command);
    wait(child, out, err, TIMEOUT)
}

pub fn spawn(command: &mut Command) -> (Child, JoinHandle<String>, JoinHandle<String>) {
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

pub fn wait(
    mut child: Child,
    out: JoinHandle<String>,
    err: JoinHandle<String>,
    timeout: Duration,
) -> Run {
    let status = wait_status(&mut child, timeout);
    Run {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    }
}

pub fn wait_status(child: &mut Child, timeout: Duration) -> ExitStatus {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("wait for azurose-cli") {
            return status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            return child.wait().expect("reap azurose-cli");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// A running child whose stdout lines arrive as they are written.
pub struct Streamed {
    pub child: Child,
    pub lines: Receiver<String>,
    pub out: JoinHandle<String>,
    pub err: JoinHandle<String>,
}

pub fn spawn_streaming(command: &mut Command) -> Streamed {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn azurose-cli");
    let stdout = child.stdout.take().expect("stdout pipe");
    let mut stderr = child.stderr.take().expect("stderr pipe");
    let (tx, lines) = mpsc::channel();
    let out = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut text = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let _ = tx.send(line.clone());
                    text.push_str(&line);
                }
            }
        }
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    Streamed {
        child,
        lines,
        out,
        err,
    }
}

/// Waits until a stdout line contains `needle`; the caller must kill the child on failure.
pub fn wait_for_line(lines: &Receiver<String>, needle: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match lines.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => {
                if line.contains(needle) {
                    return true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
    false
}

/// Sends a signal with `kill(1)`; the test suite is Linux-only like the CLI's signal path.
pub fn signal(child: &Child, name: &str) {
    let status = Command::new("kill")
        .args([format!("-{name}"), child.id().to_string()])
        .status()
        .expect("send signal");
    assert!(status.success(), "kill -{name} failed: {status:?}");
}

/// Writes a PCM 16-bit mono WAV of `seconds` at 8 kHz (silence; the silent backend never decodes).
pub fn write_wav(path: &Path, seconds: f64) {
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

pub fn album_with(tracks: &[(&PathBuf, &str, f64)]) {
    for (path, name, seconds) in tracks {
        write_wav(&path.join(name), *seconds);
    }
}

/// Values of `domain.Variant` event payloads, parsed from `--events` stdout.
pub fn events(stdout: &str, name: &str) -> Vec<serde_json::Value> {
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

pub fn current_keys(stdout: &str) -> Vec<String> {
    events(stdout, "transport.CurrentChanged")
        .into_iter()
        .filter_map(|value| value.get("track")?.get("key")?.as_str().map(str::to_owned))
        .collect()
}

pub fn positions(stdout: &str) -> Vec<f64> {
    events(stdout, "transport.Position")
        .into_iter()
        .filter_map(|value| value.get("position_s")?.as_f64())
        .collect()
}

pub fn status_value(stdout: &str, key: &str) -> Option<String> {
    let prefix = format!("  {key}: ");
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
}

pub fn status_seconds(stdout: &str, key: &str) -> Option<f64> {
    status_value(stdout, key)?.split(' ').next()?.parse().ok()
}

pub fn canonical(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

pub fn make_home(root: &Path) -> PathBuf {
    let home = root.join("home");
    fs::create_dir_all(home.join(".azurose")).expect("create fake home");
    fs::write(home.join(".azurose").join("sentinel"), b"keep").expect("sentinel");
    home
}

pub fn assert_home_untouched(home: &Path) {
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
