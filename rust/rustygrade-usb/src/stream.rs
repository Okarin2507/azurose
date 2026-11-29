//! Dedicated real-time USB isochronous streaming thread.
//!
//! Keeps a pool of `OUT` isochronous URBs (plus optional asynchronous `IN` feedback URBs) in
//! flight over Linux `usbdevfs`, pulling bit-exact wire-formatted PCM from [`PcmRingBuffer`] and
//! advancing `played_frames` as each completed URB returns from the USB host controller.
//!
//! The URB queue is the only buffer between this (unprivileged, `SCHED_OTHER`) thread and the
//! DAC: if the thread is not scheduled for longer than the queued bus time, the host controller
//! runs dry and the DAC hears a gap. The queue is therefore sized in bus time
//! ([`TARGET_QUEUE_US`]) rather than URB count, so screen-off CPU throttling has ~100 ms of slack.

use std::os::unix::io::RawFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::descriptors::{FeedbackEndpoint, IsoEndpoint};
use crate::ring::PcmRingBuffer;
use crate::timing::{IsoPacer, UsbSpeed, packets_per_sec};
use crate::usbfs::{self, IsoUrb};

/// Configuration for one active isochronous streaming thread.
#[derive(Debug, Clone)]
pub struct IsoStreamParams {
    pub fd: RawFd,
    pub sample_rate: u32,
    pub frame_bytes: usize,
    pub speed: UsbSpeed,
    pub out_ep: IsoEndpoint,
    pub fb_ep: Option<FeedbackEndpoint>,
}

/// `priority` values of [`StreamHealthCounters`].
pub const PRIORITY_UNKNOWN: u8 = 0;
pub const PRIORITY_ELEVATED: u8 = 1;
pub const PRIORITY_DENIED: u8 = 2;

/// Lock-free diagnostics that tell the two kinds of audible dropout apart:
///
/// * **bus gap** — the iso thread was not scheduled in time and every queued URB completed before
///   it refilled them, so the USB bus carried no audio for a moment (CPU throttling, OEM power
///   management, priority starvation).
/// * **ring underrun** — the thread was on time but the ring held less PCM than the next URB
///   needed (the decoder / ExoPlayer side fell behind).
pub struct StreamHealthCounters {
    /// Bus time held by the full OUT URB queue (µs); 0 until the thread first starts.
    pub queue_depth_us: AtomicU64,
    /// Wakeups that found every queued OUT URB already completed.
    pub bus_gaps: AtomicU64,
    /// Distinct episodes of the ring running short while real audio was playing.
    pub ring_underruns: AtomicU64,
    /// Smallest bus time still queued at a wakeup (µs); `u64::MAX` until measured.
    pub min_headroom_us: AtomicU64,
    /// Longest wall-clock interval between two consecutive reaping wakeups (µs).
    pub max_wake_interval_us: AtomicU64,
    /// URB submissions the kernel rejected without a disconnect (each one drops that URB's audio).
    pub submit_failures: AtomicU64,
    /// Whether the iso thread obtained its audio nice value (`PRIORITY_*`).
    pub priority: AtomicU8,
}

impl StreamHealthCounters {
    fn new() -> Self {
        Self {
            queue_depth_us: AtomicU64::new(0),
            bus_gaps: AtomicU64::new(0),
            ring_underruns: AtomicU64::new(0),
            min_headroom_us: AtomicU64::new(u64::MAX),
            max_wake_interval_us: AtomicU64::new(0),
            submit_failures: AtomicU64::new(0),
            priority: AtomicU8::new(PRIORITY_UNKNOWN),
        }
    }

    fn record(&self, obs: QueueObservation) {
        if obs.bus_gap {
            self.bus_gaps.fetch_add(1, Ordering::Relaxed);
        }
        self.min_headroom_us.fetch_min(obs.headroom_us, Ordering::Relaxed);
        if let Some(interval) = obs.wake_interval_us {
            self.max_wake_interval_us.fetch_max(interval, Ordering::Relaxed);
        }
    }
}

static NEXT_STREAM_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_THREAD_GEN: AtomicUsize = AtomicUsize::new(0);

/// Shared lock-free telemetry & control flags between the ExoPlayer thread and USB thread.
pub struct StreamShared {
    /// Process-unique id of this stream, so observers can tell a fresh stream (counters back at
    /// zero) from the same stream after a pause or seek.
    pub id: u64,
    pub ring: PcmRingBuffer,
    pub stop: AtomicBool,
    /// Pause request: the thread stops refilling, lets the queued URBs play out (no audio is
    /// dropped, `played_frames` stays exact) and then idles until resumed or stopped.
    pub paused: AtomicBool,
    /// True while the thread is paused with no URB in flight.
    pub idle: AtomicBool,
    pub eos: AtomicBool,
    pub drained: AtomicBool,
    pub disconnected: AtomicBool,
    pub played_frames: AtomicU64,
    pub submitted_real_frames: AtomicU64,
    pub health: StreamHealthCounters,
}

