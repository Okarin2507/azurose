//! glibc allocator tuning applied once at startup.
//!
//! glibc gives each thread that allocates its own arena (up to 8 per core), and freed memory
//! in those arenas is rarely returned to the OS. Azurose runs ~20 threads (tokio, mpv,
//! PipeWire, notify, ...) that mostly allocate small, short-lived buffers, so a couple of
//! shared arenas cost nothing measurable in speed and keep resident memory lower.

/// Number of malloc arenas Azurose asks glibc for.
pub const MALLOC_ARENAS: i32 = 2;

/// Keeps glibc's mmap/trim thresholds fixed at 128 KiB so large transient buffers
/// (images, demuxer chunks, library JSON) return straight to the OS instead of
/// ratcheting the dynamic threshold up to 32 MiB.
pub const MALLOC_THRESHOLD_BYTES: i32 = 128 * 1024;

/// Caps glibc's malloc arenas at [`MALLOC_ARENAS`] and pins `M_MMAP_THRESHOLD` /
/// `M_TRIM_THRESHOLD` at [`MALLOC_THRESHOLD_BYTES`], unless the user already set
/// the corresponding environment variable or `GLIBC_TUNABLES` entry. Returns `true`
/// when the arena cap was applied.
///
/// Call it at the very start of `main`, before any other thread exists. It does nothing on
/// non-glibc targets (musl has a single allocator lock and no `M_ARENA_MAX`).
pub fn limit_malloc_arenas() -> bool {
    let tunables = std::env::var("GLIBC_TUNABLES").unwrap_or_default();
    let arena_overridden =
        tunables.contains("malloc.arena_max") || std::env::var_os("MALLOC_ARENA_MAX").is_some();
    let mmap_overridden = tunables.contains("malloc.mmap_threshold")
        || std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_some();
    let trim_overridden = tunables.contains("malloc.trim_threshold")
        || std::env::var_os("MALLOC_TRIM_THRESHOLD_").is_some();
    apply_malloc_tuning(
        (!arena_overridden).then_some(MALLOC_ARENAS),
        (!mmap_overridden).then_some(MALLOC_THRESHOLD_BYTES),
        (!trim_overridden).then_some(MALLOC_THRESHOLD_BYTES),
    )
}

/// Asks glibc to return free top-of-heap memory to the OS. No-op on non-glibc targets.
pub fn trim_malloc() -> bool {
    trim_malloc_impl()
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn apply_malloc_tuning(
    arenas: Option<i32>,
    mmap_threshold: Option<i32>,
    trim_threshold: Option<i32>,
) -> bool {
    use std::ffi::c_int;

    // From <malloc.h>.
    const M_TRIM_THRESHOLD: c_int = -1;
    const M_MMAP_THRESHOLD: c_int = -3;
    const M_ARENA_MAX: c_int = -8;

    unsafe extern "C" {
        fn mallopt(param: c_int, value: c_int) -> c_int;
    }

    // SAFETY: `mallopt` only adjusts allocator parameters; it is safe to call at any time,
    // and glibc returns 1 on success, 0 on error.
    let mut applied = false;
    if let Some(a) = arenas {
        applied = unsafe { mallopt(M_ARENA_MAX, a) == 1 };
    }
    if let Some(t) = mmap_threshold {
        let _ = unsafe { mallopt(M_MMAP_THRESHOLD, t) };
    }
    if let Some(t) = trim_threshold {
        let _ = unsafe { mallopt(M_TRIM_THRESHOLD, t) };
    }
    applied
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn apply_malloc_tuning(
    _arenas: Option<i32>,
    _mmap_threshold: Option<i32>,
    _trim_threshold: Option<i32>,
) -> bool {
    false
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn trim_malloc_impl() -> bool {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> std::ffi::c_int;
    }
    // SAFETY: `malloc_trim(0)` is thread-safe in glibc and releases unused heap pages.
    unsafe { malloc_trim(0) == 1 }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn trim_malloc_impl() -> bool {
    false
}
