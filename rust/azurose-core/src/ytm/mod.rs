//! YouTube Music: pure data models and Innertube response parsers.
//!
//! Ported from Azurose for Linux (`azurose-core/src/ytm.rs`, `azurose-linux/src/ytm/`) and
//! Kopuz (`daemon/server/src/ytmusic/`, EUPL-1.2). No HTTP and no Android types live here: the
//! Kotlin layer sends the Innertube requests and hands the raw JSON bodies to these parsers
//! through `azurose-ffi::ytm_api`.
//!
//! YouTube Music items never enter the library, collections, stats or backups. In the play
//! queue they are [`crate::Track`]s whose id is `ytm:<video_id>` (see [`ytm_track_id`]) and
//! whose `ytm` field carries the metadata; those ids are RAM-only and stripped from sessions.

pub mod auth;
pub mod decipher;
pub mod models;
pub mod music_video;
pub mod parse;
pub mod player;

pub use models::*;
