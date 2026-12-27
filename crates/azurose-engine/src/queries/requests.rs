//! Query requests answered inside the coordinator actor.
//!
//! Queue pages, recaps, collections, stats and settings reads are small and must match `seq`
//! exactly, so they are answered by the same task that emits every event — like the snapshot.
//! Library pages never come through here: they read the published
//! [`LibraryFeed`](super::LibraryFeed) instead.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use azurose_core::listens::RecapSummary;
use azurose_core::{AppSettings, CollectionsData, PlayStats};
use tokio::sync::oneshot;

use super::pages::window;
use crate::coordinator::Coordinator;
use crate::protocol::query::{MAX_QUEUE_PAGE_LIMIT, Page, QueueItem, QueueSection};
use crate::protocol::types::{QueueRef, TrackRef};

/// One query the coordinator must answer itself.
pub(crate) enum QueryRequest {
    /// One page of a queue section, with `generation` = the queue revision.
    Queue {
        section: QueueSection,
        offset: u32,
        limit: u32,
        reply: oneshot::Sender<Page<QueueItem>>,
    },
    /// The summary computed for `HistoryCommand::ComputeRecap { request }`, if it is cached.
    Recap {
        request: u64,
        reply: oneshot::Sender<Option<RecapSummary>>,
    },
    /// The collections plus the generation the snapshot reports.
    Collections {
        reply: oneshot::Sender<(u64, Arc<CollectionsData>)>,
    },
    /// The play stats plus the generation the snapshot reports.
    Stats {
        reply: oneshot::Sender<(u64, Arc<PlayStats>)>,
    },
    /// The coordinator's authoritative settings, including keys and PEQ profiles this build does
    /// not know about.
    Settings {
        reply: oneshot::Sender<AppSettings>,
    },
    /// The UI-state entries (GAP-U1) as `(key, JSON text)` pairs sorted by key.
    UiState {
        reply: oneshot::Sender<Vec<(String, String)>>,
    },
    /// The track a listen is currently open for, if any. A test hook for the undo/listen rules.
    ActiveListen {
        reply: oneshot::Sender<Option<String>>,
    },
    /// How many listens the history store holds (every recorded listen, not per-track rows).
    ListensCount {
        reply: oneshot::Sender<u32>,
    },
    /// The coordinator's current YouTube Music auth context and auth epoch.
    #[cfg(feature = "ytm")]
    YtmAuth {
        reply: oneshot::Sender<(Option<azurose_online::ytm::YtmAuthContext>, u64)>,
    },
    /// The remote thumbnail URL for a queued or playing YouTube Music track (`ytm:<videoId>`).
    #[cfg(feature = "ytm")]
    YtmArtworkUrl {
        track_key: String,
        reply: oneshot::Sender<Option<String>>,
    },
}

