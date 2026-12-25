//! Video frames rendered by libmpv's software render API, handed to the UI.
//!
//! The render thread (see `libmpv::SwVideoRenderer`) draws into its own back buffer and swaps it
//! into a [`VideoFrameSlot`]; the UI reads the latest frame when its `generation` changes and
//! uploads it to a GPU texture. The UI also reports the on-screen surface size so mpv never
//! scales video above what is shown.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use azurose_core::backend::CopyRgbaResult;

/// Bytes per pixel of the `rgb0` software render format.
pub const VIDEO_BYTES_PER_PIXEL: usize = 4;
/// Row alignment asked for by libmpv's software renderer for its fast SIMD paths.
const STRIDE_ALIGN: usize = 64;
/// Size used until mpv reports the video dimensions.
const FALLBACK_SIZE: (u32, u32) = (1280, 720);
/// Redraw interval while no frames arrive (paused, buffering).
const IDLE_POLL: Duration = Duration::from_millis(100);
/// Render height while the video is hidden but kept decoding (mpv's VO must keep getting
/// frames rendered, so it is fed a thumbnail instead of nothing).
const HIDDEN_HEIGHT: u32 = 36;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Block([u8; STRIDE_ALIGN]);

/// One `rgb0` picture (`R, G, B, padding` per pixel; the 4th byte is undefined).
pub struct VideoFrame {
    width: u32,
    height: u32,
    stride: usize,
    blocks: Vec<Block>,
    /// Rendered while the slot was hidden (a thumbnail the UI does not show).
    hidden: bool,
}

impl Default for VideoFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for VideoFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoFrame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("stride", &self.stride)
            .finish()
    }
}

impl VideoFrame {
    pub const fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            stride: 0,
            blocks: Vec::new(),
            hidden: false,
        }
    }

    /// A thumbnail rendered while the video was hidden; not meant to be shown.
    pub fn rendered_hidden(&self) -> bool {
        self.hidden
    }

    pub(crate) fn set_rendered_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Bytes between the start of two rows (a multiple of 64).
    pub fn stride(&self) -> usize {
        self.stride
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// `stride * height` bytes of pixel rows.
    pub fn bytes(&self) -> &[u8] {
        let len = self.stride * self.height as usize;
        // SAFETY: `Block` is a plain `[u8; 64]`; the vector holds at least `len` bytes.
        unsafe { std::slice::from_raw_parts(self.blocks.as_ptr().cast::<u8>(), len) }
    }

    /// Resizes the buffer (keeping its allocation when it is big enough).
    pub(crate) fn reshape(&mut self, width: u32, height: u32) {
        let stride = (width as usize * VIDEO_BYTES_PER_PIXEL).next_multiple_of(STRIDE_ALIGN);
        let blocks = (stride * height as usize).div_ceil(STRIDE_ALIGN);
        if self.blocks.len() < blocks {
            self.blocks.resize(blocks, Block([0; STRIDE_ALIGN]));
        }
        self.width = width;
        self.height = height;
        self.stride = stride;
    }

    pub(crate) fn as_mut_ptr(&mut self) -> *mut u8 {
        self.blocks.as_mut_ptr().cast::<u8>()
    }
}

fn pack(w: u32, h: u32) -> u64 {
    (u64::from(w) << 32) | u64::from(h)
}

fn unpack(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, v as u32)
}

/// The size to render a `video` picture at: its own size, scaled down (keeping the aspect
/// ratio) to fit `surface` and `max_height`. Even dimensions, never zero.
pub fn render_size(video: (u32, u32), surface: (u32, u32), max_height: u32) -> (u32, u32) {
    let (vw, vh) = if video.0 == 0 || video.1 == 0 {
        FALLBACK_SIZE
    } else {
        video
    };
    let mut scale = 1.0_f64;
    if surface.0 > 0 && surface.1 > 0 {
        scale = scale
            .min(f64::from(surface.0) / f64::from(vw))
            .min(f64::from(surface.1) / f64::from(vh));
    }
    if max_height > 0 {
        scale = scale.min(f64::from(max_height) / f64::from(vh));
    }
    let even = |v: f64| ((v.round() as u32) & !1).max(2);
    (even(f64::from(vw) * scale), even(f64::from(vh) * scale))
}

