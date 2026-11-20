// OWNER: HD-2D module MODELS — `PropMaterial` (StandardMaterial + PropExt) for the merged GLB models
// (docs/hd2d/PLAN.md §4.5). One file for the forward pass and the prepass / shadow pass (`PREPASS_PIPELINE`).
//
// Vertex data (models_bake.rs): uv = original UV (may exceed [0, 1]: wrapped here), uv_b = (layer, packed) with
// packed = w + 256·h for tiles (periodic 64×64 layers, mip-mapped) and -(1 + w + 128·(h - 1) + 256·row) for palette
// strips (read exactly with textureLoad), color = (ao, y_norm = y / model height, emissive flag, hull flag).
//
// Per-instance state in MeshTag (get_tag(instance_index)):
//   bits 0-1 mode: 0 solid, 1 dither ghost, 2 placement ghost valid, 3 placement ghost invalid
//   bits 2-9 value8: mode 0 → construction progress (255 = complete, no clip); mode 1 → dither coverage, or with the
//            invert bit the clip plane (progress) of the unbuilt remainder
//   bits 10-13 highlight 0..15, bit 14 invert clip (mode 1: keep only fragments ABOVE the plane),
//   bits 15-24 H (1/64 world units, informative), bits 25-31 coverage of an inverted mode-1 remainder (0..127).
// Fog of war: sampled at the instance origin (like the sprites' per-foot tint); unexplored → discard (also in the
// prepass, so no silhouette and no shadow leaks).

