//! `Ctl.pick(wx, wy)` — what is under the mouse (05 §7.2), HD-2D version (05 §17.5): the 2-D sprite-space hitboxes
//! of the JS game are rebuilt as billboard rectangles standing on the foot point (sprite px up = world +Y, 1 px =
//! 1/64 world unit), projected to the screen and tested against the cursor. Priority classes: units → buildings →
//! capture points → sheep → gold/stone nodes → trees; within units, buildings and trees the front-most (largest
//! sim `y`) wins, within the other classes the first in list order. Fog gating per 05 §12.2 (the mirror only
//! contains enemy units / sheep that are visible now; buildings in it are known; points/nodes/trees need the cell
//! explored).
//!
//! 3D models (HD-2D, docs/hd2d/PLAN.md §6.6 C1): kinds drawn as GLB models publish oriented boxes in
//! [`ModelObbs`]. A hit (renderer rect or fallback rect) on such a target only counts when the cursor ray meets one
//! of its boxes, or (buildings and capture points) when the ground under the cursor lies on its footprint: the
//! cells are the gameplay object even where a narrow model leaves them bare. Otherwise the hit is dropped and the
//! next best one wins, so the empty corners of a yawed model's screen rect select what is behind it. Targets with
//! no box this frame (sprites, fail-soft kinds) keep the plain rect test.

use super::scene::SceneIndex;
use super::view::ViewInfo;
use crate::mirror::Mirror;
use crate::render::models::ModelObbs;
use crate::render::sprites::HitTarget;
use bevy::prelude::*;
use ts_sim::TILE;
use ts_sim::cmd::EntityRef;
use ts_sim::defs::{NodeKind, UnitKind};
use ts_sim::map::Map;
use ts_sim::slab::NodeId;
use ts_sim::snapshot_types::UF_INSIDE;

/// `Fog.knows(x, y)`: explored by the local player (everything when the fog is off / spectating / match over).
pub fn knows(mirror: &Mirror, x: f32, y: f32) -> bool {
    if fog_off(mirror) {
        return true;
    }
    let Some(m) = mirror.map() else {
        return false;
    };
    let c = m.cell_at(x, y);
    m.valid(c) && mirror.view.explored.get(c as usize)
}

/// Fog disabled for the local view.
pub fn fog_off(mirror: &Mirror) -> bool {
    mirror.view.fog_off || mirror.you.is_none() || mirror.view.outcome.is_some()
}

/// Screen rectangle of a billboard hitbox: horizontal `±half` sprite px around the foot, vertical from `below` px
/// under the foot to `above` px over it.
fn billboard_rect(
    view: &ViewInfo,
    map: Option<&Map>,
    x: f32,
    y: f32,
    half: f32,
    above: f32,
    below: f32,
) -> Option<Rect> {
    let foot = view.project_px(map, x, y, 0.0)?;
    let top = view.project_px(map, x, y, above)?;
    let bottom = view.project_px(map, x, y, -below)?;
    let scale = view.scale_at(map, x, y) / TILE;
    let hw = half * scale;
    Some(Rect::new(
        foot.x - hw,
        top.y.min(bottom.y),
        foot.x + hw,
        top.y.max(bottom.y),
    ))
}

/// Screen rectangle of a footprint (ground rect `x0..x1 × y0..y1`) plus a billboard rising `lift` px from the
/// south edge (buildings, capture points).
fn footprint_rect(
    view: &ViewInfo,
    map: Option<&Map>,
    r: Rect,
    foot_y: f32,
    lift: f32,
) -> Option<Rect> {
    let mut out: Option<Rect> = None;
    let mut add = |p: Option<Vec2>| {
        if let Some(p) = p {
            out = Some(match out {
                Some(o) => o.union_point(p),
                None => Rect::from_center_size(p, Vec2::ZERO),
            });
        }
    };
    let hy = ground_level_px(map, (r.min.x + r.max.x) * 0.5, foot_y);
    for (x, y) in [
        (r.min.x, r.min.y),
        (r.max.x, r.min.y),
        (r.min.x, r.max.y),
        (r.max.x, r.max.y),
    ] {
        add(project_at_h(view, x, y, hy, 0.0));
    }
    add(project_at_h(view, r.min.x, foot_y, hy, lift));
    add(project_at_h(view, r.max.x, foot_y, hy, lift));
    out
}

