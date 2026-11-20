// OWNER: HD-2D module LIGHT (was C2) — light rig of the HD-2D look: docs/hd2d/PLAN.md §3.1, §3.3, §3.5, §3.8
// (spec 07-light-sfx.md §4 flicker, §7 quality levels still apply).
//
// * `LightState`: phase, night, quality level (2 complete / 1 light / 0 off, mirrored from CONTROL's
//   `GraphicsQuality`), and the interpolated time-of-day `Look` (`light_keys`). `--time T` overrides the phase.
// * One shadow-casting `DirectionalLight` = sun by day, moon by night (`light_keys::look`: the sun stays in the north
//   half of the sky and swings east → west, low and long-shadowed; it fades out at dusk, the moon rises; the light
//   only changes direction while it is dark). Illuminance from the key's light multiplier (`SUN_UNIT` per 1.0).
//   Cascades / map size / biases per `RenderCaps` (Full: 2 cascades, 4096 native / 2048 WebGPU, Gaussian filtering
//   on the camera; Compat: 1 cascade, 2048, Hardware2x2), sun map 1024 at quality 1, no shadows at quality 0.
//   Contact shadows on the sun with the prepass effects (native Full, quality 2).
// * Hd2dLight (`Hd2dSystems::Fill`): the HD-2D uniform (fills by zone, front fill, sprite floor, night), sun
//   direction / colour, haze, `lit`. L7 switch `HD2D_FILL_ACTIVE` (on): fill scale `misc.x` = 1 and Bevy's
//   `GlobalAmbientLight` = `NONE`; every world material (terrain, water, foam, sprites, models) adds the fill itself.
//   With the switch off (debug only) the ambient is the open-zone sky fill and `misc.x` = 0.
// * Point lights: every draw system pushes `LightSrc` candidates; the `RenderCaps::point_lights` (12 at quality 1)
//   nearest / strongest become pooled `PointLight`s above the source (`LIGHT_LIFT`·r/200, 0.6–2 units: a 2–4 tile
//   pool, no camera push), in the candidate's colour, intensity ∝ `power_eff · r² · (0.04 + 0.96 · night)` (coloured
//   VFX lights keep ≥ 50 % by day). Full tier, quality 2: the `point_shadows` (2) shadow candidates nearest the screen
//   centre that are not dimmed by daylight get cube shadows (512²), held ≥ 0.5 s before being swapped.
// * Night halos (`draw_halos`, glow sprites): a JS-era stand-in for bloom, drawn only when bloom is off (quality 0
//   or `--post off`).
// * Camera post (tonemapping, bloom, DoF, grade, overlay camera, SSAO, volumetrics) lives in `post.rs`.

use crate::assets::SpriteAtlas;
use crate::control::GraphicsQuality;
use crate::dev::DevArgs;
use crate::mirror::Mirror;
use crate::render::anim::WorldClock;
use crate::render::camera::CameraRig;
use crate::render::consts::{GROUND_Y, PX};
use crate::render::hd2d::{Hd2dLight, Hd2dLightUniform, Hd2dSystems};
use crate::render::light_keys::{self, Look};
use crate::render::sprites::{Basis, Flavor, Layer, Painter, SpriteBatches, SpriteSystems};
use crate::render::sprites_world::{NONE, Sheets};
use crate::render::tier::RenderCaps;
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, PointLightShadowMap,
};
use bevy::prelude::*;
use ts_sim::defs::DAY_KEYS;

/// L7 integration switch (PLAN §6.4): `true` once terrain, water, sprites and models add the HD-2D fill themselves.
/// Flips `Hd2dLightUniform.misc.x` 0 → 1 and `GlobalAmbientLight` → `NONE` in the same change.
pub const HD2D_FILL_ACTIVE: bool = true;

/// The L7 switch, or (native dev only) a preview of it with `TS_HD2D_FILL=1`.
pub fn hd2d_fill_active() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static PREVIEW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        HD2D_FILL_ACTIVE || *PREVIEW.get_or_init(|| std::env::var("TS_HD2D_FILL").is_ok_and(|v| v == "1"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        HD2D_FILL_ACTIVE
    }
}

