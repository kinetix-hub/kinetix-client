// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use wgpu::util::DeviceExt as _;

use crate::geometry::{Point, Rect};
use crate::sprites::{LAYER_BYTES, LAYER_SIDE, SpritePlace, Sprites};

/// Bytes of one sprite in the list; the order is the one of `world.wgsl`.
const SPRITE_BYTES: usize = 20;
/// Colors that sprites can be painted with.
pub const PALETTE: usize = 133;
/// Bytes of the numbers that change with the frame, before the palette.
const SIZES_BYTES: usize = 64 + TINTS * 16;
/// Colors that whole sprites can be mixed with at the same time.
pub const TINTS: usize = 3;
/// Where the tint is in the byte of the layer.
const TINT_SHIFT: u8 = 6;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Parts of a pixel that places are told in.
const PARTS: f32 = 16.0;
/// The picture has at most this many pixels, to each side, for a pixel of the world.
const MOST_ZOOM: u32 = 3;

/// The colors of a sprite, which its mask says where to put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint {
    /// As large as the sprite: yellow, red, green and blue for the four colors, in this order.
    pub mask: SpritePlace,
    /// Places in the palette.
    pub colors: [u8; 4],
}

/// How much light there is on each tile. The picture is multiplied by it, and it changes softly from tile to tile.
#[derive(Debug, Clone, Default)]
pub struct LightMap {
    /// Line by line. Without any, the world is seen as it is.
    pub colors: Vec<[u8; 4]>,
    pub columns: u32,
    /// Where the first tile begins, in pixels of the world.
    pub corner: Point,
    /// Pixels of the world in each tile.
    pub tile: f32,
}

/// How the picture of the world is enlarged onto the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Smoothing {
    /// Each pixel of the screen has the color of one of the picture.
    None,
    /// Pixels go little by little from one to the next.
    Smooth,
    /// Only the pixels of the screen that fall between two of the picture are mixed.
    #[default]
    Retro,
}

/// The game world: sprites drawn in a small picture, two or three times their size, which is then enlarged once onto the
/// screen. Everything stops at a pixel of the picture, so what goes along with the camera does not tremble on the
/// screen. The cost of a frame does not follow the size of the window, and what is on the card has a limit. Several windows can show the
/// same world: the small picture is drawn once and each one enlarges it to its own size.
pub struct World {
    pub sprites: Sprites,
    pub light: LightMap,
    /// The colors for [`Paint`]. It goes to the card when the first picture is drawn.
    pub palette: [[u8; 3]; PALETTE],
    /// Red, green, blue and how much of it, from zero to one. A change is seen with the next list.
    pub tints: [[f32; 4]; TINTS],
    /// Which of them the next sprites have, until it is changed.
    pub tint: Option<u8>,
    /// How much of the next sprites is seen, from zero to one, until it is changed. Not for the ones with a [`Paint`].
    pub opacity: f32,
    /// Pixels of the world that are seen.
    seen: (u32, u32),
    /// Pixels of the picture for each one of the world. It only grows, so that windows of two sizes do not fight.
    zoom: u32,
    /// Part of the first pixel that is already out of the screen, from zero to one.
    pub shift: Point,
    pub smoothing: Smoothing,
    /// The one of the small picture.
    drawn_shift: Point,
    list: Vec<u8>,
    /// The small picture no longer shows the list.
    changed: bool,
    card: Option<Card>,
}

