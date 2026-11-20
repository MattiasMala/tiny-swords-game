// OWNER: C1 (terrain) — HD-2D sea (docs/hd2d/PLAN.md §3.9, research-octopath §8, checklist W1): dark, opaque water
// with lighter banded shallows near the coast, small drifting pixel ripples, HD-2D fill (open zone) + contact AO
// around models standing in the water, a dim sky-colour reflection (no SSR), and pixel-snapped HDR glints along the
// sun / moon reflection that bloom.
// StandardMaterial lighting (day/night, cliff and model shadows), fog of war, distance fog.
//
// Glints: a cell grid of ~2 screen px rows (coarser when zoomed out, so they never shimmer below one pixel), cells
// twice as wide as deep (short horizontal sparkle dashes, like sun glitter on ripples); each cell
// flashes briefly at its own random rate. The flash density and strength follow the mirror lobe of the key light
// (reflected view ray · direction to the light), plus a sparse twinkle everywhere. Colour = the directional light's
// radiance (sun warm by day, moon blue at night) × `GLINT_GAIN`, shadowed by the same cascade lookup Bevy uses, so
// glints vanish in the shadow of a cliff or a building. They are added after lighting (HDR, pre-tonemap) and so feed
// the bloom.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    mesh_view_bindings::{globals, lights, view},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
};
import ts_client::render::shaders::hd2d::{Hd2dLight, hd2d_fill, hd2d_zone_uv};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// Field order = `WaterExt`'s `#[uniform(100)]` fields; the HD-2D block is the last member.
struct WaterParams {
    map_size: vec4<f32>,
    fog_color: vec4<f32>,
    shallow: vec4<f32>,
    hd2d: Hd2dLight,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: WaterParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var fog_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var fog_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var shore_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var shore_sampler: sampler;
// ground light map (LIGHT): .r zone (unused: the sea is open), .g contact AO (1 = none)
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var hd2d_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var hd2d_map_s: sampler;

const PI: f32 = 3.141592653589793;
// HDR multiplier of a glint over the key light's radiance on white (blooms: ≥ ~2)
const GLINT_GAIN: f32 = 8.0;
// sharpness of the mirror lobe (cos^n of the angle between the reflected view ray and the light)
const GLINT_LOBE_POW: f32 = 28.0;
// fraction of cells that flash inside the lobe / everywhere
const GLINT_DENSITY_LOBE: f32 = 0.05;
const GLINT_DENSITY_BASE: f32 = 0.0025;
// night look of the sea: desaturate toward a navy-grey tint (× luma) and darken
const NIGHT_TINT: vec3<f32> = vec3<f32>(0.55, 0.75, 1.0);
const NIGHT_DESAT: f32 = 0.6;
const NIGHT_DARKEN: f32 = 0.5;
// share of the contact AO applied to the direct light
const CAO_SUN: f32 = 0.35;
// dim sky reflection (no SSR: research-octopath §8 "fake it with sky colour plus sparkles"), as a share of the open
// sky fill added independently of the albedo: shaded and low-sun water keeps the sky's tint (blue by day, rose at
// golden hour, navy at night) instead of going black
const SKY_REFLECT: f32 = 0.12;

fn fog_of_war(c: vec3<f32>, s: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let grey = mix(c, vec3<f32>(l), clamp(s * 1.6, 0.0, 0.7));
    return mix(grey, params.fog_color.rgb, s);
}

// Integer hash of a cell (1/8 resolution, so the fractional decorrelation offsets of the callers stay distinct).
// The classic `fract(sin(dot(p, k)) * 43758)` loses its f32 precision at map-sized cell coordinates (cells ~ 1e3,
// `dot` ~ 1e6) and turned into a regular lattice: glints flashed on a visible grid that bloomed into rows of discs.
fn hash2(p: vec2<f32>) -> f32 {
    // offset keeps the (sea outside the map: slightly negative) cells positive: plain u32 conversion, GLSL ES-safe
    let i = vec2<u32>(vec2<i32>(floor(p * 8.0)) + vec2<i32>(1048576));
    var h = i.x * 1664525u + i.y * 22695477u + 1013904223u;
    h = h ^ (h >> 16u);
    h = h * 2246822519u;
    h = h ^ (h >> 13u);
    h = h * 3266489917u;
    h = h ^ (h >> 16u);
    return f32(h & 0x00ffffffu) / 16777216.0;
}

// Short horizontal ripple dashes drifting slowly, on a 1/16-tile pixel grid (pixel-art water texture).
fn ripples(xz: vec2<f32>, t: f32) -> f32 {
    let px = floor(xz * 16.0) / 16.0;
    // dashes: cells of 1.5 × 0.5 tiles, each with one dash that fades in and out
    let cell_size = vec2<f32>(1.5, 0.5);
    let shifted = px + vec2<f32>(t * 0.05, 0.0);
    let cell = floor(shifted / cell_size);
    let local = shifted / cell_size - cell;
    let r = hash2(cell);
    let phase = fract(t * 0.12 + r);
    let life = smoothstep(0.0, 0.25, phase) * (1.0 - smoothstep(0.45, 0.7, phase));
    let dash_x = abs(local.x - (0.2 + 0.6 * hash2(cell + 7.0)));
    let dash_y = abs(local.y - 0.5);
    let on = step(dash_x, 0.12 + 0.08 * r) * step(dash_y, 0.07);
    return on * life * step(0.45, r);
}

// Flash of one glint cell (0..1): `density` = probability that the cell takes part, each cell blinks at its own
// rate and phase, on for ~12 % of its period.
fn glint_flash(cell: vec2<f32>, t: f32, density: f32) -> f32 {
    let pick = hash2(cell + vec2<f32>(3.1, 17.7));
    let rate = 0.6 + 0.9 * hash2(cell + vec2<f32>(41.3, 5.9));
    let phase = fract(t * rate + hash2(cell + vec2<f32>(11.0, 23.0)));
    let life = sin(clamp(phase / 0.12, 0.0, 1.0) * PI);
    return step(pick, density) * life;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let xz = in.world_position.xz;
    let uv = xz / params.map_size.xy;
    let fog_s = textureSample(fog_tex, fog_sampler, uv).r * params.map_size.z;
    let shore = textureSample(shore_tex, shore_sampler, uv).r;
    let gl_uv = hd2d_zone_uv(params.hd2d, xz);
    let ground_light = textureSample(hd2d_map, hd2d_map_s, clamp(gl_uv, vec2<f32>(0.0), vec2<f32>(1.0)));
    // the open sea outside the map has no contact AO
    let inside = all(gl_uv >= vec2<f32>(0.0)) && all(gl_uv <= vec2<f32>(1.0));
    let cao = select(1.0, clamp(ground_light.g, 0.0, 1.0), inside);
    // world units per screen pixel (glint grid size, zoom-dependent)
    let fw = max(max(fwidth(xz.x), fwidth(xz.y)), 1e-5);
    let t = globals.time;

    // shallows: lighter / greener within ~2 cells of land, quantised in 4 bands (pixel-art look)
    let shallow_k = clamp(1.0 - shore * 1.6, 0.0, 1.0);
    let banded = floor(shallow_k * 4.0 + 0.5) / 4.0;
    var albedo = pbr_input.material.base_color.rgb;
    albedo = mix(albedo, params.shallow.rgb, banded * 0.6);
    // per key: at night the sea goes deep navy and darker than the land (a teal albedo under the blue night fill
    // would otherwise read as a bright electric blue)
    let night = clamp(params.hd2d.zone.w, 0.0, 1.0);
    let luma = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    albedo = mix(albedo, luma * NIGHT_TINT, NIGHT_DESAT * night) * (1.0 - NIGHT_DARKEN * night);
    // ripples, fewer near the coast (the foam already animates there)
    albedo = albedo * (1.0 + 0.45 * ripples(xz, t) * (0.35 + 0.65 * shore));

    let ssao = pbr_input.diffuse_occlusion;
    let sun_k = mix(1.0, cao, CAO_SUN);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        vec4<f32>(albedo * sun_k, 1.0),
    );
    pbr_input.diffuse_occlusion = ssao * (cao / max(sun_k, 1e-3));

