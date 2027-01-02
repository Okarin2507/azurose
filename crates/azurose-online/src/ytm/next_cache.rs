//! Singleflight coalescing and short-TTL cache for `POST /youtubei/v1/next` responses.
//!
//! When a YouTube Music track starts playing, Lyrics lookup, Music Video counterpart probing,
//! and Autoplay Radio all request `/next` for the exact same `(video_id, playlist_id)` at the
//! same instant. Coalescing concurrent callers onto one `isAudioOnly: false` request cuts 3×
//! redundant 150–400 KB payloads down to 1 while freeing bandwidth for audio chunk 0.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::models::{YtmAuthContext, YtmError};

const NEXT_CACHE_TTL: Duration = Duration::from_secs(60);
const NEXT_CACHE_MAX_ENTRIES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct NextKey {
    video_id: String,
    playlist_id: String,
    auth_hash: u64,
}

type WaiterSlot = Arc<(Mutex<Option<Result<Arc<Value>, YtmError>>>, Condvar)>;

struct CachedNext {
    value: Arc<Value>,
    inserted_at: Instant,
}

#[derive(Default)]
struct NextCacheInner {
    entries: HashMap<NextKey, CachedNext>,
    in_flight: HashMap<NextKey, WaiterSlot>,
}

pub(crate) struct NextCache {
    inner: Mutex<NextCacheInner>,
}

impl NextCache {
    pub(crate) fn shared() -> &'static Self {
        static CACHE: OnceLock<NextCache> = OnceLock::new();
        CACHE.get_or_init(Self::new)
    }

    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(NextCacheInner::default()),
        }
    }

    /// Returns a cached `/next` response or coalesces concurrent requests for the same
    /// `(video_id, playlist_id, auth)` into a single network call.
    pub(crate) fn get_or_fetch<F>(
        &self,
        video_id: &str,
        playlist_id: &str,
        auth: Option<&YtmAuthContext>,
        fetch: F,
    ) -> Result<Arc<Value>, YtmError>
    where
        F: FnOnce() -> Result<Value, YtmError>,
    {
        let key = NextKey {
            video_id: video_id.to_owned(),
            playlist_id: playlist_id.to_owned(),
            auth_hash: auth_context_hash(auth),
        };
        let now = Instant::now();

        let waiter_to_join: Option<WaiterSlot>;
        let leader_slot: Option<WaiterSlot>;
        {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner
                .entries
                .retain(|_, v| now.saturating_duration_since(v.inserted_at) < NEXT_CACHE_TTL);

            if let Some(hit) = inner.entries.get(&key) {
                return Ok(Arc::clone(&hit.value));
            }
            if let Some(slot) = inner.in_flight.get(&key) {
                waiter_to_join = Some(Arc::clone(slot));
                leader_slot = None;
            } else {
                let slot = Arc::new((Mutex::new(None), Condvar::new()));
                inner.in_flight.insert(key.clone(), Arc::clone(&slot));
                waiter_to_join = None;
                leader_slot = Some(slot);
            }
        }

        if let Some(slot) = waiter_to_join {
            let (lock, cvar) = &*slot;
            let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
            while guard.is_none() {
                guard = cvar.wait(guard).unwrap_or_else(|p| p.into_inner());
            }
            return guard
                .clone()
                .unwrap_or_else(|| Err(YtmError::Transient("coalesced /next cancelled".into())));
        }

        let slot = leader_slot.expect("leader slot present when not joining waiter");
        let mut guard = LeaderGuard {
            cache: self,
            key,
            slot: Some(slot),
        };
        let result = fetch().map(Arc::new);
        guard.complete(result.clone());
        result
    }
}

/// Ensures waiters are always woken and the `in_flight` slot is removed even if `fetch` panics.
struct LeaderGuard<'a> {
    cache: &'a NextCache,
    key: NextKey,
    slot: Option<WaiterSlot>,
}