/// Day phase 0..1 used by the lighting (kept for other modules).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct DayTime(pub f32);

#[derive(Component)]
pub struct Sun;

#[derive(Component)]
struct PooledLight(usize);

/// Upper bound of pooled point lights (Full tier); the running count is `RenderCaps::point_lights`.
pub const MAX_POINT_LIGHTS: usize = 48;
/// Pooled lights at quality level 1 (PLAN §5).
const POINT_LIGHTS_LIGHT_QUALITY: usize = 12;
/// Cube shadow map size of the shadowed point lights.
const POINT_SHADOW_MAP: usize = 512;
/// Minimum time a shadowed point light keeps its slot (s).
const SHADOW_SLOT_HOLD: f64 = 0.5;
/// Minimum day/night strength factor of a light that may take a shadow slot (warm pools: from night ≈ 0.27 on).
const SHADOW_MIN_DAY_K: f32 = 0.3;
/// Height of a pooled point light above its source (world units) for a 200 px light. It scales with the light's
/// radius (clamped to `LIGHT_LIFT_RANGE`), so every pool has the same shape: a soft 2–4 tile disc (L5) instead of an
/// inverse-square hot spot half a tile wide.
const LIGHT_LIFT: f32 = 1.25;
const LIGHT_LIFT_RANGE: (f32, f32) = (0.6, 2.0);
/// Lumens of a 200 px, power-1 pool at night: ≈ 2.3× albedo right under it, ≈ 0.3× at 2 tiles.
const POOL_LUMENS: f32 = 140_000.0;
/// Bevy range (falloff window) of a pooled light, in tiles per tile of its sim radius.
const POOL_RANGE: f32 = 1.6;

/// A light source candidate pushed by the draw systems this frame.
#[derive(Clone, Copy, Debug)]
pub struct LightSrc {
    /// world position
    pub pos: Vec3,
    /// radius in sim px
    pub r: f32,
    pub power: f32,
    pub seed: f32,
    pub flick: f32,
    /// linear colour (HD-2D §3.8; default warm `WARM_LIGHT`)
    pub color: Vec3,
    /// candidate for a shadowed point light (Full tier: burning buildings, explosions, campfires at night)
    pub shadow: bool,
}

/// Default lamp / fire colour (linear).
pub const WARM_LIGHT: Vec3 = Vec3::new(1.0, 0.72, 0.42);

impl LightSrc {
    /// A warm, unshadowed light (the classic lamp / fire pool).
    #[inline]
    pub fn warm(pos: Vec3, r: f32, power: f32, seed: f32, flick: f32) -> Self {
        LightSrc {
            pos,
            r,
            power,
            seed,
            flick,
            color: WARM_LIGHT,
            shadow: false,
        }
    }
}

impl Default for LightSrc {
    fn default() -> Self {
        LightSrc::warm(Vec3::ZERO, 0.0, 0.0, 0.0, 0.0)
    }
}

#[derive(Resource, Default)]
pub struct LightCandidates {
    pub list: Vec<LightSrc>,
}

impl LightCandidates {
    #[inline]
    pub fn push(&mut self, l: LightSrc) {
        self.list.push(l);
    }
}

/// Lighting state of the frame.
#[derive(Resource, Debug, Clone)]
pub struct LightState {
    pub phase: f32,
    /// 0 day .. 1 night
    pub night: f32,
    /// 2 complete, 1 light, 0 off
    pub level: u8,
    /// the time-of-day look of `phase` (noon look at level 0)
    pub look: Look,
}

impl Default for LightState {
    fn default() -> Self {
        LightState {
            phase: 0.0,
            night: 0.0,
            level: 2,
            look: light_keys::look(0.28),
        }
    }
}

