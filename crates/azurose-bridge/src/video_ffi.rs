//! C-ABI frame bridge for desktop Flutter pixel-buffer textures: Linux `FlPixelBufferTexture`
//! (`dlsym` on `libazurose_bridge.so`, WP10.4) and Windows `FlutterDesktopPixelBufferTexture`
//! (`GetProcAddress` on `azurose_bridge.dll`, WP8.7).
//!
//! mpv renders into the active backend's [`VideoSurface`] (`azurose_audio_mpv::VideoFrameSlot`);
//! the desktop runner registers a push callback through [`azurose_video_set_frame_callback`],
//! copies each new frame into its reusable pixel buffer through [`azurose_video_copy_rgba`],
//! and marks the texture available (falling back to a timer only on older bridges). The symbols
//! are resolved dynamically by the runner, so no hard link to the bridge library is needed at
//! CMake link time.
//!
//! The runner supplies its own RGBA pixel buffer and [`azurose_video_copy_rgba`] converts the
//! current `rgb0` frame directly into it, with no thread-local staging allocation: nothing is
//! retained between calls, so detaching returns idle memory to zero.
//!
//! Every entry point catches panics (D-11): no unwind crosses the C ABI.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use azurose_core::backend::VideoSurface;

#[cfg(test)]
static TEST_SURFACE: std::sync::Mutex<Option<Arc<dyn VideoSurface>>> = std::sync::Mutex::new(None);

/// The active video surface, or `None` while no music video is shown/initialized.
fn active_surface() -> Option<Arc<dyn VideoSurface>> {
    #[cfg(test)]
    if let Some(surface) = TEST_SURFACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .map(Arc::clone)
    {
        return Some(surface);
    }
    crate::api::engine::engine_opt().and_then(|engine| engine.video_surface())
}

/// Monotonic generation of the current showable video frame; 0 when no video is active or no
/// full-size frame has been rendered yet. Used by the runner's frame pump to avoid marking the
/// texture when nothing changed.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_video_generation() -> u64 {
    catch_unwind(|| active_surface().map_or(0, |surface| surface.frame_generation())).unwrap_or(0)
}

/// Surface-independent aspect ratio (`width / height`) of the active video picture after black-bar
/// cropping, or `0.0` when unavailable. Decoupled from `azurose_video_set_surface_size` so UI
/// layout never oscillates against rendered pixel rounding.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_video_aspect() -> f32 {
    catch_unwind(|| {
        active_surface()
            .and_then(|surface| surface.aspect())
            .filter(|a| a.is_finite() && *a > 0.0)
            .unwrap_or(0.0)
    })
    .unwrap_or(0.0)
}

/// Reports the on-screen surface size (physical pixels) to the renderer. Passing a zero width or
/// height clears it.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_video_set_surface_size(width: u32, height: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(surface) = active_surface() {
            surface.set_surface_size(width, height);
        }
    }));
}

/// Registers (or clears with `None`) a process-lifetime C callback invoked whenever the active
/// video surface publishes a new frame or changes visibility. Stored on the engine so it
/// survives attach-before-surface, slot swaps, and late detach.
#[unsafe(no_mangle)]
pub extern "C" fn azurose_video_set_frame_callback(cb: Option<extern "C" fn()>) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let wrapped = cb.map(|func| -> Arc<dyn Fn() + Send + Sync> {
            Arc::new(move || {
                let _ = catch_unwind(AssertUnwindSafe(|| func()));
            })
        });
        if let Some(engine) = crate::api::engine::engine_opt() {
            engine.set_video_frame_callback(wrapped);
        } else if let Some(surface) = active_surface() {
            surface.set_frame_callback(wrapped);
        }
    }));
}

