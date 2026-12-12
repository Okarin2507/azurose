//! The `azurose-cli --help` text, kept apart so `args.rs` stays under the 600-line rule.
//!
//! The text is part of the contract: tests and `docs/DEVELOPMENT.md` refer to these flags,
//! defaults and exit codes.

pub(crate) const USAGE: &str = "\
azurose-cli — headless harness for the Azurose engine

USAGE:
  azurose-cli play [OPTIONS] <PATH>...
  azurose-cli devices [--app-dir <dir>] [--allow-real-app-dir] [--platform <name>]
  azurose-cli --help
  azurose-cli --version

PLAY OPTIONS:
  --start <n>             Start at track n (1-based; default: the first track)
  --shuffle               Shuffle the source (off unless given)
  --repeat <mode>         off | one | all (default: keep the stored mode). `one` and `all`
                          repeat until --duration elapses or Ctrl-C/SIGTERM
  --crossfade <secs>      0, 2, 4, 6, 8, 10 or 12 (mpv backend only)
  --direct <hw:N,M>       Open one ALSA card exclusively (bit-perfect). Also accepts
                          alsa/hw:... ids from `azurose-cli devices`; the run exits 1
                          when Direct does not become active
  --device <id>           Shared output id (`auto`, `pipewire/...`, an OS device id)
  --volume <0-100>        App volume (default: 50)
  --replaygain <mode>     off | track | album
  --seek <secs>           Seek this many seconds after the first track starts
  --next-after <secs>     Send Next after this many seconds of playback
  --duration <secs>       Shut down this many seconds after playback starts (not from
                          process start); without it the run lasts until the queue ends.
                          Ctrl-C and SIGTERM always shut down cleanly
  --scan-timeout <secs>   Give up when the initial library scan takes longer
                          (default: 600)
  --events                Print every engine event as one line (`seq=<n> <domain>.<event> {json}`).
                          A closed stdout (for example `| head`) ends the trace and the run
                          shuts down cleanly
  --backend <name>        mpv (default) | silent (no audio device; for CI and scripts)
  --platform <name>       null (default, headless) | linux (MPRIS and power tier)

GLOBAL OPTIONS:
  --app-dir <dir>         Data directory. Default: $AZUROSE_APPDIR when set, otherwise a fresh
                          temporary directory under $XDG_RUNTIME_DIR or /tmp, removed on exit.
                          A kept directory loads its own native-settings.json; only the options
                          given here override it. The CLI refuses the real ~/.azurose unless
                          --allow-real-app-dir is passed.
  --allow-real-app-dir    Permit --app-dir/$AZUROSE_APPDIR to be the real app dir. Tests and
                          CI runs must never need it
  -h, --help              Print this help
  -V, --version           Print the version

A folder argument becomes an album-like source; folder arguments keep their command-line order,
and within a folder tracks play in disc/track order, then natural path order (2 before 10).
`devices` lists every output the backend reports, including Direct-capable cards.

EXIT CODES:
  0  success (queue ended, --duration elapsed or an interrupt)
  1  engine error (output selection, scan or playback failure, engine stopped)
  2  invalid command line
  3  nothing playable
";
