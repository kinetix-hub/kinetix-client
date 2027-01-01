// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;

use wgpu::util::DeviceExt as _;

use crate::RenderError;
use crate::atlas::Atlas;
use crate::draw_list::{DrawList, INSTANCE_BYTES};
use crate::geometry::Rect;
use crate::images::{self, Images};
use crate::text::{self, Fonts};
use crate::world::World;

const SNAPSHOT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The graphics card and what lives in it. Several windows share one.
pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    shader: wgpu::ShaderModule,
    group_layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    viewport: wgpu::Buffer,
    /// Grows with what the interface has shown.
    images: wgpu::Texture,
    letters: wgpu::Texture,
    quads: wgpu::Buffer,
}

/// What a frame shows.
pub struct Frame<'a> {
    /// The world and where it goes on this screen, behind the interface.
    pub world: Option<(&'a mut World, Rect)>,
    pub list: &'a DrawList,
    pub images: &'a mut Images,
    pub fonts: &'a mut Fonts,
}

/// A window of the system the interface is drawn on.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
}

/// A picture in memory, for tests and for looking at a window without opening it.
pub struct Snapshot {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha of each pixel.
    pub pixels: Vec<u8>,
}

impl Snapshot {
    pub fn save(&self, path: &Path) -> Result<(), RenderError> {
        let failed = |error: String| RenderError::Snapshot(error);
        let file = std::fs::File::create(path).map_err(|error| failed(error.to_string()))?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| failed(error.to_string()))?;
        writer.write_image_data(&self.pixels).map_err(|error| failed(error.to_string()))
    }
}

