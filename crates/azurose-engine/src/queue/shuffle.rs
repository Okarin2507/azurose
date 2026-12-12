//! Shuffle RNG and slice shuffling.

use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn from_os_entropy() -> Self {
        let mut buf = [0_u8; 8];
        let mut seed = if let Ok(mut f) = File::open("/dev/urandom")
            && f.read_exact(&mut buf).is_ok()
        {
            u64::from_le_bytes(buf)
        } else {
            0
        };
        if seed == 0 {
            let mut hasher = RandomState::new().build_hasher();
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            hasher.write_u64(nanos);
            hasher.write_usize(buf.as_ptr() as usize);
            seed = hasher.finish();
        }
        if seed == 0 {
            seed = 0x9e37_79b9_7f4a_7c15;
        }
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        if bound <= 1 {
            return 0;
        }
        let bound_u64 = bound as u64;
        let limit = u64::MAX - (u64::MAX % bound_u64);
        loop {
            let v = self.next_u64();
            if v < limit {
                return (v % bound_u64) as usize;
            }
        }
    }
}

static SHUFFLE_RNG: LazyLock<Mutex<SplitMix64>> =
    LazyLock::new(|| Mutex::new(SplitMix64::from_os_entropy()));

fn next_rand_usize(bound: usize) -> usize {
    match SHUFFLE_RNG.lock() {
        Ok(mut rng) => rng.next_usize(bound),
        Err(poisoned) => poisoned.into_inner().next_usize(bound),
    }
}

pub(super) fn shuffle_slice<T>(slice: &mut [T]) {
    let n = slice.len();
    for i in (1..n).rev() {
        let j = next_rand_usize(i + 1);
        slice.swap(i, j);
    }
}
