//! Settings-saved events.
//!
//! The payload is the authoritative settings the engine wrote: the Dart settings screens replace
//! their copy with it instead of re-reading the file (the write is asynchronous).

use azurose_engine::protocol::event::settings as settings_events;

use crate::api::settings::SettingsDto;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsEventKind {
    #[default]
    Saved,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsEvent {
    pub kind: SettingsEventKind,
    /// The settings as saved; the UI replaces its copy with these.
    pub settings: Option<SettingsDto>,
}

impl From<settings_events::Event> for SettingsEvent {
    fn from(event: settings_events::Event) -> Self {
        use settings_events::Event as E;
        match event {
            E::Saved(settings) => {
                crate::api::settings::remember(&settings);
                Self {
                    kind: SettingsEventKind::Saved,
                    settings: Some(SettingsDto::from_settings(&settings)),
                }
            }
        }
    }
}
