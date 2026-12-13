//! Tag editor events.

use azurose_engine::protocol::event::tags as tags_events;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagsEventKind {
    #[default]
    Saved,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagsEvent {
    pub kind: TagsEventKind,
    pub saved: Option<TagSavedDto>,
}

impl From<tags_events::Event> for TagsEvent {
    fn from(event: tags_events::Event) -> Self {
        use tags_events::Event as E;
        match event {
            E::Saved {
                first_path,
                written,
                failed,
            } => Self {
                kind: TagsEventKind::Saved,
                saved: Some(TagSavedDto {
                    first_path: first_path.map(|path| path.to_string_lossy().into_owned()),
                    written,
                    failed,
                }),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagSavedDto {
    pub first_path: Option<String>,
    pub written: usize,
    pub failed: Vec<String>,
}
