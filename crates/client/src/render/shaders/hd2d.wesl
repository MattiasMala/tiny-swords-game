// OWNER: HD-2D module LIGHT — shared HD-2D lighting terms (docs/hd2d/PLAN.md §3.1, §7).
//
// Import path (registered with `load_shader_library!` from `render/hd2d.rs`):
//     import ts_client::render::shaders::hd2d::{Hd2dLight, hd2d_fill, hd2d_front, hd2d_sprite_floor, hd2d_zone_uv};
//
// Every world material puts a `hd2d: Hd2dLight` as the LAST member of its binding-100 uniform struct (one GL uniform
// block, §4.5) and binds the ground light map at 121 (texture, .r zone 1 = open / 0 = enclosed, .g contact AO) / 122
// (sampler). The functions take the struct by value: callers pass `params.hd2d`.
//
// colour = albedo · (Sun·shadow·N·L  +  hd2d_fill·ao  [+ hd2d_front·ao: 3D models]  [+ hd2d_sprite_floor: sprites])
// All terms are post-exposure linear multipliers and are scaled by `misc.x` (0 until the ambient switch L7, then 1),
// so materials can add them before the switch without any visual change.
//
// Plain WGSL (no imports): `render::hd2d` tests validate it with naga.

struct Hd2dLight {
    // rgb linear multipliers, a unused
    sky_open: vec4<f32>,
    ground_open: vec4<f32>,
    sky_closed: vec4<f32>,
    ground_closed: vec4<f32>,
    // camera-side front fill on 3D models (rgb), a unused
    front: vec4<f32>,
    // sprite emissive floor: tint × k (rgb), a unused
    sprite: vec4<f32>,
    // 1 / map width in tiles, 1 / map height in tiles, zone strength (0 = always open), night 0..1
    zone: vec4<f32>,
    // x fill scale (0 until L7, then 1), y coarse time (s; refreshed only when the lighting changes), zw unused
    misc: vec4<f32>,
}

// Hemispheric fill chosen by the place map: `zone` 1 = open (blue shadows), 0 = enclosed (olive/brown).
fn hd2d_fill(u: Hd2dLight, zone: f32, n: vec3<f32>) -> vec3<f32> {
    let z = clamp(mix(1.0, zone, u.zone.z), 0.0, 1.0);
    let sky = mix(u.sky_closed.rgb, u.sky_open.rgb, z);
    let ground = mix(u.ground_closed.rgb, u.ground_open.rgb, z);
    let up = 0.5 + 0.5 * clamp(n.y, -1.0, 1.0);
    return mix(ground, sky, up) * u.misc.x;
}

// Weak fill from behind/above the camera (south, +Z) on 3D models: south facades are never in direct sun.
fn hd2d_front(u: Hd2dLight, n: vec3<f32>) -> vec3<f32> {
    let d = vec3<f32>(0.0, 0.5, 0.866);
    return u.front.rgb * max(dot(n, d), 0.0) * u.misc.x;
}

// Emissive floor of sprites (readability at night and in shadow).
fn hd2d_sprite_floor(u: Hd2dLight) -> vec3<f32> {
    return u.sprite.rgb * u.misc.x;
}

// UV of the ground light map for a world XZ position (1 world unit = 1 tile).
fn hd2d_zone_uv(u: Hd2dLight, world_xz: vec2<f32>) -> vec2<f32> {
    return world_xz * u.zone.xy;
}
