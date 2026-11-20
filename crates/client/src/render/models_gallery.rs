// OWNER: HD-2D module MODELS — `--gallery` (dev only): every 3D kind, colour and state on a flat stage
// (docs/hd2d/PLAN.md §4.8, checks G1–G9, vignette metric V15).
//
// After the match starts, a flat grass plate (`terrain::spawn_flat_stage`, seed-7 open sea window 116..156 × 171..191,
// level 0; camera `--cam 136,181`, `TS_NOFOG=1`) and rows of models, back (north) to front (south):
//   (2) the 13 coloured buildings in Blue + a palisade chain (front, vertical, corner), done;
//   (3) House, Barracks, Castle in the five colours;
//   (4) Barracks states: construction 25 % / 75 %, damaged (fire anchors), ghost valid, ghost invalid, dying t = 0.3 s;
//   (1) every neutral model: capture points, props, rocks, water rocks, resources, stumps, pickups, chests;
//   (5) reference sprites for scale (Pawn, Warrior, a pine, a bush) drawn through `Painter`.
// Row (6) (2D vegetation presentation modes) belongs to SPRITES (S9); `GalleryStage` tells them where the stage is.
// `TS_GALLERY_SPRITES=1` also draws each model's sprite just east of it (scale / footprint review, G2).

use super::table::MODEL_TABLE;
use super::world::{MODE_DITHER, MODE_GHOST_BAD, MODE_GHOST_OK, MODE_SOLID, spawn_inst, tag, tag_solid};
use super::{ModelKind, ModelLibrary, PickupModel, SocketFx, SocketFxRequests, SocketKind};
use crate::AppState;
use crate::assets::SpriteAtlas;
use crate::dev::DevArgs;
use crate::mirror::Mirror;
use crate::render::anim::{AnimKey, UnitSheetCache, WorldClock};
use crate::render::consts::{PX, level_y};
use crate::render::sprites::{Basis, DrawStage, Flavor, Layer, Painter, SpriteBatches, SpriteOpts};
use crate::render::sprites_world::{NONE, Sheets};
use crate::render::terrain::{TerrainMaterial, TerrainTextures, spawn_flat_stage};
use bevy::prelude::*;
use ts_sim::defs::{AnimKind, BuildingKind, Dir5, KingdomColor, PointKind, PropKind, TREE_DEF, UnitKind};

/// Stage rectangle (cells) on seed 7: the whole open-sea window around PLAN §4.8's 116..156 × 171..191 (all water, tested).
pub const STAGE: IRect = IRect {
    min: IVec2::new(113, 164),
    max: IVec2::new(163, 192),
};

/// Where the gallery stage is (for SPRITES' row 6), once spawned.
#[derive(Resource, Default, Clone, Debug)]
pub struct GalleryStage {
    pub spawned: bool,
    pub rect: IRect,
    /// ground height of the stage top
    pub ground_y: f32,
    /// first free row (cells) south of the model rows: SPRITES may use `row6.y .. rect.max.y`
    pub row6: IVec2,
}

/// One gallery item drawn every frame (sockets, sprite comparisons).
#[derive(Clone, Debug)]
struct Item {
    kind: ModelKind,
    variant: u8,
    color: KingdomColor,
    tf: Transform,
    /// sim px foot
    foot_px: Vec2,
    /// east edge of the model (px) for the comparison sprite
    east_px: f32,
    fires: bool,
}

#[derive(Resource, Default)]
struct GalleryState {
    items: Vec<Item>,
    refs: Vec<(u8, Vec2)>,
}

pub struct GalleryPlugin;

impl Plugin for GalleryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GalleryStage>()
            .init_resource::<GalleryState>()
            .add_systems(
                Update,
                (gallery_setup, gallery_frame)
                    .chain()
                    .in_set(DrawStage::Fill)
                    .run_if(in_state(AppState::InGame))
                    .run_if(gallery_on),
            )
            .add_systems(OnExit(AppState::InGame), |mut s: ResMut<GalleryStage>, mut g: ResMut<GalleryState>| {
                *s = GalleryStage::default();
                *g = GalleryState::default();
            });
    }
}

/// Flow layout: items left to right, wrapping into new rows southwards.
struct Flow {
    x: f32,
    z: f32,
    row_depth: f32,
    x0: f32,
    x1: f32,
    gap: f32,
}

