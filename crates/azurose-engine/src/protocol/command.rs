//! The command surface sent to the engine.
//!
//! Commands are grouped in domain submodules that mirror `Architect.md` §2 and the handler layout
//! (§3.8). A flat enum with every payload would not fit the file-size rule.

pub mod audio;
pub mod collections;
pub mod engine;
pub mod history;
pub mod library;
pub mod lyrics;
pub mod playlists;
pub mod settings;
pub mod tags;
pub mod transport;
pub mod ytm;

#[derive(Debug, Clone)]
pub enum Command {
    Transport(transport::Command),
    Audio(audio::Command),
    Collections(collections::Command),
    Playlists(playlists::Command),
    Library(library::Command),
    Tags(tags::Command),
    Lyrics(lyrics::Command),
    History(history::Command),
    Settings(settings::Command),
    Ytm(ytm::Command),
    Engine(engine::Command),
}
