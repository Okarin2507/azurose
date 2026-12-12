//! The event surface emitted by the engine.
//!
//! Every event carries a monotonically increasing `seq`, assigned by the single emitter. Events
//! are grouped in the same domains as commands; `Playlists` has no events of its own (its
//! results arrive as `Collections::Updated` and `Engine::Notice`).

pub mod audio;
pub mod collections;
pub mod engine;
pub mod history;
pub mod library;
pub mod lyrics;
pub mod platform;
pub mod settings;
pub mod tags;
pub mod transport;
pub mod ytm;

#[derive(Debug, Clone)]
pub struct Event {
    /// Monotonically increasing sequence number, unique across the whole engine.
    pub seq: u64,
    pub kind: EventKind,
}

#[derive(Debug, Clone)]
pub enum EventKind {
    Transport(transport::Event),
    Audio(audio::Event),
    Collections(collections::Event),
    Library(library::Event),
    Tags(tags::Event),
    Lyrics(lyrics::Event),
    History(history::Event),
    Settings(settings::Event),
    Ytm(ytm::Event),
    Engine(engine::Event),
    Platform(platform::Event),
}