impl Flow {
    /// Returns the foot (world XZ) of an item `w` wide and `d` deep (world units), front-aligned.
    fn place(&mut self, w: f32, d: f32) -> Vec2 {
        if self.x + w > self.x1 && self.x > self.x0 {
            self.newline();
        }
        let foot = Vec2::new(self.x + w * 0.5, self.z + d);
        self.x += w + self.gap;
        self.row_depth = self.row_depth.max(d);
        foot
    }

    fn newline(&mut self) {
        if self.row_depth > 0.0 {
            self.z += self.row_depth + self.gap;
        }
        self.x = self.x0;
        self.row_depth = 0.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn gallery_setup(
    mut commands: Commands,
    mirror: Res<Mirror>,
    lib: Res<ModelLibrary>,
    tt: Res<TerrainTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tmats: ResMut<Assets<TerrainMaterial>>,
    mut stage: ResMut<GalleryStage>,
    mut st: ResMut<GalleryState>,
) {
    if stage.spawned || !lib.ready() || tt.material.is_none() || mirror.map().is_none() {
        return;
    }
    stage.spawned = true;
    stage.rect = STAGE;
    spawn_flat_stage(&mut commands, &mut meshes, &mut tmats, STAGE, 0);
    let gy = level_y(0);
    stage.ground_y = gy;
    let cmp = std::env::var("TS_GALLERY_SPRITES").is_ok_and(|v| v == "1");
    let mut flow = Flow {
        x: STAGE.min.x as f32 + 0.5,
        z: STAGE.min.y as f32 + 0.3,
        row_depth: 0.0,
        x0: STAGE.min.x as f32 + 0.5,
        x1: STAGE.max.x as f32 - 0.5,
        gap: 0.3,
    };
    let mut items: Vec<Item> = Vec::new();
    let mut missing = Vec::new();
    // spawns one model at the next flow slot
    let mut put = |commands: &mut Commands,
                   flow: &mut Flow,
                   kind: ModelKind,
                   variant: u8,
                   color: KingdomColor,
                   t: u32,
                   shadow: bool,
                   sink: f32,
                   fires: bool|
     -> Option<Transform> {
        let Some(p) = lib.placement(kind, variant) else {
            missing.push(format!("{kind:?}"));
            return None;
        };
        let km = lib.kind(kind)?;
        // footprint of the yawed AABB (world units)
        let r = p.rot();
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for i in 0..8 {
            let c = Vec3::new(
                if i & 1 == 0 { km.aabb.0.x } else { km.aabb.1.x },
                0.0,
                if i & 4 == 0 { km.aabb.0.z } else { km.aabb.1.z },
            );
            let q = r * c * p.scale;
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let (w, d) = (hi.x - lo.x, hi.z - lo.z);
        let slot_w = if cmp { w * 2.0 + 0.3 } else { w };
        let f = flow.place(slot_w, d);
        // centre the model in its half of the slot (x), front edge on the slot's front line
        let cx = if cmp { f.x - slot_w * 0.5 + w * 0.5 } else { f.x } - (lo.x + hi.x) * 0.5;
        let foot = Vec3::new(cx, gy, f.y);
        let mut tf = p.transform(foot);
        tf.translation.y -= sink * p.height;
        spawn_inst(commands, &lib, kind, variant, color, tf, t, true, shadow)?;
        items.push(Item {
            kind,
            variant,
            color,
            tf,
            foot_px: Vec2::new(cx, f.y) / PX,
            east_px: (cx + hi.x) / PX,
            fires,
        });
        Some(tf)
    };
    let blue = KingdomColor::Blue;
    // (2) coloured buildings in Blue
    for row in MODEL_TABLE.iter().filter(|r| r.family.is_some()) {
        put(&mut commands, &mut flow, row.kind, 0, blue, tag_solid(0), true, 0.0, false);
    }
    // palisade chain (auto-tiled like the game): three front segments ending in a corner, a vertical run north
    {
        let f = flow.place(3.2, 3.0);
        let (c0x, c0y) = ((f.x - 1.5).floor() as i32, (f.y - 1.0).floor() as i32);
        let cells = [(c0x, c0y), (c0x + 1, c0y), (c0x + 2, c0y), (c0x + 2, c0y - 1), (c0x + 2, c0y - 2)];
        let set: bevy::platform::collections::HashSet<(i32, i32)> = cells.iter().copied().collect();
        for (cx, cy) in cells {
            let shape = super::world::wall_shape(&set, cx, cy);
            for v in [0u8, 1] {
                if shape & (1 << v) != 0
                    && let Some(p) = lib.placement(ModelKind::Wall, v)
                {
                    let tf = Transform {
                        translation: Vec3::new(cx as f32 + 0.5, gy, cy as f32 + 0.5),
                        rotation: p.rot(),
                        scale: Vec3::splat(p.scale),
                    };
                    spawn_inst(&mut commands, &lib, ModelKind::Wall, v, blue, tf, tag_solid(0), true, true);
                }
            }
        }
    }
    flow.newline();
    debug!("galleria: sezione fino a z = {:.1}", flow.z);
    // (3) House (3 variants), Barracks, Castle × 5 colours
    for c in KingdomColor::ALL {
        for (k, v) in [(BuildingKind::House, 0u8), (BuildingKind::Barracks, 0), (BuildingKind::Castle, 0)] {
            put(&mut commands, &mut flow, ModelKind::Building(k), v, *c, tag_solid(0), true, 0.0, false);
        }
    }
    for v in [1u8, 2] {
        put(&mut commands, &mut flow, ModelKind::Building(BuildingKind::House), v, blue, tag_solid(0), true, 0.0, false);
    }
    flow.newline();
    debug!("galleria: sezione fino a z = {:.1}", flow.z);
    // (4) Barracks states
    let barracks = ModelKind::Building(BuildingKind::Barracks);
    let h = lib.placement(barracks, 0).map_or(1.0, |p| p.height);
    for prog in [0.25f32, 0.75] {
        if let Some(tf) = put(&mut commands, &mut flow, barracks, 0, blue, tag(MODE_SOLID, prog, 0, false, h, 0.0), true, 0.0, false) {
            spawn_inst(&mut commands, &lib, barracks, 0, blue, tf, tag(MODE_DITHER, prog, 0, true, h, 0.3), true, false);
        }
    }
    put(&mut commands, &mut flow, barracks, 0, blue, tag_solid(0), true, 0.0, true);
    put(&mut commands, &mut flow, barracks, 0, blue, tag(MODE_GHOST_OK, 0.0, 0, false, h, 0.0), false, 0.0, false);
    put(&mut commands, &mut flow, barracks, 0, blue, tag(MODE_GHOST_BAD, 0.0, 0, false, h, 0.0), false, 0.0, false);
    // dying, frozen at t = 0.3 s of 0.6 s
    put(&mut commands, &mut flow, barracks, 0, blue, tag(MODE_DITHER, 0.5, 0, false, h, 0.0), false, 0.5, false);
    flow.newline();
    debug!("galleria: sezione fino a z = {:.1}", flow.z);
    // (1) neutral models
    for k in PointKind::ALL {
        put(&mut commands, &mut flow, ModelKind::Point(*k), 0, blue, tag_solid(0), true, 0.0, false);
    }
    for row in MODEL_TABLE.iter().filter(|r| {
        r.family.is_none() && !matches!(r.kind, ModelKind::Point(_) | ModelKind::Wall)
    }) {
        put(&mut commands, &mut flow, row.kind, 0, blue, tag_solid(0), true, 0.0, false);
    }
    // a depleted gold stage (dither 45 %)
    put(&mut commands, &mut flow, ModelKind::GoldStage(3), 0, blue, tag(MODE_DITHER, 0.45, 0, false, 0.0, 0.0), false, 0.0, false);
    flow.newline();
    debug!("galleria: sezione fino a z = {:.1}", flow.z);
    // (5) reference sprites (drawn per frame)
    let z = flow.z + 0.8;
    st.refs = (0..4u8)
        .map(|i| (i, Vec2::new(STAGE.min.x as f32 + 1.5 + i as f32 * 2.0, z) / PX))
        .collect();
    stage.row6 = IVec2::new(STAGE.min.x, (z + 0.5).ceil() as i32);
    if !missing.is_empty() {
        warn!("galleria: modelli non pronti: {}", missing.join(", "));
    }
    if stage.row6.y > STAGE.max.y {
        warn!("galleria: le file escono dal palco (fino a y = {})", stage.row6.y);
    }
    info!("galleria: {} modelli", items.len());
    for it in &items {
        debug!("galleria: {:?} v{} {:?} @ ({:.1}, {:.1})", it.kind, it.variant, it.color, it.foot_px.x / 64.0, it.foot_px.y / 64.0);
    }
    st.items = items;
}

#[allow(clippy::too_many_arguments)]
fn gallery_frame(
    lib: Res<ModelLibrary>,
    st: Res<GalleryState>,
    stage: Res<GalleryStage>,
    clock: Res<WorldClock>,
    atlas: Res<SpriteAtlas>,
    sheets: Res<Sheets>,
    basis: Res<Basis>,
    mut cache: ResMut<UnitSheetCache>,
    mut batches: ResMut<SpriteBatches>,
    mut sockets: ResMut<SocketFxRequests>,
) {
    if !stage.spawned {
        return;
    }
    let t = clock.t;
    // sockets of every item (sparkles always on in the gallery) + damage-fire anchors on the "damaged" Barracks
    for (n, it) in st.items.iter().enumerate() {
        let Some(km) = lib.kind(it.kind) else { continue };
        let s = it.tf.scale.x;
        for so in &km.sockets {
            sockets.list.push(SocketFx {
                pos: it.tf.transform_point(so.pos),
                kind: so.kind,
                height_world: so.height_m * s,
                frames: so.frames,
                fps: so.fps,
                phase: n as f32 * 1.7,
            });
        }
        if it.fires
            && let Some(p) = lib.placement(it.kind, it.variant)
        {
            for i in 0..3u32 {
                let a = super::bake_anchor(&lib, it.kind, it.variant, &it.tf, i * 5 + 1);
                if let Some(pos) = a {
                    sockets.list.push(SocketFx {
                        pos,
                        kind: SocketKind::Fire,
                        height_world: 0.9 * p.scale,
                        frames: 8,
                        fps: 10.0,
                        phase: i as f32 * 3.0,
                    });
                }
            }
        }
    }
    if !atlas.ready || !sheets.ready || !basis.valid || batches.pages == 0 {
        return;
    }
    let gy = stage.ground_y;
    let mut p = Painter {
        batches: &mut batches,
        basis: &basis,
        atlas: &atlas,
    };
    // (5) reference sprites: Pawn, Warrior, a pine, a bush
    for &(i, px) in &st.refs {
        let foot = Vec3::new(px.x * PX, gy, px.y * PX);
        match i {
            0 | 1 => {
                let kind = if i == 0 { UnitKind::Pawn } else { UnitKind::Warrior };
                let key = AnimKey {
                    color: KingdomColor::Blue,
                    kind,
                    anim: AnimKind::Idle,
                    dir: Dir5::Down,
                    carry: None,
                    tool: None,
                };
                if let Some((sh, fps)) = cache.get(&atlas, key) {
                    p.sprite(Layer::Dynamic, Flavor::Lit, sh, (t * fps as f64).floor() as i64, foot, SpriteOpts::default());
                }
            }
            2 => {
                let sh = sheets.trees[0];
                if sh != NONE {
                    let f = *atlas.frame(sh, (t * 8.0).floor() as i64);
                    p.frame(Layer::Dynamic, Flavor::Lit, &f, 96.0, TREE_DEF[0].0 as f32, foot, SpriteOpts::default());
                }
            }
            _ => {
                let sh = sheets.bush[0];
                if sh != NONE {
                    p.sprite(Layer::Dynamic, Flavor::Lit, sh, (t * 8.0).floor() as i64, foot, SpriteOpts::default());
                }
            }
        }
    }
    // optional: each model's sprite east of it
    if !std::env::var("TS_GALLERY_SPRITES").is_ok_and(|v| v == "1") {
        return;
    }
    for it in &st.items {
        let (w_px, _) = sprite_size(&atlas, &sheets, it.kind, it.color, it.variant);
        if w_px <= 0.0 {
            continue;
        }
        let fx = it.east_px + 20.0 + w_px * 0.5;
        let foot = Vec3::new(fx * PX, gy, it.foot_px.y * PX);
        draw_sprite(&mut p, &atlas, &sheets, it.kind, it.color, it.variant, foot);
    }
}

/// Sheet of a kind's sprite (anchored by the sheet) and its frame anchor.
fn sprite_of(sheets: &Sheets, kind: ModelKind, color: KingdomColor, variant: u8) -> Option<(u32, Option<(f32, f32)>, f32)> {
    let s = match kind {
        ModelKind::Building(k) => (sheets.building(color, k, variant), None, 1.0),
        ModelKind::Wall => (sheets.building(color, BuildingKind::Wall, 0), None, 1.0),
        ModelKind::Point(k) => (sheets.points[k.index()], None, 1.0),
        ModelKind::GoldStage(s) => (sheets.gold_stone[(s.clamp(1, 6) - 1) as usize], Some((64.0, 82.0)), 1.0),
        ModelKind::GoldBig => (sheets.gold_big, None, 1.0),
        ModelKind::Stone(s) => (sheets.stones[(s.clamp(1, 3) - 1) as usize], None, 1.0),
        ModelKind::StoneBig => (sheets.stone_big, None, 1.0),
        ModelKind::Stump(s) => {
            let v = (s.clamp(1, 4) - 1) as usize;
            (sheets.stumps[v], Some((96.0, TREE_DEF[v].1 as f32)), 1.0)
        }
        ModelKind::Rock(s) => (sheets.rock[(s.clamp(1, 4) - 1) as usize], Some((32.0, 50.0)), 1.0),
        ModelKind::WaterRock(s) => (sheets.water_rock[(s.clamp(1, 4) - 1) as usize], Some((32.0, 36.0)), 1.0),
        ModelKind::Pickup(PickupModel::Gold) => (sheets.gold_res, Some((64.0, 70.0)), 1.5),
        ModelKind::Pickup(PickupModel::Stone) => (sheets.stone_res, Some((13.0, 20.0)), 1.5),
        ModelKind::Pickup(PickupModel::Wood) => (sheets.wood_res, Some((32.0, 42.0)), 1.5),
        ModelKind::Pickup(PickupModel::Meat) => (sheets.meat_res, Some((32.0, 42.0)), 1.5),
        ModelKind::Chest => return prop_sprite(sheets, PropKind::Chest),
        ModelKind::ChestOpen => return prop_sprite(sheets, PropKind::ChestOpen),
        ModelKind::Prop(k) => return prop_sprite(sheets, k),
    };
    (s.0 != NONE).then_some(s)
}

fn prop_sprite(sheets: &Sheets, k: PropKind) -> Option<(u32, Option<(f32, f32)>, f32)> {
    let sh = sheets.props.get(k.index()).copied().unwrap_or(NONE);
    let (w, h) = k.size();
    (sh != NONE).then_some((sh, Some(((w / 2) as f32, h as f32)), 1.0))
}

fn sprite_size(atlas: &SpriteAtlas, sheets: &Sheets, kind: ModelKind, color: KingdomColor, variant: u8) -> (f32, f32) {
    match sprite_of(sheets, kind, color, variant) {
        Some((sh, _, scale)) => {
            let s = atlas.sheet(sh);
            (s.fw * scale, s.fh * scale)
        }
        None => (0.0, 0.0),
    }
}

fn draw_sprite(p: &mut Painter, atlas: &SpriteAtlas, sheets: &Sheets, kind: ModelKind, color: KingdomColor, variant: u8, foot: Vec3) {
    let Some((sh, anchor, scale)) = sprite_of(sheets, kind, color, variant) else {
        return;
    };
    let s = *atlas.sheet(sh);
    let f = *atlas.frame(sh, 0);
    let (ax, ay) = match (anchor, kind) {
        (Some(a), _) => a,
        (None, ModelKind::GoldBig | ModelKind::StoneBig) => ((s.fw * 0.5).floor(), s.fh),
        (None, ModelKind::Stone(_)) => ((s.fw * 0.5).floor(), s.fh - 2.0),
        _ => (s.ax, s.ay),
    };
    p.frame(Layer::Dynamic, Flavor::Lit, &f, ax, ay, foot, SpriteOpts {
        scale,
        ..default()
    });
}

fn gallery_on(d: Option<Res<DevArgs>>) -> bool {
    d.is_some_and(|d| d.gallery)
}

#[cfg(test)]
mod tests {
    /// Prints the largest all-water rectangle around the stage on seed 7 (layout helper).
    #[test]
    fn stage_is_water_on_seed_7() {
        let g = ts_sim::mapgen::generate(7, &ts_sim::world::MatchSetup::default());
        let m = &g.map;
        let water = |x0: i32, y0: i32, x1: i32, y1: i32| {
            (y0..y1).all(|y| (x0..x1).all(|x| m.inside(x, y) && !m.is_land(m.idx(x, y))))
        };
        assert!(water(super::STAGE.min.x, super::STAGE.min.y, super::STAGE.max.x, super::STAGE.max.y));
        let (mut x0, mut y0, mut x1, mut y1) = (116, 171, 156, 191);
        assert!(water(113, 164, 163, 192));
        loop {
            let mut grew = false;
            if water(x0 - 1, y0, x1, y1) { x0 -= 1; grew = true; }
            if water(x0, y0, x1 + 1, y1) { x1 += 1; grew = true; }
            if water(x0, y0 - 1, x1, y1) { y0 -= 1; grew = true; }
            if water(x0, y0, x1, y1 + 1) { y1 += 1; grew = true; }
            if !grew { break; }
        }
        println!("water rect {x0}..{x1} x {y0}..{y1}");
    }
}
