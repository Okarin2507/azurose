//! Coordinator handlers, one module per former `controller/*.rs` domain.
//!
//! Step 2a ports the transport/audio/settings/integrations domains plus their helpers.
//! [`stubs`] is the single marked place where later-step domains log "not yet ported".

pub(crate) mod audio;
mod integrations;
mod playback;
mod settings;
pub(crate) mod stubs;