fn ground_level_px(map: Option<&Map>, x: f32, y: f32) -> f32 {
    super::view::ground_h(map, x, y)
}

fn project_at_h(view: &ViewInfo, x: f32, y: f32, h: f32, lift: f32) -> Option<Vec2> {
    view.project(Vec3::new(x / TILE, h + lift / TILE, y / TILE))
}

/// Model gate of one target: `None` when it has no model box this frame (the rect test decides alone), else whether
/// the cursor ray enters one of its boxes. Without a ray (no camera) nothing is gated.
pub fn obb_gate(obbs: &ModelObbs, t: HitTarget, ray: Option<Ray3d>) -> Option<bool> {
    let ray = ray?;
    let mut boxed = false;
    for (ht, b) in &obbs.list {
        if *ht != t {
            continue;
        }
        if b.ray(ray.origin, *ray.direction).is_some() {
            return Some(true);
        }
        boxed = true;
    }
    boxed.then_some(false)
}

/// Footprint (sim px) of a building or capture point; `None` for the other targets.
fn footprint_of(mirror: &Mirror, scene: &SceneIndex, t: HitTarget) -> Option<Rect> {
    match t {
        HitTarget::Building(id) => mirror.view.buildings.get(&id).map(|b| {
            let d = b.kind.def();
            Rect::new(
                b.cx as f32 * TILE,
                b.cy as f32 * TILE,
                (b.cx + d.w) as f32 * TILE,
                (b.cy + d.h) as f32 * TILE,
            )
        }),
        HitTarget::Point(p) => scene.points.get(p.0 as usize).map(|p| p.rect),
        _ => None,
    }
}

/// Model gate plus the footprint rule: `None` = no model (the rect decides), `Some(ok)` = the model decides.
fn model_ok(
    mirror: &Mirror,
    scene: &SceneIndex,
    obbs: &ModelObbs,
    t: HitTarget,
    ray: Option<Ray3d>,
    g: Option<Vec2>,
) -> Option<bool> {
    let hit = obb_gate(obbs, t, ray)?;
    Some(hit || g.is_some_and(|g| footprint_of(mirror, scene, t).is_some_and(|r| r.contains(g))))
}

