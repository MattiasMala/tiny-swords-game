// OWNER: HD-2D module LIGHT — depth-driven tilt-shift depth of field with bokeh discs (docs/hd2d/PLAN.md §3.7).
// Passes and their bindings: see `render/post_dof.rs`. Entry points must not end with a digit (naga_oil on wasm).
//
// Shader defs (exactly one): DEPTH_DEPTH (`texture_depth_2d`), DEPTH_FLOAT (the depth view as an unfilterable
// `texture_2d<f32>`, WebGL2), DEPTH_ANALYTIC (no depth binding: ground plane along the pixel ray).
// Bevy's projection is reverse-Z infinite: ndc depth = near / view_z (0 = cleared / infinitely far).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Hd2dDof {
    // focus view depth z_f, camera near, CoC scale (rows / 1080 / 2: px at 1080 → half-res px), gather taps
    focus: vec4<f32>,
    // far start, far ramp, far max (px at 1080), |CoC| clamp (px at 1080)
    far: vec4<f32>,
    // near start, near ramp, near max (px at 1080), unused
    near: vec4<f32>,
    // analytic depth: tan(fov/2)·aspect, tan(fov/2)
    ray: vec4<f32>,
    // analytic depth: ground plane in view space, dot(n, p) = w
    plane: vec4<f32>,
}

@group(0) @binding(0) var<uniform> dof: Hd2dDof;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var tex_b: texture_2d<f32>;
@if(DEPTH_DEPTH) @group(0) @binding(4) var depth_tex: texture_depth_2d;
@if(DEPTH_FLOAT) @group(0) @binding(4) var depth_tex: texture_2d<f32>;

const GOLDEN: f32 = 2.39996323;
// HDR input clamp of the blurred image (single-pixel fireflies would become huge discs)
const FIREFLY: f32 = 16.0;
const FAR_Z: f32 = 100000.0;
// near-CoC tile size in half-res texels (16 full-res px)
const TILE_HALF: i32 = 8;

// Signed CoC in px at 1080 rows of a relative depth r = (z - z_f) / z_f (same as `post_dof::coc`).
fn coc_of_r(r: f32) -> f32 {
    var c = 0.0;
    if (r > dof.far.x) {
        c = dof.far.z * smoothstep(dof.far.x, dof.far.x + dof.far.y, r);
    } else if (r < -dof.near.x) {
        c = -dof.near.z * smoothstep(dof.near.x, dof.near.x + dof.near.y, -r);
    }
    return clamp(c, -dof.far.w, dof.far.w);
}

// View depth of the ground plane along the ray through `uv` (analytic fallback).
fn analytic_z(uv: vec2<f32>) -> f32 {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let dir = vec3<f32>(ndc.x * dof.ray.x, ndc.y * dof.ray.y, -1.0);
    let d = dot(dof.plane.xyz, dir);
    if (abs(d) < 1e-6) {
        return FAR_Z;
    }
    let t = dof.plane.w / d;
    if (t <= 0.0) {
        return FAR_Z;
    }
    return t;
}

// View depth (world units) at a full-resolution pixel.
fn view_z(pix: vec2<i32>, uv: vec2<f32>) -> f32 {
    var z = FAR_Z;
    @if(DEPTH_DEPTH) {
        let d = textureLoad(depth_tex, pix, 0);
        if (d > 1e-7) {
            z = dof.focus.y / d;
        }
    }
    @if(DEPTH_FLOAT) {
        let d = textureLoad(depth_tex, pix, 0).r;
        if (d > 1e-7) {
            z = dof.focus.y / d;
        }
    }
    @if(DEPTH_ANALYTIC) {
        z = analytic_z(uv);
    }
    return z;
}

// Signed CoC in half-res px at a full-resolution pixel.
fn coc_half(pix: vec2<i32>, uv: vec2<f32>) -> f32 {
    let zf = max(dof.focus.x, 1e-3);
    let z = view_z(pix, uv);
    return coc_of_r((z - zf) / zf) * dof.focus.z;
}