/// Legacy 2D `Light.tick()` values for a phase: (ambient 0..255 rounded, shade, night, lx, ly) — exact JS formulas.
/// No longer drives the 3D lighting (see `light_keys`); kept for the haze fallback in `sky.rs`.
pub fn day_values(phase: f32) -> ([f32; 3], f32, f32, f32, f32) {
    let mut i = 1;
    while i < DAY_KEYS.len() - 1 && DAY_KEYS[i].0 < phase {
        i += 1;
    }
    let (p0, c0, s0) = DAY_KEYS[i - 1];
    let (p1, c1, s1) = DAY_KEYS[i];
    let k = if p1 > p0 { (phase - p0) / (p1 - p0) } else { 0.0 };
    let mut amb = [0.0f32; 3];
    for j in 0..3 {
        amb[j] = (c0[j] as f32 + (c1[j] as f32 - c0[j] as f32) * k + 0.5).floor();
    }
    let shade = s0 + (s1 - s0) * k;
    let lum = (amb[0] * 0.3 + amb[1] * 0.59 + amb[2] * 0.11) / 255.0;
    let night = ((0.92 - lum) / 0.42).clamp(0.0, 1.0);
    let day = (phase / 0.7).clamp(0.0, 1.0);
    let sun = (day - 0.5) * 2.0;
    let (lx, ly) = if night > 0.9 {
        (-0.55, 0.34)
    } else {
        (sun * 1.15, 0.26 + 0.2 * sun * sun)
    };
    (amb, shade, night, lx, ly)
}

/// JS flicker: `power * (1 - flick + flick*(0.5 + 0.5*sin(t*9+seed)*sin(t*5.3+seed*1.7)))`.
#[inline]
pub fn power_eff(power: f32, flick: f32, seed: f32, t: f32) -> f32 {
    power
        * (1.0 - flick + flick * (0.5 + 0.5 * (t * 9.0 + seed).sin() * (t * 5.3 + seed * 1.7).sin()))
}

pub struct LightPlugin;

impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        let caps = app
            .world()
            .get_resource::<RenderCaps>()
            .copied()
            .unwrap_or_default();
        app.init_resource::<DayTime>()
            .init_resource::<LightState>()
            .init_resource::<LightCandidates>()
            .insert_resource(DirectionalLightShadowMap {
                size: caps.sun_map as usize,
            })
            .insert_resource(PointLightShadowMap {
                size: POINT_SHADOW_MAP,
            })
            .insert_resource(if HD2D_FILL_ACTIVE {
                GlobalAmbientLight::NONE
            } else {
                GlobalAmbientLight {
                    color: Color::WHITE,
                    brightness: 600.0,
                    ..default()
                }
            })
            .add_systems(Startup, spawn_lights)
            .add_systems(
                Update,
                (
                    (sync_level, update_day, shadow_setup)
                        .chain()
                        .in_set(Hd2dSystems::Fill),
                    clear_candidates.in_set(SpriteSystems::Prepare),
                    (draw_halos, place_point_lights)
                        .chain()
                        .in_set(crate::render::sprites::DrawStage::Late),
                ),
            );
    }
}

fn spawn_lights(mut commands: Commands, caps: Res<RenderCaps>) {
    let (depth_bias, normal_bias) = sun_biases(&caps);
    commands.spawn((
        Sun,
        DirectionalLight {
            illuminance: 3_000.0,
            shadow_maps_enabled: true,
            color: Color::srgb(1.0, 0.98, 0.94),
            shadow_depth_bias: depth_bias,
            shadow_normal_bias: normal_bias,
            ..default()
        },
        Transform::from_xyz(-0.5, 1.0, -0.6).looking_at(Vec3::ZERO, Vec3::Y),
        // layer 1 = shadow-only casters (cloud shadows, sprite shadow proxies); never layer 2 (overlay camera)
        bevy::camera::visibility::RenderLayers::from_layers(&[0, crate::render::fx::SHADOW_ONLY_LAYER]),
        cascade_config(&caps, crate::render::camera::BASE_DISTANCE),
    ));
    for i in 0..caps.point_lights.min(MAX_POINT_LIGHTS) {
        commands.spawn((
            PooledLight(i),
            PointLight {
                color: Color::LinearRgba(LinearRgba::rgb(WARM_LIGHT.x, WARM_LIGHT.y, WARM_LIGHT.z)),
                intensity: 0.0,
                range: 4.0,
                radius: 0.1,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, -50.0, 0.0),
            Visibility::Hidden,
        ));
    }
}