impl Gpu {
    /// `card` is part of the name of the card to use, for computers with more than one. `window` is the first window to
    /// draw on; without one, only snapshots work.
    pub fn new(
        backends: wgpu::Backends,
        card: Option<&str>,
        window: Option<wgpu::SurfaceTarget<'static>>,
    ) -> Result<(Self, Option<wgpu::Surface<'static>>), RenderError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = match window {
            Some(window) => {
                Some(instance.create_surface(window).map_err(|error| RenderError::Surface(error.to_string()))?)
            }
            None => None,
        };
        let adapter = match card {
            Some(card) => choose(&instance, backends, card, surface.as_ref())?,
            None => pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: surface.as_ref(),
                ..Default::default()
            }))
            .map_err(|error| RenderError::NoAdapter(error.to_string()))?,
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kinetix"),
            // The least every card of the last fifteen years has.
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|error| RenderError::Device(error.to_string()))?;

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let group_layout = group_layout(&device);
        let viewport = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("viewport"),
            contents: &[0; 16],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let images = images_texture(&device, images::STEP);
        let letters = texture(&device, (text::SIDE, text::SIDE), wgpu::TextureFormat::R8Unorm, "letters");
        let group = group(&device, &group_layout, &viewport, &images, &letters);
        let quads = quad_buffer(&device, 1024);
        let gpu =
            Self { instance, adapter, device, queue, shader, group_layout, group, viewport, images, letters, quads };
        Ok((gpu, surface))
    }

    /// Name of the card and of the system it is used through.
    pub fn description(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
    }

    pub fn screen(
        &self,
        surface: Option<wgpu::Surface<'static>>,
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Screen, RenderError> {
        let surface = match surface {
            Some(surface) => surface,
            None => self.instance.create_surface(window).map_err(|error| RenderError::Surface(error.to_string()))?,
        };
        let mut config = surface
            .get_default_config(&self.adapter, width.max(1), height.max(1))
            .ok_or_else(|| RenderError::Surface("the graphics card does not support it".into()))?;
        // Colors are mixed as the official client and web pages do, without converting them to light.
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&self.device, &config);
        let pipeline = self.pipeline(config.format);
        Ok(Screen { surface, config, pipeline })
    }

    /// Whether each picture waits for the screen, so that no half of one is seen.
    pub fn wait_for_screen(&self, screen: &mut Screen, waits: bool) {
        let mode = if waits { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
        if screen.config.present_mode != mode {
            screen.config.present_mode = mode;
            screen.surface.configure(&self.device, &screen.config);
        }
    }

    pub fn resize(&self, screen: &mut Screen, width: u32, height: u32) {
        screen.config.width = width.max(1);
        screen.config.height = height.max(1);
        screen.surface.configure(&self.device, &screen.config);
    }

    /// Shows a frame. Returns false when the window could not take it now and it must be drawn again.
    pub fn show(&mut self, screen: &Screen, content: Frame<'_>) -> bool {
        let frame = match screen.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Occluded => return true,
            _ => {
                screen.surface.configure(&self.device, &screen.config);
                return false;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (screen.config.width, screen.config.height);
        let encoder = self.encode(&screen.pipeline, screen.config.format, &view, size, content);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }

    pub fn snapshot(&mut self, content: Frame<'_>, width: u32, height: u32) -> Result<Snapshot, RenderError> {
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snapshot"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SNAPSHOT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let pipeline = self.pipeline(SNAPSHOT_FORMAT);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.encode(&pipeline, SNAPSHOT_FORMAT, &view, (width, height), content);
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            target.size(),
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| RenderError::Snapshot(error.to_string()))?;
        let mapped = slice.get_mapped_range().map_err(|error| RenderError::Snapshot(error.to_string()))?;
        let pixels =
            mapped.chunks(row as usize).flat_map(|line| line.iter().take(width as usize * 4)).copied().collect();
        Ok(Snapshot { width, height, pixels })
    }

    fn encode(
        &mut self,
        pipeline: &wgpu::RenderPipeline,
        format: wgpu::TextureFormat,
        view: &wgpu::TextureView,
        size: (u32, u32),
        content: Frame<'_>,
    ) -> wgpu::CommandEncoder {
        let Frame { mut world, list, images, fonts } = content;
        self.make_room(images.atlas.used());
        self.upload(&self.images, &mut images.atlas, 4);
        self.upload(&self.letters, &mut fonts.atlas, 1);
        let mut screen = [0; 16];
        let sizes = [size.0 as f32, size.1 as f32].map(f32::to_ne_bytes);
        screen[..8].copy_from_slice(sizes.as_flattened());
        self.queue.write_buffer(&self.viewport, 0, &screen);
        if self.quads.size() < list.bytes.len() as u64 {
            self.quads = quad_buffer(&self.device, list.len().next_power_of_two());
        }
        self.queue.write_buffer(&self.quads, 0, &list.bytes);

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if let Some((world, target)) = &mut world {
            world.encode(&self.device, &self.queue, &mut encoder, size, *target);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        let world = world.filter(|(_, target)| !target.is_empty());
        let (all, behind) = (list.len() as u32, if world.is_some() { list.behind as u32 } else { 0 });
        let draw = |pass: &mut wgpu::RenderPass<'_>, quads: std::ops::Range<u32>| {
            if !quads.is_empty() {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, self.quads.slice(..));
                pass.draw(0..4, quads);
            }
        };
        draw(&mut pass, 0..behind);
        if let Some((world, _)) = world {
            world.enlarge(&self.device, &mut pass, format);
        }
        draw(&mut pass, behind..all);
        drop(pass);
        encoder
    }

    /// More height for the images, with the ones that are already there.
    fn make_room(&mut self, used: u32) {
        let highest = images::SIZE.1.min(self.device.limits().max_texture_dimension_2d);
        let height = used.next_multiple_of(images::STEP).min(highest);
        if height <= self.images.height() {
            return;
        }
        let larger = images_texture(&self.device, height);
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(self.images.as_image_copy(), larger.as_image_copy(), self.images.size());
        self.queue.submit([encoder.finish()]);
        self.images = larger;
        self.group = group(&self.device, &self.group_layout, &self.viewport, &self.images, &self.letters);
    }

    fn upload(&self, texture: &wgpu::Texture, atlas: &mut Atlas, bytes_per_pixel: u32) {
        for part in atlas.pending.drain(..) {
            if part.y + part.height > texture.height() {
                continue; // Too low for this card: it stays empty.
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: part.x, y: part.y, z: 0 },
                    ..texture.as_image_copy()
                },
                &part.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(part.width * bytes_per_pixel),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width: part.width, height: part.height, depth_or_array_layers: 1 },
            );
        }
    }

    fn pipeline(&self, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("interface"),
            bind_group_layouts: &[Some(&self.group_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Unorm8x4
        ];
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("interface"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn choose(
    instance: &wgpu::Instance,
    backends: wgpu::Backends,
    card: &str,
    surface: Option<&wgpu::Surface>,
) -> Result<wgpu::Adapter, RenderError> {
    let all = pollster::block_on(instance.enumerate_adapters(backends));
    let name = |adapter: &wgpu::Adapter| adapter.get_info().name;
    let names: Vec<_> = all.iter().map(name).collect();
    all.into_iter()
        .filter(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)))
        .find(|adapter| name(adapter).to_lowercase().contains(&card.to_lowercase()))
        .ok_or_else(|| RenderError::NoAdapter(format!("none named '{card}' among: {}", names.join(", "))))
}

fn group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let viewport = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("interface"),
        entries: &[viewport, texture(1), texture(2)],
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    viewport: &wgpu::Buffer,
    images: &wgpu::Texture,
    letters: &wgpu::Texture,
) -> wgpu::BindGroup {
    let images = images.create_view(&wgpu::TextureViewDescriptor::default());
    let letters = letters.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("interface"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: viewport.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&images) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&letters) },
        ],
    })
}

fn images_texture(device: &wgpu::Device, height: u32) -> wgpu::Texture {
    texture(device, (images::SIZE.0, height), wgpu::TextureFormat::Rgba8Unorm, "images")
}

fn texture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn quad_buffer(device: &wgpu::Device, quads: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("quads"),
        size: (quads * INSTANCE_BYTES) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
