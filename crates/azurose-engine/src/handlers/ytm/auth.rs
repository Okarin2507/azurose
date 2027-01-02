//! YTM authentication: startup load, cookie imports, sign-out and re-auth handling.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm.rs` (the auth half). Worker notices travel in
//! [`YtmAuthTaskDone`] so the coordinator remains the only emitter.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::state::{YtmAuthOp, YtmAuthTaskDone, YtmLyricsAuth};
use crate::coordinator::Coordinator;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeKind, RedactedString, YtmAuthUiState};
use azurose_core::YtmBrowserSource;
use azurose_online::ytm::{LoadedYtmAuth, YtmAuthStatus, YtmAuthStore, YtmError};

impl Coordinator {
    pub(crate) fn init_ytm_auth_startup(&mut self) {
        self.spawn_ytm_auth_task(YtmAuthOp::StartupLoad, |_| Ok((YtmAuthStore::load(), None)));
    }

    pub(crate) fn import_ytm_cookies_file(&mut self, path: PathBuf) {
        self.spawn_ytm_auth_task(YtmAuthOp::Import, move |_| {
            YtmAuthStore::import_cookies_file(&path).map(|auth| (auth, None))
        });
    }

    pub(crate) fn import_ytm_cookies_header(&mut self, raw: RedactedString) {
        self.spawn_ytm_auth_task(YtmAuthOp::Import, move |_| {
            YtmAuthStore::import_raw_header(raw.as_str()).map(|auth| (auth, None))
        });
    }

    /// Signs in from the first browser in `sources` (the chosen one first, then the other
    /// detected ones) that has a signed-in YouTube session.
    pub(crate) fn import_ytm_cookies_browser(&mut self, sources: Vec<YtmBrowserSource>) {
        self.spawn_ytm_auth_task(YtmAuthOp::Import, move |cancel| {
            YtmAuthStore::import_from_browsers(&sources, cancel).map(|(auth, used)| {
                // Say which browser's Google account is now in use when it was not the
                // one the user picked.
                let notice = sources
                    .first()
                    .filter(|picked| **picked != used)
                    .map(|picked| {
                        let text = format!(
                            "{} had no YouTube session · signed in with {} instead",
                            picked.label(),
                            used.label()
                        );
                        (NoticeKind::Info, text)
                    });
                (auth, notice)
            })
        });
    }

