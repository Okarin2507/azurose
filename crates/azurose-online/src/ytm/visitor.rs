//! Shared `X-Goog-Visitor-Id` cache for YouTube Music Innertube discovery and `/player` calls.
//!
//! Partitioned into separate `guest` and `authed(auth_epoch)` slots with a 30-minute TTL so:
//! - Guest Home/Search responses warm anonymous `VISIONOS` `/player` requests with zero extra
//!   `POST /visitor_id` round-trips.
//! - Signed-in Home/Search responses warm signed-in `WEB_REMIX` `/player` requests for the same
//!   `auth_epoch`, and never leak an account-bound visitor ID onto anonymous requests or a
//!   subsequent account session.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::models::YtmAuthContext;

pub(crate) const VISITOR_TTL: Duration = Duration::from_secs(30 * 60);

struct VisitorStore {
    guest: Option<(String, Instant)>,
    authed: Option<(String, Instant, u64)>,
}

impl VisitorStore {
    const fn new() -> Self {
        Self {
            guest: None,
            authed: None,
        }
    }

    fn get_guest_at(&self, now: Instant) -> Option<String> {
        self.guest
            .as_ref()
            .filter(|(_, at)| now.saturating_duration_since(*at) < VISITOR_TTL)
            .map(|(id, _)| id.clone())
    }

    fn set_guest_at(&mut self, id: String, now: Instant) {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return;
        }
        self.guest = Some((trimmed.to_owned(), now));
    }

    fn get_authed_at(&self, auth_epoch: u64, now: Instant) -> Option<String> {
        self.authed
            .as_ref()
            .filter(|(_, at, epoch)| {
                *epoch == auth_epoch && now.saturating_duration_since(*at) < VISITOR_TTL
            })
            .map(|(id, _, _)| id.clone())
    }

    fn set_authed_at(&mut self, id: String, auth_epoch: u64, now: Instant) {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return;
        }
        self.authed = Some((trimmed.to_owned(), now, auth_epoch));
    }

    fn get_for_auth_at(&self, auth: Option<&YtmAuthContext>, now: Instant) -> Option<String> {
        match auth {
            Some(ctx) => self.get_authed_at(ctx.auth_epoch, now),
            None => self.get_guest_at(now),
        }
    }

    fn set_for_auth_at(&mut self, id: String, auth: Option<&YtmAuthContext>, now: Instant) {
        match auth {
            Some(ctx) => self.set_authed_at(id, ctx.auth_epoch, now),
            None => self.set_guest_at(id, now),
        }
    }
}

static SHARED_VISITOR: Mutex<VisitorStore> = Mutex::new(VisitorStore::new());

pub(crate) fn get_guest() -> Option<String> {
    let guard = SHARED_VISITOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get_guest_at(Instant::now())
}

pub(crate) fn set_guest(id: String) {
    let mut guard = SHARED_VISITOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.set_guest_at(id, Instant::now());
}

pub(crate) fn get_for_auth(auth: Option<&YtmAuthContext>) -> Option<String> {
    let guard = SHARED_VISITOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get_for_auth_at(auth, Instant::now())
}

pub(crate) fn set_for_auth(id: String, auth: Option<&YtmAuthContext>) {
    let mut guard = SHARED_VISITOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.set_for_auth_at(id, auth, Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth(epoch: u64) -> YtmAuthContext {
        YtmAuthContext {
            cookies_file: None,
            cookie_header: Some("SAPISID=abc".to_owned()),
            sapisid: Some("abc".to_owned()),
            auth_user: Some("0".to_owned()),
            account_hint: None,
            auth_epoch: epoch,
        }
    }

    #[test]
    fn guest_and_authed_slots_are_isolated_and_epoch_scoped() {
        let mut store = VisitorStore::new();
        let t0 = Instant::now();

        store.set_for_auth_at("guest-vid".to_owned(), None, t0);
        assert_eq!(store.get_guest_at(t0).as_deref(), Some("guest-vid"));
        assert_eq!(store.get_for_auth_at(Some(&auth(1)), t0), None);

        store.set_for_auth_at("authed-vid-1".to_owned(), Some(&auth(1)), t0);
        assert_eq!(
            store.get_for_auth_at(Some(&auth(1)), t0).as_deref(),
            Some("authed-vid-1")
        );
        // Guest slot stays untouched (never poisoned by account-bound visitor ID).
        assert_eq!(store.get_guest_at(t0).as_deref(), Some("guest-vid"));
        // Next auth epoch invalidates prior signed-in visitor ID.
        assert_eq!(store.get_for_auth_at(Some(&auth(2)), t0), None);

        store.set_for_auth_at("authed-vid-2".to_owned(), Some(&auth(2)), t0);
        assert_eq!(
            store.get_for_auth_at(Some(&auth(2)), t0).as_deref(),
            Some("authed-vid-2")
        );
    }

    #[test]
    fn expired_and_blank_visitor_ids_are_ignored() {
        let mut store = VisitorStore::new();
        let t0 = Instant::now();

        store.set_guest_at("   ".to_owned(), t0);
        assert_eq!(store.get_guest_at(t0), None);

        store.set_guest_at("  fresh-vid  ".to_owned(), t0);
        assert_eq!(store.get_guest_at(t0).as_deref(), Some("fresh-vid"));
        assert_eq!(
            store.get_guest_at(t0 + VISITOR_TTL),
            None,
            "visitor ID must expire at VISITOR_TTL"
        );
    }
}
