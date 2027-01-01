// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

struct Screen {
    size: vec2<f32>,
    unused: vec2<f32>,
}

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var images: texture_2d<f32>;
@group(0) @binding(2) var letters: texture_2d<f32>;

struct Quad {
    @location(0) place: vec4<f32>,
    @location(1) source: vec4<f32>,
    @location(2) clip: vec4<f32>,
    // Pixels skipped at the top left, or the size of a stretched image; kind; and screen pixels per image pixel.
    @location(3) shape: vec4<f32>,
    @location(4) color: vec4<f32>,
}

struct Pixel {
    @builtin(position) position: vec4<f32>,
    @location(0) inside: vec2<f32>,
    @location(1) @interpolate(flat) source: vec4<f32>,
    @location(2) @interpolate(flat) clip: vec4<f32>,
    @location(3) @interpolate(flat) shape: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, quad: Quad) -> Pixel {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let place = quad.place.xy + corner * quad.place.zw;
    var pixel: Pixel;
    pixel.position = vec4<f32>(place.x / screen.size.x * 2.0 - 1.0, 1.0 - place.y / screen.size.y * 2.0, 0.0, 1.0);
    pixel.inside = corner * quad.place.zw;
    pixel.source = quad.source;
    pixel.clip = quad.clip;
    pixel.shape = quad.shape;
    pixel.color = quad.color;
    return pixel;
}

// The image repeats, so a neighbour past the edge comes from the other side. `at` is always a whole number; the half
// keeps the division from falling just short of one.
fn image_pixel(source: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    let wrapped = round(at - floor((at + 0.5) / source.zw) * source.zw);
    let color = textureLoad(images, vec2<i32>(source.xy + wrapped), 0);
    return vec4<f32>(color.rgb * color.a, color.a);
}

// Sharp at any scale: only the pixels that fall between two image pixels are mixed.
fn image_color(source: vec4<f32>, at: vec2<f32>, scale: f32) -> vec4<f32> {
    if abs(scale - round(scale)) < 0.001 {
        return image_pixel(source, floor(at));
    }
    let centered = at - 0.5;
    let base = floor(centered);
    let mixing = clamp((centered - base - 0.5) * scale + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let top = mix(image_pixel(source, base), image_pixel(source, base + vec2<f32>(1.0, 0.0)), mixing.x);
    let bottom = mix(image_pixel(source, base + vec2<f32>(0.0, 1.0)), image_pixel(source, base + vec2<f32>(1.0, 1.0)), mixing.x);
    return mix(top, bottom, mixing.y);
}

// Mixed with its neighbours, without going over the edges.
fn stretched_color(source: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    let last = source.zw - 1.0;
    let inside = clamp(at - 0.5, vec2<f32>(0.0), last);
    let base = floor(inside);
    let next = min(base + 1.0, last);
    let mixing = inside - base;
    let top = mix(image_pixel(source, base), image_pixel(source, vec2<f32>(next.x, base.y)), mixing.x);
    let bottom = mix(image_pixel(source, vec2<f32>(base.x, next.y)), image_pixel(source, next), mixing.x);
    return mix(top, bottom, mixing.y);
}

// How much of a pixel is in a part of a ring. `source` is its inner and outer radius, where it begins and how far it
// goes, in radians from the right side to below.
fn sector_coverage(source: vec4<f32>, at: vec2<f32>, line: f32) -> f32 {
    let far = length(at);
    var depth = min(far - source.x, source.y - far);
    if source.w < 6.283 {
        let end = source.z + source.w;
        let after = cos(source.z) * at.y - sin(source.z) * at.x;
        let before = sin(end) * at.x - cos(end) * at.y;
        depth = min(depth, select(max(after, before), min(after, before), source.w <= 3.1416));
    }
    let covered = clamp(depth + 0.5, 0.0, 1.0);
    if line <= 0.0 {
        return covered;
    }
    return covered * clamp(line - depth + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(pixel: Pixel) -> @location(0) vec4<f32> {
    let color = painted(pixel);
    // What only adds its light leaves all that is behind it.
    return vec4<f32>(color.rgb, select(color.a, 0.0, pixel.shape.z > 9.5));
}

fn painted(pixel: Pixel) -> vec4<f32> {
    let position = pixel.position.xy;
    if any(position < pixel.clip.xy) || any(position >= pixel.clip.zw) {
        discard;
    }
    let tint = vec4<f32>(pixel.color.rgb * pixel.color.a, pixel.color.a);
    let kind = pixel.shape.z % 10.0;
    if kind < 0.5 {
        return tint;
    }
    if kind < 1.5 {
        return image_color(pixel.source, pixel.inside / pixel.shape.w + pixel.shape.xy, pixel.shape.w) * tint;
    }
    if kind > 6.5 {
        let color = image_color(pixel.source, pixel.inside / pixel.shape.w + pixel.shape.xy, pixel.shape.w);
        let highest = max(max(color.r, color.g), color.b);
        let lowest = min(min(color.r, color.g), color.b);
        return vec4<f32>(vec3<f32>((highest + lowest) / 2.0), color.a) * tint;
    }
    if kind > 5.5 {
        return tint * sector_coverage(pixel.source, pixel.inside - pixel.shape.xy, pixel.shape.w);
    }
    if kind > 4.5 {
        // Only the shape of the image, in one color.
        return image_color(pixel.source, pixel.inside / pixel.shape.w + pixel.shape.xy, pixel.shape.w).a * tint;
    }
    if kind > 3.5 {
        return stretched_color(pixel.source, pixel.inside / pixel.shape.xy * pixel.source.zw) * tint;
    }
    var letter = floor(pixel.inside);
    if kind > 2.5 {
        // Read from below to above: the left side of the letter is at the bottom.
        letter = vec2<f32>(pixel.source.z - 1.0 - letter.y, letter.x);
    }
    return tint * textureLoad(letters, vec2<i32>(pixel.source.xy + letter), 0).r;
}
