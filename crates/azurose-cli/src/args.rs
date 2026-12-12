//! Command-line parsing for `azurose-cli`.
//!
//! Hand-rolled so the harness adds no dependency to the workspace: the grammar is small and a
//! hand-written parser keeps the usage text and the accepted spellings in one place.

use std::path::PathBuf;
use std::time::Duration;

/// Exit code for an invalid command line.
pub(crate) const USAGE_ERROR: u8 = 2;

/// Default for `--scan-timeout`, in seconds.
pub(crate) const DEFAULT_SCAN_TIMEOUT_S: f64 = 600.0;

pub(crate) use crate::usage::USAGE;

/// Which `PlatformServices` implementation the CLI builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlatformChoice {
    /// No OS integration (`NullPlatform`): the headless default.
    Null,
    /// Linux MPRIS/tray/power tier, without claiming single-instance ownership.
    Linux,
}

/// Which `PlaybackBackend` the CLI builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BackendChoice {
    /// libmpv through `azurose-audio-mpv`; the real playback path.
    Mpv,
    /// A deterministic in-process backend that reports position and end-of-track, no hardware.
    Silent,
}

/// How the source plays after its last track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RepeatChoice {
    Off,
    One,
    All,
}

/// ReplayGain mode, mapped to the engine's `"no"` / `"track"` / `"album"` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplayGainChoice {
    Off,
    Track,
    Album,
}

impl ReplayGainChoice {
    pub(crate) fn setting(self) -> &'static str {
        match self {
            Self::Off => "no",
            Self::Track => "track",
            Self::Album => "album",
        }
    }
}

/// Options shared by every subcommand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommonArgs {
    pub(crate) app_dir: Option<PathBuf>,
    pub(crate) allow_real_app_dir: bool,
    pub(crate) platform: PlatformChoice,
}

/// Options of `azurose-cli devices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DevicesArgs {
    pub(crate) common: CommonArgs,
}

/// Options of `azurose-cli play`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlayArgs {
    pub(crate) common: CommonArgs,
    pub(crate) backend: BackendChoice,
    pub(crate) paths: Vec<PathBuf>,
    /// 1-based track number from `--start`.
    pub(crate) start: Option<u32>,
    pub(crate) shuffle: bool,
    pub(crate) repeat: Option<RepeatChoice>,
    /// One of `CROSSFADE_CHOICES`; validated by the parser.
    pub(crate) crossfade: Option<i32>,
    /// Normalised `alsa/hw:...` id from `--direct`.
    pub(crate) direct: Option<String>,
    /// Output id from `--device` (`auto`, `pipewire/...`).
    pub(crate) device: Option<String>,
    /// `--volume`, already normalised to 0.0..=1.0.
    pub(crate) volume: Option<f64>,
    pub(crate) replaygain: Option<ReplayGainChoice>,
    pub(crate) seek: Option<f64>,
    pub(crate) next_after: Option<f64>,
    pub(crate) duration: Option<f64>,
    /// Seconds the initial scan may take (`--scan-timeout`, default 600).
    pub(crate) scan_timeout: f64,
    pub(crate) events: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Invocation {
    Help,
    Version,
    Play(Box<PlayArgs>),
    Devices(DevicesArgs),
}

/// Parses the arguments after the program name.
pub(crate) fn parse(args: &[String]) -> Result<Invocation, String> {
    let Some(command) = args.first() else {
        return Err("missing command (try `azurose-cli --help`)".to_owned());
    };
    match command.as_str() {
        "-h" | "--help" | "help" => Ok(Invocation::Help),
        "-V" | "--version" | "version" => Ok(Invocation::Version),
        "play" => {
            if wants_help(&args[1..]) {
                return Ok(Invocation::Help);
            }
            parse_play(&args[1..]).map(|args| Invocation::Play(Box::new(args)))
        }
        "devices" => {
            if wants_help(&args[1..]) {
                return Ok(Invocation::Help);
            }
            parse_devices(&args[1..]).map(Invocation::Devices)
        }
        other => Err(format!(
            "unknown command `{other}` (try `azurose-cli --help`)"
        )),
    }
}

/// `--help` before a `--` terminator asks for usage; after it, it is a path.
fn wants_help(args: &[String]) -> bool {
    args.iter()
        .take_while(|arg| arg.as_str() != "--")
        .any(|arg| arg == "-h" || arg == "--help")
}