    fn spawn_ytm_auth_task<F>(&mut self, op: YtmAuthOp, work: F)
    where
        F: FnOnce(&AtomicBool) -> Result<(LoadedYtmAuth, Option<(NoticeKind, String)>), YtmError>
            + Send
            + 'static,
    {
        self.ytm.auth_import_gen = self.ytm.auth_import_gen.wrapping_add(1);
        let generation = self.ytm.auth_import_gen;
        if let Some(prev) = self.ytm.auth_import_cancel.take() {
            prev.store(true, Ordering::Release);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.ytm.auth_import_cancel = Some(Arc::clone(&cancel));
        let tx = self.ytm.sender();
        if op == YtmAuthOp::Import {
            self.ytm.auth_importing = true;
            self.emit(EventKind::Ytm(event::ytm::Event::AuthImporting(true)));
        } else if self.ytm.auth_importing {
            // A non-import auth operation supersedes any in-flight import: clear the flag and
            // announce it so the UI does not stay stuck on "importing".
            self.ytm.auth_importing = false;
            self.emit(EventKind::Ytm(event::ytm::Event::AuthImporting(false)));
        }
        tokio::task::spawn_blocking(move || {
            let (result, notice) = match work(&cancel) {
                Ok((auth, notice)) => (Ok(auth), notice),
                Err(error) => (Err(error), None),
            };
            let _ = tx.send(super::state::YtmMsg::Auth(YtmAuthTaskDone {
                generation,
                op,
                result,
                notice,
            }));
        });
    }

    fn apply_loaded_ytm_auth(&mut self, loaded: LoadedYtmAuth) -> YtmAuthUiState {
        self.ytm.auth_epoch = self.ytm.auth_epoch.wrapping_add(1).max(1);
        let epoch = self.ytm.auth_epoch;
        self.ytm.cache.clear();
        self.ytm.preresolve_failed.clear();
        let ui = match (loaded.status, loaded.context) {
            (YtmAuthStatus::SignedIn { account_hint, .. }, Some(mut ctx)) => {
                ctx.auth_epoch = epoch;
                self.ytm.auth_context = Some(ctx);
                YtmAuthUiState {
                    signed_in: true,
                    account_name: account_hint,
                    needs_reauth: None,
                    auth_epoch: epoch,
                }
            }
            (YtmAuthStatus::NeedsReauth { reason, .. }, _) => {
                self.ytm.auth_context = None;
                YtmAuthUiState {
                    signed_in: false,
                    account_name: None,
                    needs_reauth: Some(reason),
                    auth_epoch: epoch,
                }
            }
            _ => {
                self.ytm.auth_context = None;
                YtmAuthUiState {
                    signed_in: false,
                    account_name: None,
                    needs_reauth: None,
                    auth_epoch: epoch,
                }
            }
        };
        self.ytm.auth_ui = ui.clone();
        // Keep the signed-in/guest UI state as the only protocol payload.
        // Do NOT pre-warm QuickJS + 3 MB `base.js` at cold startup for local-only listeners;
        // warming happens when High quality is enabled in settings, and playback installs lazily
        // on the first `solve_cipher` call.
        self.emit(EventKind::Ytm(event::ytm::Event::AuthUpdated {
            ui: ui.clone(),
        }));
        if self.settings.ytm_enabled {
            // Pre-warm pooled TLS sockets and guest visitor_id for every YTM listener (including
            // Guest and Normal/Low); QuickJS + `base.js` warming stays gated to signed-in High.
            azurose_online::ytm::prewarm_tls_connections(ui.signed_in);
        }
        if ui.signed_in {
            // Warm QuickJS + the disk-cached preprocessed player in the background for
            // signed-in High-quality YTM listeners (local-only listeners stay untouched).
            self.warm_ytm_player_if_needed();
        }
        ui
    }

    /// Pre-warms the YTM `base.js` + QuickJS solver in the background whenever YTM is enabled,
    /// signed in, and configured for High quality, so the first track plays at 256 kbps without
    /// waiting for a cold AST install.
    pub(crate) fn warm_ytm_player_if_needed(&mut self) {
        if !self.settings.ytm_enabled
            || self.ytm.auth_context.is_none()
            || self.settings.ytm_quality != azurose_core::YtmQuality::High
            || self.ytm.player_warm_cancel.is_some()
        {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.ytm.player_warm_cancel = Some(Arc::clone(&cancel));
        let resolver = Arc::clone(&self.ytm.resolver);
        tokio::task::spawn_blocking(move || {
            resolver.warm_player(&cancel);
        });
    }

    pub(crate) fn cancel_ytm_player_warm(&mut self) {
        if let Some(cancel) = self.ytm.player_warm_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
    }

    pub(crate) fn sign_out_ytm(&mut self) {
        self.spawn_ytm_auth_task(YtmAuthOp::SignOut, |_| Ok((YtmAuthStore::sign_out(), None)));
    }

    pub(crate) fn dismiss_ytm_reauth_notice(&mut self) {
        self.spawn_ytm_auth_task(YtmAuthOp::DismissReauth, |_| {
            Ok((YtmAuthStore::clear_reauth_notice(), None))
        });
    }

    pub(crate) fn expire_ytm_auth(&mut self, expected_epoch: u64, reason: String) {
        if expected_epoch != self.ytm.auth_epoch || self.ytm.auth_context.is_none() {
            return;
        }
        self.ytm.auth_epoch = self.ytm.auth_epoch.wrapping_add(1).max(1);
        let epoch = self.ytm.auth_epoch;
        self.ytm.auth_context = None;
        self.ytm.cache.clear();
        self.ytm.preresolve_failed.clear();
        let ui = YtmAuthUiState {
            signed_in: false,
            account_name: None,
            needs_reauth: Some(reason.clone()),
            auth_epoch: epoch,
        };
        self.ytm.auth_ui = ui.clone();
        self.emit(EventKind::Ytm(event::ytm::Event::AuthUpdated { ui }));
        tokio::task::spawn_blocking(move || {
            let _ = YtmAuthStore::mark_needs_reauth(&reason);
        });
        self.notice(
            NoticeKind::Warn,
            "YouTube session expired · continuing in Guest mode (re-import cookies)",
        );
    }

    pub(crate) fn handle_ytm_auth_task_done(&mut self, done: Option<YtmAuthTaskDone>) {
        let Some(done) = done else {
            self.ytm.auth_import_cancel = None;
            if self.ytm.auth_importing {
                self.ytm.auth_importing = false;
                self.emit(EventKind::Ytm(event::ytm::Event::AuthImporting(false)));
            }
            return;
        };
        // A stale completion must neither touch the newer task's cancel token nor its
        // importing flag; only the generation that is still current may clear them.
        if done.generation != self.ytm.auth_import_gen {
            return;
        }
        self.ytm.auth_import_cancel = None;
        if self.ytm.auth_importing {
            self.ytm.auth_importing = false;
            self.emit(EventKind::Ytm(event::ytm::Event::AuthImporting(false)));
        }
        if let Some((kind, text)) = done.notice {
            self.notice(kind, text);
        }
        match done.result {
            Ok(loaded) => {
                let ui = self.apply_loaded_ytm_auth(loaded);
                match done.op {
                    YtmAuthOp::Import if ui.signed_in => {
                        self.notice(NoticeKind::Success, "Signed in to YouTube Music");
                    }
                    YtmAuthOp::SignOut => {
                        self.notice(NoticeKind::Info, "Signed out of YouTube Music");
                    }
                    _ => {}
                }
            }
            Err(YtmError::Cancelled) => {}
            Err(err) => {
                if done.op == YtmAuthOp::Import {
                    self.notice(NoticeKind::Error, format!("YouTube sign-in failed · {err}"));
                }
            }
        }
    }

    pub(crate) fn ytm_lyrics_auth(&self) -> YtmLyricsAuth {
        self.ytm.auth_context.clone()
    }

    pub(crate) fn shutdown_ytm(&mut self) {
        self.cancel_ytm_resolve();
        self.cancel_ytm_preresolve();
        self.cancel_ytm_player_warm();
        self.cancel_ytm_radio();
        if let Some(cancel) = self.ytm.auth_import_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        self.ytm.tool_probe_in_flight = false;
    }

    pub(crate) fn clear_ytm_runtime_state(&mut self) {
        self.cancel_ytm_resolve();
        self.cancel_ytm_preresolve();
        self.cancel_ytm_player_warm();
        self.cancel_ytm_radio();
        self.ytm.cache.clear();
        self.reset_ytm_track_flags();
    }
}
