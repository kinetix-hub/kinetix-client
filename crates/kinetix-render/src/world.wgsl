// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

struct Sizes {
    // Pixels of the world that are seen.
    seen: vec2<f32>,
    screen: vec2<f32>,
    // Where the world goes on the screen.
    place: vec4<f32>,
    // The part of the first pixel that is out of the screen.
    shift: vec2<f32>,
    // Pixels of the picture for each one of the world.
    zoom: f32,
    // How it is enlarged, by its number in `Smoothing`.
    smoothing: f32,
    // Where the first tile of the light begins, in pixels of the world, and how large each one is.
    light: vec4<f32>,
    // The colors that whole sprites can be mixed with, and how much of each.
    tints: array<vec4<f32>, 3>,
    palette: array<vec4<f32>, 133>,
}

@group(0) @binding(0) var<uniform> sizes: Sizes;
@group(0) @binding(1) var sprites: texture_2d_array<f32>;
@group(0) @binding(2) var world: texture_2d<f32>;
@group(0) @binding(3) var lights: texture_2d<f32>;

struct Pixel {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

struct SpritePixel {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    // The layer of the sprite and the one of its mask, which is less than zero when it has none.
    @location(1) @interpolate(flat) layers: vec2<i32>,
    // From the sprite to its mask.
    @location(2) @interpolate(flat) to_mask: vec2<i32>,
    @location(3) @interpolate(flat) colors: vec4<u32>,
    // One more than the place in `tints`; zero for none.
    @location(4) @interpolate(flat) tint: u32,
}

fn corner(index: u32) -> vec2<f32> {
    return vec2<f32>(f32(index & 1u), f32(index >> 1u));
}

fn position(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(place.x / size.x * 2.0 - 1.0, 1.0 - place.y / size.y * 2.0, 0.0, 1.0);
}

@vertex
fn sprite_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec2<i32>,
    @location(1) source: vec2<u32>,
    // Width, height, layer with the tint in its two highest bits, and one more than the layer of the mask.
    @location(2) shape: vec4<u32>,
    @location(3) mask: vec2<u32>,
    @location(4) colors: vec4<u32>,
) -> SpritePixel {
    let inside = corner(index) * vec2<f32>(shape.xy);
    var pixel: SpritePixel;
    // Places are in parts of sixteen. All stop at a pixel of the picture; a little more than half, because halves are
    // common and must always go to the same side.
    let at = floor((vec2<f32>(place) / 16.0 - sizes.shift) * sizes.zoom + 0.51) / sizes.zoom;
    pixel.position = position(at + inside, sizes.seen);
    pixel.at = vec2<f32>(source) + inside;
    pixel.layers = vec2<i32>(i32(shape.z & 63u), i32(shape.w) - 1);
    pixel.tint = shape.z >> 6u;
    pixel.to_mask = vec2<i32>(mask) - vec2<i32>(source);
    pixel.colors = colors;
    return pixel;
}

fn tinted(color: vec4<f32>, number: u32) -> vec4<f32> {
    if number == 0u {
        return color;
    }
    let tint = sizes.tints[min(number, 3u) - 1u];
    return vec4<f32>(mix(color.rgb, tint.rgb * color.a, tint.a), color.a);
}

// The colors are already multiplied by the alpha.
@fragment
fn sprite_fragment(pixel: SpritePixel) -> @location(0) vec4<f32> {
    let at = vec2<i32>(floor(pixel.at));
    let color = textureLoad(sprites, at, pixel.layers.x, 0);
    if pixel.layers.y < 0 {
        // Without a mask, the first one says how much is seen.
        return tinted(color, pixel.tint) * (f32(pixel.colors.x) / 255.0);
    }
    let mask = textureLoad(sprites, at + pixel.to_mask, pixel.layers.y, 0) > vec4<f32>(0.5);
    var paint = vec4<f32>(1.0);
    if mask.r && mask.g && !mask.b {
        paint = sizes.palette[min(pixel.colors.x, 132u)];
    } else if mask.r && !mask.g && !mask.b {
        paint = sizes.palette[min(pixel.colors.y, 132u)];
    } else if mask.g && !mask.r && !mask.b {
        paint = sizes.palette[min(pixel.colors.z, 132u)];
    } else if mask.b && !mask.r && !mask.g {
        paint = sizes.palette[min(pixel.colors.w, 132u)];
    }
    return tinted(color * paint, pixel.tint);
}