/// Picks the entity under the window point `s`. `g` = ground point under it (sim px) for the cheap prefilter.
/// Fallback when the renderer published no hit boxes; kinds drawn as models are tested against their
/// [`ModelObbs`] boxes instead of the sprite rect.
pub fn pick(
    mirror: &Mirror,
    scene: &SceneIndex,
    view: &ViewInfo,
    obbs: &ModelObbs,
    s: Vec2,
    g: Option<Vec2>,
) -> Option<EntityRef> {
    if !view.ok || !mirror.active {
        return None;
    }
    let ray = if obbs.list.is_empty() { None } else { view.ray(s) };
    let model = |t: HitTarget| model_ok(mirror, scene, obbs, t, ray, g);
    let map = mirror.map();
    let me = mirror.you;
    // objects south of the cursor stand up and can cover it; objects far away cannot
    let near = |x: f32, y: f32, reach: f32| -> bool {
        match g {
            Some(g) => (x - g.x).abs() < reach && y > g.y - reach * 0.8 && y < g.y + reach * 2.5,
            None => true,
        }
    };
    // 1. units: front-most
    let mut best: Option<(f32, EntityRef)> = None;
    for u in mirror.view.units.values() {
        if u.flags & UF_INSIDE != 0 {
            continue;
        }
        if !near(u.x, u.y, 320.0) {
            continue;
        }
        let d = u.kind.def();
        let wide = if d.siege || u.kind == UnitKind::Knight {
            40.0
        } else {
            24.0
        };
        let _ = me;
        if let Some(r) = billboard_rect(view, map, u.x, u.y, wide, d.bar_y - 8.0, 10.0)
            && r.contains(s)
            && best.is_none_or(|(by, _)| u.y > by)
        {
            best = Some((u.y, EntityRef::Unit(u.id)));
        }
    }
    if let Some((_, e)) = best {
        return Some(e);
    }
    // 2. buildings (known): front-most
    for b in mirror.view.buildings.values() {
        let d = b.kind.def();
        let x0 = b.cx as f32 * TILE;
        let y0 = b.cy as f32 * TILE;
        let x1 = (b.cx + d.w) as f32 * TILE;
        let y1 = (b.cy + d.h) as f32 * TILE;
        let bx = (x0 + x1) * 0.5;
        let by = y1 - 4.0;
        if !near(bx, by, 500.0) {
            continue;
        }
        let top = if d.w > 1 {
            by - d.ay as f32 * 0.85
        } else {
            y0 - 6.0
        };
        let lift = (by - top).max(0.0);
        let inside = model(HitTarget::Building(b.id)).unwrap_or_else(|| {
            footprint_rect(view, map, Rect::new(x0 - 4.0, y0, x1 + 4.0, y1), by, lift)
                .is_some_and(|r| r.contains(s))
        });
        if inside && best.is_none_or(|(yy, _)| by > yy)
        {
            best = Some((by, EntityRef::Building(b.id)));
        }
    }
    if let Some((_, e)) = best {
        return Some(e);
    }
    // 3. capture points (explored at (x, y - TILE)): first in list order
    for (i, p) in scene.points.iter().enumerate() {
        if !near(p.pos.x, p.pos.y, 400.0) || !knows(mirror, p.pos.x, p.pos.y - TILE) {
            continue;
        }
        let lift = p.kind.def().ay as f32 * 0.85;
        let r = Rect::new(p.rect.min.x - 4.0, p.rect.min.y, p.rect.max.x + 4.0, p.rect.max.y);
        let inside = model(HitTarget::Point(ts_sim::slab::PointId(i as u32))).unwrap_or_else(|| {
            footprint_rect(view, map, r, p.pos.y, lift).is_some_and(|sr| sr.contains(s))
        });
        if inside {
            return Some(EntityRef::Point(ts_sim::slab::PointId(i as u32)));
        }
    }
    // 4. sheep (visible now)
    for sh in mirror.view.sheep.values() {
        if !near(sh.x, sh.y, 200.0) {
            continue;
        }
        if let Some(r) = billboard_rect(view, map, sh.x, sh.y, 26.0, 44.0, 8.0)
            && r.contains(s)
        {
            return Some(EntityRef::Sheep(sh.id));
        }
    }
    // 5. gold then stone nodes (explored; exhausted ones are dropped by the selection refresh)
    for kind in [NodeKind::Gold, NodeKind::Stone] {
        for (i, n) in scene.nodes.iter().enumerate() {
            if n.kind != kind || !near(n.pos.x, n.pos.y, 260.0) {
                continue;
            }
            let r = if n.big { 68.0 } else { 36.0 };
            if !knows(mirror, n.pos.x, n.pos.y) {
                continue;
            }
            let inside = model(HitTarget::Node(NodeId(i as u32))).unwrap_or_else(|| {
                billboard_rect(view, map, n.pos.x, n.pos.y, r, r, r).is_some_and(|sr| sr.contains(s))
            });
            if inside {
                return Some(EntityRef::Node(NodeId(i as u32)));
            }
        }
    }
    // 6. trees with wood: front-most
    let mut tree: Option<(f32, usize)> = None;
    for (i, n) in scene.nodes.iter().enumerate() {
        if n.kind != NodeKind::Tree || !near(n.pos.x, n.pos.y, 260.0) {
            continue;
        }
        if mirror.view.node_amounts.get(i).copied().unwrap_or(0.0) <= 0.0
            || !knows(mirror, n.pos.x, n.pos.y)
        {
            continue;
        }
        if let Some(r) = billboard_rect(view, map, n.pos.x, n.pos.y, 30.0, 100.0, 8.0)
            && r.contains(s)
            && tree.is_none_or(|(y, _)| n.pos.y > y)
        {
            tree = Some((n.pos.y, i));
        }
    }
    tree.map(|(_, i)| EntityRef::Node(NodeId(i as u32)))
}

