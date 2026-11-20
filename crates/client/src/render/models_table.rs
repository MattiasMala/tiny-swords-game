// OWNER: HD-2D module MODELS — the model table (data only): one row per `ModelKind` (docs/hd2d/PLAN.md §4.2, §4.4).
//
// Columns: GLB path under `assets/Models/` (Blue file for team-coloured buildings, neutral otherwise), palette family
// of the Blender kit (`core` / `extra`: which `palettes.json` map recolours it), yaw per variant (degrees, applied as
// `Quat::from_rotation_y`), the sprite's visible width in px (the bake fits the model's projected width to it at
// `fit_yaw`), and the scale clamp. Starting values = research-client §3.1 with the PLAN §4.4 decisions.
//
// Never referenced (user's rules, PLAN §4.1): `Nature/tree*` (vegetation stays 2D), `Resources/tool*` (no sim entity),
// `Props/puddle`, `Props/pebbles` (the user wants them flat). A unit test enforces it.

use super::{ModelKind, PickupModel};
use ts_sim::defs::{BuildingKind, PointKind, PropKind};

/// Palette family of a team-coloured model (`assets/Models/_lib/palettes.json` top-level keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Core,
    Extra,
}

/// One table row.
#[derive(Clone, Copy, Debug)]
pub struct ModelRow {
    pub kind: ModelKind,
    /// path under `assets/Models/` (the Blue file for coloured buildings)
    pub path: &'static str,
    /// `Some` = team-coloured building: the five colours are recoloured from the Blue file
    pub family: Option<Family>,
    /// yaw (degrees) per variant; variant `v` uses `yaws[v % len]`
    pub yaws: &'static [f32],
    /// sprite visible width in sprite px (fit target)
    pub fit_w_px: f32,
    /// yaw (degrees) the fit is computed at (every variant shares the scale)
    pub fit_yaw: f32,
    /// scale clamp (world units per model metre)
    pub lo: f32,
    pub hi: f32,
}

const CLAMP: (f32, f32) = (0.40, 0.70);
const PICKUP_CLAMP: (f32, f32) = (0.60, 0.85);
const STUMP_CLAMP: (f32, f32) = (0.27, 0.40);

const Y0: &[f32] = &[0.0];
const YQ15: &[f32] = &[-15.0];
const YQ35: &[f32] = &[-35.0];
const Y90: &[f32] = &[90.0];
/// House variants `House1..3` (one model, varied by yaw, PLAN §4.4)
const YHOUSE: &[f32] = &[-35.0, -20.0, 90.0];
/// palisade: variant 0 = front (runs east–west), 1 = vertical (runs north–south)
const YWALL: &[f32] = &[0.0, 90.0];

const fn row(kind: ModelKind, path: &'static str, yaws: &'static [f32], fit_w_px: f32) -> ModelRow {
    ModelRow {
        kind,
        path,
        family: None,
        yaws,
        fit_w_px,
        fit_yaw: yaws[0],
        lo: CLAMP.0,
        hi: CLAMP.1,
    }
}

const fn building(k: BuildingKind, path: &'static str, family: Family, yaws: &'static [f32], fit_w_px: f32) -> ModelRow {
    let mut r = row(ModelKind::Building(k), path, yaws, fit_w_px);
    r.family = Some(family);
    r
}

const fn clamp(mut r: ModelRow, c: (f32, f32)) -> ModelRow {
    r.lo = c.0;
    r.hi = c.1;
    r
}

const fn prop(k: PropKind, path: &'static str, yaws: &'static [f32], fit_w_px: f32) -> ModelRow {
    row(ModelKind::Prop(k), path, yaws, fit_w_px)
}

use BuildingKind as B;
use Family::{Core, Extra};
use ModelKind as M;
use PropKind as P;