/// Sun shadow biases per tier (PLAN §3.5).
fn sun_biases(caps: &RenderCaps) -> (f32, f32) {
    if caps.is_full() { (0.02, 0.9) } else { (0.03, 1.2) }
}

/// Sun cascades per tier (PLAN §3.5): Full 2 cascades, the first ending just past the focus; Compat 1.
fn cascade_config(caps: &RenderCaps, distance: f32) -> CascadeShadowConfig {
    if caps.cascades >= 2 {
        let far = (distance * 2.4).clamp(24.0, 200.0);
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 1.0,
            maximum_distance: far,
            first_cascade_far_bound: (distance * 1.05).min(far * 0.9),
            overlap_proportion: 0.2,
        }
        .build()
    } else {
        let far = (distance * 2.2).clamp(24.0, 200.0);
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 1.0,
            maximum_distance: far,
            first_cascade_far_bound: far,
            overlap_proportion: 0.2,
        }
        .build()
    }
}

/// The light level follows `control::GraphicsQuality` (C4 owns the F2 key, the slow-frame watchdog and their toasts,
/// spec 07 §7). Dev screenshots render their first frames as fast as possible while pipelines compile: there an
/// automatic drop is ignored (a level chosen with F2 still applies).
fn sync_level(dev: Res<DevArgs>, q: Res<GraphicsQuality>, mut ls: ResMut<LightState>) {
    let level = if dev.screenshot.is_some() && q.lights_auto {
        2
    } else {
        q.lights.min(2)
    };
    if ls.level != level {
        ls.level = level;
    }
}

/// Ambient-light brightness that yields albedo × 1.0 (Bevy: radiance × exposure, default EV100 9.7 ≈ 1/998).
pub const AMBIENT_UNIT: f32 = 998.0;
/// Directional illuminance that yields albedo × 1.0 on a surface facing the light (Lambert ÷ π).
pub const SUN_UNIT: f32 = 998.0 * std::f32::consts::PI;

/// Splits a linear colour into (colour with max channel 1, scale).
fn color_and_scale(c: Vec3) -> (Color, f32) {
    let m = c.max_element();
    if m > 1e-6 && m.is_finite() {
        let n = c / m;
        (Color::LinearRgba(LinearRgba::rgb(n.x, n.y, n.z)), m)
    } else {
        (Color::WHITE, 0.0)
    }
}

