//! Settings events.

use azurose_core::AppSettings;

#[derive(Debug, Clone)]
pub enum Event {
    Saved(Box<AppSettings>),
}