/// World position (sim px, foot point) of an entity, if it is in the view.
pub fn entity_pos(mirror: &Mirror, scene: &SceneIndex, e: EntityRef) -> Option<Vec2> {
    match e {
        EntityRef::Unit(id) => mirror.view.units.get(&id).map(|u| Vec2::new(u.x, u.y)),
        EntityRef::Building(id) => mirror.view.buildings.get(&id).map(|b| {
            let d = b.kind.def();
            Vec2::new(
                (b.cx as f32 + d.w as f32 / 2.0) * TILE,
                (b.cy + d.h) as f32 * TILE - 4.0,
            )
        }),
        EntityRef::Node(n) => scene.nodes.get(n.0 as usize).map(|n| n.pos),
        EntityRef::Sheep(id) => mirror.view.sheep.get(&id).map(|s| Vec2::new(s.x, s.y)),
        EntityRef::Point(p) => scene.points.get(p.0 as usize).map(|p| p.pos),
    }
}

/// `nodeValid` / still-present test used by the selection refresh (05 §7.1).
pub fn entity_valid(mirror: &Mirror, scene: &SceneIndex, e: EntityRef) -> bool {
    match e {
        EntityRef::Unit(id) => mirror.view.units.contains_key(&id),
        EntityRef::Building(id) => mirror.view.buildings.contains_key(&id),
        EntityRef::Sheep(id) => mirror.view.sheep.contains_key(&id),
        EntityRef::Point(p) => (p.0 as usize) < scene.points.len(),
        EntityRef::Node(n) => {
            (n.0 as usize) < scene.nodes.len()
                && mirror
                    .view
                    .node_amounts
                    .get(n.0 as usize)
                    .is_some_and(|a| *a > 0.0)
        }
    }
}

/// `pick()` over the sprite renderer's hit boxes (C2 `SpriteHits`, built with the exact billboard basis and the
/// spec hitboxes). `None` when the renderer published nothing this frame (caller falls back to [`pick`]).
/// Class order: lowest `priority` wins (pickups are not selectable); within units, buildings and trees the
/// front-most (largest sim `y`) wins, within the other classes the first in list order. Fog gating is applied
/// again here so a stale hit can never select something unknown. Hits on 3D models must also pass the model gate
/// (`ray` = cursor ray, `g` = ground under the cursor in sim px): a rect hit whose ray misses the model's boxes is
/// dropped and the next best hit wins.
pub fn pick_hits(
    hits: &crate::render::sprites::SpriteHits,
    mirror: &Mirror,
    scene: &SceneIndex,
    obbs: &ModelObbs,
    ray: Option<Ray3d>,
    g: Option<Vec2>,
    s: Vec2,
) -> Option<Option<EntityRef>> {
    use crate::render::sprites::prio;
    if hits.hits.is_empty() {
        return None;
    }
    let mut best: Option<(u16, f32, EntityRef)> = None;
    for h in &hits.hits {
        if h.priority > prio::TREE || !h.screen_rect.contains(s) {
            continue;
        }
        if model_ok(mirror, scene, obbs, h.target, ray, g) == Some(false) {
            continue;
        }
        let Some(e) = h.target.entity_ref() else {
            continue;
        };
        let ok = match e {
            EntityRef::Unit(id) => mirror
                .view
                .units
                .get(&id)
                .is_some_and(|u| u.flags & UF_INSIDE == 0),
            EntityRef::Building(id) => mirror.view.buildings.contains_key(&id),
            EntityRef::Sheep(id) => mirror.view.sheep.contains_key(&id),
            EntityRef::Point(p) => scene
                .points
                .get(p.0 as usize)
                .is_some_and(|p| knows(mirror, p.pos.x, p.pos.y - TILE)),
            EntityRef::Node(n) => scene.nodes.get(n.0 as usize).is_some_and(|n| {
                knows(mirror, n.pos.x, n.pos.y)
                    && (n.kind != NodeKind::Tree
                        || mirror.view.node_amounts.get(n_index(e)).copied().unwrap_or(0.0) > 0.0)
            }),
        };
        if !ok {
            continue;
        }
        let front_most = matches!(h.priority, p if p == prio::UNIT || p == prio::BUILDING || p == prio::TREE);
        // class rank: the deposits class is "gold, then stone" (05 §7.2 step 5)
        let rank = h.priority as u16 * 2
            + match e {
                EntityRef::Node(n) => scene
                    .nodes
                    .get(n.0 as usize)
                    .is_some_and(|n| n.kind == NodeKind::Stone) as u16,
                _ => 0,
            };
        let better = match best {
            None => true,
            Some((bp, by, _)) => rank < bp || (rank == bp && front_most && h.foot.y > by),
        };
        if better {
            best = Some((rank, h.foot.y, e));
        }
    }
    Some(best.map(|(_, _, e)| e))
}