impl<'a> LeaderGuard<'a> {
    fn complete(&mut self, outcome: Result<Arc<Value>, YtmError>) {
        let Some(slot) = self.slot.take() else {
            return;
        };
        {
            let mut inner = self
                .cache
                .inner
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            inner.in_flight.remove(&self.key);
            if let Ok(ref value) = outcome {
                if inner.entries.len() >= NEXT_CACHE_MAX_ENTRIES
                    && let Some(oldest_key) = inner
                        .entries
                        .iter()
                        .min_by_key(|(_, v)| v.inserted_at)
                        .map(|(k, _)| k.clone())
                {
                    inner.entries.remove(&oldest_key);
                }
                inner.entries.insert(
                    self.key.clone(),
                    CachedNext {
                        value: Arc::clone(value),
                        inserted_at: Instant::now(),
                    },
                );
            }
        }
        let (lock, cvar) = &*slot;
        let mut state = lock.lock().unwrap_or_else(|p| p.into_inner());
        *state = Some(outcome);
        cvar.notify_all();
    }
}

impl Drop for LeaderGuard<'_> {
    fn drop(&mut self) {
        if self.slot.is_some() {
            self.complete(Err(YtmError::Transient(
                "coalesced /next fetch aborted".into(),
            )));
        }
    }
}

fn auth_context_hash(auth: Option<&YtmAuthContext>) -> u64 {
    let Some(a) = auth else {
        return 0;
    };
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        *h ^= 0xff;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    if let Some(s) = a.sapisid.as_deref() {
        mix(&mut hash, s.as_bytes());
    }
    if let Some(c) = a.cookie_header.as_deref() {
        mix(&mut hash, c.as_bytes());
    }
    if let Some(u) = a.auth_user.as_deref() {
        mix(&mut hash, u.as_bytes());
    }
    hash.max(1)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;

    use serde_json::json;

    use super::*;

    #[test]
    fn coalesces_concurrent_next_calls_into_one_fetch() {
        let cache = Arc::new(NextCache::new());
        let fetches = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(3));

        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..3 {
                let cache = Arc::clone(&cache);
                let fetches = Arc::clone(&fetches);
                let barrier = Arc::clone(&barrier);
                handles.push(scope.spawn(move || {
                    barrier.wait();
                    cache.get_or_fetch("dQw4w9WgXcQ", "RDAMVMdQw4w9WgXcQ", None, || {
                        fetches.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(25));
                        Ok(json!({ "ok": true }))
                    })
                }));
            }
            for h in handles {
                let val = h.join().expect("thread ok").expect("fetch ok");
                assert_eq!(val["ok"], Value::Bool(true));
            }
        });
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn caches_success_within_ttl_and_isolates_auth_contexts() {
        let cache = NextCache::new();
        let calls = AtomicUsize::new(0);
        let auth = YtmAuthContext {
            sapisid: Some("secret-sap".into()),
            ..YtmAuthContext::default()
        };

        let _ = cache
            .get_or_fetch("vid1", "RDAMVMvid1", None, || {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(json!({ "guest": true }))
            })
            .unwrap();
        let hit = cache
            .get_or_fetch("vid1", "RDAMVMvid1", None, || {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(json!({ "guest": false }))
            })
            .unwrap();
        assert_eq!(hit["guest"], Value::Bool(true));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let authed = cache
            .get_or_fetch("vid1", "RDAMVMvid1", Some(&auth), || {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(json!({ "authed": true }))
            })
            .unwrap();
        assert_eq!(authed["authed"], Value::Bool(true));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn does_not_cache_errors() {
        let cache = NextCache::new();
        let calls = AtomicUsize::new(0);
        let first = cache.get_or_fetch("vid2", "RDAMVMvid2", None, || {
            calls.fetch_add(1, Ordering::SeqCst);
            Err(YtmError::Transient("boom".into()))
        });
        assert!(first.is_err());

        let second = cache
            .get_or_fetch("vid2", "RDAMVMvid2", None, || {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(json!({ "recovered": true }))
            })
            .unwrap();
        assert_eq!(second["recovered"], Value::Bool(true));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}
