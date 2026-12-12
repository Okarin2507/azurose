//! Ignored comparison harness: `r128` against `rsgain` on synthetic albums.
//!
//! Requires `/usr/bin/ffmpeg` and `rsgain` in `PATH`. Run with:
//!
//! ```text
//! cargo test -p azurose-core --test r128_vs_rsgain -- --ignored --nocapture
//! ```
//!
//! `r128_track_and_album_values_match_rsgain` generates albums with tones, multichannel layouts,
//! lossy codecs and edge cases, decodes every file with ffmpeg to interleaved f32, measures it
//! with [`R128Analyzer`], and compares track and album loudness, gain (with rsgain `-c p` clip
//! prevention on both sides) and sample peak with `rsgain custom -a -s s -O -c a`. Every album is
//! then copied, tagged with `rsgain custom -a -s i -c p` (the desktop runner's exact arguments)
//! and read back through `read_replaygain_tags`.
//!
//! `r128_measure_file_matches_rsgain_end_to_end` (feature `rg-scan`) runs the same albums through
//! the in-process Symphonia decoder ([`azurose_core::replaygain::decode::measure_file`]) instead
//! of ffmpeg and applies the same tolerances: FLAC, WAV, MP3, AAC-LC m4a, ALAC m4a, Vorbis and
//! AIFF.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use azurose_core::r128::{
    R128Analyzer, R128TrackResult, album_gain_with_clip_prevention, album_loudness_lufs,
    track_gain_with_clip_prevention,
};
use azurose_core::read_replaygain_tags;

const FFMPEG: &str = "/usr/bin/ffmpeg";
const FFPROBE: &str = "/usr/bin/ffprobe";
const RSGAIN: &str = "rsgain";

const LUFS_TOL: f64 = 0.1;
const GAIN_TOL: f64 = 0.1;
const PEAK_TOL: f64 = 0.001;

/// Scratch directory removed on drop, including after a failing assertion.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("azurose-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct AlbumSpec {
    name: &'static str,
    dir: PathBuf,
    names: Vec<&'static str>,
}

impl AlbumSpec {
    fn paths(&self) -> Vec<PathBuf> {
        self.names.iter().map(|n| self.dir.join(n)).collect()
    }
}

struct RsRow {
    loudness: f64,
    gain: f64,
    peak: f64,
    peak_type: String,
    clipping: String,
}

