//! Ctrl-C and SIGTERM: one listener installed at the top of `main`, clean shutdown and exit 0.
//!
//! The interrupt is sent after the first `transport.CurrentChanged` line appears on stdout (the
//! stream is read line by line), never after a fixed sleep.

mod common;

use std::fs;
use std::time::Duration;

use common::*;

fn play_until_first_track(label: &str) -> (TempDir, std::path::PathBuf, Streamed) {
    let tmp = TempDir::new(label);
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
            "30",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let streamed = spawn_streaming(&mut command);
    (tmp, home, streamed)
}

fn interrupt_after_first_track(label: &str, signal_name: &str) {
    let (_tmp, home, mut streamed) = play_until_first_track(label);
    if !wait_for_line(
        &streamed.lines,
        "transport.CurrentChanged",
        Duration::from_secs(30),
    ) {
        let _ = streamed.child.kill();
        let run = wait(
            streamed.child,
            streamed.out,
            streamed.err,
            Duration::from_secs(5),
        );
        panic!(
            "no CurrentChanged line arrived\nstdout:\n{}\nstderr:\n{}",
            run.stdout, run.stderr
        );
    }
    signal(&streamed.child, signal_name);
    let run = wait(streamed.child, streamed.out, streamed.err, TIMEOUT);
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
fn ctrl_c_shuts_down_cleanly_and_exits_zero() {
    interrupt_after_first_track("sigint", "INT");
}

#[test]
fn sigterm_shuts_down_cleanly_and_exits_zero() {
    interrupt_after_first_track("sigterm", "TERM");
}