impl Coordinator {
    /// Answers one query; the caller awaits the reply on its own task.
    pub(crate) fn handle_query_request(&mut self, request: QueryRequest) {
        match request {
            QueryRequest::Queue {
                section,
                offset,
                limit,
                reply,
            } => {
                let page = self.queue_page(section, offset, limit);
                let _ = reply.send(page);
            }
            QueryRequest::Recap { request, reply } => {
                let _ = reply.send(self.listens.recaps.get(&request).cloned());
            }
            QueryRequest::Collections { reply } => {
                let _ = reply.send((
                    self.collections_generation.load(Ordering::Relaxed),
                    Arc::clone(&self.collections),
                ));
            }
            QueryRequest::Stats { reply } => {
                let _ = reply.send((
                    self.stats_generation.load(Ordering::Relaxed),
                    Arc::clone(&self.stats),
                ));
            }
            QueryRequest::Settings { reply } => {
                let _ = reply.send(self.settings.clone());
            }
            QueryRequest::UiState { reply } => {
                let entries = self
                    .settings
                    .ui_state_entries()
                    .into_iter()
                    .map(|(key, value)| (key, value.to_string()))
                    .collect();
                let _ = reply.send(entries);
            }
            QueryRequest::ActiveListen { reply } => {
                let _ = reply.send(
                    self.listens
                        .current
                        .as_ref()
                        .map(|(track, _, _)| track.runtime_key().to_owned()),
                );
            }
            QueryRequest::ListensCount { reply } => {
                // Parked until the history has loaded (see ListenState::answer_pending_counts);
                // answered immediately once loaded.
                self.listens.pending_counts.push(reply);
                self.listens.answer_pending_counts();
            }
            #[cfg(feature = "ytm")]
            QueryRequest::YtmAuth { reply } => {
                let _ = reply.send((self.ytm.auth_context.clone(), self.ytm.auth_epoch));
            }
            #[cfg(feature = "ytm")]
            QueryRequest::YtmArtworkUrl { track_key, reply } => {
                let artwork = self
                    .queue
                    .current()
                    .and_then(azurose_core::PlayableTrack::ytm_track)
                    .filter(|y| y.key.as_ref() == track_key)
                    .and_then(|y| y.artwork_url.clone())
                    .or_else(|| {
                        self.ytm
                            .pending
                            .as_ref()
                            .filter(|p| p.track.key.as_ref() == track_key)
                            .and_then(|p| p.track.artwork_url.clone())
                    })
                    .or_else(|| {
                        self.queue
                            .play_next_tracks()
                            .iter()
                            .chain(self.queue.source_tracks().iter())
                            .filter_map(azurose_core::PlayableTrack::ytm_track)
                            .find(|y| y.key.as_ref() == track_key)
                            .and_then(|y| y.artwork_url.clone())
                    });
                let _ = reply.send(artwork);
            }
        }
    }

    fn queue_page(&self, section: QueueSection, offset: u32, limit: u32) -> Page<QueueItem> {
        let tracks = match section {
            QueueSection::PlayNext => self.queue.play_next_tracks(),
            QueueSection::Source => self.queue.source_tracks(),
        };
        let range = queue_window(tracks.len(), offset, limit);
        // Only index the <= MAX_QUEUE_PAGE_LIMIT tracks in the requested window rather than
        // hashing the entire 25k-track library on the coordinator actor for every page fetch.
        let needed: std::collections::HashSet<&str> = range
            .clone()
            .filter_map(|index| tracks[index].local_track().map(|t| t.id.as_str()))
            .collect();
        let mut album_artists: std::collections::HashMap<&str, &str> =
            std::collections::HashMap::with_capacity(needed.len());
        if !needed.is_empty() {
            'albums: for album in self.albums.iter() {
                for track in &album.tracks {
                    let id = track.id.as_str();
                    if needed.contains(id) {
                        album_artists.insert(id, album.artist.as_str());
                        if album_artists.len() == needed.len() {
                            break 'albums;
                        }
                    }
                }
            }
        }
        let items = range
            .map(|index| QueueItem {
                position: match section {
                    QueueSection::PlayNext => QueueRef::PlayNext(index as u32),
                    QueueSection::Source => QueueRef::Source(index as u32),
                },
                track: TrackRef::from_playable(
                    &tracks[index],
                    album_artists
                        .get(tracks[index].runtime_key())
                        .copied(),
                ),
            })
            .collect();
        Page {
            items,
            offset,
            total: tracks.len() as u32,
            generation: self.queue_revision,
        }
    }
}

/// The queue slice for `offset..offset+limit`, clamped to [`MAX_QUEUE_PAGE_LIMIT`] before
/// [`window`] applies the shared page guard.
fn queue_window(total: usize, offset: u32, limit: u32) -> std::ops::Range<usize> {
    window(total, offset, limit.min(MAX_QUEUE_PAGE_LIMIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_pages_clamp_to_the_queue_cap() {
        // A whole 600-track source asked for in one go still returns at most 500 rows.
        assert_eq!(queue_window(600, 0, 10_000), 0..500);
        // The clamp is on `limit`, not on `offset`: past it, the tail is still addressable.
        assert_eq!(queue_window(600, 550, 10_000), 550..600);
        // A small request is untouched.
        assert_eq!(queue_window(10, 0, 3), 0..3);
    }
}