impl StreamShared {
    pub fn new(ring_bytes: usize) -> Self {
        Self {
            id: NEXT_STREAM_ID.fetch_add(1, Ordering::Relaxed),
            ring: PcmRingBuffer::with_capacity(ring_bytes),
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            idle: AtomicBool::new(false),
            eos: AtomicBool::new(false),
            drained: AtomicBool::new(false),
            disconnected: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
            submitted_real_frames: AtomicU64::new(0),
            health: StreamHealthCounters::new(),
        }
    }

    /// True only while paused with nothing queued on the bus. A resumed stream is never parked, even
    /// before its thread has woken up to clear `idle`.
    pub fn is_parked(&self) -> bool {
        self.paused.load(Ordering::Acquire) && self.idle.load(Ordering::Acquire)
    }

    /// Marks the stream drained unless a gapless `configure` cleared `eos` meanwhile. `configure`
    /// stores `eos = false` before `drained = false` (both `SeqCst`), so re-checking `eos` after the
    /// store either sees the new track and undoes it, or the reset lands after this store.
    fn publish_drained(&self) {
        self.drained.store(true, Ordering::SeqCst);
        if !self.eos.load(Ordering::SeqCst) {
            self.drained.store(false, Ordering::SeqCst);
        }
    }
}

/// Handle to a running isochronous USB streaming thread.
pub struct IsoStreamThread {
    shared: Arc<StreamShared>,
    handle: Option<JoinHandle<()>>,
}

/// Bus time the OUT URB queue should hold (~96 ms: 24 URBs of 4 ms). Pausing plays this much of
/// the already-queued audio out before going silent; flushing (seek) discards it immediately.
pub const TARGET_QUEUE_US: u64 = 96_000;
const MIN_OUT_URBS: usize = 8;
const MAX_OUT_URBS: usize = 48;
const FB_URB_COUNT: usize = 2;
const FB_TAG_OFFSET: usize = 1000;
/// URB tags carry the owning thread's generation above this shift, so a URB a previous thread had
/// to leak (still in flight at teardown) can never be mistaken for one of ours when it completes.
const TAG_GEN_SHIFT: u32 = 16;
const TAG_INDEX_MASK: usize = (1 << TAG_GEN_SHIFT) - 1;
/// After a rejected submission, how long the queue stays capped at the depth that worked.
const DEPTH_RETRY: Duration = Duration::from_millis(1000);
/// How long a fully drained, paused thread sleeps between disconnect checks (unparked on resume).
const IDLE_PARK: Duration = Duration::from_millis(1000);

/// Number of OUT URBs needed to keep [`TARGET_QUEUE_US`] of bus time queued.
fn out_urb_count(urb_us: u64) -> usize {
    let wanted = TARGET_QUEUE_US.div_ceil(urb_us.max(1));
    usize::try_from(wanted).unwrap_or(MAX_OUT_URBS).clamp(MIN_OUT_URBS, MAX_OUT_URBS)
}

impl IsoStreamThread {
    /// Spawns the thread. It honours `shared.paused`: a thread started while paused idles until
    /// [`Self::resume`].
    pub fn start(params: IsoStreamParams, shared: Arc<StreamShared>) -> Self {
        shared.stop.store(false, Ordering::Release);
        shared.drained.store(false, Ordering::Release);
        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("rustygrade-usb-iso".into())
            .spawn(move || run_iso_loop(params, thread_shared))
            .expect("spawn USB iso thread");
        Self {
            shared,
            handle: Some(handle),
        }
    }

    /// Non-blocking pause: queued audio keeps playing until the URB queue drains.
    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::Release);
    }

    /// Resumes feeding the bus (also cancels a pause whose drain is still in progress).
    pub fn resume(&self) {
        self.shared.paused.store(false, Ordering::Release);
        if let Some(h) = self.handle.as_ref() {
            h.thread().unpark();
        }
    }

    /// Hard stop: discards every in-flight URB and joins the thread.
    pub fn stop(mut self) {
        self.stop_and_join();
    }

    fn stop_and_join(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            h.thread().unpark();
            let _ = h.join();
        }
    }
}

