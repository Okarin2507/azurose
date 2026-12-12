//! Default smart playlists for a library that has none yet.

use crate::collections::CollectionsData;
use crate::smart::SmartPlaylists;

pub fn ensure_default_smart_playlists(collections: &mut CollectionsData) -> bool {
    if collections.smart.is_none() {
        collections.smart = Some(SmartPlaylists::examples());
        true
    } else {
        false
    }
}
