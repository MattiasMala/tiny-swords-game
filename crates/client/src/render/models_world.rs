// OWNER: HD-2D module MODELS — model entities in the match (docs/hd2d/PLAN.md §4.6, §3.6, §3.8, §4.7).
//
// One entity per instance: `Mesh3d(merged) + MeshMaterial3d(palette set) + Transform (front-aligned origin, yaw, fit
// scale) + MeshTag (state) + ModelInstance + Visibility`; animated parts are children (`ModelPart`). Only kinds the
// library `covers()` are spawned (the sprites draw the rest). Everything is despawned `OnExit(AppState::InGame)`.
//
// * static scenery (decor props, rocks, water rocks, capture points, gold/stone nodes): spawned once per
//   `Mirror::generation`, bucketed in 16×16-cell chunks; `Visibility` from `Fog::knows` at 5 Hz; nodes swap their
//   mesh when the stage changes, depleted nodes dither (mode 1, 45 %); tree stumps spawn / despawn with the tree.
// * buildings (`mirror.view.buildings`): spawn on a new id, respawn when the look changes; construction = solid half
//   clipped at the progress (mode 0) + dithered remainder above it (mode 1 inverted, 30 %); palisades auto-tiled
//   (front / vertical / corner); remembered ghosts follow the sprites' rule; dying buildings sink and dissolve 0.6 s.
// * pickups (chests, bobbing / blinking loot), event props (opened chests), the placement ghost (modes 2/3).
// * per frame, for drawn instances in view: `SpriteHits` (projected OBB; buildings ∪ footprint), `ModelObbs`,
//   `SocketFxRequests` (fire / candle always, sparkles in glint windows), `LightCandidates` (sockets, gold veins,
//   owned points); `ContactAoStamps` (drawn footprints, ≤ 1 rebuild / s); part spin from `WorldClock`.

use super::bake::Placement;
use super::{
    ContactAoStamps, ModelInstance, ModelKind, ModelLibrary, ModelObbs, Obb, PickupModel, SocketFx, SocketFxRequests,
    SocketKind,
};
use crate::AppState;
use crate::mirror::Mirror;
use crate::render::anim::{WorldClock, hash01};
use crate::render::consts::{PX, WATER_Y};
use crate::render::light::{LightCandidates, LightSrc};
use crate::render::sprites::{Basis, DrawStage, Ghost, HitTarget, SpriteHit, SpriteHits, foot_world, prio};
use crate::render::sprites_world::{EventProps, Fog, building_foot, gold_shine};
use crate::render::terrain::FogTexture;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use std::hash::{Hash, Hasher};
use ts_sim::TILE;
use ts_sim::defs::{BuildingKind, KingdomColor, NodeKind, PropKind, TREE_FOOT_DY};
use ts_sim::map::{DecorKind, Map};
use ts_sim::slab::{BuildingId, NodeId, PickupId, PointId};

/// Cells per scenery chunk (culling of per-frame outputs).
const CHUNK: i32 = 16;
/// Seconds a destroyed building takes to sink and dissolve.
pub const DYING_SECS: f32 = 0.6;
/// Dither coverage of depleted nodes.
const DEPLETED_COVERAGE: f32 = 0.45;
/// Dither coverage of the unbuilt remainder of a construction site.
const REMAINDER_COVERAGE: f32 = 0.3;

// ---------------------------------------------------------------------------------------------------------------
// MeshTag
// ---------------------------------------------------------------------------------------------------------------

pub const MODE_SOLID: u32 = 0;
pub const MODE_DITHER: u32 = 1;
pub const MODE_GHOST_OK: u32 = 2;
pub const MODE_GHOST_BAD: u32 = 3;