impl Drop for IsoStreamThread {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

/// Generation for a new iso thread: non-zero and small enough to fit any `usize` tag.
fn next_thread_gen() -> usize {
    (NEXT_THREAD_GEN.fetch_add(1, Ordering::Relaxed) & 0x7FFF) + 1
}

fn make_tag(generation: usize, index: usize) -> usize {
    (generation << TAG_GEN_SHIFT) | index
}

/// Index of a reaped URB's tag if it belongs to `generation`, `None` for a stale (leaked) URB.
fn tag_index(tag: usize, generation: usize) -> Option<usize> {
    (tag >> TAG_GEN_SHIFT == generation).then_some(tag & TAG_INDEX_MASK)
}

fn elevate_audio_thread_priority() -> bool {
    // Request Android's `THREAD_PRIORITY_AUDIO` nice value (-16) on a best-effort basis. On Linux
    // `PRIO_PROCESS` with `who == 0` targets the calling thread. Returns 0 on success, -1 on error.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, -16) == 0 }
}

/// What one reaping wakeup revealed about the OUT queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QueueObservation {
    /// Every URB queued at wakeup had already completed: the bus ran (or was about to run) dry.
    pub bus_gap: bool,
    /// Bus time still queued at wakeup (µs).
    pub headroom_us: u64,
    /// Wall-clock time since the previous reaping wakeup (µs), when both were judged.
    pub wake_interval_us: Option<u64>,
}

/// Judges each reaping wakeup of the iso thread.
///
/// `out_in_flight` is only cleared when a URB is reaped, so a stalled thread still sees every URB
/// "in flight" even though the kernel finished them all. The reliable signal is per wakeup: if the
/// batch reaps as many OUT URBs as were in flight when the thread woke, nothing was left queued.
///
/// The first batch after any non-judged stretch (start, pause, EOS, before real audio) is skipped:
/// it only re-arms the watch, since the queue is legitimately short or empty there.
#[derive(Debug)]
pub(crate) struct QueueWatch {
    urb_us: u64,
    armed: bool,
    last_wake_us: Option<u64>,
}

impl QueueWatch {
    pub fn new(urb_us: u64) -> Self {
        Self {
            urb_us,
            armed: false,
            last_wake_us: None,
        }
    }

    /// Forgets the previous wakeup (the queue is being re-primed or deliberately drained).
    pub fn disarm(&mut self) {
        self.armed = false;
        self.last_wake_us = None;
    }

    /// `in_flight_at_wake`: OUT URBs marked in flight right after `poll` returned (before reaping).
    /// `reaped`: OUT URBs reaped in this batch. `judged`: real audio is streaming (not EOS, not
    /// paused, at least one real frame submitted).
    pub fn observe(
        &mut self,
        now_us: u64,
        in_flight_at_wake: usize,
        reaped: usize,
        judged: bool,
    ) -> Option<QueueObservation> {
        if !judged || in_flight_at_wake == 0 || reaped == 0 {
            if !judged {
                self.disarm();
            }
            return None;
        }
        let previous = self.last_wake_us.replace(now_us);
        if !self.armed {
            self.armed = true;
            return None;
        }
        let remaining = in_flight_at_wake.saturating_sub(reaped) as u64;
        Some(QueueObservation {
            bus_gap: remaining == 0,
            headroom_us: remaining * self.urb_us,
            wake_interval_us: previous.map(|p| now_us.saturating_sub(p)),
        })
    }
}

/// Whether an idle URB may be added to the queue: only when the ring can fill it completely, so a
/// (re)start never queues zero-padded URBs ahead of the next audio (a hole of up to the whole
/// queue depth). At end of stream the tail is flushed out regardless.
fn may_grow_queue(ring_bytes: usize, urb_need_bytes: usize, eos: bool) -> bool {
    eos || ring_bytes >= urb_need_bytes
}

/// Outcome of one [`submit_idle_out`] pass.
#[derive(Debug, Default, Clone, Copy)]
struct PrimeStats {
    attempted: usize,
    submitted: usize,
    /// A submission was rejected (not a disconnect); the pass stopped there.
    failed: bool,
}

/// Grows the OUT queue with every idle URB the ring can fill. Steady-state refills happen in the
/// reap loop; this primes on start / resume and recovers URBs whose last submission failed.
/// Returns `Err(())` on a disconnect.
#[allow(clippy::too_many_arguments)]
fn submit_idle_out(
    fd: RawFd,
    out_urbs: &mut [Option<IsoUrb>],
    out_in_flight: &mut [bool],
    out_real_frames: &mut [u64],
    pacer: &mut IsoPacer,
    shared: &StreamShared,
    frame_bytes: usize,
    urb_need_bytes: usize,
    depth_cap: usize,
    ring_short: &mut bool,
) -> Result<PrimeStats, ()> {
    let mut stats = PrimeStats::default();
    let mut in_flight = out_in_flight.iter().filter(|&&f| f).count();
    for i in 0..out_urbs.len() {
        if in_flight >= depth_cap {
            break;
        }
        if out_in_flight[i] {
            continue;
        }
        let Some(urb) = out_urbs[i].as_mut() else {
            continue;
        };
        let eos = shared.eos.load(Ordering::Acquire);
        if !may_grow_queue(shared.ring.available_read(), urb_need_bytes, eos) {
            break;
        }
        stats.attempted += 1;
        // Priming never counts as an underrun (as before): only full URBs or the EOS tail get here.
        let real = fill_out_urb(urb, pacer, shared, frame_bytes, false, ring_short);
        match usbfs::submit_urb(fd, urb) {
            Ok(()) => {
                out_in_flight[i] = true;
                out_real_frames[i] = real;
                stats.submitted += 1;
                in_flight += 1;
            }
            Err(e) if is_disconnect_error(&e) => return Err(()),
            // The frames were consumed from the ring but never reached the device. Stop here: if
            // the host controller rejects this depth, retrying every wakeup would drain the ring
            // faster than real time.
            Err(_) => {
                stats.failed = true;
                break;
            }
        }
    }
    Ok(stats)
}