/// Phase → look → sun / moon, ambient (until L7) and the `Hd2dLight` resource.
#[allow(clippy::too_many_arguments)]
fn update_day(
    dev: Res<DevArgs>,
    mirror: Res<Mirror>,
    rig: Res<CameraRig>,
    caps: Res<RenderCaps>,
    clock: Res<WorldClock>,
    mut day: ResMut<DayTime>,
    mut ls: ResMut<LightState>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut hd2d: ResMut<Hd2dLight>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
) {
    let phase = dev
        .time
        .map(|t| t.rem_euclid(1.0))
        .unwrap_or_else(|| ts_sim::defs::day_phase(mirror.view.time));
    let phase = if phase.is_finite() { phase } else { 0.3 };
    if (day.0 - phase).abs() > 1e-5 {
        day.0 = phase;
    }
    let off = ls.level == 0;
    let look = light_keys::look(if off { 0.28 } else { phase });
    ls.phase = phase;
    ls.night = look.night;
    ls.look = look;

    // key light (sun or moon)
    let (lcol, lscale) = color_and_scale(look.light_rgb);
    let focus = Vec3::new(rig.cur_focus.x * PX, GROUND_Y, rig.cur_focus.y * PX);
    let (depth_bias, normal_bias) = sun_biases(&caps);
    for (mut l, mut tf) in &mut sun {
        l.color = lcol;
        l.illuminance = look.light_mult * lscale * SUN_UNIT;
        l.shadow_maps_enabled = !off && look.light_mult > 1e-3;
        l.contact_shadows_enabled = caps.prepass_effects && ls.level >= 2;
        l.shadow_depth_bias = depth_bias;
        l.shadow_normal_bias = normal_bias;
        let want = Transform::from_translation(focus + look.to_light * 50.0).looking_at(focus, Vec3::Y);
        if *tf != want {
            *tf = want;
        }
    }

    // ambient: the open-zone sky fill until the materials add it themselves (L7)
    let fill_on = hd2d_fill_active();
    if fill_on {
        if ambient.brightness != 0.0 {
            *ambient = GlobalAmbientLight::NONE;
        }
    } else {
        let (c, s) = color_and_scale(look.fill_up(1.0));
        ambient.color = c;
        ambient.brightness = s * AMBIENT_UNIT;
    }

    // HD-2D uniform + light data for the materials / other modules
    let tiles = mirror
        .map()
        .map(|m| Vec2::new(m.w.max(1) as f32, m.h.max(1) as f32))
        .unwrap_or(Vec2::new(ts_sim::MAP_W as f32, ts_sim::MAP_H as f32));
    let fill_scale = if fill_on { 1.0 } else { 0.0 };
    // whole seconds: the materials are re-pushed at most every 0.5 s anyway
    let t = (clock.t % 100_000.0).floor() as f32;
    hd2d.uniform = Hd2dLightUniform::from_look(&look, tiles, fill_scale, t);
    hd2d.sun_dir = look.to_light;
    let lc = look.light_rgb * look.light_mult;
    hd2d.light_color = LinearRgba::rgb(lc.x, lc.y, lc.z);
    hd2d.haze = Color::LinearRgba(LinearRgba::rgb(look.haze.x, look.haze.y, look.haze.z));
    hd2d.night = look.night;
    hd2d.lit = !off;
}

/// Shadow map size per quality level and the cascades following the zoom (PLAN §3.5).
fn shadow_setup(
    caps: Res<RenderCaps>,
    ls: Res<LightState>,
    rig: Res<CameraRig>,
    mut map: ResMut<DirectionalLightShadowMap>,
    mut q: Query<&mut CascadeShadowConfig, With<Sun>>,
    mut last_distance: Local<f32>,
) {
    let size = if ls.level >= 2 { caps.sun_map as usize } else { 1024 };
    if map.size != size {
        map.size = size;
    }
    let d = rig.distance();
    if (d - *last_distance).abs() > *last_distance * 0.08 || q.iter().any(|c| c.bounds.is_empty()) {
        *last_distance = d;
        for mut c in &mut q {
            *c = cascade_config(&caps, d);
        }
    }
}

fn clear_candidates(mut c: ResMut<LightCandidates>) {
    c.list.clear();
}

