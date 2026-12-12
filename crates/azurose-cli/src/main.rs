//! `azurose-cli`: a headless host for the Azurose engine.
//!
//! It exists so playback can be exercised without a UI or a desktop session: `play` imports the
//! given paths, starts playback and reports the final state; `devices` prints the output menu.
//! The CLI never touches `~/.azurose` unless `--allow-real-app-dir` is given: see [`app_dir`].

mod app_dir;
mod args;
mod backend;
mod devices;
mod driver;
mod error;
mod event_line;
mod host;
mod input;
mod output;
mod run;
mod signal;
mod tracker;
mod usage;

use std::process::ExitCode;

use args::Invocation;
use error::CliError;
use output::Out;
use signal::Interrupt;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // Installed before parsing, the app dir or the engine: the handlers are active for the whole
    // process, so an interrupt is never lost to a not-yet-created future.
    let interrupt = Interrupt::install();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let invocation = match args::parse(&raw) {
        Ok(invocation) => invocation,
        Err(message) => {
            eprintln!("azurose-cli: {message}");
            eprintln!();
            eprint!("{}", args::USAGE);
            return ExitCode::from(args::USAGE_ERROR);
        }
    };
    match invocation {
        Invocation::Help => {
            let mut out = Out::new();
            out.write(format_args!("{}", args::USAGE));
            ExitCode::SUCCESS
        }
        Invocation::Version => {
            let mut out = Out::new();
            out.line(format_args!("azurose-cli {}", env!("CARGO_PKG_VERSION")));
            ExitCode::SUCCESS
        }
        Invocation::Play(play) => finish(run::play(*play, &interrupt).await),
        Invocation::Devices(devices) => finish(devices::devices(devices, &interrupt).await),
    }
}

fn finish(result: Result<(), CliError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if !error.message().is_empty() {
                eprintln!("azurose-cli: {}", error.message());
            }
            ExitCode::from(error.code())
        }
    }
}
