//! DSF / DSDIFF (DFF) container probing for the library scanner and the playback extractors.
//!
//! Only the container is read here: where the 1-bit sound data lives, its rate / channel layout /
//! bit order, and where an embedded ID3v2 tag (or DFF `DIIN` text) is. Every size read from the
//! file is checked against the real stream length before it is used, so truncated or garbage input
//! yields an error, never a panic or a huge allocation.

mod probe;

pub use probe::{
    DsdContainer, DsdFileError, DsdFileInfo, codec_label, is_dsd_extension, probe, read_id3_blob,
};
#[cfg(test)]
pub(crate) use probe::MAX_ID3_BYTES;

#[cfg(test)]
pub(crate) mod fixtures;

#[cfg(test)]
mod tests;