/// Night halos: additive glow sprites at the light sources (`r·0.62`, alpha `0.3·night·power_eff`). Only without
/// bloom (quality 0, `--post off`): Octopath has no sprite halos, bloom does that job (PLAN §3.8).
#[allow(clippy::too_many_arguments)]
fn draw_halos(
    atlas: Res<SpriteAtlas>,
    sheets: Res<Sheets>,
    basis: Res<Basis>,
    ls: Res<LightState>,
    post: Res<crate::render::post::PostState>,
    clock: Res<WorldClock>,
    cands: Res<LightCandidates>,
    mut batches: ResMut<SpriteBatches>,
) {
    // the camera's actual bloom (also honours the browser's `?nopost` and the quality level)
    let bloom_on = post.flags.bloom;
    if bloom_on || !atlas.ready || !basis.valid || ls.night <= 0.02 || sheets.glow == NONE {
        return;
    }
    let t = clock.t as f32;
    let f = *atlas.frame(sheets.glow, 0);
    let mut p = Painter {
        batches: &mut batches,
        basis: &basis,
        atlas: &atlas,
    };
    for l in &cands.list {
        let pe = power_eff(l.power, l.flick, l.seed, t);
        let a = (0.3 * ls.night * pe).clamp(0.0, 1.0);
        if a < 0.01 {
            continue;
        }
        let size = l.r * 0.62 * 2.0;
        let scale = size / f.w.max(1) as f32;
        p.frame(
            Layer::Dynamic,
            Flavor::Glow,
            &f,
            f.w as f32 * 0.5,
            f.h as f32 * 0.5,
            l.pos,
            crate::render::sprites::SpriteOpts {
                scale,
                color: [a, a, a, a],
                fold: false,
                pull: 1.0,
                ..default()
            },
        );
    }
}

/// Shadowed point-light slots held across frames (hysteresis).
#[derive(Default)]
struct ShadowSlots {
    /// position of the chosen source and the time it got the slot
    chosen: Vec<(Vec3, f64)>,
}

/// Same light source as last frame (sources have no id; they move at most a little).
fn same_source(a: Vec3, b: Vec3) -> bool {
    a.distance_squared(b) < 0.35 * 0.35
}