/// Every model of the game (PLAN §4.1).
pub const MODEL_TABLE: &[ModelRow] = &[
    // ---- team-coloured buildings (13 kinds × 5 colours) ----
    building(B::Castle, "Buildings/Castle/Castle_Blue.glb", Core, Y0, 312.0),
    {
        let mut r = building(B::House, "Buildings/House/House_Blue.glb", Core, YHOUSE, 112.0);
        r.fit_yaw = 90.0;
        r
    },
    building(B::Tower, "Buildings/Tower/Tower_Blue.glb", Core, Y0, 120.0),
    building(B::Barracks, "Buildings/Barracks/Barracks_Blue.glb", Core, Y0, 184.0),
    building(B::Archery, "Buildings/Archery/Archery_Blue.glb", Core, Y0, 183.0),
    building(B::Monastery, "Buildings/Monastery/Monastery_Blue.glb", Core, Y0, 160.0),
    building(B::Camp, "ExtraBuildings/Camp/Camp_Blue.glb", Extra, YQ15, 188.0),
    building(B::Depot, "ExtraBuildings/Depot/Depot_Blue.glb", Extra, YQ15, 124.0),
    building(B::Farm, "ExtraBuildings/Farm/Farm_Blue.glb", Extra, YQ15, 190.0),
    building(B::Stable, "ExtraBuildings/Stable/Stable_Blue.glb", Extra, YQ15, 188.0),
    building(B::Smith, "ExtraBuildings/Smith/Smith_Blue.glb", Extra, YQ15, 184.0),
    building(B::Market, "ExtraBuildings/Market/Market_Blue.glb", Extra, YQ15, 190.0),
    building(B::Siege, "ExtraBuildings/Siege/Siege_Blue.glb", Extra, YQ15, 190.0),
    // ---- palisade (neutral, auto-tiled) ----
    row(M::Wall, "ExtraBuildings/Wall/Wall.glb", YWALL, 64.0),
    // ---- capture points (neutral) ----
    row(M::Point(PointKind::Outpost), "ExtraBuildings/Outpost/Outpost.glb", YQ35, 156.0),
    row(M::Point(PointKind::Mine), "ExtraBuildings/Mine/Mine.glb", YQ35, 156.0),
    row(M::Point(PointKind::Quarry), "ExtraBuildings/Quarry/Quarry.glb", YQ35, 156.0),
    row(M::Point(PointKind::Sawmill), "ExtraBuildings/Sawmill/Sawmill.glb", YQ35, 156.0),
    row(M::Point(PointKind::Ranch), "ExtraBuildings/Ranch/Ranch.glb", YQ35, 156.0),
    // ---- resources ----
    row(M::GoldStage(1), "Resources/gold_stone1/GoldStone1.glb", Y0, 27.0),
    row(M::GoldStage(2), "Resources/gold_stone2/GoldStone2.glb", Y0, 28.0),
    row(M::GoldStage(3), "Resources/gold_stone3/GoldStone3.glb", Y0, 47.0),
    row(M::GoldStage(4), "Resources/gold_stone4/GoldStone4.glb", Y0, 52.0),
    row(M::GoldStage(5), "Resources/gold_stone5/GoldStone5.glb", Y0, 69.0),
    row(M::GoldStage(6), "Resources/gold_stone6/GoldStone6.glb", Y0, 72.0),
    row(M::GoldBig, "Resources/gold_big/GoldBig.glb", Y0, 134.0),
    row(M::Stone(1), "Resources/stone1/Stone1.glb", Y0, 44.0),
    row(M::Stone(2), "Resources/stone2/Stone2.glb", Y0, 71.0),
    row(M::Stone(3), "Resources/stone3/Stone3.glb", Y0, 84.0),
    row(M::StoneBig, "Resources/stone_big/StoneBig.glb", Y0, 133.0),
    // ---- felled tree stumps (variant = tree.variant % 4) ----
    clamp(row(M::Stump(1), "Nature/stump1/Stump1.glb", Y0, 41.0), STUMP_CLAMP),
    clamp(row(M::Stump(2), "Nature/stump2/Stump2.glb", Y0, 34.0), STUMP_CLAMP),
    clamp(row(M::Stump(3), "Nature/stump3/Stump3.glb", Y0, 19.0), STUMP_CLAMP),
    clamp(row(M::Stump(4), "Nature/stump4/Stump4.glb", Y0, 18.0), STUMP_CLAMP),
    // ---- rocks ----
    row(M::Rock(1), "Nature/rock1/Rock1.glb", Y0, 29.0),
    row(M::Rock(2), "Nature/rock2/Rock2.glb", Y0, 46.0),
    row(M::Rock(3), "Nature/rock3/Rock3.glb", Y0, 35.0),
    row(M::Rock(4), "Nature/rock4/Rock4.glb", Y0, 54.0),
    row(M::WaterRock(1), "Nature/water_rock1/WaterRock1.glb", Y0, 29.0),
    row(M::WaterRock(2), "Nature/water_rock2/WaterRock2.glb", Y0, 50.0),
    row(M::WaterRock(3), "Nature/water_rock3/WaterRock3.glb", Y0, 36.0),
    row(M::WaterRock(4), "Nature/water_rock4/WaterRock4.glb", Y0, 51.0),
    // ---- pickups (sprite drawn at 1.5×: widths already scaled) ----
    clamp(row(M::Pickup(PickupModel::Gold), "Resources/gold_resource/GoldResource.glb", Y0, 36.0), PICKUP_CLAMP),
    clamp(row(M::Pickup(PickupModel::Wood), "Resources/wood_resource/WoodResource.glb", Y0, 71.0), PICKUP_CLAMP),
    clamp(row(M::Pickup(PickupModel::Meat), "Resources/meat_resource/MeatResource.glb", Y0, 71.0), PICKUP_CLAMP),
    clamp(row(M::Pickup(PickupModel::Stone), "Resources/stone_resource/StoneResource.glb", Y0, 39.0), PICKUP_CLAMP),
    row(M::Chest, "Props/chest/chest.glb", Y0, 45.0),
    row(M::ChestOpen, "Props/chest_open/chest_open.glb", Y0, 41.0),
    // ---- decor props (33 kinds) ----
    prop(P::Barrel, "Props/barrel/barrel.glb", Y0, 34.0),
    prop(P::Crate, "Props/crate/crate.glb", Y0, 39.0),
    prop(P::Logs, "Props/logs/logs.glb", YQ35, 50.0),
    prop(P::Hay, "Props/hay/hay.glb", YQ35, 51.0),
    prop(P::Well, "Props/well/Well.glb", Y0, 60.0),
    prop(P::Signpost, "Props/signpost/signpost.glb", Y0, 45.0),
    prop(P::Campfire, "Props/campfire/Campfire.glb", Y0, 49.0),
    prop(P::Cart, "Props/cart/cart.glb", YQ35, 69.0),
    prop(P::Tent, "Props/tent/Tent.glb", Y0, 80.0),
    prop(P::Statue, "Props/statue/Statue.glb", Y0, 51.0),
    prop(P::Column, "Props/column/Column.glb", Y0, 62.0),
    prop(P::Bones, "Props/bones/Bones.glb", Y0, 51.0),
    prop(P::Fence, "Props/fence/fence.glb", Y0, 65.0),
    prop(P::Scarecrow, "Props/scarecrow/scarecrow.glb", Y0, 58.0),
    prop(P::Chest, "Props/chest/chest.glb", Y0, 45.0),
    prop(P::ChestOpen, "Props/chest_open/chest_open.glb", Y0, 41.0),
    prop(P::Grave, "Props/grave/Grave.glb", Y0, 55.0),
    prop(P::Boat, "Props/boat/boat.glb", Y90, 59.0),
    prop(P::RuinArch, "Props/ruin_arch/RuinArch.glb", Y0, 102.0),
    prop(P::RuinWall, "Props/ruin_wall/RuinWall.glb", Y0, 95.0),
    prop(P::Menhir, "Props/menhir/Menhir.glb", Y0, 63.0),
    prop(P::StoneCircle, "Props/stone_circle/StoneCircle.glb", Y0, 73.0),
    prop(P::Boulder, "Props/boulder/Boulder.glb", Y0, 58.0),
    prop(P::Shrine, "Props/shrine/Shrine.glb", Y0, 64.0),
    prop(P::Obelisk, "Props/obelisk/Obelisk.glb", Y0, 54.0),
    prop(P::Windmill, "Props/windmill/Windmill.glb", Y0, 99.0),
    prop(P::Shipwreck, "Props/shipwreck/shipwreck.glb", Y90, 72.0),
    prop(P::Dock, "Props/dock/dock.glb", YQ35, 64.0),
    prop(P::WagonWreck, "Props/wagon_wreck/wagon_wreck.glb", YQ35, 70.0),
    prop(P::Beehive, "Props/beehive/beehive.glb", Y0, 38.0),
    prop(P::FallenLog, "Props/fallen_log/fallen_log.glb", Y90, 51.0),
    prop(P::Stump, "Props/stump/stump.glb", Y0, 49.0),
    prop(P::Sticks, "Props/sticks/sticks.glb", YQ35, 41.0),
];