impl World {
    pub fn new(width: u32, height: u32, most_layers: u8) -> Self {
        Self {
            sprites: Sprites::new(most_layers),
            light: LightMap::default(),
            palette: [[255; 3]; PALETTE],
            tints: [[0.0; 4]; TINTS],
            tint: None,
            opacity: 1.0,
            seen: (width.max(1), height.max(1)),
            zoom: 1,
            shift: Point::default(),
            smoothing: Smoothing::default(),
            drawn_shift: Point::default(),
            list: Vec::new(),
            changed: true,
            card: None,
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.changed = true;
    }

    /// Adds a sprite over the others. Sprites outside the picture are left out.
    pub fn draw(&mut self, place: SpritePlace, x: f32, y: f32) {
        self.paint(place, None, x, y);
    }

    /// The same, with its own colors. A mask of another size is not used.
    pub fn paint(&mut self, place: SpritePlace, paint: Option<Paint>, x: f32, y: f32) {
        // With room for the shift.
        let inside = |at: f32, size: u8, side: u32| at + f32::from(size) > 0.0 && at < (side + 1) as f32;
        if !inside(x, place.width, self.seen.0) || !inside(y, place.height, self.seen.1) {
            return;
        }
        let (x, y) = ((x * PARTS).round() as i16, (y * PARTS).round() as i16);
        let halves = [x.to_ne_bytes(), y.to_ne_bytes(), place.x.to_ne_bytes(), place.y.to_ne_bytes()];
        self.changed = true;
        self.list.extend_from_slice(halves.as_flattened());
        let tint = self.tint.filter(|&tint| usize::from(tint) < TINTS).map_or(0, |tint| tint + 1);
        self.list.extend_from_slice(&[place.width, place.height, place.layer | tint << TINT_SHIFT]);
        let same = |paint: &Paint| (paint.mask.width, paint.mask.height) == (place.width, place.height);
        // The layer of the mask counts from one; zero is a sprite with its own colors, which says there how much is seen.
        let opacity = (self.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let (layer, x, y, colors) = paint.filter(same).map_or((0, 0, 0, [opacity, 0, 0, 0]), |paint| {
            (paint.mask.layer + 1, paint.mask.x, paint.mask.y, paint.colors)
        });
        self.list.push(layer);
        self.list.extend_from_slice([x.to_ne_bytes(), y.to_ne_bytes()].as_flattened());
        self.list.extend_from_slice(&colors);
    }

    /// Sprites in the list.
    pub fn len(&self) -> usize {
        self.list.len() / SPRITE_BYTES
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Bytes of the graphics card in use by the world.
    pub fn card_bytes(&self) -> u64 {
        let picture = u64::from(self.seen.0) * u64::from(self.seen.1) * u64::from(self.zoom).pow(2) * 4;
        self.card.as_ref().map_or(0, |card| card.layers() * LAYER_BYTES + picture + card.list.size())
    }

    /// Draws the small picture, if it changed. [`Self::enlarge`] puts it on the screen in a later pass.
    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        screen: (u32, u32),
        target: Rect,
    ) {
        let seen = (self.seen.0 as f32, self.seen.1 as f32);
        let zoom = (target.width / seen.0).max(target.height / seen.1).ceil().clamp(1.0, MOST_ZOOM as f32) as u32;
        if zoom > self.zoom {
            self.zoom = zoom;
            self.changed = true;
        }
        let card = self.card.get_or_insert_with(|| Card::new(device, &self.palette));
        card.fit_picture(device, (self.seen.0 * self.zoom, self.seen.1 * self.zoom));
        card.make_room(device, queue, self.sprites.layers());
        card.upload(queue, &mut self.sprites);
        let zoom = self.zoom as f32;
        let stop = |shift: f32| (shift * zoom).round() / zoom;
        let shift = Point { x: stop(self.shift.x), y: stop(self.shift.y) };
        self.changed |= std::mem::replace(&mut self.drawn_shift, shift) != shift;
        let numbers = [
            [seen.0, seen.1, screen.0 as f32, screen.1 as f32],
            [target.x, target.y, target.width, target.height],
            [shift.x, shift.y, zoom, f32::from(self.smoothing as u8)],
            [self.light.corner.x, self.light.corner.y, self.light.tile.max(1.0), 0.0],
        ];
        let numbers = numbers.as_flattened().iter().chain(self.tints.as_flattened());
        let bytes: Vec<u8> = numbers.flat_map(|number| number.to_ne_bytes()).collect();
        queue.write_buffer(&card.sizes, 0, &bytes);
        if !std::mem::take(&mut self.changed) {
            return;
        }
        if card.list.size() < self.list.len() as u64 {
            card.list = list_buffer(device, (self.list.len() / SPRITE_BYTES).next_power_of_two());
        }
        queue.write_buffer(&card.list, 0, &self.list);
        let lines = card.upload_light(device, queue, &self.light);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &card.picture,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&card.draw);
        pass.set_bind_group(0, &card.sprites_group, &[]);
        pass.set_vertex_buffer(0, card.list.slice(..));
        pass.draw(0..4, 0..(self.list.len() / SPRITE_BYTES) as u32);
        if lines > 0 {
            pass.set_pipeline(&card.darken);
            pass.set_bind_group(0, &card.light_group, &[]);
            pass.draw(0..4, 0..1);
        }
    }

    /// Must come after [`Self::encode`] for the same screen, which says where.
    pub(crate) fn enlarge(
        &mut self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
    ) {
        let Some(card) = self.card.as_mut() else {
            return;
        };
        if card.enlarge.as_ref().is_none_or(|(known, _)| *known != format) {
            card.enlarge = Some((format, pipeline(device, &card.shader, "enlarge", &[], format, OVER)));
            card.picture_group = None;
        }
        let Some((_, pipeline)) = &card.enlarge else { return };
        let group = card.picture_group.get_or_insert_with(|| group(device, pipeline, &card.sizes, 2, &card.picture));
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &*group, &[]);
        pass.draw(0..4, 0..1);
    }
}

