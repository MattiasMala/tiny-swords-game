// OWNER: HD-2D module SPRITES — ambient 2D effects of the HD-2D look (docs/hd2d/PLAN.md §3.4, §3.9, V2, W1).
//
// * Contact blobs: a soft dark ellipse under every unit and sheep (2:1 on screen, width 0.9 × the hit width),
//   `Translucent` ground quad, alpha 0.18 by day → 0.40 at night (Live A Live's per-map blob strength).
// * Motes (quality level 2 only): dust specks by day (≤ 30, 1–2 px, warm, HDR ×2), fireflies near trees at night
//   (≤ 25, yellow-green, HDR ×4, blinking) and embers rising from the fire sockets (×3). Additive `Glow` specks so
//   they fade smoothly and bloom (bokeh discs out of focus). World-anchored and deterministic from `WorldClock`
//   (frozen while the game is paused), never inside unexplored fog.
// * Water-rock ripples: the 3D water rocks lose their 2D ripple; `water_rock_ring` draws an animated ring decal
//   (16 frames, 10 fps, per-rock phase) on the water (called from the static layer).

use crate::assets::SpriteAtlas;
use crate::mirror::Mirror;
use crate::render::anim::{WorldClock, hash01};
use crate::render::consts::{PX, WATER_Y};
use crate::render::hd2d::Hd2dLight;
use crate::render::light::LightState;
use crate::render::models::{SocketFxRequests, SocketKind};
use crate::render::sprites::{
    Basis, DrawStage, Flavor, Layer, Painter, SpriteBatches, SpriteOpts, drawable, foot_world,
};
use crate::render::sprites_world::{Fog, NONE, Scenery, Sheets};
use crate::render::terrain::FogTexture;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use ts_sim::TILE;
use ts_sim::defs::{NodeKind, UnitKind};
use ts_sim::snapshot_types::UF_INSIDE;

/// Blob alpha by day / at night.
const BLOB_DAY: f32 = 0.18;
const BLOB_NIGHT: f32 = 0.40;
/// `ground_quad` lifts by 0.02: blobs lie at +0.003, under the folded feet rows of the billboards (+0.004).
const BLOB_DROP: Vec3 = Vec3::new(0.0, -0.017, 0.0);
/// Blob colour (deep navy: shadows are never neutral black).
const BLOB_RGB: [f32; 3] = [0.02, 0.025, 0.06];

/// Mote budgets.
const MAX_DUST: usize = 30;
const MAX_FIREFLIES: usize = 25;
/// Dust cells (px): two specks per world-anchored 6×6-tile block.
const DUST_BLOCK: f32 = 384.0;
const DUST_PER_BLOCK: u32 = 2;
/// Lifetime of one dust speck (s).
const DUST_LIFE: f64 = 7.0;
/// Embers per fire socket and their life (s).
const EMBERS_PER_FIRE: u32 = 3;
const EMBER_LIFE: f64 = 1.4;
/// Fireflies are pulled this far (world units) towards the camera: drawn over the foliage of their tree.
const FIREFLY_PULL: f32 = 1.6;
/// Share of the living trees in view that host a firefly (before the occlusion test).
const FIREFLY_SHARE: f32 = 0.5;
/// Diameter (sprite px) of the soft halo around a firefly.
const FIREFLY_HALO_PX: f32 = 14.0;

/// Sim cell of a sim point (px).
#[inline]
fn cell_of(x: f32, y: f32) -> (i32, i32) {
    ((x / TILE).floor() as i32, (y / TILE).floor() as i32)
}

pub struct FxAmbientPlugin;

impl Plugin for FxAmbientPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                draw_blobs.in_set(DrawStage::Fill),
                draw_motes.in_set(DrawStage::Late),
            )
                .run_if(in_state(crate::AppState::InGame)),
        );
    }
}

/// Night factor 0..1 (the HD-2D light state, or the day/night cycle while LIGHT has not filled it yet).
fn night_of(light: &Hd2dLight, ls: &LightState) -> f32 {
    light.night.max(ls.night).clamp(0.0, 1.0)
}