fn run(cmd: &mut Command, what: &str) -> Output {
    let out = cmd
        .output()
        .unwrap_or_else(|e| panic!("{what}: could not spawn {cmd:?}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed with {}\nstdout:\n{}\nstderr:\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn generate(out: &Path, input: &str, audio_filter: &str, codec_args: &[&str]) {
    let mut cmd = Command::new(FFMPEG);
    cmd.args(["-v", "error", "-y", "-f", "lavfi", "-i", input]);
    if !audio_filter.is_empty() {
        cmd.args(["-af", audio_filter]);
    }
    cmd.args(codec_args).arg(out);
    run(&mut cmd, &format!("ffmpeg generate {}", out.display()));
}

/// A stereo tone from the mono `sine` source, at `volume_db` relative to the source level.
fn tone(out: &Path, sample_rate: u32, seconds: f64, freq: f64, volume_db: f64, codec: &[&str]) {
    let input = format!("sine=frequency={freq}:sample_rate={sample_rate}:duration={seconds}");
    let filter = format!("pan=stereo|c0=c0|c1=c0,volume={volume_db}dB");
    generate(out, &input, &filter, codec);
}

fn flac24() -> [&'static str; 4] {
    ["-c:a", "flac", "-sample_fmt", "s32"]
}

fn multichannel(out: &Path, expressions: &[&str], layout: &str, seconds: f64, volume_db: f64) {
    let input = format!(
        "aevalsrc={}:s=48000:d={seconds}:c={layout}",
        expressions.join("|")
    );
    let filter = format!("volume={volume_db}dB");
    generate(out, &input, &filter, &flac24());
}

fn sine_expr(amplitude: f64, freq: f64) -> String {
    format!("{amplitude}*sin(2*PI*{freq}*t)")
}

fn build_source(root: &Path) -> Vec<AlbumSpec> {
    let mut albums = Vec::new();

    // A "Tones": lossless PCM at three rates and two bit depths.
    let tones = root.join("tones");
    fs::create_dir_all(&tones).unwrap();
    tone(
        &tones.join("tone_44k_16.flac"),
        44_100,
        4.0,
        997.0,
        -6.0,
        &["-c:a", "flac", "-sample_fmt", "s16"],
    );
    tone(
        &tones.join("tone_48k_24.flac"),
        48_000,
        3.5,
        440.0,
        -12.0,
        &flac24(),
    );
    tone(
        &tones.join("tone_96k_24.flac"),
        96_000,
        3.0,
        300.0,
        -20.0,
        &flac24(),
    );
    tone(
        &tones.join("tone_44k_16_alac.m4a"),
        44_100,
        4.0,
        997.0,
        -6.0,
        &["-c:a", "alac"],
    );
    // Positive gain whose boosted peak would clip: full-scale short bursts every second at an
    // integrated loudness far below -18 LUFS. rsgain -c p must lower the gain to the peak cap.
    generate(
        &tones.join("tone_44k_16_peaky.flac"),
        "aevalsrc=0.95*lt(t-floor(t)\\,0.0001):s=44100:d=4:c=stereo",
        "",
        &["-c:a", "flac", "-sample_fmt", "s16"],
    );
    albums.push(AlbumSpec {
        name: "Tones",
        dir: tones,
        names: vec![
            "tone_44k_16.flac",
            "tone_48k_24.flac",
            "tone_96k_24.flac",
            "tone_44k_16_alac.m4a",
            "tone_44k_16_peaky.flac",
        ],
    });

    // B "Spaces": mono, quad, 5.1 (LFE weight 0) and 7.1 (channels 7/8 ignored).
    let spaces = root.join("spaces");
    fs::create_dir_all(&spaces).unwrap();
    generate(
        &spaces.join("mono_44k_16.wav"),
        "sine=frequency=997:sample_rate=44100:duration=3",
        "volume=-9dB",
        &["-c:a", "pcm_s16le"],
    );
    generate(
        &spaces.join("mono_44k_16.aiff"),
        "sine=frequency=997:sample_rate=44100:duration=3",
        "volume=-9dB",
        &["-c:a", "pcm_s16be"],
    );
    let quad = [
        sine_expr(0.10, 300.0),
        sine_expr(0.10, 500.0),
        sine_expr(0.20, 700.0),
        sine_expr(0.20, 900.0),
    ];
    let quad: Vec<&str> = quad.iter().map(String::as_str).collect();
    multichannel(&spaces.join("quad_48k_24.flac"), &quad, "quad", 4.0, -10.0);
    let five_one = [
        sine_expr(0.10, 300.0),
        sine_expr(0.10, 500.0),
        sine_expr(0.12, 700.0),
        // Loud LFE content: its weight must stay 0.
        sine_expr(0.50, 50.0),
        sine_expr(0.15, 1100.0),
        sine_expr(0.15, 1300.0),
    ];
    let five_one: Vec<&str> = five_one.iter().map(String::as_str).collect();
    multichannel(
        &spaces.join("five_one_48k_24.flac"),
        &five_one,
        "5.1",
        4.0,
        -8.0,
    );
    let seven_one = [
        sine_expr(0.05, 300.0),
        sine_expr(0.05, 500.0),
        sine_expr(0.05, 700.0),
        sine_expr(0.05, 900.0),
        sine_expr(0.05, 1100.0),
        sine_expr(0.05, 1300.0),
        // Loud channels 7/8: libebur128/rsgain ignore them for loudness.
        sine_expr(0.40, 1500.0),
        sine_expr(0.30, 1700.0),
    ];
    let seven_one: Vec<&str> = seven_one.iter().map(String::as_str).collect();
    multichannel(
        &spaces.join("seven_one_48k_24.flac"),
        &seven_one,
        "7.1",
        4.0,
        -8.0,
    );
    albums.push(AlbumSpec {
        name: "Spaces",
        dir: spaces,
        names: vec![
            "mono_44k_16.wav",
            "mono_44k_16.aiff",
            "quad_48k_24.flac",
            "five_one_48k_24.flac",
            "seven_one_48k_24.flac",
        ],
    });

    // C "Lossy": MP3, AAC-LC in m4a, and Ogg Vorbis.
    let lossy = root.join("lossy");
    fs::create_dir_all(&lossy).unwrap();
    tone(
        &lossy.join("lossy_48k_mp3_192.mp3"),
        48_000,
        4.0,
        997.0,
        -8.0,
        &["-c:a", "libmp3lame", "-b:a", "192k"],
    );
    tone(
        &lossy.join("lossy_44k_aac_192.m4a"),
        44_100,
        3.5,
        440.0,
        -14.0,
        &["-c:a", "aac", "-b:a", "192k"],
    );
    tone(
        &lossy.join("lossy_48k_vorbis_q5.ogg"),
        48_000,
        4.0,
        300.0,
        -18.0,
        &["-c:a", "libvorbis", "-q:a", "5"],
    );
    albums.push(AlbumSpec {
        name: "Lossy",
        dir: lossy,
        names: vec![
            "lossy_48k_mp3_192.mp3",
            "lossy_44k_aac_192.m4a",
            "lossy_48k_vorbis_q5.ogg",
        ],
    });

    // Edge set: shorter than one 400 ms block, a very quiet 24-bit track at ~-46 LUFS, silence.
    let edges = root.join("edges");
    fs::create_dir_all(&edges).unwrap();
    tone(
        &edges.join("edge_short_0p2s.flac"),
        48_000,
        0.2,
        997.0,
        -6.0,
        &["-c:a", "flac", "-sample_fmt", "s16"],
    );
    tone(
        &edges.join("edge_quiet_46lufs_24.flac"),
        48_000,
        4.0,
        997.0,
        -27.95,
        &flac24(),
    );
    generate(
        &edges.join("edge_silence_1s.flac"),
        "anullsrc=r=48000:cl=stereo",
        "",
        &["-t", "1", "-c:a", "flac", "-sample_fmt", "s16"],
    );
    albums.push(AlbumSpec {
        name: "Edges",
        dir: edges,
        names: vec![
            "edge_short_0p2s.flac",
            "edge_quiet_46lufs_24.flac",
            "edge_silence_1s.flac",
        ],
    });

    albums
}

fn probe_format(path: &Path) -> (u32, u8) {
    let out = run(
        Command::new(FFPROBE)
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=sample_rate,channels",
                "-of",
                "csv=p=0",
            ])
            .arg(path),
        &format!("ffprobe {}", path.display()),
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next().expect("ffprobe produced no line");
    let mut parts = line.split(',');
    let sample_rate = parts
        .next()
        .expect("sample rate")
        .trim()
        .parse()
        .expect("parse sample rate");
    let channels = parts
        .next()
        .expect("channels")
        .trim()
        .parse()
        .expect("parse channels");
    (sample_rate, channels)
}

fn analyze_file(path: &Path) -> R128TrackResult {
    let (sample_rate, channels) = probe_format(path);
    let out = run(
        Command::new(FFMPEG)
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-f", "f32le", "-acodec", "pcm_f32le", "-"]),
        &format!("ffmpeg decode {}", path.display()),
    );
    let mut analyzer = R128Analyzer::new(sample_rate, channels);
    analyzer.feed_f32le(&out.stdout);
    analyzer.finish()
}

fn rsgain_scan(album: &AlbumSpec) -> HashMap<String, RsRow> {
    let mut cmd = Command::new(RSGAIN);
    cmd.current_dir(&album.dir)
        .args(["custom", "-a", "-s", "s", "-O", "-c", "a", "--"])
        .args(&album.names);
    let out = run(&mut cmd, &format!("rsgain scan {}", album.name));
    parse_rsgain(&String::from_utf8_lossy(&out.stdout))
}

fn parse_rsgain(text: &str) -> HashMap<String, RsRow> {
    let mut rows = HashMap::new();
    for line in text.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(
            cols.len() >= 7,
            "unexpected rsgain output row: {line:?} (full output:\n{text})"
        );
        let loudness = match cols[1].trim() {
            "-∞" | "-inf" | "-Inf" => f64::NEG_INFINITY,
            v => v
                .parse()
                .unwrap_or_else(|_| panic!("unexpected rsgain loudness {v:?} in {line:?}")),
        };
        let gain = cols[2]
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("unexpected rsgain gain {:?}", cols[2]));
        let peak = cols[3]
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("unexpected rsgain peak {:?}", cols[3]));
        rows.insert(
            cols[0].trim().to_string(),
            RsRow {
                loudness,
                gain,
                peak,
                peak_type: cols[5].trim().to_string(),
                clipping: cols[6].trim().to_string(),
            },
        );
    }
    rows
}