fn parse_devices(args: &[String]) -> Result<DevicesArgs, String> {
    let mut common = CommonArgs {
        app_dir: None,
        allow_real_app_dir: false,
        platform: PlatformChoice::Null,
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "-h" || arg == "--help" {
            return Err("`devices` takes no command-specific options".to_owned());
        }
        if let Some((flag, value)) = split_option(arg) {
            match flag {
                "--app-dir" => common.app_dir = Some(path_value(flag, value)?),
                "--allow-real-app-dir" => {
                    return Err("--allow-real-app-dir takes no value".to_owned());
                }
                "--platform" => common.platform = platform_value(flag, value)?,
                _ => {
                    return Err(format!(
                        "unknown option `{flag}` (try `azurose-cli --help`)"
                    ));
                }
            }
            continue;
        }
        match arg.as_str() {
            "--app-dir" => {
                let value = next_value(&mut iter, "--app-dir")?;
                common.app_dir = Some(path_value("--app-dir", value)?);
            }
            "--allow-real-app-dir" => common.allow_real_app_dir = true,
            "--platform" => {
                let value = next_value(&mut iter, "--platform")?;
                common.platform = platform_value("--platform", value)?;
            }
            "--" => break,
            other => {
                return Err(format!(
                    "unexpected argument `{other}` for `devices` (try `azurose-cli --help`)"
                ));
            }
        }
    }
    Ok(DevicesArgs { common })
}

fn parse_play(args: &[String]) -> Result<PlayArgs, String> {
    let mut parsed = PlayArgs {
        common: CommonArgs {
            app_dir: None,
            allow_real_app_dir: false,
            platform: PlatformChoice::Null,
        },
        backend: BackendChoice::Mpv,
        paths: Vec::new(),
        start: None,
        shuffle: false,
        repeat: None,
        crossfade: None,
        direct: None,
        device: None,
        volume: None,
        replaygain: None,
        seek: None,
        next_after: None,
        duration: None,
        scan_timeout: DEFAULT_SCAN_TIMEOUT_S,
        events: false,
    };

    let mut iter = args.iter();
    let mut options = true;
    while let Some(arg) = iter.next() {
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && (arg == "-h" || arg == "--help") {
            return Err("help requested".to_owned());
        }
        if options && arg.starts_with('-') {
            let (flag, inline) =
                split_option(arg).map_or((arg.as_str(), None), |(f, v)| (f, Some(v)));
            match flag {
                "--start" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    let n: u32 = parse_u32(flag, value)?;
                    if n == 0 {
                        return Err("--start is 1-based: use 1 for the first track".to_owned());
                    }
                    parsed.start = Some(n);
                }
                "--shuffle" => {
                    reject_inline(flag, inline)?;
                    parsed.shuffle = true;
                }
                "--repeat" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.repeat = Some(match value {
                        "off" => RepeatChoice::Off,
                        "one" => RepeatChoice::One,
                        "all" => RepeatChoice::All,
                        other => {
                            return Err(format!(
                                "--repeat expects `off`, `one` or `all`, got `{other}`"
                            ));
                        }
                    });
                }
                "--crossfade" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    let secs: i32 = value
                        .parse()
                        .map_err(|_| format!("--crossfade expects whole seconds, got `{value}`"))?;
                    if !azurose_core::CROSSFADE_CHOICES.contains(&secs) {
                        return Err(format!(
                            "--crossfade must be one of {:?}, got {secs}",
                            azurose_core::CROSSFADE_CHOICES
                        ));
                    }
                    parsed.crossfade = Some(secs);
                }
                "--direct" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.direct = Some(normalize_direct(value)?);
                }
                "--device" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    if value.is_empty() {
                        return Err("--device expects an output id".to_owned());
                    }
                    parsed.device = Some(value.to_owned());
                }
                "--volume" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    let percent = parse_f64(flag, value)?;
                    if !(0.0..=100.0).contains(&percent) {
                        return Err(format!("--volume expects 0..=100, got {percent}"));
                    }
                    parsed.volume = Some(percent / 100.0);
                }
                "--replaygain" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.replaygain = Some(match value {
                        "off" => ReplayGainChoice::Off,
                        "track" => ReplayGainChoice::Track,
                        "album" => ReplayGainChoice::Album,
                        other => {
                            return Err(format!(
                                "--replaygain expects `off`, `track` or `album`, got `{other}`"
                            ));
                        }
                    });
                }
                "--seek" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.seek = Some(seconds_value(flag, value)?);
                }
                "--next-after" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.next_after = Some(seconds_value(flag, value)?);
                }
                "--duration" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.duration = Some(seconds_value(flag, value)?);
                }
                "--events" => {
                    reject_inline(flag, inline)?;
                    parsed.events = true;
                }
                "--backend" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.backend = match value {
                        "mpv" => BackendChoice::Mpv,
                        "silent" => BackendChoice::Silent,
                        other => {
                            return Err(format!(
                                "--backend expects `mpv` or `silent`, got `{other}`"
                            ));
                        }
                    };
                }
                "--platform" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.common.platform = platform_value(flag, value)?;
                }
                "--app-dir" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.common.app_dir = Some(path_value(flag, value)?);
                }
                "--allow-real-app-dir" => {
                    reject_inline(flag, inline)?;
                    parsed.common.allow_real_app_dir = true;
                }
                "--scan-timeout" => {
                    let value = inline_or_next(inline, &mut iter, flag)?;
                    parsed.scan_timeout = seconds_value(flag, value)?;
                }
                other => {
                    return Err(format!(
                        "unknown option `{other}` (try `azurose-cli --help`)"
                    ));
                }
            }
            continue;
        }
        parsed.paths.push(PathBuf::from(arg));
    }

    if parsed.paths.is_empty() {
        return Err("play needs at least one folder or file".to_owned());
    }
    if parsed.direct.is_some() && parsed.device.is_some() {
        return Err("--direct and --device select the same output; give only one".to_owned());
    }
    Ok(parsed)
}