/// Animated ripple ring around a 3D water rock at sim point `(x, y)` (W1): 16 frames at 10 fps, per-rock phase.
/// `(x, y)` = centre of the rock (sim px), `hx` = ring half width at its largest frame (sprite px).
#[allow(clippy::too_many_arguments)]
pub fn water_rock_ring(p: &mut Painter, sheets: &Sheets, x: f32, y: f32, hx: f32, phase: f32, t: f64, tint: [f32; 4]) {
    let sh = sheets.ripple;
    if sh == NONE {
        return;
    }
    let fr = (t * 10.0 + phase.floor() as f64).floor() as i64;
    let f = *p.atlas.frame(sh, fr);
    // `ground_quad` lifts by 0.02: the ring lies at WATER_Y + 0.004
    let c = Vec3::new(x * PX, WATER_Y + 0.004 - 0.02, y * PX);
    // a circle on the water seen at the camera pitch (≈ 45°)
    let hz = hx * 0.7;
    p.ground_quad(Layer::Static, Flavor::Translucent, &f, c, hx, hz, [
        tint[0],
        tint[1],
        tint[2],
        0.5,
    ]);
}

/// Soft contact blobs under units and sheep.
#[allow(clippy::too_many_arguments)]
fn draw_blobs(
    mirror: Res<Mirror>,
    atlas: Res<SpriteAtlas>,
    sheets: Res<Sheets>,
    basis: Res<Basis>,
    light: Res<Hd2dLight>,
    ls: Res<LightState>,
    time: Res<Time<Real>>,
    mut batches: ResMut<SpriteBatches>,
) {
    let Some(map) = drawable(&mirror, &atlas, &basis) else {
        return;
    };
    if !sheets.ready || sheets.blob == NONE || batches.pages == 0 || ls.level == 0 {
        return;
    }
    let night = night_of(&light, &ls);
    let a = BLOB_DAY + (BLOB_NIGHT - BLOB_DAY) * night;
    let col = [BLOB_RGB[0], BLOB_RGB[1], BLOB_RGB[2], a];
    let f = *atlas.frame(sheets.blob, 0);
    let now = time.elapsed_secs_f64();
    let mut p = Painter {
        batches: &mut batches,
        basis: &basis,
        atlas: &atlas,
    };
    for (id, u) in &mirror.view.units {
        if u.flags & UF_INSIDE != 0 {
            continue;
        }
        let pos = mirror
            .unit_pos_interp(*id, now)
            .unwrap_or(Vec2::new(u.x, u.y));
        if !basis.in_view(pos.x, pos.y, 120.0) {
            continue;
        }
        let d = u.kind.def();
        let hw = if d.siege || u.kind == UnitKind::Knight {
            40.0
        } else {
            24.0
        };
        let hx = 0.9 * hw;
        p.ground_quad(Layer::Dynamic, Flavor::Translucent, &f, foot_world(map, pos.x, pos.y) + BLOB_DROP, hx, hx * 0.5, col);
    }
    for s in mirror.view.sheep.values() {
        if !basis.in_view(s.x, s.y, 80.0) {
            continue;
        }
        let hx = 0.9 * 26.0;
        p.ground_quad(Layer::Dynamic, Flavor::Translucent, &f, foot_world(map, s.x, s.y) + BLOB_DROP, hx, hx * 0.5, col);
    }
}

