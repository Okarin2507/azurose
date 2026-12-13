//! Collections (likes, playlists, play stats) events.

use azurose_engine::protocol::event::collections as collections_events;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CollectionsEventKind {
    #[default]
    Updated,
    LikedChanged,
    StatsUpdated,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionsEvent {
    pub kind: CollectionsEventKind,
    pub liked: Option<LikedChangedDto>,
}

impl From<collections_events::Event> for CollectionsEvent {
    fn from(event: collections_events::Event) -> Self {
        use collections_events::Event as E;
        match event {
            E::Updated => Self {
                kind: CollectionsEventKind::Updated,
                liked: None,
            },
            E::LikedChanged { added, removed } => Self {
                kind: CollectionsEventKind::LikedChanged,
                liked: Some(LikedChangedDto { added, removed }),
            },
            E::StatsUpdated => Self {
                kind: CollectionsEventKind::StatsUpdated,
                liked: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LikedChangedDto {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}
