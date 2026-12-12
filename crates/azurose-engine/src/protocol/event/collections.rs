//! Collections, likes and stats events.

use std::sync::Arc;

use azurose_core::{CollectionsData, PlayStats};

#[derive(Debug, Clone)]
pub enum Event {
    Updated(CollectionsData),
    /// The liked list gained/lost these ids after a toggle. `Updated` still carries the full
    /// list (order, liked page); this delta lets the UI update its set without rebuilding it.
    LikedChanged {
        added: Vec<String>,
        removed: Vec<String>,
    },
    StatsUpdated(Arc<PlayStats>),
}
