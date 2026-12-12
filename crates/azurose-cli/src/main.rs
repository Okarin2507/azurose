//! `azurose-cli`: a headless host for the Azurose engine.
//!
//! It exists so playback can be exercised without a UI or a desktop session: `play` imports the
//! given paths, starts playback and reports the final state; `devices` prints the output menu.
//! The CLI never touches `~/.azurose`: see [`app_dir`].

mod app_dir;
mod args;
mod backend;
mod devices;
mod event_line;
mod host;
mod input;
mod run;
mod tracker;

use std::process::ExitCode;

use args::Invocation;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    match args::parse(&raw) {
        Ok(Invocation::Help) => {
            print!("{}", args::USAGE);
            ExitCode::SUCCESS
        }
        Ok(Invocation::Version) => {
            println!("azurose-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Invocation::Play(play)) => finish(run::play(*play).await),
        Ok(Invocation::Devices(devices)) => finish(devices::devices(devices).await),
        Err(message) => {
            eprintln!("azurose-cli: {message}");
            eprintln!();
            eprint!("{}", args::USAGE);
            ExitCode::from(args::USAGE_ERROR)
        }
    }
}

fn finish(result: Result<(), run::RunError>) -> ExitCode {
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
