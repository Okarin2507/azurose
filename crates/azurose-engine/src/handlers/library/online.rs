//! Online library maintenance (GAP-B2 album cover, GAP-B3 artist pictures).
//!
//! Every operation runs on the blocking pool and reports through [`OnlineMsg`], like the scan and
//! tag workers: the coordinator stays the only emitter. The pure helpers below carry the logic a
//! test can pin without the network — the only live-network step is downloading the chosen cover
//! and refreshing one artist picture, both through the shared `azurose-online` resolver.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use azurose_core::artist_images::{
    ArtistImageMisses, remove_custom_artist_image, resolve_artist_image_path,
    save_artist_image, save_custom_artist_image,
};
use azurose_core::covers::ImageLimits;
use azurose_core::{Album, LibraryStore, library_view};

use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{ArtistPictureInfo, NoticeCode, NoticeKind, NoticeParam};

#[cfg(test)]
mod tests;

/// Which artist-picture operation an [`OnlineMsg::ArtistPicture`] completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArtistPictureOp {
    Change,
    Reset,
    Refresh,
}

/// Completion of one online library operation, sent by its blocking worker.
pub(crate) enum OnlineMsg {
    /// The album-cover download + store finished (`Ok(None)` = the album vanished meanwhile).
    AlbumCoverSet {
        album_name: String,
        result: Result<Option<PathBuf>, String>,
    },
    /// A local cover was stored, or the album's cached cover was removed (WP5.6).
    AlbumCoverChanged {
        album_name: String,
        removed: bool,
        result: Result<Option<PathBuf>, String>,
    },
    /// A change/reset/refresh finished; `info` is the picture resolved afterwards.
    ArtistPicture {
        op: ArtistPictureOp,
        artist_key: String,
        result: Result<Option<ArtistPictureInfo>, String>,
    },
    /// The settings-wide refresh cleared the auto pictures and misses.
    ArtistPicturesCleared {
        removed: Result<usize, String>,
    },
}

/// The 1.0 artist key for any input a host sends (GAP-B3 invariant).
///
/// Trim + Unicode lowercase only — never the folded search key — so an existing
/// `artists/{a_,c_}<sha256(key)>.jpg` from a 1.0.0 install keeps resolving and a `Beyoncé`
/// picture never orphans under a folded `beyonce` name.
pub(crate) fn canonical_artist_key(input: &str) -> String {
    library_view::artist_key(input)
}

/// The resolved picture for an already-canonical key, as the protocol value.
fn picture_info(key: &str) -> Option<ArtistPictureInfo> {
    resolve_artist_image_path(key).map(|(path, custom)| ArtistPictureInfo {
        artist_key: key.to_owned(),
        path: path.to_string_lossy().into_owned(),
        custom,
    })
}

/// Stores downloaded cover bytes on one album via core (decode + sanity inside
/// `LibraryStore::set_album_cover_for`, resolved by `(name, artist)` so a same-title album by
/// another artist is never overwritten). `Ok(None)` means the album is no longer in
/// `library.json`.
pub(crate) fn set_album_cover_from_bytes(
    album_name: &str,
    artist: &str,
    bytes: &[u8],
) -> Result<Option<PathBuf>, String> {
    LibraryStore::set_album_cover_for(album_name, artist, bytes).map_err(|e| e.to_string())
}

/// Stores a local image file as one album's cover (WP5.6 cover picker): the same sanity limits
/// and core path as a downloaded cover, so a picked file never bypasses the size/format check.
pub(crate) fn set_album_cover_from_file(
    album_name: &str,
    artist: &str,
    image_path: &Path,
) -> Result<Option<PathBuf>, String> {
    if !ImageLimits::is_sane_path(image_path) {
        return Err("Image is unreadable, empty, or exceeds size limits.".to_owned());
    }
    let bytes =
        std::fs::read(image_path).map_err(|e| format!("Could not read image: {e}"))?;
    set_album_cover_from_bytes(album_name, artist, &bytes)
}

/// Removes one album's cached cover so the scanner's own art takes over (WP5.6 reset).
/// `Ok(false)` means the album is no longer in `library.json`; playlist covers are pinned so a
/// playlist that still shows this album's art keeps its file.
pub(crate) fn reset_album_cover(
    album_name: &str,
    artist: &str,
    extra_pinned: &std::collections::HashSet<PathBuf>,
) -> Result<bool, String> {
    LibraryStore::clear_covers(
        &[(album_name.to_owned(), artist.to_owned())],
        extra_pinned,
    )
    .map_err(|e| e.to_string())
    .map(|()| true)
}