fn n_index(e: EntityRef) -> usize {
    match e {
        EntityRef::Node(n) => n.0 as usize,
        _ => usize::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::models::Obb;
    use crate::render::sprites::{SpriteHit, SpriteHits, prio};
    use ts_sim::defs::{Act, AnimKind, BuildingKind, Dir5};
    use ts_sim::slab::{BuildingId, Key, UnitId};
    use ts_sim::snapshot_types::{BuildingView, UnitView};

    const BID: BuildingId = BuildingId(Key { index: 1, generation: 0 });
    const UID: UnitId = UnitId(Key { index: 2, generation: 0 });

    /// A House at cells (10, 10)..(12, 11) (sim px 640..768 × 640..704), a tree just north of it, a unit in front.
    fn world(with_unit: bool) -> (Mirror, SceneIndex) {
        let mut m = Mirror::default();
        m.view.buildings.insert(
            BID,
            BuildingView {
                id: BID,
                kind: BuildingKind::House,
                faction: 0,
                cx: 10,
                cy: 10,
                variant: 0,
                hp: 320,
                max_hp: 320,
                done: true,
                progress: 0.0,
                queue: Vec::new(),
                train_speed: 1.0,
                rally: None,
                sheltered: 0,
            },
        );
        if with_unit {
            m.view.units.insert(
                UID,
                UnitView {
                    id: UID,
                    kind: UnitKind::Warrior,
                    faction: 0,
                    x: 704.0,
                    y: 720.0,
                    hp: 10,
                    max_hp: 10,
                    anim: AnimKind::Idle,
                    dir: Dir5::Down,
                    anim_t: 0.0,
                    flags: 0,
                    carry: None,
                    tool: None,
                    act: Act::Idle,
                    job: None,
                    faith: 0,
                },
            );
        }
        m.view.node_amounts = vec![100.0];
        let mut scene = SceneIndex::default();
        scene.nodes = vec![super::super::scene::NodeInfo {
            kind: NodeKind::Tree,
            big: false,
            pos: Vec2::new(700.0, 600.0),
        }];
        (m, scene)
    }

    fn hit(target: HitTarget, priority: u8, foot: Vec2) -> SpriteHit {
        SpriteHit {
            target,
            screen_rect: Rect::new(0.0, 0.0, 100.0, 100.0),
            depth: 10.0,
            priority,
            anchor: Vec2::ZERO,
            foot,
        }
    }

    /// The House model: 2.2 × 1.4 × 1.2 world units, yawed −35°, front-aligned on the footprint's south edge.
    fn house_obbs() -> ModelObbs {
        ModelObbs {
            list: vec![(
                HitTarget::Building(BID),
                Obb {
                    center: Vec3::new(11.0, 0.7, 10.4),
                    half: Vec3::new(1.1, 0.7, 0.6),
                    rot: Quat::from_rotation_y(-35f32.to_radians()),
                },
            )],
        }
    }

    /// Camera-like ray (pitch 45°, looking north) through the world point `p`.
    fn ray_to(p: Vec3) -> Ray3d {
        let dir = Dir3::new(Vec3::new(0.0, -1.0, -1.0)).unwrap();
        Ray3d::new(p - *dir * 20.0, dir)
    }

    fn hits(with_unit: bool) -> SpriteHits {
        let mut h = SpriteHits::default();
        h.hits.push(hit(HitTarget::Node(NodeId(0)), prio::TREE, Vec2::new(700.0, 600.0)));
        h.hits.push(hit(HitTarget::Building(BID), prio::BUILDING, Vec2::new(704.0, 700.0)));
        if with_unit {
            h.hits.push(hit(HitTarget::Unit(UID), prio::UNIT, Vec2::new(704.0, 720.0)));
        }
        h
    }

    #[test]
    fn obb_gate_rules() {
        let obbs = house_obbs();
        let through = ray_to(Vec3::new(11.0, 0.7, 10.4));
        // no box for the target, or no ray: the rect decides
        assert_eq!(obb_gate(&obbs, HitTarget::Node(NodeId(0)), Some(through)), None);
        assert_eq!(obb_gate(&obbs, HitTarget::Building(BID), None), None);
        assert_eq!(obb_gate(&ModelObbs::default(), HitTarget::Building(BID), Some(through)), None);
        // through the model / far beside it
        assert_eq!(obb_gate(&obbs, HitTarget::Building(BID), Some(through)), Some(true));
        let beside = ray_to(Vec3::new(14.0, 0.0, 10.5));
        assert_eq!(obb_gate(&obbs, HitTarget::Building(BID), Some(beside)), Some(false));
        // a second box of the same target (construction pair) is enough
        let mut two = house_obbs();
        two.list.push((
            HitTarget::Building(BID),
            Obb { center: Vec3::new(14.0, 0.5, 10.5), half: Vec3::splat(0.5), rot: Quat::IDENTITY },
        ));
        assert_eq!(obb_gate(&two, HitTarget::Building(BID), Some(beside)), Some(true));
    }

    #[test]
    fn model_click_selects_it() {
        let (m, scene) = world(false);
        let ray = ray_to(Vec3::new(11.0, 0.7, 10.4));
        let g = ground_point(ray);
        let r = pick_hits(&hits(false), &m, &scene, &house_obbs(), Some(ray), Some(g), Vec2::splat(50.0));
        assert_eq!(r, Some(Some(EntityRef::Building(BID))));
    }

    #[test]
    fn unit_in_front_of_a_building_wins() {
        let (m, scene) = world(true);
        let ray = ray_to(Vec3::new(11.0, 0.7, 10.4));
        let g = ground_point(ray);
        let r = pick_hits(&hits(true), &m, &scene, &house_obbs(), Some(ray), Some(g), Vec2::splat(50.0));
        assert_eq!(r, Some(Some(EntityRef::Unit(UID))));
    }

    #[test]
    fn empty_corner_of_a_yawed_model_falls_through() {
        let (m, scene) = world(false);
        // upper-left corner of the yawed House's screen rect: the ray passes above/behind the box (north-west of
        // it) and meets the ground north of the footprint, where the tree stands
        let ray = ray_to(Vec3::new(9.95, 1.35, 9.75));
        let obbs = house_obbs();
        assert_eq!(obb_gate(&obbs, HitTarget::Building(BID), Some(ray)), Some(false));
        let g = ground_point(ray);
        assert!(!Rect::new(640.0, 640.0, 768.0, 704.0).contains(g), "{g}");
        let r = pick_hits(&hits(false), &m, &scene, &obbs, Some(ray), Some(g), Vec2::splat(50.0));
        assert_eq!(r, Some(Some(EntityRef::Node(NodeId(0)))));
        // without model boxes (sprite fallback) the old rect rule still selects the building
        let r = pick_hits(&hits(false), &m, &scene, &ModelObbs::default(), Some(ray), Some(g), Vec2::splat(50.0));
        assert_eq!(r, Some(Some(EntityRef::Building(BID))));
    }

    #[test]
    fn bare_footprint_ground_still_selects_the_building() {
        let (m, scene) = world(false);
        // a narrow model: the box covers only the middle; the cursor is on the footprint's east cell
        let obbs = ModelObbs {
            list: vec![(
                HitTarget::Building(BID),
                Obb { center: Vec3::new(11.0, 0.5, 10.5), half: Vec3::new(0.3, 0.5, 0.3), rot: Quat::IDENTITY },
            )],
        };
        let ray = ray_to(Vec3::new(11.8, 0.0, 10.6));
        assert_eq!(obb_gate(&obbs, HitTarget::Building(BID), Some(ray)), Some(false));
        let g = ground_point(ray);
        let r = pick_hits(&hits(false), &m, &scene, &obbs, Some(ray), Some(g), Vec2::splat(50.0));
        assert_eq!(r, Some(Some(EntityRef::Building(BID))));
    }

    /// Where the ray meets the y = 0 plane, in sim px.
    fn ground_point(r: Ray3d) -> Vec2 {
        let t = -r.origin.y / r.direction.y;
        let p = r.origin + *r.direction * t;
        Vec2::new(p.x, p.z) * TILE
    }
}