/// A pixel brighter than this (max of R, G, B) counts as picture, not as a black bar.
const BAR_LEVEL: u8 = 28;
/// Frames that must be seen before baked-in bars are cropped (every frame is sampled until
/// then, so this is about 0.4 s of video).
const CROP_MIN_FRAMES: u32 = 10;
/// The first picture is held back at most this long for the bar detection to settle (dark
/// intros may never count toward it).
const CROP_SETTLE_MAX: Duration = Duration::from_millis(900);
/// Bars thinner than this fraction of the picture are left alone.
const CROP_MIN_BAR: f32 = 0.02;
/// A frame counts toward the crop only when its picture covers at least this much of it
/// (a title card or a dark scene would otherwise make the crop far too tight).
const CROP_MIN_AREA: f32 = 0.35;
/// Picture shapes a baked-in letterbox / pillarbox is cropped to (within the tolerance).
const STANDARD_ASPECTS: [f32; 10] = [
    1.0,
    5.0 / 4.0,
    4.0 / 3.0,
    3.0 / 2.0,
    16.0 / 9.0,
    1.85,
    2.0,
    2.2,
    2.35,
    2.39,
];
const CROP_ASPECT_TOLERANCE: f32 = 0.03;

/// Content bounds (fractions of the picture) of one frame, symmetric per axis: how far in from
/// the left/right and the top/bottom the first picture pixels are.
fn content_inset(frame: &VideoFrame) -> Option<(f32, f32)> {
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    if w < 16 || h < 16 {
        return None;
    }
    let bytes = frame.bytes();
    let stride = frame.stride();
    let lit = |x: usize, y: usize| {
        let i = y * stride + x * VIDEO_BYTES_PER_PIXEL;
        bytes[i].max(bytes[i + 1]).max(bytes[i + 2]) > BAR_LEVEL
    };
    let col_lit = |x: usize| (0..h).step_by((h / 48).max(1)).any(|y| lit(x, y));
    let row_lit = |y: usize| (0..w).step_by((w / 64).max(1)).any(|x| lit(x, y));
    let left = (0..w / 2).find(|&x| col_lit(x) || col_lit(w - 1 - x))?;
    let top = (0..h / 2).find(|&y| row_lit(y) || row_lit(h - 1 - y))?;
    Some((left as f32 / w as f32, top as f32 / h as f32))
}

/// Baked-in letterbox / pillarbox detection: the widest picture area seen over many frames.
#[derive(Debug, Default, Clone, Copy)]
struct CropState {
    frames: u32,
    /// Smallest inset seen per axis (the crop only ever loosens).
    inset: Option<(f32, f32)>,
    /// Source picture size (mpv's `dwidth` x `dheight`) the observation belongs to.
    size: (u32, u32),
    /// When the first full-size frame was looked at.
    started: Option<Instant>,
}

/// The latest rendered frame plus the sizes both sides agree on.
static NEXT_SLOT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct VideoFrameSlot {
    /// Unique per slot (never reused), so a GPU texture can tell slots apart.
    id: u64,
    frame: Mutex<VideoFrame>,
    generation: AtomicU64,
    /// Display size of the video (`dwidth` x `dheight`), from mpv property changes.
    video_size: AtomicU64,
    /// On-screen size of the video surface in physical pixels, from the UI.
    surface_size: AtomicU64,
    max_height: AtomicU32,
    /// When the last frame was published and the smoothed time between frames.
    pacing: Mutex<Option<(Instant, Duration)>>,
    active: AtomicBool,
    /// Kept decoding off screen (Cover shown for a while): frames render as thumbnails.
    hidden: AtomicBool,
    /// At least one frame was published and the current one is full size (not a thumbnail).
    visible_frame: AtomicBool,
    crop: Mutex<CropState>,
    /// The picture was shown once (bar detection settled); later re-detections never hide
    /// it again.
    revealed: AtomicBool,
}