    // ---- glints (computed in every pipeline for uniform control flow of the derivatives above; cheap)
    // grid: 2 screen px at least, in power-of-two steps of the 1/32-tile pixel grid
    let grid = clamp(exp2(floor(log2(0.5 / fw))), 2.0, 32.0);
    let cell = floor(xz * vec2<f32>(grid * 0.5, grid));
    var glint = vec3<f32>(0.0);
    if (lights.n_directional_lights > 0u) {
        let light = &lights.directional_lights[0];
        let to_light = (*light).direction_to_light;
        // reflected view ray off the (flat) water
        let v = pbr_input.V;
        let r = vec3<f32>(-v.x, v.y, -v.z);
        let lobe = pow(max(dot(r, to_light), 0.0), GLINT_LOBE_POW) * smoothstep(0.0, 0.1, to_light.y);
        // per-cell probability scaled to the cell's screen area (cells are 2..4 px): constant density on screen
        let cell_px = 1.0 / (grid * fw);
        let density = (GLINT_DENSITY_BASE + GLINT_DENSITY_LOBE * lobe) * clamp(cell_px * cell_px / 8.0, 0.0, 1.0);
        let flash = glint_flash(cell, t, density) * (0.25 + 0.75 * lobe)
            // only on water in sight: remembered (explored) and unexplored sea never sparkle
            * (1.0 - smoothstep(0.0, 0.3, fog_s));
        if (flash > 0.0) {
            var shadow = 1.0;
            if (((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                let view_z = dot(vec4<f32>(
                    view.view_from_world[0].z,
                    view.view_from_world[1].z,
                    view.view_from_world[2].z,
                    view.view_from_world[3].z
                ), in.world_position);
                shadow = fetch_directional_shadow(0u, in.world_position, vec3<f32>(0.0, 1.0, 0.0), view_z, in.position.xy);
            }
            // radiance of a white surface facing the light (Bevy: colour premultiplied by illuminance, Lambert ÷ π)
            let radiance = (*light).color.rgb * view.exposure / PI;
            glint = radiance * GLINT_GAIN * flash * shadow;
        }
    }

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
        // HD-2D fill: the sea is always "open" (zone 1); + the dim sky reflection
        let fill = hd2d_fill(params.hd2d, 1.0, vec3<f32>(0.0, 1.0, 0.0)) * cao * ssao;
        out.color = vec4<f32>(out.color.rgb + (albedo + vec3<f32>(SKY_REFLECT)) * fill + glint, out.color.a);
    } else {
        out.color = vec4<f32>(albedo, 1.0);
    }
    // distance fog (and in-shader tonemapping) first: unexplored ground stays very dark, without haze on it
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    out.color = vec4<f32>(fog_of_war(out.color.rgb, fog_s), out.color.a);
}
    return out;
}
