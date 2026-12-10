//! Monthly recap card and yearly recap story, drawn over the whole window.
//!
//! The coordinator announces a due recap (`ControllerEvent::RecapDue`); [`App::on_recap_due`]
//! opens the overlay and requests its summary, [`App::recap_overlay_accept`] takes the matching
//! `RecapReady`, and closing it sends `MarkRecapSeen` so it is not shown again.
//!
//! - [`card`]: the small monthly card (any period but a year).
//! - [`story`]: the full-window yearly story, its frame (progress, close, tap zones).
//! - [`slides`]: the story's slides.
//! - [`parts`]: slide clock, faded text, pictures, number formatting.
//!
//! Motion: the overlay keeps the `Instant` its content started at; `view` derives every
//! entrance (fade, rise, count-up) from the time since then, and `App::motion_running` keeps
//! the frame ticks coming while it plays (nothing moves when animations are off).

mod card;
mod parts;
mod slides;
mod story;

use std::sync::Arc;
use std::time::{Duration, Instant};

use azurose_core::listens::{RecapPeriod, RecapSummary};
use iced::{Element, Task};

use crate::{App, Message, Tab};

/// How long the entrance of a card or slide keeps the frame ticks coming.
const ENTRANCE: Duration = Duration::from_millis(2300);

/// Overlay state: which recap, the summary once computed, the request it waits for.
#[derive(Debug, Clone)]
pub struct RecapOverlay {
    pub period: RecapPeriod,
    pub request: u64,
    pub summary: Option<Arc<RecapSummary>>,
    /// Story: index into [`slides::slides`] of the shown slide.
    pub slide: usize,
    /// When the shown content (card, or story slide) started its entrance.
    pub started: Instant,
    /// Opened by the coordinator's `RecapDue` (not by hand from the Stats tab).
    pub auto: bool,
}

#[derive(Debug, Clone)]
pub enum RecapMsg {
    /// Open a recap by hand (Stats tab).
    Open(RecapPeriod),
    /// Story: next / previous slide.
    Next,
    Prev,
    Close,
    /// Close, mark seen and show the period on the Stats tab.
    ViewInStats,
}

/// Whether the period is over (a manual look at the running month must not mark it seen).
fn period_ended(period: RecapPeriod) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    period.bounds(now, None).1 <= now
}

/// `MarkRecapSeen` when the overlay was the offered recap or the period is over.
fn mark_seen_task(o: &RecapOverlay) -> Task<Message> {
    if o.auto || period_ended(o.period) {
        Task::done(Message::MarkRecapSeen(o.period))
    } else {
        Task::none()
    }
}

/// Drops focus from every focusable widget (text inputs) when the overlay opens.
struct UnfocusAll;

impl iced::advanced::widget::Operation for UnfocusAll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        _id: Option<&iced::widget::Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        state.unfocus();
    }
}

/// Years get the story, everything else the card.
fn is_story(period: RecapPeriod) -> bool {
    matches!(period, RecapPeriod::Year(_))
}

impl App {
    /// A recap became due: remember it and open it unless something already covers the window.
    /// While a dialog, a scan or the first-run prompt is up (or the main window is not shown)
    /// it stays in `recap_due` and [`App::maybe_open_due_recap`] retries after every update.
    pub(crate) fn on_recap_due(&mut self, period: RecapPeriod) -> Task<Message> {
        self.recap_due = Some(period);
        self.maybe_open_due_recap()
    }

    /// Opens the pending due recap once nothing blocks the window. Cheap when none is pending.
    pub(crate) fn maybe_open_due_recap(&mut self) -> Task<Message> {
        let Some(period) = self.recap_due else {
            return Task::none();
        };
        if !(self.settings.listening_stats && self.settings.recap_popups) {
            // Turned off while the recap was waiting: drop it (the coordinator re-announces it
            // when the setting comes back on).
            self.recap_due = None;
            return Task::none();
        }
        if self.recap_overlay.is_some() || self.recap_blocked() {
            return Task::none();
        }
        self.recap_due = None;
        self.open_recap(period, true)
    }

    fn recap_blocked(&self) -> bool {
        self.main_window.is_none()
            || !self.window_visible
            || self.shutting_down
            || self.bg_prompt
            || self.confirm.is_some()
            || self.context_menu.is_some()
            || self.show_shortcuts_modal
            || self.create_playlist_open
            || self.remote_import.is_some()
            || self.smart_draft.is_some()
            || self.tag_draft.is_some()
            || self.cover_picker.is_some()
            || self.lyric_picker.is_some()
            || self.lyrics_batch.as_ref().is_some_and(|b| !b.minimized)
            || self.deleting_albums
            || self.scan.is_some()
    }