@vertex
fn light_vertex(@builtin(vertex_index) index: u32) -> Pixel {
    var pixel: Pixel;
    let at = corner(index) * sizes.seen;
    pixel.position = position(at, sizes.seen);
    pixel.at = (at + sizes.shift - sizes.light.xy) / sizes.light.z;
    return pixel;
}

fn light_at(tile: vec2<f32>) -> vec4<f32> {
    let last = vec2<f32>(textureDimensions(lights)) - 1.0;
    return textureLoad(lights, vec2<i32>(clamp(tile, vec2<f32>(0.0), last)), 0);
}

// Each tile has its light in the middle, and it goes little by little to the one of the next.
@fragment
fn light_fragment(pixel: Pixel) -> @location(0) vec4<f32> {
    let centered = pixel.at - 0.5;
    let base = floor(centered);
    let mixing = centered - base;
    let top = mix(light_at(base), light_at(base + vec2<f32>(1.0, 0.0)), mixing.x);
    let bottom = mix(light_at(base + vec2<f32>(0.0, 1.0)), light_at(base + vec2<f32>(1.0, 1.0)), mixing.x);
    return vec4<f32>(mix(top, bottom, mixing.y).rgb, 1.0);
}

@vertex
fn enlarge_vertex(@builtin(vertex_index) index: u32) -> Pixel {
    var pixel: Pixel;
    pixel.position = position(sizes.place.xy + corner(index) * sizes.place.zw, sizes.screen);
    pixel.at = corner(index) * sizes.seen * sizes.zoom;
    return pixel;
}

fn world_pixel(at: vec2<f32>) -> vec4<f32> {
    return textureLoad(world, vec2<i32>(clamp(at, vec2<f32>(0.0), sizes.seen * sizes.zoom - 1.0)), 0);
}

// The pixels of the world are larger in the picture: the middle of each one is read.
fn smooth_pixel(at: vec2<f32>) -> vec4<f32> {
    let centered = at - 0.5;
    let base = floor(centered);
    let mixing = centered - base;
    let first = (base + 0.5) * sizes.zoom;
    let next = first + sizes.zoom;
    let top = mix(world_pixel(first), world_pixel(vec2<f32>(next.x, first.y)), mixing.x);
    let bottom = mix(world_pixel(vec2<f32>(first.x, next.y)), world_pixel(next), mixing.x);
    return mix(top, bottom, mixing.y);
}

// Sharp at any size: only the screen pixels that fall between two pixels of the picture are mixed. When the player wants
// it smooth, all of them are, and between the pixels of the world.
@fragment
fn enlarge_fragment(pixel: Pixel) -> @location(0) vec4<f32> {
    if sizes.smoothing < 0.5 {
        return world_pixel(floor(pixel.at));
    }
    if sizes.smoothing < 1.5 {
        return smooth_pixel(pixel.at / sizes.zoom);
    }
    let scale = max(sizes.place.zw / (sizes.seen * sizes.zoom), vec2<f32>(1.0));
    let centered = pixel.at - 0.5;
    let base = floor(centered);
    let mixing = clamp((centered - base - 0.5) * scale + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let top = mix(world_pixel(base), world_pixel(base + vec2<f32>(1.0, 0.0)), mixing.x);
    let bottom = mix(world_pixel(base + vec2<f32>(0.0, 1.0)), world_pixel(base + vec2<f32>(1.0, 1.0)), mixing.x);
    return mix(top, bottom, mixing.y);
}