/// What the world has on the graphics card.
struct Card {
    shader: wgpu::ShaderModule,
    draw: wgpu::RenderPipeline,
    darken: wgpu::RenderPipeline,
    /// For the format of the screen.
    enlarge: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    sizes: wgpu::Buffer,
    sprites: wgpu::Texture,
    sprites_group: wgpu::BindGroup,
    picture: wgpu::TextureView,
    picture_size: (u32, u32),
    picture_group: Option<wgpu::BindGroup>,
    light: wgpu::Texture,
    light_group: wgpu::BindGroup,
    list: wgpu::Buffer,
}

impl Card {
    fn new(device: &wgpu::Device, palette: &[[u8; 3]; PALETTE]) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("world.wgsl"));
        let attributes =
            wgpu::vertex_attr_array![0 => Sint16x2, 1 => Uint16x2, 2 => Uint8x4, 3 => Uint16x2, 4 => Uint8x4];
        let list = wgpu::VertexBufferLayout {
            array_stride: SPRITE_BYTES as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        };
        let draw = pipeline(device, &shader, "sprite", &[Some(list)], FORMAT, OVER);
        let darken = pipeline(device, &shader, "light", &[], FORMAT, MULTIPLY);
        let colors = palette.iter().flat_map(|[red, green, blue]| [*red, *green, *blue, 255]);
        let colors = colors.flat_map(|channel| (f32::from(channel) / 255.0).to_ne_bytes());
        let contents: Vec<u8> = std::iter::repeat_n(0, SIZES_BYTES).chain(colors).collect();
        let sizes = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world sizes"),
            contents: &contents,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sprites = sprite_texture(device, 1);
        let sprites_group = sprites_group(device, &draw, &sizes, &sprites);
        let picture = picture(device, (1, 1));
        let picture_size = (1, 1);
        let light = light_texture(device, (1, 1));
        let light_group = light_group(device, &darken, &sizes, &light);
        let list = list_buffer(device, 2048);
        Self {
            shader,
            draw,
            darken,
            enlarge: None,
            sizes,
            sprites,
            sprites_group,
            picture,
            picture_size,
            picture_group: None,
            light,
            light_group,
            list,
        }
    }

    fn layers(&self) -> u64 {
        u64::from(self.sprites.depth_or_array_layers())
    }

    fn fit_picture(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.picture_size != size {
            (self.picture, self.picture_size, self.picture_group) = (picture(device, size), size, None);
        }
    }

    /// Changes to a larger texture when the sprites need more layers, taking along what was there.
    fn make_room(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layers: u32) {
        let before = self.sprites.size();
        if before.depth_or_array_layers >= layers {
            return;
        }
        let larger = sprite_texture(device, layers);
        // Sent now, because new sprites are written before the commands of the frame and the copy would erase them.
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(self.sprites.as_image_copy(), larger.as_image_copy(), before);
        queue.submit([encoder.finish()]);
        self.sprites_group = sprites_group(device, &self.draw, &self.sizes, &larger);
        self.sprites = larger;
    }

    /// Returns how many lines there are.
    fn upload_light(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, light: &LightMap) -> u32 {
        let lines = (light.colors.len() as u32).checked_div(light.columns).unwrap_or(0);
        let most = device.limits().max_texture_dimension_2d;
        if lines == 0 || lines > most || light.columns > most {
            return 0;
        }
        if (self.light.width(), self.light.height()) != (light.columns, lines) {
            self.light = light_texture(device, (light.columns, lines));
            self.light_group = light_group(device, &self.darken, &self.sizes, &self.light);
        }
        queue.write_texture(
            self.light.as_image_copy(),
            light.colors.as_flattened(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(light.columns * 4), rows_per_image: None },
            self.light.size(),
        );
        lines
    }

    fn upload(&self, queue: &wgpu::Queue, sprites: &mut Sprites) {
        for part in sprites.pending.drain(..) {
            let place = part.place;
            let [x, y, z] = [place.x, place.y, place.layer.into()].map(u32::from);
            let (width, height) = (u32::from(place.width), u32::from(place.height));
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z }, ..self.sprites.as_image_copy() },
                &part.pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
    }
}

