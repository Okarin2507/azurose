//! Full-screen player overlay with a Material 3 vertical slide-and-fade transition,
//! dynamic cover backdrop, queue view, and synced lyrics panel.

mod lyrics;
mod reveal;
mod view;

pub(crate) use lyrics::LYRIC_STEP_DUR;
pub use reveal::view;

use std::time::Instant;

use iced::Task;
use iced::widget::image;

use crate::motion::{Ease, dur};
use crate::{App, Message, Tab};

const OPEN_DUR: std::time::Duration = dur::MEDIUM_4;
const CLOSE_DUR: std::time::Duration = dur::MEDIUM_2;

/// Pure Material 3 vertical container transition for opening and closing the full-screen player.
#[derive(Debug, Clone, Copy)]
pub struct FsAnim {
    pub leg_start: Instant,
    pub opening: bool,
    pub from: f32,
}

impl FsAnim {
    fn raw_progress(&self, now: Instant) -> f32 {
        let ms = now.saturating_duration_since(self.leg_start).as_secs_f32() * 1000.0;
        let span = if self.opening {
            (1.0 - self.from) * OPEN_DUR.as_secs_f32() * 1000.0
        } else {
            self.from * CLOSE_DUR.as_secs_f32() * 1000.0
        };
        if span <= 0.0 {
            1.0
        } else {
            (ms / span).clamp(0.0, 1.0)
        }
    }

    pub fn progress_at(&self, now: Instant) -> f32 {
        let t = self.raw_progress(now);
        if self.opening {
            self.from + (1.0 - self.from) * Ease::EmphasizedDecelerate.apply(t)
        } else {
            self.from * (1.0 - Ease::EmphasizedAccelerate.apply(t))
        }
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.raw_progress(now) >= 1.0
    }
}

impl App {
    /// Starts the M3 transition (or reverses it) when entering or leaving the full-screen player.
    pub fn fs_sync(&mut self, was_open: bool) {
        let open = self.active_tab == Tab::NowPlaying;
        if open == was_open {
            return;
        }
        self.queue_open = false;
        self.audio_open = false;
        if !self.animations_enabled() {
            self.fs_anim = None;
            return;
        }
        let now = Instant::now();
        if let Some(mut a) = self.fs_anim {
            if a.opening != open {
                a.from = a.progress_at(now);
                a.opening = open;
                a.leg_start = now;
                self.fs_anim = Some(a);
            }
            return;
        }
        self.fs_anim = Some(FsAnim {
            leg_start: now,
            opening: open,
            from: if was_open { 1.0 } else { 0.0 },
        });
    }

    /// Marks the transition leg ending at `leg_start` complete once presented.
    pub fn fs_anim_done(&mut self, leg_start: Instant) {
        if self.fs_anim.is_some_and(|a| a.leg_start == leg_start) {
            self.fs_anim = None;
        }
    }

    /// Decodes the current track's cover off the UI thread (once per track).
    pub fn fs_refresh_backdrop(&mut self) -> Task<Message> {
        let id = self
            .current_track
            .as_ref()
            .map(azurose_core::PlayableTrack::runtime_key);
        if self.fs_blur_tried.as_deref() == id {
            return Task::none();
        }
        self.fs_blur_tried = id.map(str::to_owned);
        self.fs_blur_gen = self.fs_blur_gen.wrapping_add(1);
        let generation = self.fs_blur_gen;
        let Some(track) = &self.current_track else {
            self.set_fs_blur(None);
            self.fs_cover = None;
            return Task::none();
        };
        let (thumb, full) = match track {
            azurose_core::PlayableTrack::Local(local) => {
                (local.cover_thumb_path.clone(), local.cover_full_path.clone())
            }
            azurose_core::PlayableTrack::YouTubeMusic(ytm) => {
                let art = azurose_core::CoverPaths::ytm_art_path(&ytm.video_id);
                if art.exists() {
                    (Some(art.clone()), Some(art))
                } else {
                    (None, None)
                }
            }
        };
        if thumb.is_none() && full.is_none() {
            self.set_fs_blur(None);
            self.fs_cover = None;
            return Task::none();
        }
        let id = track.runtime_key().to_owned();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let rgba = |img: ::image::DynamicImage| {
                        let edge = azurose_core::covers::MAX_FULL_COVER_EDGE;
                        let img = if img.width() > edge || img.height() > edge {
                            img.resize(edge, edge, ::image::imageops::FilterType::Triangle)
                        } else {
                            img
                        };
                        let img = img.to_rgba8();
                        let (w, h) = img.dimensions();
                        image::Handle::from_rgba(w, h, img.into_raw())
                    };
                    let separate_thumb = thumb.as_deref().filter(|t| full.as_deref() != Some(*t));
                    let full_img = full
                        .as_deref()
                        .or(thumb.as_deref())
                        .and_then(|p| ::image::open(p).ok());
                    let thumb_img = separate_thumb.and_then(|p| ::image::open(p).ok());
                    let blur = thumb_img.as_ref().or(full_img.as_ref()).map(|img| {
                        let small = img
                            .resize_exact(48, 48, ::image::imageops::FilterType::Triangle)
                            .to_rgba8();
                        let blurred = ::image::imageops::blur(&small, 3.0);
                        let (w, h) = blurred.dimensions();
                        image::Handle::from_rgba(w, h, blurred.into_raw())
                    });
                    (blur, full_img.map(rgba))
                })
                .await
                .unwrap_or((None, None))
            },
            move |(blur, cover)| Message::FsBlurReady(generation, id, blur, cover),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn transition_runs_both_legs_and_reverses_from_mid_flight() {
        let t0 = Instant::now();
        let open = FsAnim {
            leg_start: t0,
            opening: true,
            from: 0.0,
        };
        assert_eq!(open.progress_at(t0), 0.0);
        let mid = open.progress_at(t0 + Duration::from_millis(200));
        assert!(mid > 0.5 && mid < 1.0);
        assert!(!open.finished(t0 + Duration::from_millis(300)));
        assert!(open.finished(t0 + OPEN_DUR));
        assert_eq!(open.progress_at(t0 + Duration::from_secs(2)), 1.0);

        let close = FsAnim {
            leg_start: t0,
            opening: false,
            from: 0.6,
        };
        assert!((close.progress_at(t0) - 0.6).abs() < 1e-6);
        assert!(close.finished(t0 + Duration::from_millis(185)));
        assert_eq!(close.progress_at(t0 + Duration::from_secs(1)), 0.0);
    }
}