import bevy_pbr::render::mesh_functions::{get_tag, get_world_from_local};
import ts_client::render::shaders::hd2d::{Hd2dLight, hd2d_fill, hd2d_front, hd2d_zone_uv};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct PropParams {
    // x, y = map size in cells; z = fog strength (1 on); w unused
    map_size: vec4<f32>,
    // fog of war colour (linear rgb)
    fog_color: vec4<f32>,
    // x emissive gain (HDR), y highlight gain, zw unused
    misc: vec4<f32>,
    hd2d: Hd2dLight,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: PropParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var tex_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var fog_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var fog_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var hd2d_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var hd2d_map_sampler: sampler;

const LAYER_PX: f32 = 64.0;

// Bayer 4×4 threshold in (0, 1) for screen-door transparency.
fn bayer4(p: vec2<f32>) -> f32 {
    let x = u32(p.x) & 3u;
    let y = u32(p.y) & 3u;
    let m = array<u32, 16>(0u, 8u, 2u, 10u, 12u, 4u, 14u, 6u, 3u, 11u, 1u, 9u, 15u, 7u, 13u, 5u);
    return (f32(m[y * 4u + x]) + 0.5) / 16.0;
}

// Fog opacity at a world XZ (0 visible, 0.42 explored, 1 unexplored).
fn fog_at(xz: vec2<f32>) -> f32 {
    return textureSampleLevel(fog_tex, fog_sampler, xz / params.map_size.xy, 0.0).r * params.map_size.z;
}

// Discards of every pass (fog, construction clip, screen-door). Returns the fog opacity at the instance.
fn prop_discards(frag_xy: vec2<f32>, instance_index: u32, y_norm: f32) -> f32 {
    let wfl = get_world_from_local(instance_index);
    let s = fog_at(wfl[3].xz);
    if (s > 0.97) {
        discard;
    }
    let tag = get_tag(instance_index);
    let mode = tag & 3u;
    let value = f32((tag >> 2u) & 255u) / 255.0;
    let invert = ((tag >> 14u) & 1u) == 1u;
    if (mode == 0u) {
        if (value < 1.0 && y_norm > value) {
            discard;
        }
    } else if (mode == 1u) {
        var coverage = value;
        if (invert) {
            if (y_norm <= value) {
                discard;
            }
            coverage = f32((tag >> 25u) & 127u) / 127.0;
        }
        if (bayer4(frag_xy) >= coverage) {
            discard;
        }
    } else {
        if (bayer4(frag_xy) >= 0.65) {
            discard;
        }
    }
    return s;
}

// Albedo from the texture array. `duv_dx` / `duv_dy` = derivatives of the raw UV (taken in uniform control flow).
fn prop_albedo(uv: vec2<f32>, uv_b: vec2<f32>, duv_dx: vec2<f32>, duv_dy: vec2<f32>) -> vec3<f32> {
    let layer = i32(uv_b.x + 0.5);
    if (uv_b.y < 0.0) {
        // palette strip: exact texel, no filtering, no mips
        let p = u32(-uv_b.y - 1.0 + 0.5);
        let w = f32(p & 127u);
        let h = f32(((p >> 7u) & 1u) + 1u);
        let row = i32(p >> 8u);
        let f = fract(uv);
        let x = clamp(i32(floor(f.x * w)), 0, i32(w) - 1);
        let y = row + clamp(i32(floor(f.y * h)), 0, i32(h) - 1);
        return textureLoad(tex, vec2<i32>(x, y), layer, 0).rgb;
    }
    // pixel-art tile, periodic in its layer: crisp texels when magnified, mips (LOD capped) when minified
    let p = u32(uv_b.y + 0.5);
    let size = vec2<f32>(f32(p & 255u), f32(p >> 8u));
    let t = uv * size;
    let dx = duv_dx * size;
    let dy = duv_dy * size;
    let fw = clamp(abs(dx) + abs(dy), vec2<f32>(1e-4), vec2<f32>(1.0));
    let seam = floor(t + 0.5);
    let q = seam + clamp((t - seam) / fw, vec2<f32>(-0.5), vec2<f32>(0.5));
    // wrap into [0.5, size + 0.5): the bilinear footprint then reads the periodic copy, never the clamp edge
    let wq = q - floor((q - 0.5) / size) * size;
    let rho = max(max(length(dx), length(dy)), 1e-6);
    let max_lod = max(0.0, log2(min(size.x, size.y)) - 2.0);
    let k = min(1.0, exp2(max_lod) / rho);
    return textureSampleGrad(tex, tex_sampler, wq / LAYER_PX, layer, dx * (k / LAYER_PX), dy * (k / LAYER_PX)).rgb;
}

// Fog of war: same curve as the terrain (s = 0 visible, 0.42 explored, 1 unexplored).
fn fog_of_war(c: vec3<f32>, s: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let grey = mix(c, vec3<f32>(l), clamp(s * 1.6, 0.0, 0.7));
    return mix(grey, params.fog_color.rgb, s);
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    prop_discards(in.position.xy, in.instance_index, in.color.g);
    var out: FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + vec3<f32>(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
    prop_discards(in.position.xy, in.instance_index, in.color.g);
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    // derivatives first (uniform control flow)
    let duv_dx = dpdx(in.uv);
    let duv_dy = dpdy(in.uv);
    let s = prop_discards(in.position.xy, in.instance_index, in.color.g);
    let tag = get_tag(in.instance_index);
    let mode = tag & 3u;
    let highlight = f32((tag >> 10u) & 15u) / 15.0;
    let ao = in.color.r;
    let emissive = in.color.b;

    var albedo = prop_albedo(in.uv, in.uv_b, duv_dx, duv_dy);
    var glow = vec3<f32>(0.0);
    if (mode >= 2u) {
        // placement ghost: green (valid) / red (invalid) tint + a little emission so it reads at night
        let tint = select(vec3<f32>(0.55, 1.0, 0.6), vec3<f32>(1.0, 0.45, 0.4), mode == 3u);
        albedo = albedo * tint;
        glow = albedo * 0.25;
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
    var out: FragmentOutput;
    var c = apply_pbr_lighting(pbr_input);
    let unlit = (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) != 0u;
    if (!unlit) {
        // HD-2D terms (§3.1): hemispheric fill by place + camera-side front fill, both × vertex AO × SSAO
        let n = pbr_input.N;
        let zone = textureSampleLevel(hd2d_map, hd2d_map_sampler, hd2d_zone_uv(params.hd2d, in.world_position.xz), 0.0).r;
        let occ = pbr_input.diffuse_occlusion;
        let fill = (hd2d_fill(params.hd2d, zone, n) + hd2d_front(params.hd2d, n)) * ao * occ;
        c = vec4<f32>(c.rgb + albedo * fill, c.a);
    }
    // emissive layers (PaletteGlow, T_mint_glow): a faint glow, a little stronger at night (integration tuning: at
    // 1.5 × night the gold piles read as lamps on the dark ground; by day full gain washes the gold texture out)
    let glow_k = params.misc.x * (0.1 + 0.15 * clamp(params.hd2d.zone.w, 0.0, 1.0));
    c = vec4<f32>(c.rgb + albedo * (emissive * glow_k) + glow + albedo * (highlight * params.misc.y), 1.0);
    c = main_pass_post_lighting_processing(pbr_input, c);
    out.color = vec4<f32>(fog_of_war(c.rgb, s), c.a);
    return out;
}
