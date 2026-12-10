#[cfg(feature = "youtube-music")]
mod imp {
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::path::PathBuf;
    use std::sync::{Arc, LazyLock};

    use azurose_core::ytm::{resolve_ytm_art_path, save_ytm_art};
    use azurose_linux::validate_ytm_download_url;
    use azurose_linux::ytm::download_ytm_artwork_bytes;
    use iced::Task;
    use iced::widget::image::Handle;
    use tokio::sync::Semaphore;

    use crate::controller::ControllerCommand;
    use crate::{App, Message};

    const MAX_MEM_HANDLES: usize = 256;
    const MAX_FAILED_SEEN: usize = 512;

    static ART_WORKERS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(6)));

    #[derive(Debug, Clone)]
    pub enum YtmArtEvent {
        Ready {
            key: String,
            path: PathBuf,
            is_video_id: bool,
        },
        Failed {
            key: String,
        },
    }

    #[derive(Debug, Default)]
    pub struct YtmArt {
        handles: HashMap<String, Handle>,
        order: VecDeque<String>,
        in_flight: HashSet<String>,
        failed: HashSet<String>,
    }

    impl YtmArt {
        pub fn get(&self, key: &str) -> Option<&Handle> {
            self.handles.get(key)
        }

        fn touch_key(&mut self, key: &str) {
            if let Some(pos) = self.order.iter().position(|k| k == key)
                && let Some(k) = self.order.remove(pos)
            {
                self.order.push_back(k);
            }
        }

        fn insert_handle(&mut self, key: String, handle: Handle) {
            if let Some(slot) = self.handles.get_mut(&key) {
                *slot = handle;
                self.touch_key(&key);
                return;
            }
            if self.handles.len() >= MAX_MEM_HANDLES
                && let Some(oldest) = self.order.pop_front()
            {
                self.handles.remove(&oldest);
            }
            self.order.push_back(key.clone());
            self.handles.insert(key, handle);
        }

        pub fn clear_failed(&mut self) {
            self.failed.clear();
        }
    }

    impl App {
        pub fn request_ytm_art(
            &mut self,
            key: &str,
            is_video_id: bool,
            artwork_url: Option<&str>,
        ) -> Task<Message> {
            let trimmed_key = key.trim();
            if trimmed_key.is_empty() {
                return Task::none();
            }
            if self.ytm_art.handles.contains_key(trimmed_key) {
                self.ytm_art.touch_key(trimmed_key);
                return Task::none();
            }
            if self.ytm_art.in_flight.contains(trimmed_key)
                || self.ytm_art.failed.contains(trimmed_key)
            {
                return Task::none();
            }

            let validated_url = artwork_url.and_then(validate_ytm_download_url);
            let k = trimmed_key.to_owned();
            self.ytm_art.in_flight.insert(k.clone());

            Task::perform(
                async move {
                    let disk_key = k.clone();
                    if let Ok(Some(existing)) = tokio::task::spawn_blocking(move || {
                        resolve_ytm_art_path(&disk_key, is_video_id)
                    })
                    .await
                    {
                        return YtmArtEvent::Ready {
                            key: k,
                            path: existing,
                            is_video_id,
                        };
                    }

                    let Some(url) = validated_url else {
                        return YtmArtEvent::Failed { key: k };
                    };

                    let Ok(_permit) = ART_WORKERS.clone().acquire_owned().await else {
                        return YtmArtEvent::Failed { key: k };
                    };

                    let job_key = k.clone();
                    let saved = tokio::task::spawn_blocking(move || {
                        let bytes = download_ytm_artwork_bytes(&url).ok()?;
                        save_ytm_art(&job_key, is_video_id, &bytes).ok()
                    })
                    .await
                    .ok()
                    .flatten();

                    match saved {
                        Some(path) => YtmArtEvent::Ready {
                            key: k,
                            path,
                            is_video_id,
                        },
                        None => YtmArtEvent::Failed { key: k },
                    }
                },
                Message::YtmArt,
            )
        }

        pub(crate) fn handle_ytm_art(&mut self, evt: YtmArtEvent) -> Task<Message> {
            match evt {
                YtmArtEvent::Ready {
                    key,
                    path,
                    is_video_id,
                } => {
                    self.ytm_art.in_flight.remove(&key);
                    self.ytm_art.failed.remove(&key);
                    self.ytm_art
                        .insert_handle(key.clone(), Handle::from_path(&path));
                    if is_video_id
                        && self
                            .current_track
                            .as_ref()
                            .and_then(azurose_core::PlayableTrack::ytm_track)
                            .is_some_and(|y| y.video_id == key)
                    {
                        self.fs_blur_tried = None;
                        let _ = self
                            .cmd_tx
                            .send(ControllerCommand::YtmArtReady { video_id: key });
                        if self.active_tab == crate::Tab::NowPlaying {
                            return self.fs_refresh_backdrop();
                        }
                    }
                    Task::none()
                }
                YtmArtEvent::Failed { key } => {
                    self.ytm_art.in_flight.remove(&key);
                    if self.ytm_art.failed.len() >= MAX_FAILED_SEEN {
                        self.ytm_art.failed.clear();
                    }
                    self.ytm_art.failed.insert(key);
                    Task::none()
                }
            }
        }
    }
}

#[cfg(not(feature = "youtube-music"))]
mod imp {
    use iced::Task;
    use iced::widget::image::Handle;

    use crate::{App, Message};

    #[derive(Debug, Clone)]
    pub enum YtmArtEvent {
        Unused,
    }

    #[derive(Debug, Default)]
    pub struct YtmArt;

    impl YtmArt {
        pub fn get(&self, _key: &str) -> Option<&Handle> {
            None
        }

        #[allow(dead_code)]
        pub fn clear_failed(&mut self) {}
    }

    impl App {
        #[allow(dead_code)]
        pub fn request_ytm_art(
            &mut self,
            _key: &str,
            _is_video_id: bool,
            _artwork_url: Option<&str>,
        ) -> Task<Message> {
            Task::none()
        }

        pub(crate) fn handle_ytm_art(&mut self, _evt: YtmArtEvent) -> Task<Message> {
            Task::none()
        }
    }
}

pub use imp::{YtmArt, YtmArtEvent};