/// Picks the strongest / nearest candidates and updates the pooled point lights.
#[allow(clippy::too_many_arguments)]
fn place_point_lights(
    basis: Res<Basis>,
    ls: Res<LightState>,
    caps: Res<RenderCaps>,
    clock: Res<WorldClock>,
    time: Res<Time<Real>>,
    mut cands: ResMut<LightCandidates>,
    mut slots: Local<ShadowSlots>,
    mut q: Query<(&PooledLight, &mut PointLight, &mut Transform, &mut Visibility)>,
) {
    let t = clock.t as f32;
    let now = time.elapsed_secs_f64();
    let active = match ls.level {
        0 => 0,
        1 => POINT_LIGHTS_LIGHT_QUALITY.min(caps.point_lights),
        _ => caps.point_lights,
    };
    let shadow_n = if ls.level >= 2 { caps.point_shadows } else { 0 };
    let centre = {
        let c = basis.cull;
        Vec3::new(
            (c[0] + c[2]) * 0.5 / ts_sim::TILE,
            0.0,
            (c[1] + c[3]) * 0.5 / ts_sim::TILE,
        )
    };
    let list = &mut cands.list;
    list.retain(|l| l.pos.is_finite() && l.r.is_finite() && l.r > 0.0 && l.power.is_finite() && l.power > 0.0);
    // by day the warm pools only read in shade (L5); coloured VFX lights (explosions, heals) keep at least half their
    // strength so they still light the ground in their colour (L7)
    let night_k = 0.04 + 0.96 * ls.night;
    let day_k = |l: &LightSrc| if l.color == WARM_LIGHT { night_k } else { night_k.max(0.5) };
    // shadow slots: keep held sources that still exist; fill free slots with the nearest shadow candidates. A pool
    // dimmed by daylight casts no visible shadow: it gets no cube map (6 shadow passes saved per slot).
    let mut shadowed: Vec<usize> = Vec::new();
    if shadow_n > 0 {
        let mut by_dist: Vec<usize> =
            (0..list.len()).filter(|&i| list[i].shadow && day_k(&list[i]) >= SHADOW_MIN_DAY_K).collect();
        by_dist.sort_by(|&a, &b| {
            let da = (list[a].pos - centre).with_y(0.0).length_squared();
            let db = (list[b].pos - centre).with_y(0.0).length_squared();
            da.total_cmp(&db)
        });
        let wanted: Vec<usize> = by_dist.iter().copied().take(shadow_n).collect();
        let mut next: Vec<(Vec3, f64)> = Vec::new();
        for &(pos, since) in &slots.chosen {
            let Some(i) = by_dist.iter().copied().find(|&i| same_source(list[i].pos, pos)) else {
                continue;
            };
            // a held source that is no longer wanted gives its slot up after the hold time
            if wanted.contains(&i) || now - since < SHADOW_SLOT_HOLD {
                next.push((list[i].pos, since));
                shadowed.push(i);
            }
        }
        for &i in &wanted {
            if shadowed.len() >= shadow_n {
                break;
            }
            if !shadowed.contains(&i) {
                next.push((list[i].pos, now));
                shadowed.push(i);
            }
        }
        slots.chosen = next;
    } else {
        slots.chosen.clear();
    }
    // the remaining pool: nearest / strongest first
    let mut rest: Vec<usize> = (0..list.len()).filter(|i| !shadowed.contains(i)).collect();
    rest.sort_by(|&a, &b| {
        let score = |l: &LightSrc| (l.pos - centre).with_y(0.0).length_squared() / (l.power * l.r).max(1e-3);
        score(&list[a]).total_cmp(&score(&list[b]))
    });
    let order: Vec<usize> = shadowed.iter().copied().chain(rest).take(active).collect();
    for (pl, mut light, mut tf, mut vis) in &mut q {
        let src = order.get(pl.0).map(|&i| (list[i], pl.0 < shadowed.len()));
        match src {
            Some((l, shadow)) => {
                let pe = power_eff(l.power, l.flick, l.seed, t);
                let rk = l.r / 200.0;
                light.range = l.r / ts_sim::TILE * POOL_RANGE;
                light.intensity = POOL_LUMENS * pe * day_k(&l) * rk * rk;
                light.color = Color::LinearRgba(LinearRgba::rgb(l.color.x, l.color.y, l.color.z));
                if light.shadow_maps_enabled != shadow {
                    light.shadow_maps_enabled = shadow;
                }
                tf.translation = l.pos + Vec3::Y * (LIGHT_LIFT * rk).clamp(LIGHT_LIFT_RANGE.0, LIGHT_LIFT_RANGE.1);
                if *vis != Visibility::Inherited {
                    *vis = Visibility::Inherited;
                }
            }
            None => {
                if light.shadow_maps_enabled {
                    light.shadow_maps_enabled = false;
                }
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_day_values() {
        let (a, s, n, _, _) = day_values(0.1);
        assert_eq!(a, [255.0, 251.0, 240.0]);
        assert!((s - 0.3).abs() < 1e-6);
        assert_eq!(n, 0.0);
        let (a, _, n, lx, ly) = day_values(0.8);
        assert_eq!(a, [108.0, 124.0, 196.0]);
        assert_eq!(n, 1.0);
        assert_eq!((lx, ly), (-0.55, 0.34));
    }

    #[test]
    fn flicker_bounds() {
        for i in 0..100 {
            let v = power_eff(1.0, 0.35, 3.0, i as f32 * 0.1);
            assert!((0.65..=1.0001).contains(&v));
        }
    }

    #[test]
    fn cascades_per_tier() {
        let full = cascade_config(&RenderCaps::full_native(), 26.0);
        assert_eq!(full.bounds.len(), 2);
        assert!((full.bounds[0] - 26.0 * 1.05).abs() < 0.5, "{:?}", full.bounds);
        assert!((full.bounds[1] - 26.0 * 2.4).abs() < 0.5);
        let compat = cascade_config(&RenderCaps::compat(), 26.0);
        assert_eq!(compat.bounds.len(), 1);
        assert!((compat.bounds[0] - 26.0 * 2.2).abs() < 0.5);
    }

    #[test]
    fn light_colour_split() {
        let (c, s) = color_and_scale(Vec3::new(2.0, 1.0, 0.5));
        assert_eq!(s, 2.0);
        assert_eq!(c, Color::LinearRgba(LinearRgba::rgb(1.0, 0.5, 0.25)));
        assert_eq!(color_and_scale(Vec3::ZERO).1, 0.0);
    }
}