fn copy_files(album: &AlbumSpec, dest: &Path) {
    fs::create_dir_all(dest).unwrap();
    for name in &album.names {
        fs::copy(album.dir.join(name), dest.join(name)).unwrap();
    }
}

fn tag_with_rsgain(album: &AlbumSpec, dest: &Path) {
    copy_files(album, dest);
    let mut cmd = Command::new(RSGAIN);
    cmd.current_dir(dest)
        .args(["custom", "-a", "-s", "i", "-c", "p", "--"])
        .args(&album.names);
    run(&mut cmd, &format!("rsgain tag {}", album.name));
}

fn fmt_lufs(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.2}")
    } else {
        "-inf".to_string()
    }
}

fn assert_lufs(what: &str, ours: f32, rsgain: f64) {
    if !ours.is_finite() || !rsgain.is_finite() {
        assert!(
            ours == f32::NEG_INFINITY && rsgain == f64::NEG_INFINITY,
            "{what}: ours={ours} rsgain={rsgain} (one side has loudness, the other does not)"
        );
        return;
    }
    let diff = (f64::from(ours) - rsgain).abs();
    assert!(
        diff <= LUFS_TOL,
        "{what}: ours={ours:.4} rsgain={rsgain:.4} diff={diff:.4} > {LUFS_TOL}"
    );
}

