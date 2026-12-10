//! Draws libmpv's software-rendered music-video frames with iced's `shader` widget.
//!
//! The render thread publishes `rgb0` frames into a [`VideoFrameSlot`]. Each redraw the
//! primitive uploads the latest frame into one reused texture (only when its generation
//! changed; the texture is recreated only when the frame size changes), then a single
//! full-surface triangle samples it letterboxed with rounded corners. The widget asks for its
//! next redraw at the slot's frame pace instead of emitting messages, so `App::view` is not
//! rebuilt per video frame. It also reports its on-screen size so mpv never scales above it.

use std::sync::Arc;

use azurose_audio::VideoFrameSlot;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Color, Element, Length, Rectangle, mouse, window};

const SHADER: &str = r"
struct Uniforms {
    // Video rectangle inside the surface, in surface UV (x0, y0, x1, y1).
    video_rect: vec4<f32>,
    // Surface size in physical pixels (w, h), corner radius in pixels, has-frame flag.
    surface: vec4<f32>,
    // Color outside the video picture (straight alpha; transparent shows what is behind).
    background: vec4<f32>,
    // Part of the texture to show (x0, y0, x1, y1): inside black bars burnt into the video.
    crop: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var frame_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VsOut;
    out.position = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    out.uv = p;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let size = u.surface.xy;
    let radius = u.surface.z;
    let half_size = size * 0.5;
    let q = abs(in.uv * size - half_size) - (half_size - vec2<f32>(radius));
    let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let coverage = clamp(0.5 - dist, 0.0, 1.0);

    var color = u.background.rgb;
    var alpha = u.background.a;
    let r0 = u.video_rect.xy;
    let r1 = u.video_rect.zw;
    if (u.surface.w > 0.5 && all(in.uv >= r0) && all(in.uv <= r1)) {
        let local = (in.uv - r0) / max(r1 - r0, vec2<f32>(1e-6));
        let tuv = mix(u.crop.xy, u.crop.zw, local);
        // rgb0: the fourth byte is padding, never alpha.
        color = textureSampleLevel(frame, frame_sampler, tuv, 0.0).rgb;
        alpha = 1.0;
    }
    return vec4<f32>(color, alpha * coverage);
}
";

/// `video_rect`, `surface`, `background`, `crop`: four `vec4<f32>`.
const UNIFORM_BYTES: u64 = 64;

/// The music-video surface for the Fullscreen view.
pub fn video_surface<'a, Message: 'a>(
    slot: Arc<VideoFrameSlot>,
    width: f32,
    height: f32,
    radius: f32,
) -> Element<'a, Message> {
    iced::widget::shader(VideoProgram { slot, radius })
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .into()
}

struct VideoProgram {
    slot: Arc<VideoFrameSlot>,
    radius: f32,
}