/// Packs the per-instance state read by `prop.wesl` (layout in its header and PLAN §4.5).
pub fn tag(mode: u32, value: f32, highlight: u32, invert: bool, height: f32, remainder_cov: f32) -> u32 {
    let v = (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    let h = ((height.max(0.0) * 64.0).round() as u32).min(1023);
    let c = (remainder_cov.clamp(0.0, 1.0) * 127.0).round() as u32;
    (mode & 3) | (v << 2) | (highlight.min(15) << 10) | ((invert as u32) << 14) | (h << 15) | (c << 25)
}

/// A complete, unclipped solid instance.
pub fn tag_solid(highlight: u32) -> u32 {
    tag(MODE_SOLID, 1.0, highlight, false, 0.0, 0.0)
}

/// Spinning part of a model (windmill sails, sawmill saw, siege gear).
#[derive(Component, Clone, Copy, Debug)]
pub struct ModelPart {
    pub axis: Vec3,
    pub omega: f32,
    pub pivot: Vec3,
}

/// One spawned model (root entity + part children).
#[derive(Clone, Debug)]
pub struct Inst {
    pub entity: Entity,
    pub parts: Vec<Entity>,
    pub kind: ModelKind,
    pub variant: u8,
    pub tf: Transform,
    pub tag: u32,
    pub shown: bool,
    pub shadow: bool,
}

impl Inst {
    fn set_tag(&mut self, commands: &mut Commands, tag: u32) {
        if self.tag == tag {
            return;
        }
        self.tag = tag;
        for e in std::iter::once(self.entity).chain(self.parts.iter().copied()) {
            if let Ok(mut ec) = commands.get_entity(e) {
                ec.try_insert(MeshTag::new(tag));
            }
        }
    }

    fn set_shadow(&mut self, commands: &mut Commands, on: bool) {
        if self.shadow == on {
            return;
        }
        self.shadow = on;
        for e in std::iter::once(self.entity).chain(self.parts.iter().copied()) {
            if let Ok(mut ec) = commands.get_entity(e) {
                if on {
                    ec.try_remove::<NotShadowCaster>();
                } else {
                    ec.try_insert(NotShadowCaster);
                }
            }
        }
    }

    fn show(&mut self, commands: &mut Commands, on: bool) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        if let Ok(mut ec) = commands.get_entity(self.entity) {
            ec.try_insert(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    }

    fn set_tf(&mut self, commands: &mut Commands, tf: Transform) {
        if self.tf == tf {
            return;
        }
        self.tf = tf;
        if let Ok(mut ec) = commands.get_entity(self.entity) {
            ec.try_insert(tf);
        }
    }

    pub fn despawn(&self, commands: &mut Commands) {
        if let Ok(mut ec) = commands.get_entity(self.entity) {
            ec.try_despawn();
        }
    }
}

/// Spawns one model instance (hidden until `shown`). `None` when the kind is not baked.
#[allow(clippy::too_many_arguments)]
pub fn spawn_inst(
    commands: &mut Commands,
    lib: &ModelLibrary,
    kind: ModelKind,
    variant: u8,
    color: KingdomColor,
    tf: Transform,
    tag: u32,
    shown: bool,
    shadow: bool,
) -> Option<Inst> {
    let km = lib.kind(kind)?;
    let mat = lib.material_for(kind, color)?;
    let mut e = commands.spawn((
        Name::new("model"),
        ModelInstance { kind, variant },
        Mesh3d(km.body.clone()),
        MeshMaterial3d(mat.clone()),
        tf,
        MeshTag::new(tag),
        if shown { Visibility::Inherited } else { Visibility::Hidden },
        DespawnOnExit(AppState::InGame),
    ));
    if !shadow {
        e.insert(NotShadowCaster);
    }
    let root = e.id();
    let mut parts = Vec::with_capacity(km.parts.len());
    for p in &km.parts {
        let mut c = commands.spawn((
            Name::new("model part"),
            ModelInstance { kind, variant },
            ModelPart {
                axis: p.axis,
                omega: p.omega,
                pivot: p.pivot,
            },
            Mesh3d(p.mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(p.pivot),
            MeshTag::new(tag),
            Visibility::Inherited,
            ChildOf(root),
        ));
        if !shadow {
            c.insert(NotShadowCaster);
        }
        parts.push(c.id());
    }
    Some(Inst {
        entity: root,
        parts,
        kind,
        variant,
        tf,
        tag,
        shown,
        shadow,
    })
}

// ---------------------------------------------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Decor,
    /// capture point (index = `PointId`)
    Point(u32),
    /// gold / stone node (index = `NodeId`)
    Node(u32),
}

#[derive(Clone, Debug)]
struct StaticInst {
    inst: Inst,
    role: Role,
    /// sim point of the fog rule (px)
    fog_px: Vec2,
    /// sim foot (px) for hits
    foot_px: Vec2,
    /// world foot
    foot: Vec3,
    seed: u32,
}

/// Static node data (same order as the sim's `World.nodes`: trees, golds + gold bigs, stones + stone bigs).
#[derive(Clone, Copy, Debug)]
struct NodeSpot {
    kind: NodeKind,
    big: bool,
    /// draw foot (px)
    foot: Vec2,
    /// entity position (px: fog, hits)
    pos: Vec2,
    variant: u8,
}

#[derive(Clone, Debug)]
struct BuildingInst {
    /// solid model / palisade segments
    main: Vec<Inst>,
    /// dithered remainder of a construction site
    remainder: Option<Inst>,
    /// look key: kind, variant, colour, done, wall shape
    key: (BuildingKind, u8, KingdomColor, bool, u8),
    fp: Vec2,
    foot: Vec3,
    last_hp: u16,
    flash: f32,
    done: bool,
}

#[derive(Clone, Debug)]
struct Dying {
    insts: Vec<Inst>,
    base: Vec<Transform>,
    t: f32,
}

#[derive(Resource, Default)]
pub struct ModelWorld {
    generation: Option<u32>,
    statics: Vec<StaticInst>,
    chunks: Vec<Vec<u32>>,
    cw: i32,
    ch: i32,
    nodes: Vec<NodeSpot>,
    /// node index → static index (gold / stone)
    node_inst: HashMap<u32, usize>,
    /// last node amounts seen
    amounts: Vec<f32>,
    stumps: HashMap<u32, Inst>,
    buildings: HashMap<BuildingId, BuildingInst>,
    dying: Vec<Dying>,
    pickups: HashMap<PickupId, (Inst, bool)>,
    event_props: Vec<Inst>,
    event_seen: usize,
    ghosts: Vec<Inst>,
    ghost_key: u64,
    vis_timer: f32,
    stamps_dirty: bool,
    stamps_at: f64,
}

impl ModelWorld {
    fn chunk_of(&self, p: Vec2) -> usize {
        let cx = ((p.x / TILE) as i32 / CHUNK).clamp(0, (self.cw - 1).max(0));
        let cy = ((p.y / TILE) as i32 / CHUNK).clamp(0, (self.ch - 1).max(0));
        (cy * self.cw.max(1) + cx) as usize
    }

    /// Despawns every per-match instance that is not static scenery (buildings, construction remainders, dying
    /// buildings, pickups, event props, placement ghosts). Used when `Mirror::generation` changes while staying
    /// `InGame` (reconnect into the running match, or a new `Init`): the ids of the new view may collide with the old
    /// ones (same `BuildingId`, same look key → a stale model at the old position), and a reconnect empties the view
    /// for a moment, which must not play the dying animation on every building.
    fn clear_dynamic(&mut self, commands: &mut Commands) {
        for b in self.buildings.values() {
            for i in b.main.iter().chain(b.remainder.iter()) {
                i.despawn(commands);
            }
        }
        for d in &self.dying {
            for i in &d.insts {
                i.despawn(commands);
            }
        }
        for (i, _) in self.pickups.values() {
            i.despawn(commands);
        }
        for i in self.event_props.iter().chain(self.ghosts.iter()) {
            i.despawn(commands);
        }
        self.buildings.clear();
        self.dying.clear();
        self.pickups.clear();
        self.event_props.clear();
        self.event_seen = 0;
        self.ghosts.clear();
        self.ghost_key = 0;
    }
}

pub struct ModelsWorldPlugin;

impl Plugin for ModelsWorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelWorld>()
            .add_systems(
                Update,
                (sync_static, sync_buildings, sync_misc, frame_outputs, spin_parts)
                    .chain()
                    .in_set(DrawStage::Fill)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), reset_world);
    }
}

/// The entities are `DespawnOnExit(InGame)`; forget them.
fn reset_world(mut w: ResMut<ModelWorld>, mut stamps: ResMut<ContactAoStamps>) {
    *w = ModelWorld::default();
    stamps.list.clear();
    stamps.generation = stamps.generation.wrapping_add(1);
}

#[inline]
fn color_of(mirror: &Mirror, f: u8) -> KingdomColor {
    mirror.colors.get(f as usize).copied().unwrap_or(KingdomColor::Blue)
}

/// World foot of water-native kinds never sinks below the water plane.
fn model_foot(map: &Map, kind: ModelKind, x: f32, y: f32) -> Vec3 {
    let f = foot_world(map, x, y);
    let water = matches!(
        kind,
        ModelKind::WaterRock(_) | ModelKind::Prop(PropKind::Boat | PropKind::Shipwreck | PropKind::Dock)
    );
    if water { Vec3::new(f.x, f.y.max(WATER_Y), f.z) } else { f }
}