fn assert_close(what: &str, ours: f32, rsgain: f64, tol: f64) {
    let diff = (f64::from(ours) - rsgain).abs();
    assert!(
        diff <= tol,
        "{what}: ours={ours:.6} rsgain={rsgain:.6} diff={diff:.6} > {tol}"
    );
}

fn compare_album(
    album: &AlbumSpec,
    results: &[R128TrackResult],
    rows: &HashMap<String, RsRow>,
) -> bool {
    let mut saw_clip_adjustment = false;
    let album_lufs = album_loudness_lufs(results.iter()).unwrap_or(f32::NEG_INFINITY);
    let (album_gain, album_peak) = album_gain_with_clip_prevention(results.iter());

    println!(
        "{:<28} {:>9} {:>9} | {:>8} {:>8} | {:>9} {:>9} | clip",
        "file", "LUFS", "rsgain", "gain", "rsgain", "peak", "rsgain"
    );
    for (name, result) in album.names.iter().zip(results) {
        let row = rows
            .get(*name)
            .unwrap_or_else(|| panic!("rsgain output has no row for {name}"));
        let track_gain = track_gain_with_clip_prevention(result);
        println!(
            "{:<28} {:>9} {:>9} | {:>8.2} {:>8.2} | {:>9.6} {:>9.6} | {}",
            name,
            fmt_lufs(f64::from(result.integrated_lufs)),
            fmt_lufs(row.loudness),
            track_gain,
            row.gain,
            result.peak,
            row.peak,
            row.clipping
        );
        saw_clip_adjustment |= row.clipping == "Y";
        assert_eq!(
            row.peak_type, "Sample",
            "{name}: rsgain peak type is {:?}, expected sample peak",
            row.peak_type
        );
        assert_lufs(
            &format!("{}/{} LUFS", album.name, name),
            result.integrated_lufs,
            row.loudness,
        );
        assert_close(
            &format!("{}/{} gain", album.name, name),
            track_gain,
            row.gain,
            GAIN_TOL,
        );
        assert_close(
            &format!("{}/{} peak", album.name, name),
            result.peak,
            row.peak,
            PEAK_TOL,
        );
    }

    let album_row = rows
        .get("Album")
        .unwrap_or_else(|| panic!("rsgain output has no Album row for {}", album.name));
    println!(
        "{:<28} {:>9} {:>9} | {:>8.2} {:>8.2} | {:>9.6} {:>9.6} | {}",
        "Album",
        fmt_lufs(f64::from(album_lufs)),
        fmt_lufs(album_row.loudness),
        album_gain,
        album_row.gain,
        album_peak,
        album_row.peak,
        album_row.clipping
    );
    saw_clip_adjustment |= album_row.clipping == "Y";
    assert_lufs(
        &format!("{}/Album LUFS", album.name),
        album_lufs,
        album_row.loudness,
    );
    assert_close(
        &format!("{}/Album gain", album.name),
        album_gain,
        album_row.gain,
        GAIN_TOL,
    );
    assert_close(
        &format!("{}/Album peak", album.name),
        album_peak,
        album_row.peak,
        PEAK_TOL,
    );
    saw_clip_adjustment
}