impl VideoFrameSlot {
    pub fn new(max_height: u32) -> Self {
        Self {
            id: NEXT_SLOT_ID.fetch_add(1, Ordering::Relaxed),
            frame: Mutex::new(VideoFrame::new()),
            generation: AtomicU64::new(0),
            video_size: AtomicU64::new(0),
            surface_size: AtomicU64::new(0),
            max_height: AtomicU32::new(max_height),
            pacing: Mutex::new(None),
            active: AtomicBool::new(true),
            hidden: AtomicBool::new(false),
            visible_frame: AtomicBool::new(false),
            crop: Mutex::new(CropState::default()),
            revealed: AtomicBool::new(false),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Bumped on every published frame; 0 means nothing was drawn yet.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// The current frame can be shown: something was drawn and it is not a hidden-time
    /// thumbnail. False before the first frame and right after the video is shown again,
    /// until the renderer redraws it at full size.
    pub fn has_visible_frame(&self) -> bool {
        self.visible_frame.load(Ordering::Acquire)
    }

    /// Bar detection has seen enough frames (or waited long enough) for the crop to be
    /// trusted.
    pub fn crop_settled(&self) -> bool {
        let crop = self.crop.lock().unwrap_or_else(|p| p.into_inner());
        crop.frames >= CROP_MIN_FRAMES
            || crop.started.is_some_and(|t| t.elapsed() >= CROP_SETTLE_MAX)
    }

    /// The picture can be drawn: a full-size frame is up and the black-bar crop has settled,
    /// so the video never appears with bars that are cropped a moment later.
    pub fn ready_to_show(&self) -> bool {
        if !self.has_visible_frame() {
            return false;
        }
        if self.revealed.load(Ordering::Acquire) {
            return true;
        }
        let settled = self.crop_settled();
        if settled {
            self.revealed.store(true, Ordering::Release);
        }
        settled
    }

    /// False once the renderer stopped (video turned off); the UI shows the cover instead.
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub(crate) fn deactivate(&self) {
        self.active.store(false, Ordering::Release);
    }

    /// Runs `f` on the current frame with its generation.
    pub fn with_frame<R>(&self, f: impl FnOnce(&VideoFrame, u64) -> R) -> R {
        let frame = self.frame.lock().unwrap_or_else(|p| p.into_inner());
        f(&frame, self.generation())
    }

    pub fn set_video_size(&self, width: u32, height: u32) {
        self.video_size
            .store(pack(width, height), Ordering::Release);
    }

    pub fn video_size(&self) -> (u32, u32) {
        unpack(self.video_size.load(Ordering::Acquire))
    }

    /// The UI's surface size in physical pixels.
    pub fn set_surface_size(&self, width: u32, height: u32) {
        self.surface_size
            .store(pack(width, height), Ordering::Release);
    }

    /// Hides (`true`) or shows the video without stopping it: while hidden mpv keeps
    /// decoding and frames are rendered as tiny thumbnails, so showing it again is instant.
    pub fn set_hidden(&self, hidden: bool) {
        self.hidden.store(hidden, Ordering::Release);
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden.load(Ordering::Acquire)
    }

    pub fn set_max_height(&self, max_height: u32) {
        self.max_height.store(max_height, Ordering::Release);
    }

    /// True when a frame can be exported to the platform texture: active, not hidden, full-size,
    /// and — when frames pass through `observe_frame` — after black-bar crop detection settles
    /// (up to `CROP_SETTLE_MAX` so dark intros never block indefinitely).
    fn ready_for_export(&self) -> bool {
        if !self.is_active() || self.is_hidden() || !self.has_visible_frame() {
            return false;
        }
        if self.revealed.load(Ordering::Acquire) {
            return true;
        }
        let (started, settled) = {
            let crop = self.crop.lock().unwrap_or_else(|p| p.into_inner());
            (
                crop.started.is_some(),
                crop.frames >= CROP_MIN_FRAMES
                    || crop.started.is_some_and(|t| t.elapsed() >= CROP_SETTLE_MAX),
            )
        };
        if !started {
            return true;
        }
        if settled {
            self.revealed.store(true, Ordering::Release);
        }
        settled
    }

    /// Monotonic generation of the showable frame; 0 until a full-size (not hidden-time
    /// thumbnail) frame was published and bar detection settled, or while hidden/inactive.
    pub fn frame_generation(&self) -> u64 {
        if !self.ready_for_export() {
            return 0;
        }
        self.generation()
    }

    /// Copies the cropped `rgb0` picture into tightly packed RGBA bytes (`width * height * 4`,
    /// alpha `0xFF`) directly in the caller's `dst` buffer, with no intermediate allocation.
    /// Baked-in letterbox/pillarbox bars detected by [`Self::content_rect`] are cropped out so
    /// the exported texture matches the picture aspect ratio edge-to-edge.
    /// Returns `None` when there is no showable frame (empty buffer, hidden slot, hidden-time
    /// thumbnail, or bar detection still settling), `Some(Err(required))` when `dst` is too
    /// small, and `Some(Ok((width, height, generation, written)))` on success.
    pub fn copy_rgba_frame(&self, dst: &mut [u8]) -> CopyRgbaResult {
        if !self.ready_for_export() {
            return None;
        }
        let frame = self.frame.lock().unwrap_or_else(|p| p.into_inner());
        if frame.is_empty() || frame.rendered_hidden() {
            return None;
        }
        let width = frame.width() as usize;
        let height = frame.height() as usize;
        let src_row_bytes = width.checked_mul(VIDEO_BYTES_PER_PIXEL)?;
        let stride = frame.stride();
        let source = frame.bytes();
        if stride < src_row_bytes || source.len() < stride.checked_mul(height)? {
            return None;
        }
        let [rx0, ry0, rx1, ry1] = self.content_rect();
        let x0 = ((rx0 * width as f32).round() as usize).min(width.saturating_sub(1));
        let x1 = ((rx1 * width as f32).round() as usize).clamp(x0 + 1, width);
        let y0 = ((ry0 * height as f32).round() as usize).min(height.saturating_sub(1));
        let y1 = ((ry1 * height as f32).round() as usize).clamp(y0 + 1, height);
        let out_w = x1 - x0;
        let out_h = y1 - y0;
        let out_row_bytes = out_w.checked_mul(VIDEO_BYTES_PER_PIXEL)?;
        let len = out_row_bytes.checked_mul(out_h)?;
        if dst.len() < len {
            return Some(Err(len));
        }
        let x0_bytes = x0 * VIDEO_BYTES_PER_PIXEL;
        for row in 0..out_h {
            let src_start = (y0 + row) * stride + x0_bytes;
            let src_row = &source[src_start..src_start + out_row_bytes];
            let dst_row = &mut dst[row * out_row_bytes..(row + 1) * out_row_bytes];
            for (src_px, dst_px) in src_row
                .as_chunks::<VIDEO_BYTES_PER_PIXEL>()
                .0
                .iter()
                .zip(dst_row.as_chunks_mut::<VIDEO_BYTES_PER_PIXEL>().0.iter_mut())
            {
                dst_px[0] = src_px[0];
                dst_px[1] = src_px[1];
                dst_px[2] = src_px[2];
                dst_px[3] = 0xFF;
            }
        }
        Some(Ok((out_w as u32, out_h as u32, self.generation(), len)))
    }

    /// The size the next frame should be rendered at.
    pub fn target_size(&self) -> (u32, u32) {
        self.target_size_for(self.is_hidden())
    }

    /// [`Self::target_size`] for a `hidden` state the caller already read, so the size and
    /// the frame's hidden flag come from the same snapshot.
    pub fn target_size_for(&self, hidden: bool) -> (u32, u32) {
        if hidden {
            return render_size(self.video_size(), (0, 0), HIDDEN_HEIGHT);
        }
        // The surface shows only the content rect: render the whole picture large enough
        // that the cropped part still meets the surface's resolution.
        let (sw, sh) = unpack(self.surface_size.load(Ordering::Acquire));
        let [x0, y0, x1, y1] = self.content_rect();
        let surface = (
            (sw as f32 / (x1 - x0).max(0.1)).round() as u32,
            (sh as f32 / (y1 - y0).max(0.1)).round() as u32,
        );
        render_size(
            self.video_size(),
            surface,
            self.max_height.load(Ordering::Acquire),
        )
    }

    /// Width / height of the video picture once mpv reported it, after cropping baked-in
    /// black bars (see [`Self::content_rect`]).
    pub fn aspect(&self) -> Option<f32> {
        let (w, h) = self.video_size();
        if w == 0 || h == 0 {
            return None;
        }
        let [x0, y0, x1, y1] = self.content_rect();
        Some(w as f32 * (x1 - x0) / (h as f32 * (y1 - y0)))
    }

    /// The part of the picture to show (fractions `x0, y0, x1, y1`): the whole picture, or
    /// the area inside black bars burnt into the video (4:3 music videos in 16:9 files).
    pub fn content_rect(&self) -> [f32; 4] {
        let crop = *self.crop.lock().unwrap_or_else(|p| p.into_inner());
        let full = [0.0, 0.0, 1.0, 1.0];
        let Some((ix, iy)) = crop.inset.filter(|_| crop.frames >= CROP_MIN_FRAMES) else {
            return full;
        };
        let (w, h) = crop.size;
        if w == 0 || h == 0 {
            return full;
        }
        // Only a plain letterbox or pillarbox that leaves a standard picture shape: a title
        // card or a dark scene with black on every side must not zoom the video in.
        let rect = match (ix >= CROP_MIN_BAR, iy >= CROP_MIN_BAR) {
            (true, false) => [ix, 0.0, 1.0 - ix, 1.0],
            (false, true) => [0.0, iy, 1.0, 1.0 - iy],
            _ => return full,
        };
        let aspect = w as f32 * (rect[2] - rect[0]) / (h as f32 * (rect[3] - rect[1]));
        if STANDARD_ASPECTS
            .iter()
            .any(|a| (aspect / a - 1.0).abs() <= CROP_ASPECT_TOLERANCE)
        {
            rect
        } else {
            full
        }
    }

    /// Feeds a full-size frame to the bar detection (render thread).
    pub(crate) fn observe_frame(&self, frame: &VideoFrame) {
        let inset = content_inset(frame);
        let mut crop = self.crop.lock().unwrap_or_else(|p| p.into_inner());
        // Keyed by the source picture size, not the render size: the insets are fractions,
        // so resizing the window (or tiny transitional surfaces) must not restart detection.
        let source = self.video_size();
        if crop.size != source {
            tracing::debug!(old = ?crop.size, new = ?source, "Video bar detection reset");
            let started = crop.started;
            *crop = CropState::default();
            crop.size = source;
            crop.started = started;
        }
        crop.started.get_or_insert_with(Instant::now);
        let Some((ix, iy)) = inset else {
            return;
        };
        if (1.0 - 2.0 * ix) * (1.0 - 2.0 * iy) < CROP_MIN_AREA {
            return;
        }
        crop.frames = crop.frames.saturating_add(1);
        let next = match crop.inset {
            Some((cx, cy)) => (cx.min(ix), cy.min(iy)),
            None => (ix, iy),
        };
        if crop.inset != Some(next) || crop.frames == CROP_MIN_FRAMES {
            tracing::debug!(frames = crop.frames, ix = next.0, iy = next.1, "Video content inset");
        }
        crop.inset = Some(next);
    }

    /// Swaps `back` in as the current frame (the previous one comes back for reuse).
    pub(crate) fn publish(&self, back: &mut VideoFrame) {
        let visible = !back.rendered_hidden();
        {
            let mut frame = self.frame.lock().unwrap_or_else(|p| p.into_inner());
            std::mem::swap(&mut *frame, back);
        }
        self.visible_frame.store(visible, Ordering::Release);
        self.generation.fetch_add(1, Ordering::AcqRel);
        let now = Instant::now();
        let mut pacing = self.pacing.lock().unwrap_or_else(|p| p.into_inner());
        let interval = match *pacing {
            Some((last, avg)) => {
                let dt = now
                    .saturating_duration_since(last)
                    .min(Duration::from_millis(250));
                avg.mul_f32(0.8) + dt.mul_f32(0.2)
            }
            None => Duration::from_millis(33),
        };
        *pacing = Some((now, interval));
    }

    /// When the UI should look for the next frame: about one frame interval after the last
    /// one, then every 4 ms while it is late, backing off to 100 ms once no frame came for
    /// several intervals (paused or buffering).
    pub fn next_poll(&self, now: Instant) -> Instant {
        let pacing = *self.pacing.lock().unwrap_or_else(|p| p.into_inner());
        let soon = now + Duration::from_millis(4);
        let idle = now + IDLE_POLL;
        match pacing {
            Some((last, interval)) => {
                let due = last + interval.mul_f32(0.9);
                if due > now {
                    due.min(now + interval)
                } else if now.saturating_duration_since(last) > interval * 4 {
                    idle
                } else {
                    soon
                }
            }
            None if self.generation() == 0 => idle.min(now + Duration::from_millis(16)),
            None => soon,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_size_fits_surface_and_cap_keeping_aspect() {
        assert_eq!(render_size((1920, 1080), (0, 0), 1080), (1920, 1080));
        assert_eq!(render_size((1920, 1080), (0, 0), 720), (1280, 720));
        assert_eq!(render_size((1920, 1080), (960, 540), 1080), (960, 540));
        // Narrow surface: width bound.
        assert_eq!(render_size((1920, 1080), (640, 1000), 1080), (640, 360));
        // Never upscales.
        assert_eq!(render_size((640, 360), (1920, 1080), 1080), (640, 360));
        // Unknown video size falls back to 720p, odd sizes become even.
        assert_eq!(render_size((0, 0), (0, 0), 0), (1280, 720));
        assert_eq!(render_size((1001, 563), (0, 0), 0), (1000, 562));
    }

    #[test]
    fn frames_have_aligned_rows_and_swap_through_the_slot() {
        let mut back = VideoFrame::new();
        back.reshape(3, 2);
        assert_eq!(back.stride(), 64);
        assert_eq!(back.bytes().len(), 128);
        assert_eq!(back.as_mut_ptr() as usize % 64, 0);

        let slot = VideoFrameSlot::new(720);
        assert_eq!(slot.generation(), 0);
        slot.publish(&mut back);
        assert_eq!(slot.generation(), 1);
        assert!(back.is_empty());
        slot.with_frame(|f, generation| {
            assert_eq!((f.width(), f.height(), generation), (3, 2, 1));
        });
        slot.set_video_size(1920, 1080);
        slot.set_surface_size(1280, 720);
        assert_eq!(slot.target_size(), (1280, 720));
        assert_eq!(slot.aspect(), Some(1920.0 / 1080.0));
        slot.set_hidden(true);
        assert_eq!(slot.target_size(), (64, 36));
        slot.set_hidden(false);
        assert_eq!(slot.target_size(), (1280, 720));
    }

    fn frame_with_picture(w: u32, h: u32, x0: u32, x1: u32) -> VideoFrame {
        let mut f = VideoFrame::new();
        f.reshape(w, h);
        let stride = f.stride();
        let ptr = f.as_mut_ptr();
        for y in 0..h as usize {
            for x in x0 as usize..x1 as usize {
                // SAFETY: inside the `stride * height` buffer reshape allocated.
                unsafe { *ptr.add(y * stride + x * 4) = 200 };
            }
        }
        f
    }

    #[test]
    fn baked_in_pillarbox_is_cropped_after_enough_frames() {
        let slot = VideoFrameSlot::new(1080);
        slot.set_video_size(1920, 1080);
        // 4:3 picture centered in a 16:9 frame: bars of 1/8 of the width on each side.
        let frame = frame_with_picture(320, 180, 40, 280);
        for _ in 0..CROP_MIN_FRAMES - 1 {
            slot.observe_frame(&frame);
        }
        assert_eq!(slot.content_rect(), [0.0, 0.0, 1.0, 1.0]);
        slot.observe_frame(&frame);
        let [x0, y0, x1, y1] = slot.content_rect();
        assert!((x0 - 0.125).abs() < 0.01 && (x1 - 0.875).abs() < 0.01, "{x0} {x1}");
        assert_eq!((y0, y1), (0.0, 1.0));
        assert!((slot.aspect().unwrap() - 4.0 / 3.0).abs() < 0.03);
        // A full-width frame loosens the crop again; a tiny title card never tightens it.
        slot.observe_frame(&frame_with_picture(320, 180, 0, 320));
        assert_eq!(slot.content_rect(), [0.0, 0.0, 1.0, 1.0]);
        slot.observe_frame(&frame_with_picture(320, 180, 150, 170));
        assert_eq!(slot.content_rect(), [0.0, 0.0, 1.0, 1.0]);
    }

    fn frame_with_box(w: u32, h: u32, x0: u32, x1: u32, y0: u32, y1: u32) -> VideoFrame {
        let mut f = VideoFrame::new();
        f.reshape(w, h);
        let stride = f.stride();
        let ptr = f.as_mut_ptr();
        for y in y0 as usize..y1 as usize {
            for x in x0 as usize..x1 as usize {
                // SAFETY: inside the `stride * height` buffer reshape allocated.
                unsafe { *ptr.add(y * stride + x * 4) = 200 };
            }
        }
        f
    }

    #[test]
    fn title_cards_and_odd_shapes_are_not_cropped() {
        // A centered card with black on every side (16:9 shaped, 64% x 64%).
        let slot = VideoFrameSlot::new(1080);
        slot.set_video_size(1920, 1080);
        let card = frame_with_box(320, 180, 58, 262, 32, 148);
        for _ in 0..CROP_MIN_FRAMES * 2 {
            slot.observe_frame(&card);
        }
        assert_eq!(slot.content_rect(), [0.0, 0.0, 1.0, 1.0]);
        // A pillarbox leaving a non-standard 1.6:1 shape stays uncropped too.
        let slot = VideoFrameSlot::new(1080);
        slot.set_video_size(1920, 1080);
        let odd = frame_with_picture(320, 180, 16, 304);
        for _ in 0..CROP_MIN_FRAMES {
            slot.observe_frame(&odd);
        }
        assert_eq!(slot.content_rect(), [0.0, 0.0, 1.0, 1.0]);
        // A 2.39 letterbox is cropped to its picture.
        let slot = VideoFrameSlot::new(1080);
        slot.set_video_size(1920, 1080);
        let scope = frame_with_box(320, 180, 0, 320, 23, 157);
        for _ in 0..CROP_MIN_FRAMES {
            slot.observe_frame(&scope);
        }
        let [x0, y0, x1, y1] = slot.content_rect();
        assert_eq!((x0, x1), (0.0, 1.0));
        assert!((y0 - 23.0 / 180.0).abs() < 0.01 && (y1 - 157.0 / 180.0).abs() < 0.01);
    }

    #[test]
    fn copy_rgba_packs_stride_padding_and_sets_opaque_alpha() {
        let mut frame = VideoFrame::new();
        frame.reshape(2, 2);
        let stride = frame.stride();
        let ptr = frame.as_mut_ptr();
        let write = |x: usize, y: usize, rgb: [u8; 3]| {
            // SAFETY: inside the `stride * height` buffer reshape allocated.
            unsafe {
                let p = ptr.add(y * stride + x * 4);
                *p = rgb[0];
                *p.add(1) = rgb[1];
                *p.add(2) = rgb[2];
                *p.add(3) = 0xAA; // undefined padding in rgb0
            }
        };
        write(0, 0, [1, 2, 3]);
        write(1, 0, [4, 5, 6]);
        write(0, 1, [7, 8, 9]);
        write(1, 1, [10, 11, 12]);

        let slot = VideoFrameSlot::new(720);
        let mut empty: [u8; 0] = [];
        assert_eq!(slot.copy_rgba_frame(&mut empty), None);
        assert_eq!(slot.frame_generation(), 0);

        let mut back = frame;
        slot.publish(&mut back);
        assert_eq!(slot.frame_generation(), 1);
        assert_eq!(slot.copy_rgba_frame(&mut empty), Some(Err(16)));
        let mut dst = [0u8; 16];
        let (w, h, generation, written) = slot
            .copy_rgba_frame(&mut dst)
            .expect("showable frame")
            .expect("frame fits");
        assert_eq!((w, h, generation, written), (2, 2, 1, 16));
        assert_eq!(dst.len(), 16);
        assert_eq!(&dst[0..4], &[1, 2, 3, 255]);
        assert_eq!(&dst[4..8], &[4, 5, 6, 255]);
        assert_eq!(&dst[8..12], &[7, 8, 9, 255]);
        assert_eq!(&dst[12..16], &[10, 11, 12, 255]);
    }

    #[test]
    fn hidden_thumbnails_and_hidden_slots_have_no_showable_frame() {
        let slot = VideoFrameSlot::new(720);
        let mut hidden = VideoFrame::new();
        hidden.reshape(2, 1);
        hidden.set_rendered_hidden(true);
        slot.publish(&mut hidden);
        assert_eq!(slot.frame_generation(), 0);
        let mut dst = [0u8; 8];
        assert_eq!(slot.copy_rgba_frame(&mut dst), None);

        let mut visible = VideoFrame::new();
        visible.reshape(2, 1);
        slot.publish(&mut visible);
        assert!(slot.frame_generation() >= 2);
        assert!(matches!(slot.copy_rgba_frame(&mut dst), Some(Ok(_))));
        slot.set_hidden(true);
        assert_eq!(slot.frame_generation(), 0);
        assert_eq!(slot.copy_rgba_frame(&mut dst), None);
        slot.set_hidden(false);
        assert!(slot.frame_generation() >= 2);
        assert!(matches!(slot.copy_rgba_frame(&mut dst), Some(Ok(_))));
        slot.deactivate();
        assert_eq!(slot.frame_generation(), 0);
        assert_eq!(slot.copy_rgba_frame(&mut dst), None);
    }

    #[test]
    fn next_poll_waits_about_one_frame() {
        let slot = VideoFrameSlot::new(720);
        let now = Instant::now();
        assert!(slot.next_poll(now) <= now + Duration::from_millis(16));
        let mut back = VideoFrame::new();
        back.reshape(2, 2);
        slot.publish(&mut back);
        let due = slot.next_poll(Instant::now());
        assert!(due > Instant::now());
    }

    #[test]
    fn copy_rgba_waits_for_crop_settle_and_crops_baked_in_bars() {
        let slot = VideoFrameSlot::new(1080);
        slot.set_video_size(1920, 1080);
        // 4:3 picture centered in 320x180: 40 px black pillarbox on each side.
        let mut first = frame_with_picture(320, 180, 40, 280);
        slot.observe_frame(&first);
        slot.publish(&mut first);
        // Held back while bar detection is still settling.
        assert_eq!(slot.frame_generation(), 0);
        let mut dst = vec![0u8; 320 * 180 * 4];
        assert_eq!(slot.copy_rgba_frame(&mut dst), None);

        for _ in 1..CROP_MIN_FRAMES {
            let sample = frame_with_picture(320, 180, 40, 280);
            slot.observe_frame(&sample);
        }
        assert!(slot.frame_generation() > 0);
        let (w, h, _, written) = slot
            .copy_rgba_frame(&mut dst)
            .expect("settled frame")
            .expect("buffer fits");
        assert_eq!((w, h, written), (240, 180, 240 * 180 * 4));
        // Cropped pixels are all lit (R == 200, A == 255) with no black bars remaining.
        assert_eq!(&dst[0..4], &[200, 0, 0, 255]);
    }

    #[test]
    fn next_poll_backs_off_when_frames_stop() {
        let slot = VideoFrameSlot::new(720);
        let mut back = VideoFrame::new();
        back.reshape(2, 2);
        slot.publish(&mut back);
        let later = Instant::now() + Duration::from_secs(2);
        assert_eq!(slot.next_poll(later), later + IDLE_POLL);
        let slightly_late = Instant::now() + Duration::from_millis(40);
        assert!(slot.next_poll(slightly_late) <= slightly_late + Duration::from_millis(4));
    }
}