/// Copies the current frame as tightly packed RGBA directly into `dst`.
///
/// Returns:
/// * `> 0`: bytes written (always `width * height * 4`);
/// * `0`: no frame (video hidden/not ready/thumbnail);
/// * `-required`: `capacity < required` (caller resizes its buffer and calls again);
/// * `-1`: invalid pointer or no active engine/surface.
///
/// Every entry point catches panics; a failure degrades to `0`/`-1`, never unwinds into C++.
/// The null-pointer checks below are the C-ABI contract; the C++ caller passes buffers of the
/// reported `capacity`/size (a null `dst` is accepted only with `capacity == 0`).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn azurose_video_copy_rgba(
    dst: *mut u8,
    capacity: usize,
    out_width: *mut u32,
    out_height: *mut u32,
    out_gen: *mut u64,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if (dst.is_null() && capacity > 0)
            || out_width.is_null()
            || out_height.is_null()
            || out_gen.is_null()
        {
            return -1;
        }
        if capacity > isize::MAX as usize {
            return -1;
        }
        let Some(surface) = active_surface() else {
            return -1;
        };
        let dst_slice: &mut [u8] = if capacity == 0 {
            &mut []
        } else {
            // SAFETY: `dst` is non-null (checked above), aligned for `u8`, and the caller passed
            // a valid buffer of `capacity` bytes; `capacity` is bounded above by `isize::MAX`.
            unsafe { std::slice::from_raw_parts_mut(dst, capacity) }
        };
        match surface.copy_rgba_frame(dst_slice) {
            None => 0,
            Some(Err(required)) => match i32::try_from(required) {
                Ok(required) if required > 0 => -required,
                _ => -1,
            },
            Some(Ok((width, height, generation, written))) => {
                if written == 0 || written > capacity {
                    return -1;
                }
                let Ok(written) = i32::try_from(written) else {
                    return -1;
                };
                // SAFETY: the out pointers were checked non-null above.
                unsafe {
                    *out_width = width;
                    *out_height = height;
                    *out_gen = generation;
                }
                written
            }
        }
    }))
    .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::backend::CopyRgbaResult;
    use std::ptr;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct OverrideGuard;

    impl OverrideGuard {
        fn set(surface: Option<Arc<dyn VideoSurface>>) -> Self {
            *TEST_SURFACE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = surface;
            Self
        }
    }

    impl Drop for OverrideGuard {
        fn drop(&mut self) {
            *TEST_SURFACE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        }
    }

    struct FakeSurface {
        state: std::sync::Mutex<FakeState>,
    }

    struct FakeState {
        generation: u64,
        hidden: bool,
        size: Option<(u32, u32)>,
        frame: Option<(u32, u32, Vec<u8>)>,
        panic: bool,
    }

    impl FakeSurface {
        fn new(frame: Option<(u32, u32, Vec<u8>)>, generation: u64) -> Arc<Self> {
            Arc::new(Self {
                state: std::sync::Mutex::new(FakeState {
                    generation,
                    hidden: false,
                    size: None,
                    frame,
                    panic: false,
                }),
            })
        }

        fn panicking() -> Arc<Self> {
            let surface = Self::new(None, 1);
            surface.state.lock().unwrap().panic = true;
            surface
        }
    }

    impl VideoSurface for FakeSurface {
        fn set_hidden(&self, hidden: bool) {
            self.state.lock().unwrap().hidden = hidden;
        }

        fn set_surface_size(&self, width: u32, height: u32) {
            self.state.lock().unwrap().size = Some((width, height));
        }

        fn frame_generation(&self) -> u64 {
            let state = self.state.lock().unwrap();
            if state.panic {
                panic!("fake frame generation panic");
            }
            if state.hidden { 0 } else { state.generation }
        }

        fn aspect(&self) -> Option<f32> {
            let state = self.state.lock().unwrap();
            if state.panic {
                panic!("fake aspect panic");
            }
            if state.hidden {
                return None;
            }
            state
                .frame
                .as_ref()
                .filter(|(w, h, _)| *w > 0 && *h > 0)
                .map(|(w, h, _)| *w as f32 / *h as f32)
        }

        fn copy_rgba_frame(&self, dst: &mut [u8]) -> CopyRgbaResult {
            let state = self.state.lock().unwrap();
            if state.panic {
                panic!("fake copy panic");
            }
            if state.hidden {
                return None;
            }
            let (width, height, bytes) = state.frame.as_ref()?;
            let required = bytes.len();
            if dst.len() < required {
                return Some(Err(required));
            }
            dst[..required].copy_from_slice(bytes);
            Some(Ok((*width, *height, state.generation, required)))
        }
    }

    fn out_ptrs() -> (u32, u32, u64) {
        (0, 0, 0)
    }

    #[test]
    fn null_pointers_are_rejected_without_touching_memory() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let surface = FakeSurface::new(Some((1, 1, vec![1, 2, 3, 255])), 1);
        let _override = OverrideGuard::set(Some(surface));
        let mut dst = [0u8; 4];
        let (mut width, mut height, mut generation) = out_ptrs();
        assert_eq!(
            azurose_video_copy_rgba(ptr::null_mut(), 4, &mut width, &mut height, &mut generation),
            -1
        );
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                4,
                ptr::null_mut(),
                &mut height,
                &mut generation
            ),
            -1
        );
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                4,
                &mut width,
                ptr::null_mut(),
                &mut generation
            ),
            -1
        );
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                4,
                &mut width,
                &mut height,
                ptr::null_mut()
            ),
            -1
        );
    }

    #[test]
    fn too_small_buffer_returns_required_and_valid_copy_round_trips() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let surface = FakeSurface::new(Some((2, 1, vec![10, 20, 30, 255, 40, 50, 60, 255])), 7);
        let handle: Arc<dyn VideoSurface> = surface.clone();
        let _override = OverrideGuard::set(Some(handle));
        assert_eq!(azurose_video_generation(), 7);

        let mut small = [0u8; 4];
        let (mut width, mut height, mut generation) = out_ptrs();
        assert_eq!(
            azurose_video_copy_rgba(
                ptr::null_mut(),
                0,
                &mut width,
                &mut height,
                &mut generation
            ),
            -8
        );
        assert_eq!(
            azurose_video_copy_rgba(
                small.as_mut_ptr(),
                small.len(),
                &mut width,
                &mut height,
                &mut generation
            ),
            -8
        );

        let mut dst = [0u8; 8];
        let written = azurose_video_copy_rgba(
            dst.as_mut_ptr(),
            dst.len(),
            &mut width,
            &mut height,
            &mut generation,
        );
        assert_eq!(written, 8);
        assert_eq!((width, height, generation), (2, 1, 7));
        assert_eq!(dst, [10, 20, 30, 255, 40, 50, 60, 255]);

        azurose_video_set_surface_size(640, 360);
        assert_eq!(surface.state.lock().unwrap().size, Some((640, 360)));
        assert!((azurose_video_aspect() - 2.0).abs() < 1e-6);
    }

    #[test]
    fn hidden_or_empty_frames_return_zero() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let surface = FakeSurface::new(None, 0);
        let handle: Arc<dyn VideoSurface> = surface.clone();
        let _override = OverrideGuard::set(Some(handle));
        let mut dst = [0u8; 4];
        let (mut width, mut height, mut generation) = out_ptrs();
        assert_eq!(azurose_video_generation(), 0);
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                dst.len(),
                &mut width,
                &mut height,
                &mut generation,
            ),
            0
        );

        surface.state.lock().unwrap().hidden = true;
        assert_eq!(azurose_video_generation(), 0);
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                dst.len(),
                &mut width,
                &mut height,
                &mut generation,
            ),
            0
        );
    }

    #[test]
    fn panics_in_a_surface_never_cross_the_c_abi() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let handle: Arc<dyn VideoSurface> = FakeSurface::panicking();
        let _override = OverrideGuard::set(Some(handle));
        assert_eq!(azurose_video_generation(), 0);
        assert_eq!(azurose_video_aspect(), 0.0);
        let mut dst = [0u8; 4];
        let (mut width, mut height, mut generation) = out_ptrs();
        assert_eq!(
            azurose_video_copy_rgba(
                dst.as_mut_ptr(),
                dst.len(),
                &mut width,
                &mut height,
                &mut generation,
            ),
            -1
        );
        // Swallowed panic leaves the process usable.
        azurose_video_set_surface_size(10, 10);
    }
}