fn node_spots(g: &ts_sim::map::GeneratedWorld) -> Vec<NodeSpot> {
    let map = &g.map;
    let mut v = Vec::with_capacity(g.trees.len() + g.golds.len() + g.stones.len() + g.bigs.len());
    for t in &g.trees {
        let c = map.center(t.cell);
        let p = Vec2::new(c.x, c.y + TREE_FOOT_DY);
        v.push(NodeSpot {
            kind: NodeKind::Tree,
            big: false,
            foot: p,
            pos: p,
            variant: t.variant % 4,
        });
    }
    for (kind, small) in [(NodeKind::Gold, &g.golds), (NodeKind::Stone, &g.stones)] {
        for d in small.iter() {
            let c = map.center(d.cell);
            let (foot, pos) = if kind == NodeKind::Gold {
                (Vec2::new(c.x, c.y + 18.0), Vec2::new(c.x, c.y))
            } else {
                (Vec2::new(c.x, c.y + 26.0), Vec2::new(c.x, c.y + 6.0))
            };
            v.push(NodeSpot {
                kind,
                big: false,
                foot,
                pos,
                variant: 0,
            });
        }
        for (_, d) in g.bigs.iter().filter(|(k, _)| *k == kind) {
            let (cx, cy) = map.xy(d.cell);
            v.push(NodeSpot {
                kind,
                big: true,
                foot: Vec2::new((cx + 1) as f32 * TILE, (cy + 2) as f32 * TILE - 6.0),
                pos: Vec2::new((cx + 1) as f32 * TILE, (cy + 1) as f32 * TILE),
                variant: 0,
            });
        }
    }
    v
}

/// Model of a gold / stone node for an amount.
fn node_kind(n: &NodeSpot, amount: f32) -> Option<ModelKind> {
    match (n.kind, n.big) {
        (NodeKind::Gold, true) => Some(ModelKind::GoldBig),
        (NodeKind::Stone, true) => Some(ModelKind::StoneBig),
        (NodeKind::Gold, false) => Some(ModelKind::gold_stage(amount)),
        (NodeKind::Stone, false) => Some(ModelKind::stone_stage(amount)),
        (NodeKind::Tree, _) => None,
    }
}

fn node_tag(amount: f32, highlight: u32) -> (u32, bool) {
    if amount <= 0.0 {
        (tag(MODE_DITHER, DEPLETED_COVERAGE, 0, false, 0.0, 0.0), false)
    } else {
        (tag_solid(highlight), true)
    }
}

/// Highlight level of a selected entity.
const SELECT_HL: u32 = 3;

fn selected_other(sel: Option<&crate::control::Selection>) -> Option<ts_sim::cmd::EntityRef> {
    sel.and_then(|s| s.other)
}