/// Resolves the opaque album key (`name + U+001F + artist`) to the album's `(name, artist)` —
/// both halves, because two albums can share a title and core stores covers by name alone only
/// when the artist is unknown.
pub(crate) fn resolve_album_name_artist(
    albums: &[Album],
    album_key: &str,
) -> Option<(String, String)> {
    albums
        .iter()
        .find(|album| crate::protocol::query::album_key(&album.name, &album.artist) == album_key)
        .map(|album| (album.name.clone(), album.artist.clone()))
}

/// Sets the customized artist picture from a local image file (GAP-B3 change): sanity-checked by
/// path, then decoded/cropped/capped by core, and the artist's cached miss forgotten.
pub(crate) fn change_artist_picture(
    input_key: &str,
    image_path: &Path,
) -> Result<ArtistPictureInfo, String> {
    let key = canonical_artist_key(input_key);
    if !ImageLimits::is_sane_path(image_path) {
        return Err("Image is unreadable, empty, or exceeds size limits.".to_owned());
    }
    let bytes =
        std::fs::read(image_path).map_err(|e| format!("Could not read image: {e}"))?;
    let (path, _jpeg) =
        save_custom_artist_image(&key, &bytes).map_err(|e| e.to_string())?;
    let _ = ArtistImageMisses::forget(&key);
    Ok(ArtistPictureInfo {
        artist_key: key,
        path: path.to_string_lossy().into_owned(),
        custom: true,
    })
}

/// Removes the customized picture and reports the automatic fallback, if any (GAP-B3 reset).
pub(crate) fn reset_artist_picture(
    input_key: &str,
) -> Result<Option<ArtistPictureInfo>, String> {
    let key = canonical_artist_key(input_key);
    remove_custom_artist_image(&key).map_err(|e| e.to_string())?;
    Ok(picture_info(&key))
}

/// Forgets one artist's cached miss so the next lookup runs (GAP-B3 refresh's first step).
pub(crate) fn clear_artist_miss(input_key: &str) -> Result<bool, String> {
    ArtistImageMisses::forget(&canonical_artist_key(input_key)).map_err(|e| e.to_string())
}