/// Normalises `hw:N,M` to the engine's `alsa/hw:N,M` setting; `alsa/hw:…` passes through.
fn normalize_direct(spec: &str) -> Result<String, String> {
    if let Some(rest) = spec.strip_prefix("alsa/hw:") {
        if rest.is_empty() {
            return Err("--direct needs a card after `alsa/hw:`".to_owned());
        }
        return Ok(spec.to_owned());
    }
    if spec.starts_with("hw:") && spec.len() > 3 {
        return Ok(format!("alsa/{spec}"));
    }
    Err(format!(
        "--direct expects `hw:N,M` or `alsa/hw:...`, got `{spec}`"
    ))
}

fn split_option(arg: &str) -> Option<(&str, &str)> {
    let (flag, value) = arg.split_once('=')?;
    flag.starts_with("--").then_some((flag, value))
}

fn next_value<'a>(iter: &mut std::slice::Iter<'a, String>, flag: &str) -> Result<&'a str, String> {
    iter.next()
        .map(String::as_str)
        .ok_or_else(|| format!("{flag} expects a value"))
}

fn inline_or_next<'a>(
    inline: Option<&'a str>,
    iter: &mut std::slice::Iter<'a, String>,
    flag: &str,
) -> Result<&'a str, String> {
    match inline {
        Some(value) => Ok(value),
        None => next_value(iter, flag),
    }
}

fn reject_inline(flag: &str, inline: Option<&str>) -> Result<(), String> {
    if inline.is_some() {
        return Err(format!("{flag} takes no value"));
    }
    Ok(())
}

fn path_value(flag: &str, value: &str) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err(format!("{flag} expects a directory"));
    }
    Ok(PathBuf::from(value))
}

fn platform_value(flag: &str, value: &str) -> Result<PlatformChoice, String> {
    match value {
        "null" => Ok(PlatformChoice::Null),
        "linux" => Ok(PlatformChoice::Linux),
        other => Err(format!("{flag} expects `null` or `linux`, got `{other}`")),
    }
}

fn parse_u32(flag: &str, value: &str) -> Result<u32, String> {
    value
        .parse()
        .map_err(|_| format!("{flag} expects a whole number, got `{value}`"))
}

fn parse_f64(flag: &str, value: &str) -> Result<f64, String> {
    value
        .parse()
        .map_err(|_| format!("{flag} expects a number, got `{value}`"))
}