// ---------------------------------------------------------------------------------------------------------------
// Static scenery
// ---------------------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn sync_static(
    mut commands: Commands,
    mirror: Res<Mirror>,
    lib: Res<ModelLibrary>,
    fog: Option<Res<FogTexture>>,
    time: Res<Time<Real>>,
    sel: Option<Res<crate::control::Selection>>,
    mut w: ResMut<ModelWorld>,
) {
    if !lib.ready() {
        return;
    }
    let Some(g) = mirror.world.as_ref() else {
        return;
    };
    let map = &g.map;
    let fog = Fog(fog.as_deref());
    let w = &mut *w;
    // ---- (re)build on a new match ----
    if w.generation != Some(mirror.generation) {
        for s in &w.statics {
            s.inst.despawn(&mut commands);
        }
        for s in w.stumps.values() {
            s.despawn(&mut commands);
        }
        w.statics.clear();
        w.stumps.clear();
        w.node_inst.clear();
        w.clear_dynamic(&mut commands);
        w.generation = Some(mirror.generation);
        w.nodes = node_spots(g);
        w.amounts = vec![f32::NAN; w.nodes.len()];
        w.cw = (map.w + CHUNK - 1) / CHUNK;
        w.ch = (map.h + CHUNK - 1) / CHUNK;
        w.chunks = vec![Vec::new(); (w.cw.max(1) * w.ch.max(1)) as usize];
        w.vis_timer = f32::MAX;
        let blue = KingdomColor::Blue;
        let add = |w: &mut ModelWorld, inst: Inst, role: Role, fog_px: Vec2, foot_px: Vec2, foot: Vec3, seed: u32| {
            let idx = w.statics.len();
            let ch = w.chunk_of(foot_px);
            w.chunks[ch].push(idx as u32);
            if let Role::Node(i) = role {
                w.node_inst.insert(i, idx);
            }
            w.statics.push(StaticInst {
                inst,
                role,
                fog_px,
                foot_px,
                foot,
                seed,
            });
        };
        // decor
        for (i, d) in map.decor.iter().enumerate() {
            let kind = match d.kind {
                DecorKind::Rock => ModelKind::Rock(d.variant % 4 + 1),
                DecorKind::WaterRock => ModelKind::WaterRock(d.variant % 4 + 1),
                DecorKind::Prop(k) => match ModelKind::of_prop(k) {
                    Some(m) => m,
                    None => continue,
                },
                _ => continue,
            };
            if !lib.covers(kind) {
                continue;
            }
            let foot = model_foot(map, kind, d.x, d.y);
            let Some(tf) = lib.transform(kind, 0, foot) else { continue };
            if let Some(inst) = spawn_inst(&mut commands, &lib, kind, 0, blue, tf, tag_solid(0), false, true) {
                let p = Vec2::new(d.x, d.y);
                add(w, inst, Role::Decor, p, p, foot, i as u32);
            }
        }
        // capture points
        for (i, p) in g.points.iter().enumerate() {
            let kind = ModelKind::Point(p.kind);
            if !lib.covers(kind) {
                continue;
            }
            let (cx, cy) = map.xy(p.cell);
            let pos = Vec2::new((cx + 1) as f32 * TILE, (cy + 2) as f32 * TILE - 4.0);
            let foot = foot_world(map, pos.x, pos.y);
            let Some(tf) = lib.transform(kind, 0, foot) else { continue };
            if let Some(inst) = spawn_inst(&mut commands, &lib, kind, 0, blue, tf, tag_solid(0), false, true) {
                add(w, inst, Role::Point(i as u32), Vec2::new(pos.x, pos.y - TILE), pos, foot, i as u32);
            }
        }
        // gold / stone nodes (stage from the current amount; swapped below)
        for i in 0..w.nodes.len() {
            let n = w.nodes[i];
            let amount = mirror.view.node_amounts.get(i).copied().unwrap_or(1.0);
            let Some(kind) = node_kind(&n, amount) else { continue };
            if !lib.covers(kind) {
                continue;
            }
            let foot = foot_world(map, n.foot.x, n.foot.y);
            let Some(tf) = lib.transform(kind, 0, foot) else { continue };
            let (t, shadow) = node_tag(amount, 0);
            if let Some(inst) = spawn_inst(&mut commands, &lib, kind, 0, blue, tf, t, false, shadow) {
                add(w, inst, Role::Node(i as u32), n.pos, n.pos, foot, i as u32);
            }
            w.amounts[i] = amount;
        }
        w.stamps_dirty = true;
    }
    // ---- node amounts: stage swaps, depletion, stumps ----
    let sel_other = selected_other(sel.as_deref());
    for i in 0..w.nodes.len() {
        // a missing amount reads as "not depleted", like the spawn above (no dithered flash, no stray stump)
        let amount = mirror.view.node_amounts.get(i).copied().unwrap_or(1.0);
        let prev = w.amounts[i];
        let n = w.nodes[i];
        let hl = match sel_other {
            Some(ts_sim::cmd::EntityRef::Node(id)) if id == NodeId(i as u32) => SELECT_HL,
            _ => 0,
        };
        if n.kind == NodeKind::Tree {
            if prev.to_bits() == amount.to_bits() {
                continue;
            }
            w.amounts[i] = amount;
            let kind = ModelKind::Stump(n.variant % 4 + 1);
            if amount <= 0.0 && lib.covers(kind) {
                if !w.stumps.contains_key(&(i as u32)) {
                    let foot = foot_world(map, n.foot.x, n.foot.y);
                    if let Some(tf) = lib.transform(kind, 0, foot) {
                        let shown = fog.knows(n.pos.x, n.pos.y);
                        if let Some(inst) =
                            spawn_inst(&mut commands, &lib, kind, 0, KingdomColor::Blue, tf, tag_solid(0), shown, true)
                        {
                            w.stumps.insert(i as u32, inst);
                            w.stamps_dirty = true;
                        }
                    }
                }
            } else if let Some(s) = w.stumps.remove(&(i as u32)) {
                s.despawn(&mut commands);
                w.stamps_dirty = true;
            }
            continue;
        }
        let Some(&si) = w.node_inst.get(&(i as u32)) else {
            continue;
        };
        let (t, shadow) = node_tag(amount, hl);
        let s = &mut w.statics[si];
        if prev.to_bits() != amount.to_bits() {
            w.amounts[i] = amount;
            if let Some(kind) = node_kind(&n, amount)
                && kind != s.inst.kind
                && lib.covers(kind)
                && let (Some(km), Some(tf)) = (lib.kind(kind), lib.transform(kind, 0, s.foot))
            {
                // stage change: swap the mesh, keep the entity
                s.inst.kind = kind;
                if let Ok(mut ec) = commands.get_entity(s.inst.entity) {
                    ec.try_insert((Mesh3d(km.body.clone()), ModelInstance { kind, variant: 0 }));
                }
                s.inst.set_tf(&mut commands, tf);
            }
        }
        s.inst.set_tag(&mut commands, t);
        s.inst.set_shadow(&mut commands, shadow);
    }
    // ---- selection highlight of points ----
    for s in w.statics.iter_mut() {
        if let Role::Point(i) = s.role {
            let hl = match sel_other {
                Some(ts_sim::cmd::EntityRef::Point(id)) if id == PointId(i) => SELECT_HL,
                _ => 0,
            };
            s.inst.set_tag(&mut commands, tag_solid(hl));
        }
    }
    // ---- fog visibility at 5 Hz ----
    w.vis_timer += time.delta_secs();
    if w.vis_timer >= 0.2 {
        w.vis_timer = 0.0;
        let mut changed = false;
        for s in w.statics.iter_mut() {
            let k = fog.knows(s.fog_px.x, s.fog_px.y);
            changed |= k != s.inst.shown;
            s.inst.show(&mut commands, k);
        }
        let nodes = &w.nodes;
        for (i, s) in w.stumps.iter_mut() {
            if let Some(n) = nodes.get(*i as usize) {
                let k = fog.knows(n.pos.x, n.pos.y);
                changed |= k != s.shown;
                s.show(&mut commands, k);
            }
        }
        w.stamps_dirty |= changed;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Buildings
// ---------------------------------------------------------------------------------------------------------------

/// Palisade shape bits (research-client §3.3): bit 0 front segment, bit 1 vertical segment.
pub(crate) fn wall_shape(walls: &HashSet<(i32, i32)>, cx: i32, cy: i32) -> u8 {
    let has = |dx: i32, dy: i32| walls.contains(&(cx + dx, cy + dy));
    let side = has(-1, 0) || has(1, 0);
    let up = has(0, -1);
    let down = has(0, 1);
    let front = side || !(up || down);
    let vertical = !front || up;
    front as u8 | (vertical as u8) << 1
}

/// Palisade segments of a cell: (variant, transform). Centred on the cell (not front-aligned, §3.3).
fn wall_pieces(lib: &ModelLibrary, map: &Map, cx: i32, cy: i32, shape: u8) -> Vec<(u8, Transform)> {
    let c = Vec2::new((cx as f32 + 0.5) * TILE, (cy as f32 + 0.5) * TILE);
    let ground = foot_world(map, c.x, (cy + 1) as f32 * TILE - 4.0);
    let mut v = Vec::new();
    for variant in [0u8, 1] {
        if shape & (1 << variant) == 0 {
            continue;
        }
        if let Some(p) = lib.placement(ModelKind::Wall, variant) {
            v.push((
                variant,
                Transform {
                    translation: Vec3::new(c.x * PX, ground.y, c.y * PX),
                    rotation: p.rot(),
                    scale: Vec3::splat(p.scale),
                },
            ));
        }
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn sync_buildings(
    mut commands: Commands,
    mirror: Res<Mirror>,
    lib: Res<ModelLibrary>,
    fog: Option<Res<FogTexture>>,
    ghost: Res<Ghost>,
    time: Res<Time<Real>>,
    sel: Option<Res<crate::control::Selection>>,
    mut w: ResMut<ModelWorld>,
) {
    if !lib.ready() {
        return;
    }
    let Some(map) = mirror.map() else { return };
    let fog = Fog(fog.as_deref());
    let dt = time.delta_secs();
    let w = &mut *w;
    let walls: HashSet<(i32, i32)> = mirror
        .view
        .buildings
        .values()
        .filter(|b| b.kind == BuildingKind::Wall)
        .map(|b| (b.cx, b.cy))
        .collect();
    let selected = sel.as_deref().and_then(|s| s.building);
    // removed buildings: dying animation when the foot is in sight, else gone
    let gone: Vec<BuildingId> = w
        .buildings
        .keys()
        .filter(|id| !mirror.view.buildings.contains_key(id))
        .copied()
        .collect();
    for id in gone {
        let Some(b) = w.buildings.remove(&id) else { continue };
        if let Some(r) = &b.remainder {
            r.despawn(&mut commands);
        }
        let visible = b.main.iter().any(|i| i.shown) && fog.sees(b.fp.x, b.fp.y - 20.0);
        if visible && b.done {
            let mut insts = b.main;
            for i in insts.iter_mut() {
                i.set_shadow(&mut commands, false);
            }
            let base = insts.iter().map(|i| i.tf).collect();
            w.dying.push(Dying { insts, base, t: 0.0 });
        } else {
            for i in &b.main {
                i.despawn(&mut commands);
            }
        }
        w.stamps_dirty = true;
    }
    // dying: sink by the model height and dissolve
    w.dying.retain_mut(|d| {
        d.t += dt;
        let k = (d.t / DYING_SECS).clamp(0.0, 1.0);
        if k >= 1.0 {
            for i in &d.insts {
                i.despawn(&mut commands);
            }
            return false;
        }
        for (i, base) in d.insts.iter_mut().zip(&d.base) {
            let h = lib.placement(i.kind, i.variant).map_or(1.0, |p| p.height);
            let mut tf = *base;
            tf.translation.y -= h * k;
            i.set_tf(&mut commands, tf);
            i.set_tag(&mut commands, tag(MODE_DITHER, 1.0 - k, 0, false, h, 0.0));
        }
        true
    });
    for (id, b) in &mirror.view.buildings {
        let kind = ModelKind::of_building(b.kind);
        if !lib.covers(kind) {
            continue;
        }
        let d = b.kind.def();
        let fp = building_foot(b);
        let color = color_of(&mirror, b.faction);
        let prog = if d.work > 0.0 { (b.progress / d.work).clamp(0.0, 1.0) } else { 1.0 };
        let shape = if b.kind == BuildingKind::Wall {
            wall_shape(&walls, b.cx, b.cy)
        } else {
            0
        };
        let variant = if b.kind == BuildingKind::House { b.variant % 3 } else { 0 };
        let key = (b.kind, variant, color, b.done, shape);
        let remembered = mirror.view.ghosts.contains(id);
        let own = Some(b.faction) == mirror.you;
        let moving = ghost.moving == Some(*id) && ghost.kind.is_some();
        let show = !moving && (own || remembered || fog.knows(fp.x, fp.y - 20.0));
        // (re)spawn on a new id or a new look
        let respawn = w.buildings.get(id).is_none_or(|e| e.key != key);
        if respawn {
            if let Some(old) = w.buildings.remove(id) {
                for i in old.main.iter().chain(old.remainder.iter()) {
                    i.despawn(&mut commands);
                }
            }
            let foot = foot_world(map, fp.x, fp.y);
            let mut main = Vec::new();
            let mut remainder = None;
            if b.kind == BuildingKind::Wall {
                for (v, tf) in wall_pieces(&lib, map, b.cx, b.cy, shape) {
                    if let Some(i) = spawn_inst(&mut commands, &lib, kind, v, color, tf, tag_solid(0), show, b.done) {
                        main.push(i);
                    }
                }
            } else if let Some(tf) = lib.transform(kind, variant, foot) {
                if let Some(i) = spawn_inst(&mut commands, &lib, kind, variant, color, tf, tag_solid(0), show, true) {
                    main.push(i);
                }
                if !b.done {
                    remainder = spawn_inst(&mut commands, &lib, kind, variant, color, tf, tag_solid(0), show, false);
                }
            }
            w.buildings.insert(
                *id,
                BuildingInst {
                    main,
                    remainder,
                    key,
                    fp,
                    foot,
                    last_hp: b.hp,
                    flash: 0.0,
                    done: b.done,
                },
            );
            w.stamps_dirty = true;
        }
        let Some(e) = w.buildings.get_mut(id) else { continue };
        // damage flash
        if b.hp < e.last_hp {
            e.flash = 0.25;
        }
        e.last_hp = b.hp;
        e.flash = (e.flash - dt).max(0.0);
        let hl = if e.flash > 0.0 {
            15
        } else if selected == Some(*id) {
            SELECT_HL
        } else {
            0
        };
        let h = lib.placement(kind, variant).map_or(0.0, |p| p.height);
        for i in e.main.iter_mut() {
            let t = if b.kind == BuildingKind::Wall && !b.done {
                tag(MODE_DITHER, 0.35 + 0.65 * prog, hl, false, h, 0.0)
            } else if !b.done {
                tag(MODE_SOLID, prog.min(254.0 / 255.0), hl, false, h, 0.0)
            } else {
                tag_solid(hl)
            };
            i.set_tag(&mut commands, t);
            if i.shown != show {
                w.stamps_dirty = true;
            }
            i.show(&mut commands, show);
        }
        if let Some(r) = e.remainder.as_mut() {
            r.set_tag(&mut commands, tag(MODE_DITHER, prog, 0, true, h, REMAINDER_COVERAGE));
            r.show(&mut commands, show);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pickups, event props, placement ghost
// ---------------------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn sync_misc(
    mut commands: Commands,
    mirror: Res<Mirror>,
    lib: Res<ModelLibrary>,
    fog: Option<Res<FogTexture>>,
    clock: Res<WorldClock>,
    ghost: Res<Ghost>,
    props: Res<EventProps>,
    mut w: ResMut<ModelWorld>,
) {
    if !lib.ready() {
        return;
    }
    let Some(map) = mirror.map() else { return };
    let fog = Fog(fog.as_deref());
    let t = clock.t;
    let w = &mut *w;
    let blue = KingdomColor::Blue;
    // ---- pickups ----
    let alive: HashSet<PickupId> = mirror.view.pickups.iter().map(|p| p.id).collect();
    w.pickups.retain(|id, (i, _)| {
        let keep = alive.contains(id);
        if !keep {
            i.despawn(&mut commands);
        }
        keep
    });
    for pk in &mirror.view.pickups {
        let kind = if pk.chest {
            ModelKind::Chest
        } else {
            ModelKind::Pickup(PickupModel::from_res(pk.res))
        };
        if !lib.covers(kind) {
            continue;
        }
        let (fx, fy) = if pk.chest { (pk.x, pk.y + 8.0) } else { (pk.x, pk.y) };
        let mut foot = foot_world(map, fx, fy);
        if !pk.chest {
            let lift = pk.hop + (t as f32 * 3.0).sin().abs() * 4.0;
            foot.y += lift * PX;
        }
        let Some(tf) = lib.transform(kind, 0, foot) else { continue };
        let blink_off = !pk.chest && pk.fading && (t * 6.0).floor() as i64 % 2 == 1;
        let show = fog.knows(pk.x, pk.y) && !blink_off;
        match w.pickups.get_mut(&pk.id) {
            Some((i, _)) if i.kind == kind => {
                i.set_tf(&mut commands, tf);
                i.show(&mut commands, show);
            }
            _ => {
                if let Some((old, _)) = w.pickups.remove(&pk.id) {
                    old.despawn(&mut commands);
                }
                if let Some(i) = spawn_inst(&mut commands, &lib, kind, 0, blue, tf, tag_solid(0), show, true) {
                    w.pickups.insert(pk.id, (i, pk.chest));
                }
            }
        }
    }
    // ---- event props (opened chests): permanent, per match ----
    if props.list.len() < w.event_seen {
        for i in &w.event_props {
            i.despawn(&mut commands);
        }
        w.event_props.clear();
        w.event_seen = 0;
    }
    for &(k, x, y) in props.list.iter().skip(w.event_seen) {
        let kind = if k == PropKind::ChestOpen {
            Some(ModelKind::ChestOpen)
        } else {
            ModelKind::of_prop(k)
        };
        if let Some(kind) = kind.filter(|k| lib.covers(*k)) {
            let foot = foot_world(map, x, y);
            if let Some(tf) = lib.transform(kind, 0, foot)
                && let Some(i) = spawn_inst(&mut commands, &lib, kind, 0, blue, tf, tag_solid(0), true, true)
            {
                w.event_props.push(i);
                w.stamps_dirty = true;
            }
        }
    }
    w.event_seen = props.list.len();
    for i in w.event_props.iter_mut() {
        let p = i.tf.translation;
        let shown = fog.knows(p.x / PX, p.z / PX);
        i.show(&mut commands, shown);
    }
    // ---- placement ghost ----
    sync_ghost(&mut commands, &mirror, &lib, map, &ghost, w);
}

fn sync_ghost(commands: &mut Commands, mirror: &Mirror, lib: &ModelLibrary, map: &Map, ghost: &Ghost, w: &mut ModelWorld) {
    let mut want: Vec<(ModelKind, u8, Transform, bool)> = Vec::new();
    let color = mirror.you.map_or(KingdomColor::Blue, |f| color_of(mirror, f));
    if let Some(k) = ghost.kind {
        let kind = ModelKind::of_building(k);
        if lib.covers(kind) {
            if k == BuildingKind::Wall {
                let mut cells: Vec<(IVec2, bool)> = vec![(ghost.cell, ghost.valid)];
                cells.extend(ghost.chain.iter().copied());
                let mut walls: HashSet<(i32, i32)> = mirror
                    .view
                    .buildings
                    .values()
                    .filter(|b| b.kind == BuildingKind::Wall)
                    .map(|b| (b.cx, b.cy))
                    .collect();
                walls.extend(cells.iter().map(|(c, _)| (c.x, c.y)));
                for (c, ok) in cells {
                    for (v, tf) in wall_pieces(lib, map, c.x, c.y, wall_shape(&walls, c.x, c.y)) {
                        want.push((kind, v, tf, ok));
                    }
                }
            } else {
                let d = k.def();
                let fp = Vec2::new(
                    (ghost.cell.x as f32 + d.w as f32 * 0.5) * TILE,
                    (ghost.cell.y + d.h) as f32 * TILE - 4.0,
                );
                let variant = if k == BuildingKind::House { ghost.variant % 3 } else { 0 };
                if let Some(tf) = lib.transform(kind, variant, foot_world(map, fp.x, fp.y)) {
                    want.push((kind, variant, tf, ghost.valid));
                }
            }
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (k, v, tf, ok) in &want {
        k.hash(&mut h);
        v.hash(&mut h);
        ok.hash(&mut h);
        tf.translation.to_array().map(f32::to_bits).hash(&mut h);
    }
    color.hash(&mut h);
    let key = h.finish();
    if key == w.ghost_key {
        return;
    }
    w.ghost_key = key;
    // pool: reuse entities of the same kind/variant, spawn the rest, hide the leftovers
    let mut pool = std::mem::take(&mut w.ghosts);
    for (kind, variant, tf, ok) in want {
        let t = tag(if ok { MODE_GHOST_OK } else { MODE_GHOST_BAD }, 0.0, 0, false, 0.0, 0.0);
        let reuse = pool.iter().position(|i| i.kind == kind && i.variant == variant);
        let mut inst = match reuse {
            Some(p) => pool.swap_remove(p),
            None => match spawn_inst(commands, lib, kind, variant, color, tf, t, true, false) {
                Some(i) => i,
                None => continue,
            },
        };
        // the colour may have changed since the entity was pooled: root and parts
        if let Some(mat) = lib.material_for(kind, color) {
            for e in std::iter::once(inst.entity).chain(inst.parts.iter().copied()) {
                if let Ok(mut ec) = commands.get_entity(e) {
                    ec.try_insert(MeshMaterial3d(mat.clone()));
                }
            }
        }
        inst.set_tf(commands, tf);
        inst.set_tag(commands, t);
        inst.show(commands, true);
        w.ghosts.push(inst);
    }
    for i in pool {
        i.despawn(commands);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Per-frame outputs: hits, OBBs, sockets, lights, contact AO
// ---------------------------------------------------------------------------------------------------------------

/// Screen rect + depth of a world OBB.
fn obb_rect(basis: &Basis, obb: &Obb) -> Option<(Rect, f32)> {
    let mut r = Rect {
        min: Vec2::splat(f32::MAX),
        max: Vec2::splat(f32::MIN),
    };
    for c in obb.corners() {
        let (s, _) = basis.project(c)?;
        r.min = r.min.min(s);
        r.max = r.max.max(s);
    }
    let (_, d) = basis.project(obb.center)?;
    Some((r, d))
}

fn push_hit(
    hits: &mut SpriteHits,
    obbs: &mut ModelObbs,
    basis: &Basis,
    target: HitTarget,
    obb: Obb,
    extra: Option<Rect>,
    priority: u8,
    foot: Vec3,
    foot_px: Vec2,
) {
    let Some((mut rect, depth)) = obb_rect(basis, &obb) else {
        return;
    };
    if let Some(e) = extra {
        rect = rect.union(e);
    }
    let anchor = basis.project(foot + basis.up * 26.0).map(|(s, _)| s).unwrap_or(rect.center());
    hits.hits.push(SpriteHit {
        target,
        screen_rect: rect,
        depth,
        priority,
        anchor,
        foot: foot_px,
    });
    obbs.list.push((target, obb));
}

/// Random glint window (chests, the Mine): on for one flipbook loop every 3–7 s.
fn glint_window(seed: u32, t: f64, len: f32) -> Option<f64> {
    let period = 3.0 + 4.0 * hash01(seed, 91) as f64;
    let off = hash01(seed, 92) as f64 * period;
    let ph = (t + off).rem_euclid(period);
    (ph < len as f64).then(|| t - ph)
}

/// Pushes the socket flipbooks (and their lights) of one drawn instance.
#[allow(clippy::too_many_arguments)]
fn push_sockets(
    lib: &ModelLibrary,
    inst: &Inst,
    seed: u32,
    t: f64,
    gold_glint: Option<i64>,
    smoke_on: bool,
    sockets: &mut SocketFxRequests,
    lights: &mut LightCandidates,
) {
    let Some(km) = lib.kind(inst.kind) else { return };
    let s = inst.tf.scale.x;
    for (k, so) in km.sockets.iter().enumerate() {
        let pos = inst.tf.transform_point(so.pos);
        let base = SocketFx {
            pos,
            kind: so.kind,
            height_world: so.height_m * s,
            frames: so.frames,
            fps: so.fps,
            phase: hash01(seed, 70 + k as u32) * so.frames as f32,
        };
        match so.kind {
            SocketKind::Fire | SocketKind::Candle => {
                sockets.list.push(base);
                let (r, power) = match (inst.kind, so.kind) {
                    (ModelKind::Building(BuildingKind::Smith), _) => (220.0, 1.2),
                    (_, SocketKind::Fire) => (200.0, 1.25),
                    (ModelKind::Point(_), _) => (120.0, 0.6),
                    _ => (120.0, 0.7),
                };
                let mut l = LightSrc::warm(pos, r, power, seed as f32 + k as f32, 0.35);
                l.shadow = so.kind == SocketKind::Fire;
                lights.push(l);
            }
            SocketKind::Smoke => {
                if smoke_on {
                    sockets.list.push(base);
                }
            }
            SocketKind::Sparkle => {
                let start = match gold_glint {
                    // gold: the 10 Hz `gold_shine` window (frame f started f/10 s ago)
                    Some(f) => Some(t - f as f64 / 10.0),
                    None if matches!(inst.kind, ModelKind::GoldStage(_) | ModelKind::GoldBig | ModelKind::Pickup(_)) => {
                        None
                    }
                    None => glint_window(seed.wrapping_add(k as u32 * 7919), t, so.frames as f32 / so.fps),
                };
                if let Some(t0) = start {
                    sockets.list.push(SocketFx {
                        phase: (-t0 * so.fps as f64) as f32,
                        ..base
                    });
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn frame_outputs(
    mirror: Res<Mirror>,
    lib: Res<ModelLibrary>,
    basis: Res<Basis>,
    clock: Res<WorldClock>,
    time: Res<Time<Real>>,
    mut w: ResMut<ModelWorld>,
    mut hits: ResMut<SpriteHits>,
    mut obbs: ResMut<ModelObbs>,
    mut sockets: ResMut<SocketFxRequests>,
    mut lights: ResMut<LightCandidates>,
    mut stamps: ResMut<ContactAoStamps>,
) {
    if !lib.ready() || !basis.valid {
        return;
    }
    let Some(map) = mirror.map() else { return };
    let t = clock.t;
    let w = &mut *w;
    // ---- static scenery in view ----
    if w.cw > 0 && w.ch > 0 {
        let f = |v: f32, n: i32| ((v / TILE / CHUNK as f32).floor() as i32).clamp(0, n - 1);
        let (x0, y0, x1, y1) = (
            f(basis.cull[0] - 128.0, w.cw),
            f(basis.cull[1] - 128.0, w.ch),
            f(basis.cull[2] + 128.0, w.cw),
            f(basis.cull[3] + 128.0, w.ch),
        );
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                for &si in &w.chunks[(cy * w.cw + cx) as usize] {
                    let s = &w.statics[si as usize];
                    if !s.inst.shown || !basis.in_view(s.foot_px.x, s.foot_px.y, 160.0) {
                        continue;
                    }
                    let Some(km) = lib.kind(s.inst.kind) else { continue };
                    let obb = Obb::of_model(km.aabb, &s.inst.tf);
                    match s.role {
                        Role::Node(i) => {
                            let amount = mirror.view.node_amounts.get(i as usize).copied().unwrap_or(0.0);
                            push_hit(
                                &mut hits,
                                &mut obbs,
                                &basis,
                                HitTarget::Node(NodeId(i)),
                                obb,
                                None,
                                prio::DEPOSIT,
                                s.foot,
                                s.foot_px,
                            );
                            let gold = matches!(s.inst.kind, ModelKind::GoldStage(_) | ModelKind::GoldBig);
                            if gold && amount > 0.0 {
                                lights.push(LightSrc::warm(s.foot + Vec3::Y * 0.2, 120.0, 0.08, i as f32, 0.2));
                                push_sockets(&lib, &s.inst, s.seed, t, gold_shine(i, t), false, &mut sockets, &mut lights);
                            }
                        }
                        Role::Point(i) => {
                            push_hit(
                                &mut hits,
                                &mut obbs,
                                &basis,
                                HitTarget::Point(PointId(i)),
                                obb,
                                None,
                                prio::POINT,
                                s.foot,
                                s.foot_px,
                            );
                            let owned = mirror
                                .view
                                .points
                                .iter()
                                .find(|v| v.id == PointId(i))
                                .is_some_and(|v| v.owner.is_some());
                            if owned {
                                let h = lib.placement(s.inst.kind, 0).map_or(1.0, |p| p.height);
                                lights.push(LightSrc::warm(s.foot + Vec3::Y * (0.3 * h), 160.0, 0.9, i as f32, 0.12));
                            }
                            push_sockets(&lib, &s.inst, s.seed, t, None, false, &mut sockets, &mut lights);
                        }
                        Role::Decor => {
                            push_sockets(&lib, &s.inst, s.seed, t, None, false, &mut sockets, &mut lights);
                        }
                    }
                }
            }
        }
    }
    // ---- buildings ----
    for (id, b) in w.buildings.iter() {
        if !basis.in_view(b.fp.x, b.fp.y, 260.0) {
            continue;
        }
        let Some(bv) = mirror.view.buildings.get(id) else { continue };
        let d = bv.kind.def();
        // footprint rect (union: the footprint stays clickable while the model rises)
        let (fx0, fy0) = (bv.cx as f32 * TILE, bv.cy as f32 * TILE);
        let (fx1, fy1) = (fx0 + d.w as f32 * TILE, fy0 + d.h as f32 * TILE);
        let mut fr: Option<Rect> = None;
        for (x, y) in [(fx0, fy0), (fx1, fy0), (fx0, fy1), (fx1, fy1)] {
            if let Some((s, _)) = basis.project(foot_world(map, x, y)) {
                fr = Some(fr.map_or(Rect::from_corners(s, s), |r| r.union_point(s)));
            }
        }
        let mut first = true;
        for i in b.main.iter().filter(|i| i.shown) {
            let Some(km) = lib.kind(i.kind) else { continue };
            let obb = Obb::of_model(km.aabb, &i.tf);
            if first {
                push_hit(
                    &mut hits,
                    &mut obbs,
                    &basis,
                    HitTarget::Building(*id),
                    obb,
                    fr,
                    prio::BUILDING,
                    b.foot,
                    b.fp,
                );
                first = false;
            } else {
                obbs.list.push((HitTarget::Building(*id), obb));
            }
            if b.done {
                push_sockets(&lib, i, id.0.index, t, None, true, &mut sockets, &mut lights);
            }
        }
    }
    // ---- pickups ----
    for (id, (i, _)) in w.pickups.iter() {
        let p = i.tf.translation;
        if !i.shown || !basis.in_view(p.x / PX, p.z / PX, 96.0) {
            continue;
        }
        let Some(km) = lib.kind(i.kind) else { continue };
        let obb = Obb::of_model(km.aabb, &i.tf);
        let pv = mirror.view.pickups.iter().find(|v| v.id == *id);
        let foot_px = pv.map_or(Vec2::new(p.x / PX, p.z / PX), |v| Vec2::new(v.x, v.y));
        push_hit(
            &mut hits,
            &mut obbs,
            &basis,
            HitTarget::Pickup(*id),
            obb,
            None,
            prio::PICKUP,
            foot_world(map, foot_px.x, foot_px.y),
            foot_px,
        );
        push_sockets(&lib, i, id.0.index, t, None, false, &mut sockets, &mut lights);
    }
    for (k, i) in w.event_props.iter().enumerate() {
        let p = i.tf.translation;
        if i.shown && basis.in_view(p.x / PX, p.z / PX, 96.0) {
            push_sockets(&lib, i, 5000 + k as u32, t, None, false, &mut sockets, &mut lights);
        }
    }
    // ---- contact AO stamps: drawn footprints only (no leak through fog), ≤ 1 rebuild per second ----
    let now = time.elapsed_secs_f64();
    if w.stamps_dirty && now - w.stamps_at >= 1.0 {
        w.stamps_dirty = false;
        w.stamps_at = now;
        stamps.list.clear();
        let mut stamp = |i: &Inst| {
            if i.shown
                && let Some(km) = lib.kind(i.kind)
            {
                stamps.list.push(Obb::of_model(km.aabb, &i.tf));
            }
        };
        for s in &w.statics {
            stamp(&s.inst);
        }
        for s in w.stumps.values() {
            stamp(s);
        }
        for b in w.buildings.values().filter(|b| b.done) {
            for i in &b.main {
                stamp(i);
            }
        }
        for i in &w.event_props {
            stamp(i);
        }
        stamps.generation = stamps.generation.wrapping_add(1);
    }
}

/// Spins the animated parts from the presentation clock (frozen while paused).
fn spin_parts(clock: Res<WorldClock>, mut q: Query<(&ModelPart, &mut Transform)>) {
    let t = clock.t as f32;
    for (p, mut tf) in &mut q {
        let r = Quat::from_axis_angle(p.axis, (p.omega * t).rem_euclid(std::f32::consts::TAU));
        if tf.rotation != r {
            tf.rotation = r;
        }
    }
}

/// Placement helper for the gallery: transform of a kind at a world foot.
pub fn place(lib: &ModelLibrary, kind: ModelKind, variant: u8, foot: Vec3) -> Option<(Transform, Placement)> {
    let p = lib.placement(kind, variant)?;
    Some((p.transform(foot), p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_layout() {
        assert_eq!(tag_solid(0) & 3, 0);
        assert_eq!((tag_solid(0) >> 2) & 255, 255);
        let t = tag(MODE_DITHER, 0.5, 9, true, 2.0, 0.3);
        assert_eq!(t & 3, 1);
        assert_eq!((t >> 2) & 255, 128);
        assert_eq!((t >> 10) & 15, 9);
        assert_eq!((t >> 14) & 1, 1);
        assert_eq!((t >> 15) & 1023, 128);
        assert_eq!(t >> 25, 38);
        // clamped
        assert_eq!((tag(0, 2.0, 99, false, 1e6, 5.0) >> 10) & 15, 15);
    }

    #[test]
    fn wall_shapes() {
        let mut s = HashSet::new();
        // isolated → front only
        assert_eq!(wall_shape(&s, 0, 0), 1);
        s.insert((1, 0));
        assert_eq!(wall_shape(&s, 0, 0), 1);
        // vertical run
        let mut v = HashSet::new();
        v.insert((0, 1));
        assert_eq!(wall_shape(&v, 0, 0), 2);
        v.insert((0, -1));
        assert_eq!(wall_shape(&v, 0, 0), 2);
        // corner: side + up
        let mut c = HashSet::new();
        c.insert((1, 0));
        c.insert((0, -1));
        assert_eq!(wall_shape(&c, 0, 0), 3);
    }

    #[test]
    fn glint_windows_are_short_and_periodic() {
        let mut on = 0;
        for k in 0..1000 {
            if glint_window(7, k as f64 * 0.01, 0.75).is_some() {
                on += 1;
            }
        }
        assert!(on > 50 && on < 600, "{on}");
    }
}