impl Coordinator {
    pub(crate) async fn handle_library_online_msg(&mut self, msg: Option<OnlineMsg>) {
        match msg {
            Some(OnlineMsg::AlbumCoverSet { album_name, result }) => match result {
                Ok(Some(_path)) => {
                    self.reload_library(true).await;
                    self.notice_coded(
                        NoticeKind::Success,
                        format!("Cover updated · {album_name}"),
                        Some(NoticeCode::CoverSet),
                        vec![NoticeParam::new("album", album_name.clone())],
                    );
                }
                Ok(None) => self.notice_coded(
                    NoticeKind::Error,
                    "Cover not set · album not found",
                    Some(NoticeCode::CoverFailed),
                    vec![
                        NoticeParam::new("error", "album not found"),
                        NoticeParam::new("album", album_name.clone()),
                    ],
                ),
                Err(err) => self.notice_coded(
                    NoticeKind::Error,
                    format!("Cover not set · {err}"),
                    Some(NoticeCode::CoverFailed),
                    vec![
                        NoticeParam::new("error", err.clone()),
                        NoticeParam::new("album", album_name.clone()),
                    ],
                ),
            },
            Some(OnlineMsg::AlbumCoverChanged {
                album_name,
                removed,
                result,
            }) => match result {
                Ok(Some(_)) => {
                    self.reload_library(true).await;
                    self.notice_coded(
                        NoticeKind::Success,
                        if removed {
                            format!("Cover removed · {album_name}")
                        } else {
                            format!("Cover updated · {album_name}")
                        },
                        Some(NoticeCode::CoverSet),
                        vec![NoticeParam::new("album", album_name.clone())],
                    );
                }
                Ok(None) => self.notice_coded(
                    NoticeKind::Error,
                    "Cover not set · album not found",
                    Some(NoticeCode::CoverFailed),
                    vec![
                        NoticeParam::new("error", "album not found"),
                        NoticeParam::new("album", album_name.clone()),
                    ],
                ),
                Err(err) => self.notice_coded(
                    NoticeKind::Error,
                    format!("Cover not set · {err}"),
                    Some(NoticeCode::CoverFailed),
                    vec![
                        NoticeParam::new("error", err.clone()),
                        NoticeParam::new("album", album_name.clone()),
                    ],
                ),
            },
            Some(OnlineMsg::ArtistPicture {
                op,
                artist_key,
                result,
            }) => match result {
                Ok(info) => {
                    self.emit(EventKind::Library(
                        event::library::Event::ArtistPictureChanged {
                            artist_key: artist_key.clone(),
                            path: info
                                .as_ref()
                                .map(|info| PathBuf::from(&info.path)),
                            custom: info.as_ref().is_some_and(|info| info.custom),
                        },
                    ));
                    let (kind, text, code) = match op {
                        ArtistPictureOp::Change => (
                            NoticeKind::Success,
                            "Artist picture updated · locked against rescans".to_owned(),
                            NoticeCode::ArtistPictureSet,
                        ),
                        ArtistPictureOp::Reset => (
                            NoticeKind::Info,
                            "Artist picture reset · restored to automatic".to_owned(),
                            NoticeCode::ArtistPictureReset,
                        ),
                        ArtistPictureOp::Refresh => {
                            if info.is_some() {
                                (
                                    NoticeKind::Success,
                                    "Artist picture refreshed".to_owned(),
                                    NoticeCode::ArtistPictureRefreshed,
                                )
                            } else {
                                (
                                    NoticeKind::Info,
                                    "No picture found online for this artist".to_owned(),
                                    NoticeCode::ArtistPictureNotFound,
                                )
                            }
                        }
                    };
                    self.notice_coded(
                        kind,
                        text,
                        Some(code),
                        vec![NoticeParam::new("artist_key", artist_key.clone())],
                    );
                }
                Err(err) => self.notice_coded(
                    NoticeKind::Error,
                    format!("Artist picture failed · {err}"),
                    Some(NoticeCode::ArtistPictureFailed),
                    vec![
                        NoticeParam::new("error", err.clone()),
                        NoticeParam::new("artist_key", artist_key.clone()),
                    ],
                ),
            },
            Some(OnlineMsg::ArtistPicturesCleared { removed }) => match removed {
                Ok(removed) => self.notice_coded(
                    NoticeKind::Info,
                    "Artist pictures cleared · custom pictures preserved",
                    Some(NoticeCode::ArtistPicturesCleared),
                    vec![NoticeParam::new("removed", removed.to_string())],
                ),
                Err(err) => self.notice_coded(
                    NoticeKind::Error,
                    format!("Artist pictures not cleared · {err}"),
                    Some(NoticeCode::ArtistPictureFailed),
                    vec![NoticeParam::new("error", err.clone())],
                ),
            },
            None => self.library.online_rx = None,
        }
    }

