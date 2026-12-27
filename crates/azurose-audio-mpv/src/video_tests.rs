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