// 1. Half resolution: colour (firefly-clamped) + signed CoC (near: the nearest of the 2×2, else the average).
@fragment
fn coc_down(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let full = vec2<i32>(textureDimensions(tex_a));
    let base = vec2<i32>(floor(in.position.xy)) * 2;
    var col = vec3<f32>(0.0);
    var near = 0.0;
    var avg = 0.0;
    for (var j = 0; j < 4; j = j + 1) {
        let p = min(base + vec2<i32>(j & 1, j >> 1u), full - vec2<i32>(1));
        col = col + min(textureLoad(tex_a, p, 0).rgb, vec3<f32>(FIREFLY));
        let uv = (vec2<f32>(p) + 0.5) / vec2<f32>(full);
        let c = coc_half(p, uv);
        near = min(near, c);
        avg = avg + c * 0.25;
    }
    var coc = avg;
    if (near < -0.25) {
        coc = near;
    }
    return vec4<f32>(col * 0.25, coc);
}

// 2. 1/16 resolution: max near CoC (half-res px, positive) over the 3×3 neighbouring tiles.
@fragment
fn near_tile(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let half = vec2<i32>(textureDimensions(tex_a));
    let t = vec2<i32>(floor(in.position.xy));
    let lo = max((t - vec2<i32>(1)) * TILE_HALF, vec2<i32>(0));
    let hi = min((t + vec2<i32>(2)) * TILE_HALF, half);
    var m = 0.0;
    for (var y = lo.y; y < hi.y; y = y + 1) {
        for (var x = lo.x; x < hi.x; x = x + 1) {
            m = max(m, -textureLoad(tex_a, vec2<i32>(x, y), 0).a);
        }
    }
    return vec4<f32>(m, 0.0, 0.0, 1.0);
}

// 3. Half resolution golden-angle disc gather (scatter-as-gather, unweighted → round bokeh discs).
@fragment
fn gather(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(tex_a));
    let pix = vec2<i32>(floor(in.position.xy));
    let centre = textureLoad(tex_a, pix, 0);
    let c0 = centre.a;
    let tiles = vec2<i32>(textureDimensions(tex_b));
    let tile = textureLoad(tex_b, min(pix / TILE_HALF, tiles - vec2<i32>(1)), 0).r;
    let max_r = dof.far.w * dof.focus.z;
    let radius = clamp(max(abs(c0), tile), 0.0, max_r);
    if (radius < 0.5) {
        return vec4<f32>(centre.rgb, 0.0);
    }
    let n = max(i32(dof.focus.w), 1);
    var acc = centre.rgb;
    var tot = 1.0;
    var near = 0.0;
    for (var i = 0; i < n; i = i + 1) {
        let fi = f32(i) + 0.5;
        let r = radius * sqrt(fi / f32(n));
        let ang = fi * GOLDEN;
        let off = vec2<f32>(cos(ang), sin(ang)) * r;
        let s = textureSampleLevel(tex_a, samp, (vec2<f32>(pix) + 0.5 + off) / dims, 0.0);
        var size = abs(s.a);
        // a sample behind the centre may not spread over it beyond twice the centre's own blur
        if (s.a > c0) {
            size = min(size, abs(c0) * 2.0);
        }
        let m = smoothstep(r - 0.5, r + 0.5, size);
        acc = acc + mix(acc / tot, s.rgb, m);
        tot = tot + 1.0;
        if (s.a < c0 - 0.5) {
            near = near + m;
        }
    }
    return vec4<f32>(acc / tot, clamp(near * 2.0 / f32(n), 0.0, 1.0));
}

// 4. Full resolution composite: sharp where the pixel's own CoC is below ~1 px and no near blur covers it.
@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pix = vec2<i32>(floor(in.position.xy));
    let sharp = textureLoad(tex_a, pix, 0);
    let coc_full = coc_half(pix, in.uv) * 2.0;
    let blur = textureSampleLevel(tex_b, samp, in.uv, 0.0);
    if (dof.near.w > 0.5) {
        // debug view (spike S1): grey depth bands of 1 world unit, CoC tint (red far, blue near, green sharp)
        let z = view_z(pix, in.uv);
        let band = select(0.15 + 0.5 * fract(z), 0.0, z >= FAR_Z);
        let m = clamp(abs(coc_full) / (dof.far.z * dof.focus.z * 2.0), 0.0, 1.0);
        var tint = vec3<f32>(0.3, 1.0, 0.3);
        if (coc_full > 0.5) {
            tint = mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.25, 0.2), m);
        } else if (coc_full < -0.5) {
            tint = mix(vec3<f32>(1.0), vec3<f32>(0.2, 0.35, 1.0), m);
        }
        return vec4<f32>(vec3<f32>(band) * tint, 1.0);
    }
    let k = max(smoothstep(0.5, 1.5, abs(coc_full)), blur.a);
    return vec4<f32>(mix(sharp.rgb, blur.rgb, k), sharp.a);
}