impl<Message> shader::Program<Message> for VideoProgram {
    type State = ();
    type Primitive = VideoPrimitive;

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<shader::Action<Message>> {
        match event {
            iced::Event::Window(window::Event::RedrawRequested(now)) if self.slot.is_active() => {
                Some(shader::Action::request_redraw_at(self.slot.next_poll(*now)))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        VideoPrimitive {
            slot: Arc::clone(&self.slot),
            radius: self.radius,
            background: Color::TRANSPARENT,
        }
    }
}

#[derive(Debug)]
pub struct VideoPrimitive {
    slot: Arc<VideoFrameSlot>,
    radius: f32,
    background: Color,
}

/// The texture holding the latest frame and the bind group sampling it.
struct FrameTexture {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

pub struct VideoPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    texture_format: wgpu::TextureFormat,
    frame: Option<FrameTexture>,
    /// Slot identity and generation of the uploaded frame.
    uploaded: Option<(u64, u64)>,
}

impl shader::Pipeline for VideoPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("azurose video"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("azurose video bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("azurose video pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("azurose video pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("azurose video sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("azurose video uniforms"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Frames are gamma-encoded RGB: an sRGB view decodes them when the target re-encodes.
        let texture_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        Self {
            pipeline,
            layout,
            sampler,
            uniforms,
            texture_format,
            frame: None,
            uploaded: None,
        }
    }
}

impl VideoPipeline {
    fn ensure_texture(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self
            .frame
            .as_ref()
            .is_some_and(|f| f.width == width && f.height == height)
        {
            return;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("azurose video frame"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.texture_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("azurose video bind group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.frame = Some(FrameTexture {
            texture,
            bind_group,
            width,
            height,
        });
        self.uploaded = None;
    }

    /// Copies the slot's frame into the texture unless that generation is already there.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, slot: &Arc<VideoFrameSlot>) {
        let identity = slot.id();
        let generation = slot.generation();
        if generation == 0 || self.uploaded == Some((identity, generation)) {
            return;
        }
        slot.with_frame(|frame, generation| {
            // A thumbnail from while the video was hidden: keep showing the last real frame
            // until a full-size one arrives (one frame interval after showing it again).
            if frame.is_empty() || frame.rendered_hidden() {
                return;
            }
            self.ensure_texture(device, frame.width(), frame.height());
            let Some(target) = &self.frame else {
                return;
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &target.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                frame.bytes(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(frame.stride() as u32),
                    rows_per_image: Some(frame.height()),
                },
                wgpu::Extent3d {
                    width: frame.width(),
                    height: frame.height(),
                    depth_or_array_layers: 1,
                },
            );
            self.uploaded = Some((identity, generation));
        });
    }
}

/// Aspect mismatch (relative) up to which the picture fills the surface, cropping a sliver,
/// instead of leaving hairline bars: the Fullscreen frame is sized to the video's aspect.
const FILL_TOLERANCE: f32 = 0.04;

/// The video rectangle (surface UV) for `frame` inside `surface`, keeping its aspect: it fills
/// the surface when the aspects nearly match, otherwise it fits inside it.
fn fit_rect(surface: (f32, f32), frame: (f32, f32)) -> [f32; 4] {
    if surface.0 <= 0.0 || surface.1 <= 0.0 || frame.0 <= 0.0 || frame.1 <= 0.0 {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let surface_aspect = surface.0 / surface.1;
    let frame_aspect = frame.0 / frame.1;
    let fill = (surface_aspect / frame_aspect - 1.0).abs() <= FILL_TOLERANCE;
    let scale = if fill {
        (surface.0 / frame.0).max(surface.1 / frame.1)
    } else {
        (surface.0 / frame.0).min(surface.1 / frame.1)
    };
    let w = frame.0 * scale / surface.0;
    let h = frame.1 * scale / surface.1;
    let x0 = (1.0 - w) * 0.5;
    let y0 = (1.0 - h) * 0.5;
    [x0, y0, x0 + w, y0 + h]
}

impl shader::Primitive for VideoPrimitive {
    type Pipeline = VideoPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let surface = (
            (bounds.width * scale).round().max(1.0),
            (bounds.height * scale).round().max(1.0),
        );
        self.slot
            .set_surface_size(surface.0 as u32, surface.1 as u32);
        pipeline.upload(device, queue, &self.slot);

        let identity = self.slot.id();
        let crop = self.slot.content_rect();
        // Nothing is drawn until the bar crop settled (the Fullscreen placeholder covers it).
        let shown = pipeline
            .uploaded
            .filter(|(id, _)| *id == identity && self.slot.ready_to_show())
            .and(pipeline.frame.as_ref());
        let (rect, has_frame) = match shown {
            Some(f) => (
                fit_rect(
                    surface,
                    (
                        f.width as f32 * (crop[2] - crop[0]),
                        f.height as f32 * (crop[3] - crop[1]),
                    ),
                ),
                1.0,
            ),
            None => ([0.0, 0.0, 1.0, 1.0], 0.0),
        };
        let bg = self.background;
        let values: [f32; 16] = [
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            surface.0,
            surface.1,
            self.radius * scale,
            has_frame,
            bg.r,
            bg.g,
            bg.b,
            bg.a,
            crop[0],
            crop[1],
            crop[2],
            crop[3],
        ];
        let mut bytes = [0u8; UNIFORM_BYTES as usize];
        for (chunk, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            chunk.copy_from_slice(&v.to_le_bytes());
        }
        queue.write_buffer(&pipeline.uniforms, 0, &bytes);
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(frame) = &pipeline.frame else {
            return true;
        };
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &frame.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::fit_rect;

    #[test]
    fn fit_rect_letterboxes_wide_video_in_a_square() {
        let r = fit_rect((560.0, 560.0), (1920.0, 1080.0));
        assert!((r[0] - 0.0).abs() < 1e-6 && (r[2] - 1.0).abs() < 1e-6);
        let h = r[3] - r[1];
        assert!((h - 0.5625).abs() < 1e-4);
        assert!((r[1] - (1.0 - 0.5625) / 2.0).abs() < 1e-4);
    }
}
