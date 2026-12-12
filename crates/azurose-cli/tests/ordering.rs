//! Track order: command-line order across arguments, then disc/track/natural path within a folder.

mod common;

use std::fs;

use common::*;

#[test]
fn folders_keep_their_command_line_order() {
    let tmp = TempDir::new("argvorder");
    let home = make_home(tmp.path());
    let zzz = tmp.join("zzz-album");
    let aaa = tmp.join("aaa-album");
    fs::create_dir_all(&zzz).unwrap();
    fs::create_dir_all(&aaa).unwrap();
    write_wav(&zzz.join("01.wav"), 30.0);
    write_wav(&aaa.join("01.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "2",
            "--next-after",
            "0.3",
            "--app-dir",
        ])
        .arg(&app)
        .arg(&zzz)
        .arg(&aaa);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let keys = current_keys(&run.stdout);
    assert!(keys.len() >= 2, "stdout:\n{}", run.stdout);
    assert_eq!(keys[0], canonical(&zzz.join("01.wav")));
    assert_eq!(keys[1], canonical(&aaa.join("01.wav")));
}

#[test]
fn file_arguments_keep_their_command_line_order() {
    let tmp = TempDir::new("fileorder");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    write_wav(&album.join("01-a.wav"), 30.0);
    write_wav(&album.join("02-b.wav"), 30.0);
    let app = tmp.join("app");

    let mut command = cli(&home);
    command
        .args([
            "play",
            "--backend",
            "silent",
            "--events",
            "--duration",
            "2",
            "--next-after",
            "0.3",
            "--app-dir",
        ])
        .arg(&app)
        .arg(album.join("02-b.wav"))
        .arg(album.join("01-a.wav"));
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let keys = current_keys(&run.stdout);
    assert!(keys.len() >= 2, "stdout:\n{}", run.stdout);
    assert_eq!(keys[0], canonical(&album.join("02-b.wav")));
    assert_eq!(keys[1], canonical(&album.join("01-a.wav")));
}

#[test]
fn natural_path_order_puts_two_before_ten() {
    let tmp = TempDir::new("natural");
    let home = make_home(tmp.path());
    let album = tmp.join("album");
    fs::create_dir_all(&album).unwrap();
    for name in ["10-ten.wav", "2-two.wav", "1-one.wav"] {
        write_wav(&album.join(name), 0.4);
    }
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
            "--app-dir",
        ])
        .arg(&app)
        .arg(&album);
    let run = run(command);
    assert_eq!(run.code(), 0, "stderr: {}", run.stderr);
    let keys = current_keys(&run.stdout);
    let expected: Vec<String> = ["1-one.wav", "2-two.wav", "10-ten.wav"]
        .iter()
        .map(|name| canonical(&album.join(name)))
        .collect();
    assert_eq!(keys, expected, "stdout:\n{}", run.stdout);
}