const TEXTURE: wgpu::TextureDescriptor<'static> = wgpu::TextureDescriptor {
    label: None,
    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: FORMAT,
    usage: wgpu::TextureUsages::TEXTURE_BINDING,
    view_formats: &[],
    texture_binding_view_dimension: None,
};

fn picture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("world"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ..TEXTURE
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn light_texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("light"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        ..TEXTURE
    })
}

fn light_group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    sizes: &wgpu::Buffer,
    light: &wgpu::Texture,
) -> wgpu::BindGroup {
    group(device, pipeline, sizes, 3, &light.create_view(&wgpu::TextureViewDescriptor::default()))
}

fn sprite_texture(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sprites"),
        size: wgpu::Extent3d {
            width: LAYER_SIDE,
            height: LAYER_SIDE,
            // OpenGL takes one layer for a simple texture and six for a cube, so only two, four, eight...
            depth_or_array_layers: layers.next_power_of_two().max(2),
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..TEXTURE
    })
}

fn sprites_group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    sizes: &wgpu::Buffer,
    sprites: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = sprites.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    group(device, pipeline, sizes, 1, &view)
}

fn group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    sizes: &wgpu::Buffer,
    binding: u32,
    texture: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("world"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: sizes.as_entire_binding() },
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(texture) },
        ],
    })
}

const OVER: wgpu::BlendState = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
const MULTIPLY: wgpu::BlendState = {
    let part = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Dst,
        dst_factor: wgpu::BlendFactor::Zero,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState { color: part, alpha: part }
};