/// Parses non-negative seconds that must also be representable as a [`Duration`], so the run loop
/// can never call `Duration::from_secs_f64` (which panics on overflow) or overflow an `Instant`.
fn seconds_value(flag: &str, value: &str) -> Result<f64, String> {
    let parsed = parse_f64(flag, value)?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(format!("{flag} expects seconds >= 0, got `{value}`"));
    }
    if Duration::try_from_secs_f64(parsed).is_err() {
        return Err(format!("{flag} is too large, got `{value}`"));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    fn play(items: &[&str]) -> PlayArgs {
        match parse(&args(items)).expect("parse") {
            Invocation::Play(play) => *play,
            other => panic!("expected play, got {other:?}"),
        }
    }

    #[test]
    fn play_minimal() {
        let parsed = play(&["play", "/music/album"]);
        assert_eq!(parsed.paths, vec![PathBuf::from("/music/album")]);
        assert_eq!(parsed.backend, BackendChoice::Mpv);
        assert_eq!(parsed.common.platform, PlatformChoice::Null);
        assert_eq!(parsed.volume, None);
    }

    #[test]
    fn play_all_options() {
        let parsed = play(&[
            "play",
            "--start=2",
            "--shuffle",
            "--repeat",
            "one",
            "--crossfade",
            "4",
            "--direct",
            "hw:2,0",
            "--volume",
            "80",
            "--replaygain=album",
            "--seek",
            "5",
            "--next-after",
            "1.5",
            "--duration=3",
            "--scan-timeout",
            "90",
            "--events",
            "--backend",
            "silent",
            "--platform",
            "linux",
            "--app-dir",
            "/tmp/x",
            "/music/a",
            "/music/b.flac",
        ]);
        assert_eq!(parsed.start, Some(2));
        assert!(parsed.shuffle);
        assert_eq!(parsed.repeat, Some(RepeatChoice::One));
        assert_eq!(parsed.crossfade, Some(4));
        assert_eq!(parsed.direct.as_deref(), Some("alsa/hw:2,0"));
        assert_eq!(parsed.volume, Some(0.8));
        assert_eq!(parsed.replaygain, Some(ReplayGainChoice::Album));
        assert_eq!(parsed.seek, Some(5.0));
        assert_eq!(parsed.next_after, Some(1.5));
        assert_eq!(parsed.duration, Some(3.0));
        assert_eq!(parsed.scan_timeout, 90.0);
        assert!(parsed.events);
        assert_eq!(parsed.backend, BackendChoice::Silent);
        assert_eq!(parsed.common.platform, PlatformChoice::Linux);
        assert_eq!(parsed.common.app_dir, Some(PathBuf::from("/tmp/x")));
        assert!(!parsed.common.allow_real_app_dir);
        assert_eq!(parsed.paths.len(), 2);
    }

    #[test]
    fn direct_accepts_both_spellings() {
        assert_eq!(normalize_direct("hw:1,0").unwrap(), "alsa/hw:1,0");
        assert_eq!(
            normalize_direct("alsa/hw:CARD=DAC,DEV=0").unwrap(),
            "alsa/hw:CARD=DAC,DEV=0"
        );
        assert!(normalize_direct("hw:").is_err());
        assert!(normalize_direct("device").is_err());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse(&args(&["play", "--start", "0", "/m"])).is_err());
        assert!(parse(&args(&["play", "--crossfade", "3", "/m"])).is_err());
        assert!(parse(&args(&["play", "--duration", "-1", "/m"])).is_err());
        assert!(parse(&args(&["play", "--duration", "1e300", "/m"])).is_err());
        assert!(parse(&args(&["play", "--seek", "1e300", "/m"])).is_err());
        assert!(parse(&args(&["play", "--next-after", "1e300", "/m"])).is_err());
        assert!(parse(&args(&["play", "--scan-timeout", "1e300", "/m"])).is_err());
        assert!(parse(&args(&["play", "--volume", "101", "/m"])).is_err());
        assert!(
            parse(&args(&[
                "play", "--direct", "hw:1,0", "--device", "auto", "/m"
            ]))
            .is_err()
        );
        assert!(parse(&args(&["play"])).is_err());
        assert!(parse(&args(&["play", "--backend", "alsa", "/m"])).is_err());
        assert!(parse(&args(&["devices", "--events"])).is_err());
    }

    #[test]
    fn double_dash_accepts_dash_paths() {
        let parsed = play(&["play", "--backend", "silent", "--", "-weird name"]);
        assert_eq!(parsed.paths, vec![PathBuf::from("-weird name")]);
    }

    #[test]
    fn devices_and_help() {
        assert_eq!(parse(&args(&["--help"])).unwrap(), Invocation::Help);
        assert_eq!(
            parse(&args(&["devices", "--app-dir=/tmp/a"])).unwrap(),
            Invocation::Devices(DevicesArgs {
                common: CommonArgs {
                    app_dir: Some(PathBuf::from("/tmp/a")),
                    allow_real_app_dir: false,
                    platform: PlatformChoice::Null,
                },
            })
        );
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["nope"])).is_err());
        match parse(&args(&[
            "devices",
            "--allow-real-app-dir",
            "--app-dir=/tmp/a",
        ])) {
            Ok(Invocation::Devices(devices)) => assert!(devices.common.allow_real_app_dir),
            other => panic!("expected devices, got {other:?}"),
        }
    }

    #[test]
    fn allow_real_app_dir_is_a_boolean_flag() {
        assert!(
            play(&["play", "--allow-real-app-dir", "/m"])
                .common
                .allow_real_app_dir
        );
        assert!(!play(&["play", "/m"]).common.allow_real_app_dir);
        assert!(parse(&args(&["play", "--allow-real-app-dir=yes", "/m"])).is_err());
        assert!(parse(&args(&["play", "--scan-timeout", "-1", "/m"])).is_err());
    }
}