/// Dust by day, fireflies at night, embers above the fire sockets (quality level 2).
#[allow(clippy::too_many_arguments)]
fn draw_motes(
    mirror: Res<Mirror>,
    atlas: Res<SpriteAtlas>,
    sheets: Res<Sheets>,
    basis: Res<Basis>,
    clock: Res<WorldClock>,
    light: Res<Hd2dLight>,
    ls: Res<LightState>,
    scenery: Res<Scenery>,
    sockets: Res<SocketFxRequests>,
    fog: Option<Res<FogTexture>>,
    mut batches: ResMut<SpriteBatches>,
) {
    let Some(map) = drawable(&mirror, &atlas, &basis) else {
        return;
    };
    if !sheets.ready || sheets.spark == NONE || batches.pages == 0 || ls.level < 2 {
        return;
    }
    let fog = Fog(fog.as_deref());
    let night = night_of(&light, &ls);
    let t = clock.t;
    let f = *atlas.frame(sheets.spark, 0);
    let (ax, ay) = (f.w as f32 * 0.5, f.h as f32 * 0.5);
    let mut p = Painter {
        batches: &mut batches,
        basis: &basis,
        atlas: &atlas,
    };
    let speck = |p: &mut Painter, x: f32, y: f32, lift: f32, scale: f32, pull: f32, rgb: [f32; 3]| {
        let foot = foot_world(map, x, y);
        p.frame(Layer::Dynamic, Flavor::Glow, &f, ax, ay, foot, SpriteOpts {
            scale,
            lift,
            color: [rgb[0], rgb[1], rgb[2], 1.0],
            fold: false,
            pull,
            ..default()
        });
    };
    // soft additive halo (the blob texture) around fireflies: reads as a glow even where the bloom is weak
    let halo_f = (sheets.blob != NONE).then(|| *atlas.frame(sheets.blob, 0));
    let halo = |p: &mut Painter, x: f32, y: f32, lift: f32, pull: f32, rgb: [f32; 3]| {
        let Some(hf) = halo_f else { return };
        let foot = foot_world(map, x, y);
        p.frame(Layer::Dynamic, Flavor::Glow, &hf, hf.w as f32 * 0.5, hf.h as f32 * 0.5, foot, SpriteOpts {
            scale: FIREFLY_HALO_PX / hf.w.max(1) as f32,
            lift,
            color: [rgb[0], rgb[1], rgb[2], 1.0],
            fold: false,
            pull,
            ..default()
        });
    };

    // ---- dust (day) ----
    let day = 1.0 - night;
    if day > 0.05 {
        let c = basis.cull;
        let (bx0, by0) = ((c[0] / DUST_BLOCK).floor() as i32, (c[1] / DUST_BLOCK).floor() as i32);
        let (bx1, by1) = ((c[2] / DUST_BLOCK).floor() as i32, (c[3] / DUST_BLOCK).floor() as i32);
        let mut n = 0usize;
        'blocks: for by in by0..=by1 {
            for bx in bx0..=bx1 {
                for k in 0..DUST_PER_BLOCK {
                    if n >= MAX_DUST {
                        break 'blocks;
                    }
                    let seed = (bx as u32).wrapping_mul(73_856_093) ^ (by as u32).wrapping_mul(19_349_663) ^ k;
                    let ph = hash01(seed, 1) as f64 * DUST_LIFE;
                    let cyc = (t + ph) / DUST_LIFE;
                    let epoch = cyc.floor() as u32;
                    let age = cyc.fract() as f32;
                    let s2 = seed ^ epoch.wrapping_mul(0x9E37_79B9);
                    let x0 = (bx as f32 + hash01(s2, 2)) * DUST_BLOCK;
                    let y0 = (by as f32 + hash01(s2, 3)) * DUST_BLOCK;
                    let tt = t as f32 + ph as f32;
                    let x = x0 + (tt * 0.45).sin() * 10.0 + age * 14.0;
                    let y = y0 + (tt * 0.31).cos() * 6.0;
                    if !basis.in_view(x, y, 0.0) || !fog.sees(x, y) {
                        continue;
                    }
                    n += 1;
                    let lift = 20.0 + hash01(s2, 4) * 70.0 + age * 12.0;
                    let b = (age * std::f32::consts::PI).sin() * day * 1.8;
                    let scale = if hash01(s2, 5) < 0.5 { 0.67 } else { 1.0 };
                    speck(&mut p, x, y, lift, scale, 0.0, [b, b * 0.92, b * 0.74]);
                }
            }
        }
    }

    // ---- fireflies (night): in the open air just south of the trees (forest edges, clearings) ----
    if night > 0.3 {
        let amounts = &mirror.view.node_amounts;
        let alive = |i: usize, n: &crate::render::sprites_world::NodeInfo| {
            n.kind == NodeKind::Tree && amounts.get(i).is_some_and(|&a| a > 0.0)
        };
        // cells of the living trees in view: a canopy standing south of a firefly would hide it
        let mut cells: HashSet<(i32, i32)> = HashSet::default();
        for (i, tree) in scenery.nodes.iter().enumerate() {
            if alive(i, tree) && basis.in_view(tree.x, tree.y, 260.0) {
                cells.insert(cell_of(tree.x, tree.y));
            }
        }
        let fade = ((night - 0.3) / 0.4).clamp(0.0, 1.0);
        let mut n = 0usize;
        for (i, tree) in scenery.nodes.iter().enumerate() {
            if n >= MAX_FIREFLIES {
                break;
            }
            if hash01(i as u32, 91) > FIREFLY_SHARE || !alive(i, tree) || !basis.in_view(tree.x, tree.y, 40.0) {
                continue;
            }
            let ph = hash01(i as u32, 92) * 40.0;
            let tt = t as f32 + ph;
            // blink: on for ~40 % of a 3–5 s cycle, smooth in and out
            let period = 3.0 + hash01(i as u32, 93) * 2.0;
            let w = ((tt / period).fract() * std::f32::consts::TAU).sin();
            let b = ((w - 0.2) / 0.8).clamp(0.0, 1.0);
            if b <= 0.01 {
                continue;
            }
            // wander in a 1.5-tile loop south of the trunk
            let x = tree.x + (tt * 0.5).sin() * 40.0 + (hash01(i as u32, 94) - 0.5) * 30.0;
            let y = tree.y + 56.0 + (tt * 0.37).cos() * 22.0;
            let (cx, cy) = cell_of(x, y);
            let hidden = (cy + 2..=cy + 3).any(|iy| cells.contains(&(cx, iy)));
            if hidden || !fog.knows(x, y) {
                continue;
            }
            n += 1;
            let lift = 26.0 + 26.0 * (0.5 + 0.5 * (tt * 0.8).sin());
            let k = 6.0 * b * fade;
            halo(&mut p, x, y, lift, FIREFLY_PULL, [0.75 * k * 0.12, k * 0.12, 0.3 * k * 0.12]);
            speck(&mut p, x, y, lift, 1.0, FIREFLY_PULL, [0.75 * k, 1.0 * k, 0.3 * k]);
        }
    }
    // ---- embers above the fire sockets ----
    for s in sockets.list.iter().filter(|s| s.kind == SocketKind::Fire) {
        if !s.pos.is_finite() {
            continue;
        }
        let seed = (s.pos.x * 64.0) as i32 as u32 ^ ((s.pos.z * 64.0) as i32 as u32).wrapping_mul(31);
        for j in 0..EMBERS_PER_FIRE {
            let ph = hash01(seed, 10 + j) as f64 * EMBER_LIFE;
            let cyc = (t + ph) / EMBER_LIFE;
            let age = cyc.fract() as f32;
            let e = cyc.floor() as u32;
            let dx = (hash01(seed ^ e, 20 + j) - 0.5) * 12.0 + (age * 9.0 + j as f32).sin() * 3.0;
            let rise = (0.6 + age * 1.6) * s.height_world.max(0.3) * 64.0;
            let x = s.pos.x / PX + dx;
            let y = s.pos.z / PX;
            let base_y = s.pos.y;
            let b = 4.0 * (1.0 - age) * (0.6 + 0.4 * night);
            let foot = Vec3::new(x * PX, base_y, y * PX);
            p.frame(Layer::Dynamic, Flavor::Glow, &f, ax, ay, foot, SpriteOpts {
                scale: 0.67,
                lift: rise,
                color: [b, b * 0.45, b * 0.12, 1.0],
                fold: false,
                pull: 0.15,
                ..default()
            });
        }
    }
}