/// `name` is the one of the two functions in `world.wgsl`, `<name>_vertex` and `<name>_fragment`.
fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    name: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(name),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(&format!("{name}_vertex")),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(&format!("{name}_fragment")),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn list_buffer(device: &wgpu::Device, sprites: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("world list"),
        size: (sprites * SPRITE_BYTES) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrawList, Fonts, Frame, Gpu, Images};

    /// Sprites that arrive in the frame in which the texture grows must not be lost.
    #[test]
    fn nothing_disappears_when_the_texture_grows() {
        // A computer without a graphics card, such as the one that checks the project, cannot run it.
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(64, 64, 4);
        let target = Rect::new(0.0, 0.0, 64.0, 64.0);
        // The second frame needs a third layer, and most of what it brings still goes into the first two.
        for (sprites, looked_at) in [(0..10, [0, 9]), (10..2500, [9, 10]), (2500..2501, [2499, 2500])] {
            world.sprites.next_frame();
            for id in sprites {
                assert!(world.sprites.insert(id, 64, 64, [id as u8, 100, (id >> 8) as u8, 255].repeat(64 * 64)));
            }
            for id in looked_at {
                world.clear();
                let place = world.sprites.place(id).unwrap();
                world.draw(place, 0.0, 0.0);
                let frame =
                    Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
                let picture = gpu.snapshot(frame, 64, 64).unwrap();
                assert_eq!(picture.pixels[..4], [id as u8, 100, (id >> 8) as u8, 255], "sprite {id}");
            }
        }
    }

    /// Half a pixel of the world is a pixel of the screen when it is seen twice as large, and stays sharp.
    #[test]
    fn the_camera_moves_by_pixels_of_the_screen() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(32, 32, 1);
        let target = Rect::new(0.0, 0.0, 64.0, 64.0);
        let line: Vec<u8> = (0..32).flat_map(|x| if x < 10 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        world.sprites.insert(1, 32, 32, line.repeat(32));
        let place = world.sprites.place(1).unwrap();
        world.draw(place, 0.0, 0.0);
        for (shift, edge) in [(0.0, 20), (0.5, 19), (0.6, 19), (0.99, 18)] {
            world.shift.x = shift;
            let frame =
                Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
            let picture = gpu.snapshot(frame, 64, 64).unwrap();
            let pixel = |x: usize| picture.pixels[x * 4..x * 4 + 3].to_vec();
            assert_eq!((pixel(edge - 1), pixel(edge)), (vec![255, 0, 0], vec![0, 0, 255]), "moved {shift}");
        }
    }

    /// Who the camera follows is at a part of a pixel, the same as the camera, and stays where it was on the screen.
    #[test]
    fn who_goes_with_the_camera_does_not_tremble() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        for side in [50.0, 100.0, 147.0] {
            let mut world = World::new(64, 64, 1);
            let target = Rect::new(0.0, 0.0, side, side);
            world.sprites.insert(1, 32, 32, [255, 0, 0, 255].repeat(32 * 32));
            let place = world.sprites.place(1).unwrap();
            let mut first = None;
            for part in 0..16 {
                world.shift = Point { x: part as f32 / 16.0, y: 0.0 };
                world.clear();
                world.draw(place, 12.0 + world.shift.x, 12.0);
                let frame =
                    Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
                let picture = gpu.snapshot(frame, 150, 150).unwrap().pixels;
                assert!(*first.get_or_insert_with(|| picture.clone()) == picture, "{part}/16 in {side}");
            }
        }
    }

    /// Yellow, red, green and blue of the mask become the four colors, and the rest stays as it is.
    #[test]
    fn a_mask_says_where_the_colors_go() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(32, 32, 1);
        for (color, seen) in world.palette.iter_mut().zip([[255, 0, 0], [0, 255, 0], [0, 0, 255], [51, 102, 204]]) {
            *color = seen;
        }
        let mask =
            [[255, 255, 0, 255], [255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [0; 4], [0; 4], [0; 4], [0; 4]];
        world.sprites.insert(1, 32, 32, [200, 200, 200, 255].repeat(32 * 32));
        world.sprites.insert(2, 32, 32, mask.repeat(4 * 32).concat());
        let [place, mask] = [1, 2].map(|id| world.sprites.place(id).unwrap());
        world.paint(place, Some(Paint { mask, colors: [3, 2, 1, 0] }), 0.0, 0.0);
        let target = Rect::new(0.0, 0.0, 32.0, 32.0);
        let frame = Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
        let picture = gpu.snapshot(frame, 32, 32).unwrap();
        let seen: Vec<_> = picture.pixels.chunks(4).take(5).map(|pixel| pixel[..3].to_vec()).collect();
        assert_eq!(seen, [[40, 80, 160], [0, 0, 200], [0, 200, 0], [200, 0, 0], [200, 200, 200]]);
    }

    #[test]
    fn what_is_seen_in_part_lets_the_rest_through() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(64, 32, 1);
        world.sprites.insert(1, 32, 32, [0, 100, 200, 255].repeat(32 * 32));
        world.sprites.insert(2, 32, 32, [200, 0, 0, 255].repeat(32 * 32));
        let [below, over] = [1, 2].map(|id| world.sprites.place(id).unwrap());
        world.draw(below, 0.0, 0.0);
        world.opacity = 0.5;
        world.draw(over, 0.0, 0.0);
        world.opacity = 1.0;
        world.draw(over, 32.0, 0.0);
        let target = Rect::new(0.0, 0.0, 64.0, 32.0);
        let frame = Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
        let picture = gpu.snapshot(frame, 64, 32).unwrap();
        let seen = [10, 50].map(|x| picture.pixels[x * 4..x * 4 + 3].to_vec());
        assert!(seen[0].iter().zip([100, 50, 100]).all(|(one, other)| one.abs_diff(other) < 3), "{seen:?}");
        assert_eq!(seen[1], [200, 0, 0]);
    }

    /// Two parts of the tint for each three of the sprite, and nothing where the sprite has nothing.
    #[test]
    fn a_tint_only_reaches_the_sprites_that_have_it() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(64, 32, 1);
        world.tints[1] = [1.0, 0.0, 0.0, 0.4];
        let line = [[0, 100, 200, 255].repeat(16), [0; 4].repeat(16)].concat();
        world.sprites.insert(1, 32, 32, line.repeat(32));
        let place = world.sprites.place(1).unwrap();
        world.tint = Some(1);
        world.draw(place, 0.0, 0.0);
        world.tint = None;
        world.draw(place, 32.0, 0.0);
        let target = Rect::new(0.0, 0.0, 64.0, 32.0);
        let frame = Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
        let picture = gpu.snapshot(frame, 64, 32).unwrap();
        let seen = [0, 20, 32, 52].map(|x| picture.pixels[x * 4..x * 4 + 3].to_vec());
        assert_eq!(seen, [[102, 60, 120], [0, 0, 0], [0, 100, 200], [0, 0, 0]]);
    }

    /// The middle of a tile has its light, and half way to the next one there is half of each.
    #[test]
    fn light_darkens_the_world_softly() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(64, 32, 1);
        world.sprites.insert(1, 64, 32, [200, 100, 50, 255].repeat(64 * 32));
        let place = world.sprites.place(1).unwrap();
        world.draw(place, 0.0, 0.0);
        let target = Rect::new(0.0, 0.0, 64.0, 32.0);
        let mut pixels = |world: &mut World| {
            world.changed = true;
            let frame = Frame { world: Some((world, target)), list: &list, images: &mut images, fonts: &mut fonts };
            let picture = gpu.snapshot(frame, 64, 32).unwrap();
            [0, 16, 32, 48, 63].map(|x| picture.pixels[(16 * 64 + x) * 4])
        };
        assert_eq!(pixels(&mut world), [200; 5]);
        let colors = vec![[0, 0, 0, 255], [255, 255, 255, 255]];
        world.light = LightMap { colors, columns: 2, corner: Point::default(), tile: 32.0 };
        let [first, dark, half, light, last] = pixels(&mut world);
        assert!(first == 0 && dark < 8 && (96..108).contains(&half) && light > 196 && last == 200);
    }

    /// Each window has its own size, and none keeps an old picture when the world changes.
    #[test]
    fn two_windows_show_the_same_world() {
        let Ok((mut gpu, _)) = Gpu::new(wgpu::Backends::all(), None, None) else { return };
        let (mut images, mut fonts, list) =
            (Images::new(std::path::PathBuf::new()), Fonts::load(&[]), DrawList::default());
        let mut world = World::new(32, 32, 1);
        let colors = [[255, 0, 0, 255], [0, 0, 255, 255]];
        for (id, color) in (0..).zip(colors) {
            world.sprites.insert(id, 32, 32, color.repeat(32 * 32));
        }
        for (id, color) in (0..).zip(colors) {
            world.clear();
            let place = world.sprites.place(id).unwrap();
            world.draw(place, 0.0, 0.0);
            for (side, target) in [(100, Rect::new(10.0, 10.0, 80.0, 80.0)), (40, Rect::new(0.0, 0.0, 32.0, 32.0))] {
                let frame =
                    Frame { world: Some((&mut world, target)), list: &list, images: &mut images, fonts: &mut fonts };
                let picture = gpu.snapshot(frame, side, side).unwrap();
                let shown = picture.pixels.chunks(4).filter(|pixel| **pixel == color).count();
                assert_eq!(shown as f32, target.width * target.height, "sprite {id}, window of {side}");
            }
        }
    }
}