/// Submits every idle feedback URB. Returns `Err(())` on a disconnect.
fn submit_idle_fb(fd: RawFd, fb_urbs: &mut [Option<IsoUrb>], fb_in_flight: &mut [bool]) -> Result<(), ()> {
    for (i, slot) in fb_urbs.iter_mut().enumerate() {
        if fb_in_flight[i] {
            continue;
        }
        let Some(urb) = slot.as_mut() else { continue };
        prepare_fb_urb(urb);
        match usbfs::submit_urb(fd, urb) {
            Ok(()) => fb_in_flight[i] = true,
            Err(e) if is_disconnect_error(&e) => return Err(()),
            Err(_) => {}
        }
    }
    Ok(())
}

/// Ring shortfalls only count as underruns while real (non-EOS) audio has started flowing.
fn counts_underruns(shared: &StreamShared) -> bool {
    !shared.eos.load(Ordering::Acquire) && shared.submitted_real_frames.load(Ordering::Relaxed) > 0
}

fn run_iso_loop(params: IsoStreamParams, shared: Arc<StreamShared>) {
    let priority = if elevate_audio_thread_priority() {
        PRIORITY_ELEVATED
    } else {
        PRIORITY_DENIED
    };
    shared.health.priority.store(priority, Ordering::Relaxed);

    let pps = packets_per_sec(params.speed, params.out_ep.interval);
    // ~4 ms per URB: 32 packets on HS (8000/s) or 4 packets on FS (1000/s).
    let packets_per_urb = ((pps / 250).clamp(2, 32)) as usize;
    let max_pkt = usize::from(params.out_ep.max_packet_size).max(params.frame_bytes);
    let max_urb_bytes = packets_per_urb * max_pkt;
    let urb_us = (packets_per_urb as u64 * 1_000_000) / u64::from(pps.max(1));
    // Ring bytes one URB consumes at the nominal rate, plus ~3% for async feedback running fast.
    let urb_nominal_frames = (u64::from(params.sample_rate) * packets_per_urb as u64).div_ceil(u64::from(pps.max(1)));
    let urb_need_bytes =
        usize::try_from(urb_nominal_frames + urb_nominal_frames / 32 + 1).unwrap_or(usize::MAX) * params.frame_bytes;
    let out_count = out_urb_count(urb_us);
    shared
        .health
        .queue_depth_us
        .store(out_count as u64 * urb_us, Ordering::Relaxed);

    let mut pacer = IsoPacer::new(
        params.sample_rate,
        params.speed,
        params.out_ep.interval,
        params.out_ep.max_packet_size,
        params.frame_bytes,
    );

    let generation = next_thread_gen();
    // URBs live in `Option`s so teardown can deliberately leak (`mem::forget`) any URB the kernel
    // may still reference instead of freeing DMA memory out from under `usbdevfs`.
    let mut out_urbs: Vec<Option<IsoUrb>> = (0..out_count)
        .map(|i| {
            Some(IsoUrb::new(
                params.out_ep.address,
                packets_per_urb,
                max_urb_bytes,
                make_tag(generation, i),
            ))
        })
        .collect();
    let mut out_in_flight = vec![false; out_count];
    let mut out_real_frames = vec![0u64; out_count];

    let mut fb_urbs: Vec<Option<IsoUrb>> = if let Some(fb) = params.fb_ep {
        let fb_pkt_len = usize::from(fb.max_packet_size).clamp(3, 8);
        (0..FB_URB_COUNT)
            .map(|i| Some(IsoUrb::new(fb.address, 1, fb_pkt_len, make_tag(generation, FB_TAG_OFFSET + i))))
            .collect()
    } else {
        Vec::new()
    };
    let mut fb_in_flight = [false; FB_URB_COUNT];

    let mut fatal_disconnect = false;
    let mut trailing_silent_urbs_after_eos = 0usize;
    let mut watch = QueueWatch::new(urb_us);
    let mut ring_short = false;
    let mut failed_prime_passes = 0u32;
    // Queue depth currently allowed; lowered to what worked after a rejected submission.
    let mut depth_cap = out_count;
    let mut depth_retry_at: Option<Instant> = None;
    let epoch = Instant::now();

    while !shared.stop.load(Ordering::Acquire) {
        if !shared.paused.load(Ordering::Acquire) {
            shared.idle.store(false, Ordering::Release);
            if depth_retry_at.is_some_and(|t| Instant::now() >= t) {
                depth_cap = out_count;
                depth_retry_at = None;
            }
            // Prime / re-prime idle URBs: on start, on resume, and to recover URBs whose last
            // submission failed transiently so the pool never silently shrinks.
            let Ok(stats) = submit_idle_out(
                params.fd,
                &mut out_urbs,
                &mut out_in_flight,
                &mut out_real_frames,
                &mut pacer,
                &shared,
                params.frame_bytes,
                urb_need_bytes,
                depth_cap,
                &mut ring_short,
            ) else {
                fatal_disconnect = true;
                break;
            };
            let in_flight_now = out_in_flight.iter().filter(|&&f| f).count();
            if stats.failed {
                shared.health.submit_failures.fetch_add(1, Ordering::Relaxed);
                depth_cap = in_flight_now.max(1);
                depth_retry_at = Some(Instant::now() + DEPTH_RETRY);
            }
            let bus_running = in_flight_now > 0;
            // Feedback only matters while audio flows; with an empty queue (waiting for the ring to
            // fill) it is restarted together with the first OUT URB.
            if bus_running && submit_idle_fb(params.fd, &mut fb_urbs, &mut fb_in_flight).is_err() {
                fatal_disconnect = true;
                break;
            }
            if !bus_running && stats.attempted > 0 && stats.submitted == 0 {
                // Every submission failed. Allow one retry after the poll below, as before, then
                // treat it as a dead device rather than hanging forever.
                failed_prime_passes += 1;
                if failed_prime_passes >= 2 {
                    fatal_disconnect = true;
                    break;
                }
            } else if stats.submitted > 0 || stats.attempted == 0 {
                failed_prime_passes = 0;
            }
            if !bus_running && fb_in_flight.iter().all(|&f| !f) {
                // Nothing queued (ring still filling, or a failed pass to retry). With nothing in
                // flight `poll` only reports a disconnect, so this doubles as a 15 ms wait. (A
                // feedback URB still in flight falls through to the reap path below instead, so its
                // completion is consumed rather than spinning on POLLOUT.)
                match usbfs::poll_urb_ready(params.fd, 15) {
                    Ok(ev) if (ev & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) == 0 => continue,
                    _ => {
                        fatal_disconnect = true;
                        break;
                    }
                }
            }
        } else if out_in_flight.iter().all(|&f| !f) && fb_in_flight.iter().all(|&f| !f) {
            // Paused and fully drained: every queued frame has played. Sleep until resumed.
            watch.disarm();
            ring_short = false;
            trailing_silent_urbs_after_eos = 0;
            // `drained` is deliberately not set here: a gapless `configure` may clear `eos` at any
            // moment. `mark_end_of_stream` handles EOS on a parked stream; after a resume the EOS
            // tail drains through the reap loop.
            shared.idle.store(true, Ordering::Release);
            match usbfs::poll_urb_ready(params.fd, 0) {
                Ok(ev) if (ev & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) == 0 => {}
                _ => {
                    fatal_disconnect = true;
                    break;
                }
            }
            if shared.paused.load(Ordering::Acquire) && !shared.stop.load(Ordering::Acquire) {
                thread::park_timeout(IDLE_PARK);
            }
            continue;
        }

        let revents = match usbfs::poll_urb_ready(params.fd, 15) {
            Ok(ev) => ev,
            Err(_) => {
                // EINTR is retried inside `poll_urb_ready`. Any other poll failure ends this thread,
                // so report the stream as dead: otherwise `start()` sees a live `thread` and
                // `write_pcm` keeps returning 0 forever.
                fatal_disconnect = true;
                break;
            }
        };
        if (revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            fatal_disconnect = true;
            break;
        }

        let in_flight_at_wake = out_in_flight.iter().filter(|&&f| f).count();
        let wake_us = u64::try_from(epoch.elapsed().as_micros()).unwrap_or(u64::MAX);
        let mut reaped_out = 0usize;

        loop {
            let tag = match usbfs::reap_urb_ndelay(params.fd) {
                Ok(Some(t)) => t,
                Ok(None) => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    if is_disconnect_error(&e) {
                        fatal_disconnect = true;
                    }
                    break;
                }
            };
            // A URB leaked by a previous thread of this fd finally completed: not ours, ignore.
            let Some(tag) = tag_index(tag, generation) else {
                continue;
            };
            // Re-read per URB: a pause stops refilling at once, a resume is picked up by the
            // re-prime at the top of the outer loop.
            let feeding = !shared.paused.load(Ordering::Acquire) && !shared.stop.load(Ordering::Acquire);

            if tag >= FB_TAG_OFFSET {
                let idx = tag - FB_TAG_OFFSET;
                let Some(urb) = fb_urbs.get_mut(idx).and_then(Option::as_mut) else {
                    continue;
                };
                fb_in_flight[idx] = false;
                let st = urb.status();
                if st == -libc::ENODEV || st == -libc::ESHUTDOWN {
                    fatal_disconnect = true;
                    break;
                }
                if st == 0 {
                    let pkt = urb.packets()[0];
                    if pkt.status == 0 && pkt.actual_length >= 3 {
                        let len = (pkt.actual_length as usize).min(urb.data().len());
                        pacer.apply_feedback(&urb.data()[..len]);
                    }
                }
                // Feedback keeps flowing only while OUT audio does; an empty queue restarts it.
                if feeding && out_in_flight.iter().any(|&f| f) {
                    prepare_fb_urb(urb);
                    match usbfs::submit_urb(params.fd, urb) {
                        Ok(()) => fb_in_flight[idx] = true,
                        Err(e) if is_disconnect_error(&e) => {
                            fatal_disconnect = true;
                            break;
                        }
                        Err(_) => {}
                    }
                }
            } else if tag < out_count {
                let Some(urb) = out_urbs[tag].as_mut() else {
                    continue;
                };
                reaped_out += 1;
                // URBs that may still carry real audio: this one plus every other one in flight.
                let active_out = out_in_flight.iter().filter(|&&f| f).count().max(1);
                out_in_flight[tag] = false;
                let completed_real = out_real_frames[tag];
                out_real_frames[tag] = 0;
                if completed_real > 0 {
                    shared
                        .played_frames
                        .fetch_add(completed_real, Ordering::Release);
                }

                // Check for device disconnect signaled via URB status (-ENODEV / -ESHUTDOWN).
                let st = urb.status();
                if st == -libc::ENODEV || st == -libc::ESHUTDOWN {
                    fatal_disconnect = true;
                    break;
                }

                if !feeding {
                    continue;
                }

                let eos = shared.eos.load(Ordering::Acquire);
                let count_underrun = counts_underruns(&shared);
                let real = fill_out_urb(
                    urb,
                    &mut pacer,
                    &shared,
                    params.frame_bytes,
                    count_underrun,
                    &mut ring_short,
                );
                if eos && real == 0 && shared.ring.available_read() == 0 {
                    trailing_silent_urbs_after_eos += 1;
                    // Once every URB that could still hold real audio has been reaped, mark drained.
                    if trailing_silent_urbs_after_eos >= active_out {
                        shared.publish_drained();
                    }
                } else {
                    trailing_silent_urbs_after_eos = 0;
                }

                match usbfs::submit_urb(params.fd, urb) {
                    Ok(()) => {
                        out_in_flight[tag] = true;
                        out_real_frames[tag] = real;
                    }
                    Err(e) if is_disconnect_error(&e) => {
                        fatal_disconnect = true;
                        break;
                    }
                    Err(_) => {
                        // Rejected at this depth: shrink to what is in flight and retry later.
                        shared.health.submit_failures.fetch_add(1, Ordering::Relaxed);
                        depth_cap = out_in_flight.iter().filter(|&&f| f).count().max(1);
                        depth_retry_at = Some(Instant::now() + DEPTH_RETRY);
                    }
                }
            }
        }

        if fatal_disconnect {
            break;
        }

        // Only a full-depth queue is judged: while it is still growing after a start / seek, a
        // shallow queue running dry says nothing about the thread being late.
        let judged = !shared.paused.load(Ordering::Acquire)
            && counts_underruns(&shared)
            && in_flight_at_wake >= depth_cap;
        if let Some(obs) = watch.observe(wake_us, in_flight_at_wake, reaped_out, judged) {
            shared.health.record(obs);
        }
    }

    shared.idle.store(false, Ordering::Release);
    if fatal_disconnect {
        shared.disconnected.store(true, Ordering::Release);
    }

    // Teardown: discard every still-in-flight URB and reap it before dropping the URB memory!
    for (i, slot) in out_urbs.iter().enumerate() {
        if let (true, Some(urb)) = (out_in_flight[i], slot.as_ref()) {
            let _ = usbfs::discard_urb(params.fd, urb);
        }
    }
    for (i, slot) in fb_urbs.iter().enumerate() {
        if let (true, Some(urb)) = (fb_in_flight[i], slot.as_ref()) {
            let _ = usbfs::discard_urb(params.fd, urb);
        }
    }

    let deadline = Instant::now() + Duration::from_millis(250);
    while (out_in_flight.iter().any(|&f| f) || fb_in_flight.iter().any(|&f| f)) && Instant::now() < deadline {
        match usbfs::reap_urb_ndelay(params.fd) {
            Ok(Some(raw_tag)) => {
                let Some(tag) = tag_index(raw_tag, generation) else {
                    continue;
                };
                if tag >= FB_TAG_OFFSET {
                    let idx = tag - FB_TAG_OFFSET;
                    if idx < fb_in_flight.len() {
                        fb_in_flight[idx] = false;
                    }
                } else if tag < out_count {
                    out_in_flight[tag] = false;
                }
            }
            Ok(None) => {
                let _ = usbfs::poll_urb_ready(params.fd, 5);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }

    // Any URB still in flight may be referenced by usbdevfs: leak it rather than freeing memory
    // the kernel could still DMA into.
    for (i, slot) in out_urbs.iter_mut().enumerate() {
        if out_in_flight[i]
            && let Some(urb) = slot.take()
        {
            std::mem::forget(urb);
        }
    }
    for (i, slot) in fb_urbs.iter_mut().enumerate() {
        if fb_in_flight[i]
            && let Some(urb) = slot.take()
        {
            std::mem::forget(urb);
        }
    }
}

/// Fills one OUT URB from the ring (zero-padding any shortfall) and returns the real frames it
/// carries. `ring_short` tracks whether the previous fill ran short, so one starvation episode
/// spanning many URBs counts as a single ring underrun.
fn fill_out_urb(
    urb: &mut IsoUrb,
    pacer: &mut IsoPacer,
    shared: &StreamShared,
    frame_bytes: usize,
    count_underrun: bool,
    ring_short: &mut bool,
) -> u64 {
    let mut total_bytes = 0usize;
    let max_len = urb.data().len();
    for pkt in urb.packets_mut() {
        let mut bytes = (pacer.next_packet_frames() as usize) * frame_bytes;
        if total_bytes + bytes > max_len {
            bytes = ((max_len - total_bytes) / frame_bytes) * frame_bytes;
        }
        pkt.length = bytes as u32;
        pkt.actual_length = 0;
        pkt.status = 0;
        total_bytes += bytes;
    }

    let real_bytes = shared
        .ring
        .read_or_silence(&mut urb.data_mut()[..total_bytes], count_underrun);
    urb.set_buffer_length(total_bytes);

    let short = count_underrun && real_bytes < total_bytes;
    if short && !*ring_short {
        shared.health.ring_underruns.fetch_add(1, Ordering::Relaxed);
    }
    *ring_short = short;

    let real_frames = (real_bytes / frame_bytes) as u64;
    if real_frames > 0 {
        shared.submitted_real_frames.fetch_add(real_frames, Ordering::Relaxed);
    }
    real_frames
}

fn prepare_fb_urb(urb: &mut IsoUrb) {
    let len = urb.data().len();
    for pkt in urb.packets_mut() {
        pkt.length = len as u32;
        pkt.actual_length = 0;
        pkt.status = 0;
    }
    urb.set_buffer_length(len);
}

fn is_disconnect_error(err: &std::io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(libc::ENODEV | libc::ESHUTDOWN | libc::ENOENT | libc::EBADF)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const URB_US: u64 = 4_000;

    #[test]
    fn queue_depth_targets_about_100ms_of_bus_time() {
        // 4 ms URBs (HS 32 packets, FS 4 packets) -> 24 URBs = 96 ms.
        assert_eq!(out_urb_count(4_000), 24);
        // Long URBs (low packet rate) never drop below the old fixed pool of 8.
        assert_eq!(out_urb_count(16_000), 8);
        // Degenerate tiny URBs are capped.
        assert_eq!(out_urb_count(1), MAX_OUT_URBS);
        assert_eq!(out_urb_count(0), MAX_OUT_URBS);
    }

    #[test]
    fn the_queue_only_grows_with_full_urbs_of_real_audio() {
        assert!(!may_grow_queue(0, 1_544, false));
        assert!(!may_grow_queue(1_543, 1_544, false));
        assert!(may_grow_queue(1_544, 1_544, false));
        // The EOS tail always goes out, even shorter than a URB.
        assert!(may_grow_queue(10, 1_544, true));
        assert!(may_grow_queue(0, 1_544, true));
    }

    #[test]
    fn tags_from_another_thread_generation_are_ignored() {
        let generation = next_thread_gen();
        assert_eq!(tag_index(make_tag(generation, 23), generation), Some(23));
        assert_eq!(tag_index(make_tag(generation, FB_TAG_OFFSET + 1), generation), Some(FB_TAG_OFFSET + 1));
        assert_eq!(tag_index(make_tag(generation + 1, 23), generation), None);
        // Legacy-style untagged values never match a non-zero generation.
        assert_eq!(tag_index(5, generation), None);
    }

    #[test]
    fn drained_is_withdrawn_when_a_gapless_configure_cleared_eos() {
        let shared = StreamShared::new(4096);
        shared.eos.store(true, Ordering::SeqCst);
        shared.publish_drained();
        assert!(shared.drained.load(Ordering::SeqCst));

        shared.drained.store(false, Ordering::SeqCst);
        shared.eos.store(false, Ordering::SeqCst); // next track configured meanwhile
        shared.publish_drained();
        assert!(!shared.drained.load(Ordering::SeqCst));
    }

    #[test]
    fn every_stream_gets_a_distinct_id() {
        assert_ne!(StreamShared::new(4096).id, StreamShared::new(4096).id);
    }

    #[test]
    fn only_a_paused_idle_stream_is_parked() {
        let shared = StreamShared::new(4096);
        assert!(!shared.is_parked());
        shared.paused.store(true, Ordering::Release);
        assert!(!shared.is_parked(), "still draining");
        shared.idle.store(true, Ordering::Release);
        assert!(shared.is_parked());
        // Resumed but the thread has not woken yet to clear `idle`: no longer parked.
        shared.paused.store(false, Ordering::Release);
        assert!(!shared.is_parked());
    }

    #[test]
    fn first_judged_batch_only_arms_the_watch() {
        let mut w = QueueWatch::new(URB_US);
        assert_eq!(w.observe(0, 24, 24, true), None);
        let obs = w.observe(4_000, 24, 1, true).unwrap();
        assert!(!obs.bus_gap);
        assert_eq!(obs.headroom_us, 23 * URB_US);
        assert_eq!(obs.wake_interval_us, Some(4_000));
    }

    #[test]
    fn reaping_every_queued_urb_is_a_bus_gap() {
        let mut w = QueueWatch::new(URB_US);
        w.observe(0, 24, 1, true);
        // Thread stalled ~120 ms: all 24 URBs completed before it woke.
        let obs = w.observe(120_000, 24, 24, true).unwrap();
        assert!(obs.bus_gap);
        assert_eq!(obs.headroom_us, 0);
        assert_eq!(obs.wake_interval_us, Some(120_000));
    }

    #[test]
    fn a_late_wakeup_with_urbs_left_is_not_a_gap() {
        let mut w = QueueWatch::new(URB_US);
        w.observe(0, 24, 1, true);
        // 60 ms late, but 9 URBs (36 ms) were still queued: the deeper queue absorbed it.
        let obs = w.observe(60_000, 24, 15, true).unwrap();
        assert!(!obs.bus_gap);
        assert_eq!(obs.headroom_us, 9 * URB_US);
    }

    #[test]
    fn unjudged_batches_disarm_and_skip() {
        let mut w = QueueWatch::new(URB_US);
        w.observe(0, 24, 1, true);
        w.observe(4_000, 24, 1, true).unwrap();
        // Paused / EOS: the queue drains on purpose, nothing is recorded.
        assert_eq!(w.observe(8_000, 3, 3, false), None);
        // The first batch after resuming re-arms instead of reporting the drained queue as a gap.
        assert_eq!(w.observe(500_000, 24, 24, true), None);
        let obs = w.observe(504_000, 24, 1, true).unwrap();
        assert_eq!(obs.wake_interval_us, Some(4_000));
    }

    #[test]
    fn empty_batches_are_ignored() {
        let mut w = QueueWatch::new(URB_US);
        assert_eq!(w.observe(0, 0, 0, true), None);
        assert_eq!(w.observe(15_000, 24, 0, true), None);
        // Still unarmed: the next real batch only arms.
        assert_eq!(w.observe(19_000, 24, 1, true), None);
    }

    #[test]
    fn health_counters_keep_minimum_headroom_and_maximum_interval() {
        let h = StreamHealthCounters::new();
        h.record(QueueObservation {
            bus_gap: false,
            headroom_us: 40_000,
            wake_interval_us: Some(5_000),
        });
        h.record(QueueObservation {
            bus_gap: true,
            headroom_us: 0,
            wake_interval_us: Some(110_000),
        });
        h.record(QueueObservation {
            bus_gap: false,
            headroom_us: 80_000,
            wake_interval_us: None,
        });
        assert_eq!(h.bus_gaps.load(Ordering::Relaxed), 1);
        assert_eq!(h.min_headroom_us.load(Ordering::Relaxed), 0);
        assert_eq!(h.max_wake_interval_us.load(Ordering::Relaxed), 110_000);
    }
}