    pub(crate) fn open_recap(&mut self, period: RecapPeriod, auto: bool) -> Task<Message> {
        self.recap_request_seq = self.recap_request_seq.wrapping_add(1);
        let request = self.recap_request_seq;
        self.recap_overlay = Some(RecapOverlay {
            period,
            request,
            summary: None,
            slide: 0,
            started: Instant::now(),
            auto,
        });
        let _ = self
            .cmd_tx
            .send(crate::controller::ControllerCommand::ComputeRecap { request, period });
        // Keys must reach the overlay, not a search box that still has focus underneath.
        iced::advanced::widget::operate(UnfocusAll).discard()
    }

    /// Takes a `RecapReady` meant for the overlay; `None` when it belongs to someone else.
    pub(crate) fn recap_overlay_accept(
        &mut self,
        request: u64,
        summary: &Arc<RecapSummary>,
    ) -> Option<Task<Message>> {
        let overlay = self.recap_overlay.as_mut()?;
        if overlay.request != request {
            return None;
        }
        overlay.summary = Some(summary.clone());
        // The content appears now: its entrance starts here, not when the window opened.
        overlay.started = Instant::now();
        Some(self.ensure_listen_art(summary))
    }

    pub(crate) fn update_recap(&mut self, msg: RecapMsg) -> Task<Message> {
        match msg {
            RecapMsg::Open(period) => self.open_recap(period, false),
            RecapMsg::Next | RecapMsg::Prev => {
                let Some(o) = self.recap_overlay.as_mut() else {
                    return Task::none();
                };
                let Some(summary) = o.summary.as_ref().filter(|_| is_story(o.period)) else {
                    return Task::none();
                };
                let last = slides::slides(summary).len().saturating_sub(1);
                let to = if matches!(msg, RecapMsg::Next) {
                    (o.slide + 1).min(last)
                } else {
                    o.slide.saturating_sub(1)
                };
                if to != o.slide {
                    o.slide = to;
                    o.started = Instant::now();
                }
                Task::none()
            }
            RecapMsg::Close => match self.recap_overlay.take() {
                Some(o) => mark_seen_task(&o),
                None => Task::none(),
            },
            RecapMsg::ViewInStats => match self.recap_overlay.take() {
                Some(o) => Task::batch([
                    Task::done(Message::SelectTab(Tab::Stats)),
                    Task::done(Message::StatsSetPeriod(o.period)),
                    mark_seen_task(&o),
                ]),
                None => Task::none(),
            },
        }
    }

    /// Keys while a recap is open (called before the player shortcuts, which stay blocked):
    /// `Esc` closes, the story steps with the arrows, Space and Enter, the card closes on Enter.
    pub(crate) fn recap_key(&mut self, key: &iced::keyboard::Key) -> Option<Task<Message>> {
        use iced::keyboard::{Key, key::Named};
        let o = self.recap_overlay.as_ref()?;
        let story = is_story(o.period);
        let msg = match key.as_ref() {
            Key::Named(Named::Escape) => RecapMsg::Close,
            Key::Named(Named::ArrowRight | Named::Space) if story => RecapMsg::Next,
            Key::Named(Named::Enter) if story => RecapMsg::Next,
            Key::Named(Named::Enter | Named::Space) => RecapMsg::Close,
            Key::Named(Named::ArrowLeft) if story => RecapMsg::Prev,
            _ => return Some(Task::none()),
        };
        Some(self.update_recap(msg))
    }

    /// Whether the entrance of the open card or slide is still playing (keeps frame ticks on).
    pub(crate) fn recap_animating(&self) -> bool {
        self.recap_overlay
            .as_ref()
            .is_some_and(|o| o.started.elapsed() < ENTRANCE)
    }

    /// The overlay layer, or `None` when no recap is open.
    pub(crate) fn recap_overlay_view(&self) -> Option<Element<'_, Message>> {
        let o = self.recap_overlay.as_ref()?;
        let size = self.window_size;
        let ctx = parts::Ctx {
            ms: o.started.elapsed().as_secs_f32() * 1000.0,
            s: (size.width / 1200.0)
                .min(size.height / 800.0)
                .clamp(0.78, 1.25),
            h: size.height,
        };
        Some(if is_story(o.period) {
            story::view(self, o, ctx)
        } else {
            card::view(self, o, ctx)
        })
    }
}