    /// Downloads the picker's chosen cover and stores it on the album (GAP-B2).
    pub(crate) fn start_set_album_cover(&mut self, album_key: String, urls: Vec<String>) {
        // Resolve BOTH halves of the opaque key: core must not guess by title alone, or a
        // same-title album by another artist gets overwritten.
        let resolved = resolve_album_name_artist(&self.albums, &album_key);
        let Some((album_name, artist)) = resolved else {
            self.notice_coded(
                NoticeKind::Error,
                "Cover not set · album not found",
                Some(NoticeCode::CoverFailed),
                vec![
                    NoticeParam::new("error", "album not found"),
                    NoticeParam::new("album", album_key.clone()),
                ],
            );
            return;
        };
        if urls.is_empty() {
            self.notice_coded(
                NoticeKind::Error,
                "Cover not set · no image to download",
                Some(NoticeCode::CoverFailed),
                vec![
                    NoticeParam::new("error", "no image to download"),
                    NoticeParam::new("album", album_name.clone()),
                ],
            );
            return;
        }
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let cancel = AtomicBool::new(false);
            let result = azurose_online::artwork_lookup::shared_resolver()
                .download_first(&urls, &cancel)
                .map_err(|err| err.to_string())
                .and_then(|bytes| set_album_cover_from_bytes(&album_name, &artist, &bytes));
            let _ = tx.send(OnlineMsg::AlbumCoverSet {
                album_name,
                result,
            });
        });
    }

    /// Sets one album's cover from a local image file (WP5.6 cover picker's "Choose image").
    pub(crate) fn start_set_album_cover_from_file(
        &mut self,
        album_key: String,
        image_path: PathBuf,
    ) {
        let Some((album_name, artist)) = resolve_album_name_artist(&self.albums, &album_key)
        else {
            self.notice_coded(
                NoticeKind::Error,
                "Cover not set · album not found",
                Some(NoticeCode::CoverFailed),
                vec![
                    NoticeParam::new("error", "album not found"),
                    NoticeParam::new("album", album_key.clone()),
                ],
            );
            return;
        };
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let result = set_album_cover_from_file(&album_name, &artist, &image_path);
            let _ = tx.send(OnlineMsg::AlbumCoverChanged {
                album_name,
                removed: false,
                result,
            });
        });
    }

    /// Removes one album's cached cover (WP5.6 "Reset cover"); the scanner's extracted art takes
    /// over on the next rescan.
    pub(crate) fn start_reset_album_cover(&mut self, album_key: String) {
        let Some((album_name, artist)) = resolve_album_name_artist(&self.albums, &album_key)
        else {
            self.notice_coded(
                NoticeKind::Error,
                "Cover not set · album not found",
                Some(NoticeCode::CoverFailed),
                vec![
                    NoticeParam::new("error", "album not found"),
                    NoticeParam::new("album", album_key.clone()),
                ],
            );
            return;
        };
        let extra_pinned = self
            .playlists
            .live_covers
            .lock()
            .map(|covers| covers.clone())
            .unwrap_or_default();
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let result = reset_album_cover(&album_name, &artist, &extra_pinned)
                .map(|found| found.then(PathBuf::new));
            let _ = tx.send(OnlineMsg::AlbumCoverChanged {
                album_name,
                removed: true,
                result,
            });
        });
    }

    pub(crate) fn start_change_artist_picture(&mut self, artist_key: String, image_path: PathBuf) {
        let key = canonical_artist_key(&artist_key);
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let result = change_artist_picture(&key, &image_path).map(Some);
            let _ = tx.send(OnlineMsg::ArtistPicture {
                op: ArtistPictureOp::Change,
                artist_key: key,
                result,
            });
        });
    }

    pub(crate) fn start_reset_artist_picture(&mut self, artist_key: String) {
        let key = canonical_artist_key(&artist_key);
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let result = reset_artist_picture(&key);
            let _ = tx.send(OnlineMsg::ArtistPicture {
                op: ArtistPictureOp::Reset,
                artist_key: key,
                result,
            });
        });
    }

    /// Re-fetches one artist's auto picture (GAP-B3 refresh): forget the miss, ask the enabled
    /// services, store the auto picture when one answers. A customized picture still resolves
    /// first, so a refresh never hides the user's own image.
    pub(crate) fn start_refresh_artist_picture(&mut self, artist_key: String, artist_name: String) {
        let key = canonical_artist_key(&artist_key);
        let search_name = if artist_name.trim().is_empty() {
            key.clone()
        } else {
            artist_name
        };
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let result = refresh_artist_picture_online(&key, &search_name);
            let _ = tx.send(OnlineMsg::ArtistPicture {
                op: ArtistPictureOp::Refresh,
                artist_key: key,
                result,
            });
        });
    }

    pub(crate) fn start_refresh_all_artist_pictures(&mut self) {
        let tx = self.library.online_tx.clone();
        tokio::task::spawn_blocking(move || {
            let removed =
                azurose_core::artist_images::clear_artist_images().map_err(|e| e.to_string());
            let _ = tx.send(OnlineMsg::ArtistPicturesCleared { removed });
        });
    }
}

/// The blocking half of a single-artist refresh (GAP-B3). Split out so the miss handling and the
/// outcome mapping stay in one place; only this function touches the network.
fn refresh_artist_picture_online(
    key: &str,
    search_name: &str,
) -> Result<Option<ArtistPictureInfo>, String> {
    use azurose_online::artwork_lookup::{ArtistPicture, now_unix_u64, shared_resolver};

    clear_artist_miss(key)?;
    let cancel = AtomicBool::new(false);
    match shared_resolver().fetch_artist_picture(search_name, &cancel) {
        ArtistPicture::Found(bytes) => {
            save_artist_image(key, &bytes).map_err(|e| e.to_string())?;
            Ok(picture_info(key))
        }
        ArtistPicture::NotFound => {
            let _ = ArtistImageMisses::record(key, now_unix_u64());
            Ok(picture_info(key))
        }
        ArtistPicture::Unavailable => {
            Err("No artist picture sources are enabled".to_owned())
        }
        ArtistPicture::Transient => {
            Err("Artist picture lookup failed · try again shortly".to_owned())
        }
    }
}