fn check_album(album: &AlbumSpec, tagged_root: &Path) -> bool {
    println!("\n=== album {} ===", album.name);
    let results: Vec<R128TrackResult> = album.paths().iter().map(|p| analyze_file(p)).collect();
    let rows = rsgain_scan(album);
    let saw_clip_adjustment = compare_album(album, &results, &rows);
    let (album_gain, album_peak) = album_gain_with_clip_prevention(results.iter());

    // Tag round trip through the desktop runner's exact arguments, then read the tags back.
    let tagged = tagged_root.join(album.name);
    tag_with_rsgain(album, &tagged);
    for (name, result) in album.names.iter().zip(&results) {
        let tags = read_replaygain_tags(&tagged.join(name));
        let ctx = format!("{}/{} tag", album.name, name);
        let track_gain = tags
            .track_gain_db
            .unwrap_or_else(|| panic!("{ctx}: REPLAYGAIN_TRACK_GAIN not readable"));
        let track_peak = tags
            .track_peak
            .unwrap_or_else(|| panic!("{ctx}: REPLAYGAIN_TRACK_PEAK not readable"));
        let tag_album_gain = tags
            .album_gain_db
            .unwrap_or_else(|| panic!("{ctx}: REPLAYGAIN_ALBUM_GAIN not readable"));
        let tag_album_peak = tags
            .album_peak
            .unwrap_or_else(|| panic!("{ctx}: REPLAYGAIN_ALBUM_PEAK not readable"));
        assert_close(
            &format!("{ctx} gain"),
            track_gain_with_clip_prevention(result),
            track_gain,
            GAIN_TOL,
        );
        assert_close(&format!("{ctx} peak"), result.peak, track_peak, PEAK_TOL);
        assert_close(
            &format!("{ctx} album gain"),
            album_gain,
            tag_album_gain,
            GAIN_TOL,
        );
        assert_close(
            &format!("{ctx} album peak"),
            album_peak,
            tag_album_peak,
            PEAK_TOL,
        );
    }
    saw_clip_adjustment
}

fn print_tool_versions() {
    let ffmpeg_version = run(Command::new(FFMPEG).arg("-version"), "ffmpeg -version");
    println!(
        "{}",
        String::from_utf8_lossy(&ffmpeg_version.stdout)
            .lines()
            .next()
            .unwrap_or("ffmpeg (version unknown)")
    );
    let rsgain_version = run(Command::new(RSGAIN).arg("--version"), "rsgain --version");
    let rsgain_first = String::from_utf8_lossy(&rsgain_version.stdout)
        .lines()
        .next()
        .map(str::to_owned)
        .or_else(|| {
            String::from_utf8_lossy(&rsgain_version.stderr)
                .lines()
                .next()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "rsgain (version unknown)".to_string());
    println!("{rsgain_first}");
}

#[test]
#[ignore = "needs ffmpeg + rsgain"]
fn r128_track_and_album_values_match_rsgain() {
    print_tool_versions();

    let scratch = Scratch::new("r128-vs-rsgain");
    let source_root = scratch.join("source");
    fs::create_dir_all(&source_root).unwrap();
    let albums = build_source(&source_root);
    let tagged_root = scratch.join("tagged");

    let mut saw_clip_adjustment = false;
    for album in &albums {
        saw_clip_adjustment |= check_album(album, &tagged_root);
    }
    assert!(
        saw_clip_adjustment,
        "the sample set must exercise rsgain's positive-gain clip prevention"
    );
    println!("\nall {} albums match rsgain", albums.len());
}

/// End-to-end WP2.8 comparison: the same albums decoded by Symphonia (`measure_file`, no ffmpeg
/// decode) against rsgain, with the ADR 0003 tolerances.
#[cfg(feature = "rg-scan")]
#[test]
#[ignore = "needs ffmpeg + rsgain"]
fn r128_measure_file_matches_rsgain_end_to_end() {
    use azurose_core::replaygain::decode::measure_file;

    print_tool_versions();
    println!("symphonia 0.6.1 (in-process decoder)");

    let scratch = Scratch::new("r128-measure-file");
    let source_root = scratch.join("source");
    fs::create_dir_all(&source_root).unwrap();
    let albums = build_source(&source_root);

    let mut saw_clip_adjustment = false;
    for album in &albums {
        println!("\n=== album {} (Symphonia) ===", album.name);
        let results: Vec<R128TrackResult> = album
            .paths()
            .iter()
            .map(|path| {
                measure_file(path).unwrap_or_else(|error| {
                    panic!("measure_file {}: {error}", path.display())
                })
            })
            .collect();
        let rows = rsgain_scan(album);
        saw_clip_adjustment |= compare_album(album, &results, &rows);
    }
    assert!(
        saw_clip_adjustment,
        "the sample set must exercise rsgain's positive-gain clip prevention"
    );
    println!(
        "\nall {} albums decoded by Symphonia match rsgain",
        albums.len()
    );
}