/// Animated `part_<name>` nodes: rotation axis (model space) and angular speed (rad/s), PLAN §4.6.
pub fn part_motion(name: &str) -> Option<(bevy::math::Vec3, f32)> {
    use bevy::math::Vec3;
    match name {
        "part_sails" => Some((Vec3::Z, 0.6)),
        "part_saw" => Some((Vec3::Z, 4.0)),
        "part_gear" => Some((Vec3::X, 1.0)),
        _ => None,
    }
}

/// The row of a kind.
pub fn row_of(k: ModelKind) -> Option<&'static ModelRow> {
    MODEL_TABLE.iter().find(|r| r.kind == k)
}

/// Prop kinds that are 3D (decor `PropKind`s with a row).
pub fn is_model_prop(k: PropKind) -> bool {
    row_of(ModelKind::Prop(k)).is_some()
}

/// Distinct GLB paths of the table, in table order.
pub fn paths() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for r in MODEL_TABLE {
        if !v.contains(&r.path) {
            v.push(r.path);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user's rules (PLAN §4.1, §9.2 G14): no vegetation, tools, puddle or pebbles from the library.
    #[test]
    fn no_forbidden_glbs() {
        for r in MODEL_TABLE {
            for bad in ["Nature/tree", "Resources/tool", "Props/puddle", "Props/pebbles"] {
                assert!(!r.path.starts_with(bad), "{} uses {}", r.path, bad);
            }
            assert!(r.path.ends_with(".glb"));
            assert!(!r.yaws.is_empty() && r.lo > 0.0 && r.lo <= r.hi && r.fit_w_px > 0.0);
        }
    }

    /// Coverage of §4.1: 13 coloured buildings, 33 decor props, every point, every resource stage.
    #[test]
    fn coverage() {
        let coloured = MODEL_TABLE.iter().filter(|r| r.family.is_some()).count();
        assert_eq!(coloured, 13);
        let props = PropKind::ALL.iter().filter(|k| is_model_prop(**k)).count();
        assert_eq!(props, 33);
        for k in PointKind::ALL {
            assert!(row_of(ModelKind::Point(*k)).is_some());
        }
        for b in BuildingKind::ALL {
            assert_eq!(row_of(ModelKind::Building(*b)).is_some(), *b != BuildingKind::Wall, "{b:?}");
        }
        for s in 1..=6 {
            assert!(row_of(ModelKind::GoldStage(s)).is_some());
        }
        for s in 1..=4 {
            assert!(row_of(ModelKind::Stump(s)).is_some());
            assert!(row_of(ModelKind::Rock(s)).is_some());
            assert!(row_of(ModelKind::WaterRock(s)).is_some());
        }
        for s in 1..=3 {
            assert!(row_of(ModelKind::Stone(s)).is_some());
        }
        // vegetation / flat kinds stay 2D
        for k in [P::Pumpkins, P::Puddle, P::Pebbles, P::Deadtree, P::Grass, P::Flowers, P::Ferns] {
            assert!(!is_model_prop(k));
        }
        // kinds are unique
        for (i, a) in MODEL_TABLE.iter().enumerate() {
            assert!(MODEL_TABLE[i + 1..].iter().all(|b| b.kind != a.kind), "{:?} twice", a.kind);
        }
    }

    /// Every table GLB exists and parses within the subset; triangle counts match `budget.md` (spike S5).
    #[test]
    fn every_table_glb_parses() {
        let budget = std::fs::read_to_string(super::super::glb::tests::models_dir().join("budget.md"))
            .unwrap_or_default();
        for p in paths() {
            let Some(b) = super::super::glb::tests::read(p) else {
                panic!("{p} missing");
            };
            let g = super::super::glb::parse(&b, true).unwrap_or_else(|e| panic!("{p}: {e}"));
            for n in &g.nodes {
                assert!(
                    n.name == "body" || n.name.starts_with("part_") || n.name.starts_with("FX_"),
                    "{p}: node {}",
                    n.name
                );
                if n.name.starts_with("FX_") {
                    assert!(n.socket().is_some(), "{p}: {} without extras", n.name);
                }
                if n.name.starts_with("part_") {
                    assert!(part_motion(&n.name).is_some(), "{p}: unknown part {}", n.name);
                }
            }
            // budget.md: "| `Group/name` | tris | ..."
            let dir = p.rsplit_once('/').map(|(d, _)| d).unwrap_or(p);
            if let Some(line) = budget.lines().find(|l| l.starts_with(&format!("| `{dir}` |"))) {
                let tris: usize = line.split('|').nth(2).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                assert_eq!(g.triangles(), tris, "{p}");
            } else if !budget.is_empty() {
                panic!("{p} not in budget.md");
            }
        }
    }
}
