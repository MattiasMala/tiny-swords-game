// OWNER: HD-2D module MODELS — 3D GLB models for structures, non-vegetation props, rocks, logs (docs/hd2d/PLAN.md
// §4, contract §7).
//
// * `ModelKind` (+ `PickupModel`): every kind of §4.1 that has a GLB.
// * `ModelLibrary` (resource): loading progress / readiness (loading screen), coverage, per-(kind, variant) bake data
//   (`top_px` for overlay heights, fire anchors for damage fires, placements), meshes and the six materials.
// * `PropMaterial = ExtendedMaterial<StandardMaterial, PropExt>` (`shaders/prop.wesl`): texture array per palette set,
//   fog of war, `MeshTag` states (construction clip, dither ghosts, placement ghosts, highlight), HD-2D fill.
// * `ModelInstance` (component on every model entity).
// * `SocketFxRequests`: 2D flipbooks MODELS asks SPRITES to draw at `FX_*` sockets (fire, candle, sparkle, smoke).
// * `ContactAoStamps`: footprints of the drawn models (LIGHT rasterises them into `GroundLightMap.g`).
// * `Obb` / `ModelObbs`: oriented boxes of the drawn models for picking (CONTROL `pick_at`).
//
// Loading (§4.3): every table GLB is fetched at `Startup` (`GlbBytes`), parsed and baked a few per frame (≤ 8 ms of
// work per frame), then the six texture arrays, meshes and materials are built in a few more frames. `ready()` turns
// true when done (or after a 20 s timeout / on errors: fail-soft, the sprites keep drawing what is not covered).
//
// Submodules: `glb` (reader), `table` (data), `bake` (CPU bake), `world` (entity sync, picking, sockets, lights,
// contact AO, dying, ghosts), `gallery` (`--gallery`).
//
// `SocketFxRequests` and `ModelObbs` are cleared here in `SpriteSystems::Prepare`; MODELS fills them in
// `SpriteSystems::Draw` (`DrawStage::Fill`); SPRITES draws socket FX in `DrawStage::Late`.

#[path = "models_bake.rs"]
pub mod bake;
#[path = "models_gallery.rs"]
pub mod gallery;
#[path = "models_glb.rs"]
pub mod glb;
#[path = "models_table.rs"]
pub mod table;
#[path = "models_world.rs"]
pub mod world;

use crate::mirror::Mirror;
use crate::render::hd2d::{Hd2dLight, Hd2dLightUniform, Hd2dLit, Hd2dLitPlugin};
use crate::render::sprites::{HitTarget, SpriteSystems};
use crate::render::terrain::FogTexture;
use bake::{BakedModel, Packer, Placement, Recolour, SocketData};
use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use glb::{GlbBytes, GlbBytesLoader};
use table::MODEL_TABLE;
use ts_sim::defs::{BuildingKind, KingdomColor, PointKind, PropKind, Res as ResKind};

/// Loot pickup models (`Resources/*_resource/*.glb`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PickupModel {
    Gold,
    Wood,
    Meat,
    Stone,
}

impl PickupModel {
    pub fn from_res(r: ResKind) -> PickupModel {
        match r {
            ResKind::Gold => PickupModel::Gold,
            ResKind::Wood => PickupModel::Wood,
            ResKind::Meat => PickupModel::Meat,
            ResKind::Stone => PickupModel::Stone,
        }
    }
}

/// Every model kind (§4.1). Stage / variant numbers are 1-based like the asset names (`GoldStage(1..=6)`,
/// `Stone(1..=3)`, `Stump(1..=4)`, `Rock(1..=4)`, `WaterRock(1..=4)`); per-instance variants (house look, palisade
/// shape) go in the separate `variant: u8` argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelKind {
    /// coloured buildings (`BuildingKind::Wall` is not used: palisades are `Wall`)
    Building(BuildingKind),
    /// one palisade cell (`Wall.glb`, auto-tiled: variant 0 = front segment, 1 = vertical segment)
    Wall,
    Point(PointKind),
    GoldStage(u8),
    GoldBig,
    Stone(u8),
    StoneBig,
    /// felled tree stump
    Stump(u8),
    Rock(u8),
    WaterRock(u8),
    Pickup(PickupModel),
    /// map chest (pickup)
    Chest,
    /// opened chest (event prop)
    ChestOpen,
    /// non-vegetation decor prop with a GLB
    Prop(PropKind),
}

impl ModelKind {
    /// The model of a building kind (`Wall` → the palisade).
    pub fn of_building(k: BuildingKind) -> ModelKind {
        if k == BuildingKind::Wall {
            ModelKind::Wall
        } else {
            ModelKind::Building(k)
        }
    }

    /// Small gold stage of a node amount (`ceil(amount / 40)` clamped to 1..=6, as the sprites).
    pub fn gold_stage(amount: f32) -> ModelKind {
        ModelKind::GoldStage(((amount / 40.0).ceil() as i32).clamp(1, 6) as u8)
    }

    /// Small stone model of a node amount (`> 190 → 3`, `> 80 → 2`, else 1).
    pub fn stone_stage(amount: f32) -> ModelKind {
        ModelKind::Stone(if amount > 190.0 {
            3
        } else if amount > 80.0 {
            2
        } else {
            1
        })
    }

    /// Model of a decor / event prop kind (`None` = stays 2D).
    pub fn of_prop(k: PropKind) -> Option<ModelKind> {
        let m = ModelKind::Prop(k);
        table::row_of(m).map(|_| m)
    }
}

/// Per-(kind, variant) data produced by the bake (§4.4 step 5) that other modules read.
#[derive(Clone, Debug, Default)]
pub struct ModelInfo {
    /// projected screen height above the foot in sprite px (overlay anchors, §4.7)
    pub top_px: f32,
    /// fire anchors in the model's mesh-local space (metres, unscaled): world = `entity Transform::transform_point`
    pub fire_anchors: Vec<Vec3>,
    pub placement: Placement,
}

/// GPU assets of one model kind.
#[derive(Clone, Debug)]
pub struct KindModel {
    pub body: Handle<Mesh>,
    pub parts: Vec<PartModel>,
    pub sockets: Vec<SocketData>,
    /// model-space AABB (metres)
    pub aabb: (Vec3, Vec3),
    /// team-coloured (material by colour) or neutral
    pub coloured: bool,
    /// triangles of body + parts
    pub tris: u32,
}

#[derive(Clone, Debug)]
pub struct PartModel {
    pub mesh: Handle<Mesh>,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub omega: f32,
}

/// Kinds verified in screenshots against their sprites (PLAN §6.2 M5: `covers()` flips per kind only when the model
/// renders correctly). The gallery shows every baked kind regardless.
pub fn verified(k: ModelKind) -> bool {
    // every kind of the table was reviewed in `--gallery` (day, night, `TS_GALLERY_SPRITES=1` side by side with its
    // sprite) and in game (V01, V04, V05, V10, V17): set a kind to `false` here to send it back to its sprite
    !matches!(k, ModelKind::Building(BuildingKind::Wall))
}

/// The model library (resource): loading state, coverage, bake data.
#[derive(Resource, Default)]
pub struct ModelLibrary {
    /// kinds whose model loaded, baked and renders correctly (flipped per kind, §6.2 M5)
    covered: HashSet<ModelKind>,
    info: HashMap<(ModelKind, u8), ModelInfo>,
    kinds: HashMap<ModelKind, KindModel>,
    /// `materials[bake::set_of(colour)]`
    materials: Vec<Handle<PropMaterial>>,
    /// GLBs fetched + baked (+ the final build step) / total to load
    done: u32,
    total: u32,
    /// loading finished (successfully or not)
    finished: bool,
    /// loading gave up (timeout / errors): fail-soft with sprites
    failed: bool,
}

impl ModelLibrary {
    /// Loading finished (or gave up): the loading screen may leave.
    pub fn ready(&self) -> bool {
        self.failed || self.finished
    }

    /// (done, total) GLBs, for `Caricamento modelli {n}/{m}`.
    pub fn progress(&self) -> (u32, u32) {
        (self.done.min(self.total), self.total)
    }

    /// Whether `k` is drawn as a model (the sprite path must skip it).
    pub fn covers(&self, k: ModelKind) -> bool {
        self.covered.contains(&k)
    }

    /// The model of `k` was baked (gallery; in-game drawing uses `covers`).
    pub fn baked(&self, k: ModelKind) -> bool {
        self.kinds.contains_key(&k)
    }

    fn info_of(&self, k: ModelKind, variant: u8) -> Option<&ModelInfo> {
        let n = table::row_of(k)?.yaws.len().max(1) as u8;
        self.info.get(&(k, variant % n))
    }

    /// Projected screen height of the model in sprite px (replaces `def.ay` for overlays), `None` if not covered.
    pub fn top_px(&self, k: ModelKind, variant: u8) -> Option<f32> {
        if !self.covers(k) {
            return None;
        }
        self.info_of(k, variant).map(|i| i.top_px)
    }

    /// World position of fire anchor `pick` (any u32, wrapped) of the model placed with `tf` (the model entity's
    /// transform, or `ModelLibrary::transform` of the same foot).
    pub fn fire_anchor_world(&self, tf: &Transform, k: ModelKind, variant: u8, pick: u32) -> Option<Vec3> {
        if !self.covers(k) {
            return None;
        }
        let a = &self.info_of(k, variant)?.fire_anchors;
        if a.is_empty() {
            return None;
        }
        Some(tf.transform_point(a[pick as usize % a.len()]))
    }

    /// Placement (yaw, scale, front alignment, heights) of a baked (kind, variant).
    pub fn placement(&self, k: ModelKind, variant: u8) -> Option<Placement> {
        self.info_of(k, variant).map(|i| i.placement)
    }

    /// Entity transform of a baked (kind, variant) whose foot (sprite foot / footprint south-centre) is the world
    /// point `foot`: front-aligned, the overhang goes north.
    pub fn transform(&self, k: ModelKind, variant: u8, foot: Vec3) -> Option<Transform> {
        self.placement(k, variant).map(|p| p.transform(foot))
    }

    /// GPU assets of a baked kind.
    pub fn kind(&self, k: ModelKind) -> Option<&KindModel> {
        self.kinds.get(&k)
    }

    /// Material of a palette set: `None` colour = neutral.
    pub fn material(&self, color: Option<KingdomColor>) -> Option<Handle<PropMaterial>> {
        self.materials.get(bake::set_of(color)).cloned()
    }

    /// Material for a kind (team colour only for coloured kinds).
    pub fn material_for(&self, k: ModelKind, color: KingdomColor) -> Option<Handle<PropMaterial>> {
        let coloured = self.kind(k)?.coloured;
        self.material(coloured.then_some(color))
    }
}

/// `fire_anchor_world` without the coverage check (gallery).
pub(crate) fn bake_anchor(lib: &ModelLibrary, k: ModelKind, variant: u8, tf: &Transform, pick: u32) -> Option<Vec3> {
    let a = &lib.info_of(k, variant)?.fire_anchors;
    (!a.is_empty()).then(|| tf.transform_point(a[pick as usize % a.len()]))
}

/// Marker + identity of every model entity.
#[derive(Component, Clone, Copy, Debug)]
pub struct ModelInstance {
    pub kind: ModelKind,
    pub variant: u8,
}

/// Kind of a 2D flipbook drawn at an `FX_*` socket (`assets/Models/FX/*.png`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketKind {
    Fire,
    Candle,
    Sparkle,
    Smoke,
}

/// One socket flipbook to draw this frame.
#[derive(Clone, Copy, Debug)]
pub struct SocketFx {
    /// world position of the flame base
    pub pos: Vec3,
    pub kind: SocketKind,
    /// flipbook height in world units
    pub height_world: f32,
    pub frames: u8,
    pub fps: f32,
    /// frame phase offset (frames): frame = `floor(t·fps + phase)` with `t = WorldClock.t`
    pub phase: f32,
}

/// Socket flipbooks requested by MODELS this frame (cleared in `SpriteSystems::Prepare`).
#[derive(Resource, Default)]
pub struct SocketFxRequests {
    pub list: Vec<SocketFx>,
}

/// Footprints of the models currently drawn (contact AO, §3.6); `generation` is bumped whenever `list` changes.
#[derive(Resource, Default)]
pub struct ContactAoStamps {
    pub list: Vec<Obb>,
    pub generation: u32,
}

/// Oriented box in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    pub center: Vec3,
    /// half extents along the local axes
    pub half: Vec3,
    pub rot: Quat,
}

impl Obb {
    /// Ray/box intersection (slab test in the box frame): distance along `dir` (in units of `dir`'s length) to the
    /// entry point, 0 when `origin` is inside, `None` on a miss or when the box is behind the ray.
    pub fn ray(&self, origin: Vec3, dir: Vec3) -> Option<f32> {
        let inv = self.rot.inverse();
        let o = inv * (origin - self.center);
        let d = inv * dir;
        let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
        for i in 0..3 {
            let (oi, di, hi) = (o[i], d[i], self.half[i].abs());
            if di.abs() < 1e-12 {
                if oi < -hi || oi > hi {
                    return None;
                }
                continue;
            }
            let (mut a, mut b) = ((-hi - oi) / di, (hi - oi) / di);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            t0 = t0.max(a);
            t1 = t1.min(b);
            if t0 > t1 {
                return None;
            }
        }
        if !t1.is_finite() && !t0.is_finite() {
            // zero direction: hit only if the origin is inside
            return Some(0.0);
        }
        if t1 < 0.0 {
            return None;
        }
        Some(t0.max(0.0))
    }

    /// The 8 corners in world space.
    pub fn corners(&self) -> [Vec3; 8] {
        let mut c = [Vec3::ZERO; 8];
        for (i, p) in c.iter_mut().enumerate() {
            let s = Vec3::new(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            );
            *p = self.center + self.rot * (s * self.half);
        }
        c
    }

    /// World OBB of a model-space AABB placed with `tf` (uniform scale).
    pub fn of_model(aabb: (Vec3, Vec3), tf: &Transform) -> Obb {
        let s = tf.scale.x;
        let c = (aabb.0 + aabb.1) * 0.5;
        Obb {
            center: tf.translation + tf.rotation * (c * s),
            half: (aabb.1 - aabb.0) * 0.5 * s,
            rot: tf.rotation,
        }
    }
}

/// OBBs of the pickable models drawn this frame (rebuilt every frame, cleared in `SpriteSystems::Prepare`).
#[derive(Resource, Default)]
pub struct ModelObbs {
    pub list: Vec<(HitTarget, Obb)>,
}

// ---------------------------------------------------------------------------------------------------------------
// PropMaterial
// ---------------------------------------------------------------------------------------------------------------

/// The model material: one per palette set (neutral + 5 team colours).
pub type PropMaterial = ExtendedMaterial<StandardMaterial, PropExt>;

/// HDR gain of emissive layers (`PaletteGlow`, `T_mint_glow`), §4.4 step 6.
pub const EMISSIVE_GAIN: f32 = 1.5;
/// Highlight tint gain (`+ albedo · gain · h/15`; selection uses h = 3, the damage flash 15).
pub const HIGHLIGHT_GAIN: f32 = 0.6;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PropExt {
    /// x, y = map size in cells; z = fog strength (1 on); w unused
    #[uniform(100)]
    pub map_size: Vec4,
    /// fog of war colour (linear rgb)
    #[uniform(100)]
    pub fog_color: Vec4,
    /// x emissive gain, y highlight gain, zw unused
    #[uniform(100)]
    pub misc: Vec4,
    /// HD-2D lighting terms (last member of the binding-100 block, §7)
    #[uniform(100)]
    pub hd2d: Hd2dLightUniform,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub tex: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    pub fog: Handle<Image>,
    #[texture(121)]
    #[sampler(122)]
    pub hd2d_map: Handle<Image>,
}

const PROP_SHADER: &str = "embedded://ts_client/render/shaders/prop.wesl";

impl MaterialExtension for PropExt {
    fn fragment_shader() -> ShaderRef {
        PROP_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PROP_SHADER.into()
    }
}

impl Hd2dLit for PropMaterial {
    fn hd2d_slots(&mut self) -> (&mut Hd2dLightUniform, &mut Handle<Image>) {
        (&mut self.extension.hd2d, &mut self.extension.hd2d_map)
    }
}

fn prop_material(tex: Handle<Image>, fog: Handle<Image>, light: &Hd2dLight, map: Vec2) -> PropMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 1.0,
            metallic: 0.0,
            reflectance: 0.0,
            cull_mode: Some(bevy::render::render_resource::Face::Back),
            fog_enabled: true,
            alpha_mode: AlphaMode::Mask(0.5),
            unlit: !light.lit,
            ..default()
        },
        extension: PropExt {
            map_size: Vec4::new(map.x, map.y, 1.0, 0.0),
            fog_color: crate::render::terrain::fog_color_linear(),
            misc: Vec4::new(EMISSIVE_GAIN, HIGHLIGHT_GAIN, 0.0, 0.0),
            hd2d: light.uniform,
            tex,
            fog,
            hd2d_map: light.ground_map.clone(),
        },
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Loading + bake state machine
// ---------------------------------------------------------------------------------------------------------------

/// Seconds after which loading gives up (fail-soft with sprites).
const LOAD_TIMEOUT: f64 = 20.0;
/// Bake work per frame (seconds).
const FRAME_BUDGET: f64 = 0.008;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathState {
    Pending,
    Baked,
    Failed,
}

/// Internal loading state.
#[derive(Resource, Default)]
struct ModelLoader {
    paths: Vec<&'static str>,
    handles: Vec<Handle<GlbBytes>>,
    state: Vec<PathState>,
    baked: HashMap<&'static str, BakedModel>,
    neutral: Packer,
    coloured: Packer,
    recolour: Recolour,
    /// built texture arrays (index = palette set)
    arrays: Vec<Handle<Image>>,
    started: Option<f64>,
    bake_secs: f64,
}

fn start_loading(server: Res<AssetServer>, mut loader: ResMut<ModelLoader>, mut lib: ResMut<ModelLibrary>) {
    loader.paths = table::paths();
    loader.handles = loader
        .paths
        .iter()
        .map(|p| server.load::<GlbBytes>(format!("Models/{p}")))
        .collect();
    loader.state = vec![PathState::Pending; loader.paths.len()];
    loader.recolour = Recolour::load();
    // + 1: the final step (arrays, meshes, materials)
    lib.total = loader.paths.len() as u32 + 1;
    lib.done = 0;
}

#[allow(clippy::too_many_arguments)]
fn bake_step(
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut glbs: ResMut<Assets<GlbBytes>>,
    mut loader: ResMut<ModelLoader>,
    mut lib: ResMut<ModelLibrary>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<PropMaterial>>,
    light: Res<Hd2dLight>,
    fog: Option<Res<FogTexture>>,
    mirror: Res<Mirror>,
) {
    if lib.ready() || loader.paths.is_empty() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let started = *loader.started.get_or_insert(now);
    let t0 = Instant::now();
    let loader = &mut *loader;
    if now - started > LOAD_TIMEOUT && loader.state.contains(&PathState::Pending) {
        // slow network: give up only on the GLBs still missing (their kinds keep the sprite); everything already
        // fetched is baked and drawn as usual
        let mut late = 0;
        for i in 0..loader.paths.len() {
            if loader.state[i] == PathState::Pending && glbs.get(&loader.handles[i]).is_none() {
                loader.state[i] = PathState::Failed;
                lib.done += 1;
                late += 1;
            }
        }
        if late > 0 {
            warn!("modelli 3D: {late} file non arrivati entro {LOAD_TIMEOUT} s, quei tipi restano sprite");
        }
    }
    if now - started > 3.0 * LOAD_TIMEOUT {
        // never expected (the bake itself takes ~0.1 s): hard stop, fail-soft with sprites
        warn!("modelli 3D: preparazione oltre {} s, si usano gli sprite", 3.0 * LOAD_TIMEOUT);
        lib.failed = true;
        return;
    }
    // 1) parse + bake loaded GLBs
    for i in 0..loader.paths.len() {
        if t0.elapsed().as_secs_f64() > FRAME_BUDGET {
            break;
        }
        if loader.state[i] != PathState::Pending {
            continue;
        }
        let h = &loader.handles[i];
        let path = loader.paths[i];
        if let bevy::asset::LoadState::Failed(e) = server.load_state(h) {
            warn!("modello {path}: caricamento fallito ({e}); resta lo sprite");
            loader.state[i] = PathState::Failed;
            lib.done += 1;
            continue;
        }
        let Some(bytes) = glbs.get(h) else {
            continue;
        };
        let tb = Instant::now();
        let family = MODEL_TABLE.iter().find(|r| r.path == path).and_then(|r| r.family);
        let res = glb::parse(&bytes.0, true).and_then(|g| {
            let pk = if family.is_some() {
                &mut loader.coloured
            } else {
                &mut loader.neutral
            };
            bake::bake_model(&g, |mi| pk.add(&g.images[g.materials[mi].image], family))
        });
        loader.bake_secs += tb.elapsed().as_secs_f64();
        match res {
            Ok(m) => {
                loader.baked.insert(path, m);
                loader.state[i] = PathState::Baked;
            }
            Err(e) => {
                warn!("modello {path}: {e}; resta lo sprite");
                loader.state[i] = PathState::Failed;
            }
        }
        // the bytes are no longer needed
        glbs.remove(h);
        lib.done += 1;
    }
    if loader.state.iter().any(|s| *s == PathState::Pending) {
        return;
    }
    // 2) texture arrays: one per frame (neutral, then the five colours)
    if loader.arrays.len() < bake::SETS {
        let tb = Instant::now();
        let set = loader.arrays.len();
        let img = if set == 0 {
            loader.neutral.build_image(&loader.recolour, None)
        } else {
            let c = KingdomColor::ALL[set - 1];
            loader.coloured.build_image(&loader.recolour, Some(c))
        };
        loader.arrays.push(images.add(img));
        loader.bake_secs += tb.elapsed().as_secs_f64();
        return;
    }
    // 3) meshes, materials, placements
    let tb = Instant::now();
    let fog_img = fog.map(|f| f.image.clone()).unwrap_or_default();
    let map = mirror
        .map()
        .map(|m| Vec2::new(m.w as f32, m.h as f32))
        .unwrap_or(Vec2::new(ts_sim::MAP_W as f32, ts_sim::MAP_H as f32));
    lib.materials = loader
        .arrays
        .iter()
        .map(|a| mats.add(prop_material(a.clone(), fog_img.clone(), &light, map)))
        .collect();
    let mut mesh_of: HashMap<&'static str, (Handle<Mesh>, Vec<PartModel>, u32)> = HashMap::default();
    let mut clamped = Vec::new();
    for row in MODEL_TABLE {
        let Some(m) = loader.baked.get(row.path) else {
            continue;
        };
        let (body, parts, tris) = mesh_of
            .entry(row.path)
            .or_insert_with(|| {
                let parts = m
                    .parts
                    .iter()
                    .map(|p| PartModel {
                        mesh: meshes.add(p.mesh.to_mesh()),
                        pivot: p.pivot,
                        axis: p.axis,
                        omega: p.omega,
                    })
                    .collect();
                let tris = (m.body.triangles() + m.parts.iter().map(|p| p.mesh.triangles()).sum::<usize>()) as u32;
                (meshes.add(m.body.to_mesh()), parts, tris)
            })
            .clone();
        lib.kinds.insert(
            row.kind,
            KindModel {
                body,
                parts,
                sockets: m.sockets.clone(),
                aabb: (m.aabb_min, m.aabb_max),
                coloured: row.family.is_some(),
                tris,
            },
        );
        for (v, &yaw) in row.yaws.iter().enumerate() {
            let pl = bake::placement(m, row, yaw);
            if pl.clamped && v == 0 {
                clamped.push(format!("{:?} s={:.3}", row.kind, pl.scale));
            }
            lib.info.insert(
                (row.kind, v as u8),
                ModelInfo {
                    top_px: pl.top_px,
                    fire_anchors: bake::fire_anchors(m, yaw),
                    placement: pl,
                },
            );
        }
        if verified(row.kind) {
            lib.covered.insert(row.kind);
        }
    }
    loader.bake_secs += tb.elapsed().as_secs_f64();
    info!(
        "modelli 3D: {} tipi pronti ({} strati neutri, {} a colori), bake {:.0} ms, scala limitata: {}",
        lib.kinds.len(),
        loader.neutral.layers(),
        loader.coloured.layers(),
        loader.bake_secs * 1000.0,
        clamped.join(", ")
    );
    // free the CPU data
    loader.baked.clear();
    loader.neutral = Packer::default();
    loader.coloured = Packer::default();
    loader.handles.clear();
    lib.done = lib.total;
    lib.finished = true;
}

/// Keeps the materials in sync with the lighting switch (`unlit` at quality 0), the fog image and the map size.
fn sync_materials(
    lib: Res<ModelLibrary>,
    light: Res<Hd2dLight>,
    fog: Option<Res<FogTexture>>,
    mirror: Res<Mirror>,
    mut mats: ResMut<Assets<PropMaterial>>,
    mut last: Local<Option<(bool, AssetId<Image>, Vec2)>>,
) {
    if lib.materials.is_empty() {
        return;
    }
    let fog_img = fog.map(|f| f.image.clone()).unwrap_or_default();
    let Some(map) = mirror.map().map(|m| Vec2::new(m.w as f32, m.h as f32)) else {
        return;
    };
    let key = (light.lit, fog_img.id(), map);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    for h in &lib.materials {
        if let Some(mut m) = mats.get_mut(h) {
            m.base.unlit = !light.lit;
            m.extension.fog = fog_img.clone();
            m.extension.map_size = Vec4::new(map.x, map.y, 1.0, 0.0);
        }
    }
}

pub struct ModelsPlugin;

impl Plugin for ModelsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/prop.wesl");
        app.init_asset::<GlbBytes>()
            .init_asset_loader::<GlbBytesLoader>()
            .add_plugins((
                MaterialPlugin::<PropMaterial>::default(),
                Hd2dLitPlugin::<PropMaterial>::default(),
                world::ModelsWorldPlugin,
                gallery::GalleryPlugin,
            ))
            .init_resource::<ModelLibrary>()
            .init_resource::<ModelLoader>()
            .init_resource::<SocketFxRequests>()
            .init_resource::<ContactAoStamps>()
            .init_resource::<ModelObbs>()
            .add_systems(Startup, start_loading)
            .add_systems(Update, (bake_step, sync_materials).chain())
            .add_systems(Update, clear_frame_lists.in_set(SpriteSystems::Prepare));
    }
}

fn clear_frame_lists(mut sockets: ResMut<SocketFxRequests>, mut obbs: ResMut<ModelObbs>) {
    sockets.list.clear();
    obbs.list.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obb_ray_axis_aligned() {
        let b = Obb {
            center: Vec3::new(0.0, 1.0, 0.0),
            half: Vec3::new(1.0, 1.0, 0.5),
            rot: Quat::IDENTITY,
        };
        // straight down onto the top face
        let t = b.ray(Vec3::new(0.2, 5.0, 0.1), Vec3::NEG_Y).unwrap();
        assert!((t - 3.0).abs() < 1e-5);
        // non-unit direction: t is in units of dir
        let t = b.ray(Vec3::new(0.2, 5.0, 0.1), Vec3::NEG_Y * 2.0).unwrap();
        assert!((t - 1.5).abs() < 1e-5);
        // miss beside, box behind, inside
        assert!(b.ray(Vec3::new(1.5, 5.0, 0.0), Vec3::NEG_Y).is_none());
        assert!(b.ray(Vec3::new(0.0, 5.0, 0.0), Vec3::Y).is_none());
        assert_eq!(b.ray(Vec3::new(0.0, 1.0, 0.0), Vec3::X), Some(0.0));
        // parallel to a slab, outside it
        assert!(b.ray(Vec3::new(0.0, 1.0, 2.0), Vec3::X).is_none());
    }

    #[test]
    fn obb_ray_rotated() {
        // a 2×2 box yawed 45°: its XZ footprint is a diamond with corners at distance √2 on the axes
        let b = Obb {
            center: Vec3::ZERO,
            half: Vec3::ONE,
            rot: Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
        };
        // vertical ray inside the diamond but outside an axis-aligned 2×2 box ... and in the AABB corner but outside
        assert!(b.ray(Vec3::new(1.3, 5.0, 0.0), Vec3::NEG_Y).is_some());
        assert!(b.ray(Vec3::new(0.9, 5.0, 0.9), Vec3::NEG_Y).is_none());
        // 45° camera-like ray toward the centre hits the near face
        let dir = Vec3::new(0.0, -1.0, -1.0).normalize();
        let o = Vec3::new(0.0, 10.0, 10.0);
        let t = b.ray(o, dir).unwrap();
        let p = o + dir * t;
        assert!(p.distance(Vec3::ZERO) < 2.0);
        // corners lie on the box
        for c in b.corners() {
            let l = b.rot.inverse() * (c - b.center);
            assert!((l.abs() - Vec3::ONE).length() < 1e-5);
        }
    }

    #[test]
    fn obb_of_model_matches_transform() {
        let tf = Transform {
            translation: Vec3::new(10.0, 0.5, 20.0),
            rotation: Quat::from_rotation_y(0.4),
            scale: Vec3::splat(0.5),
        };
        let aabb = (Vec3::new(-1.0, 0.0, -2.0), Vec3::new(3.0, 2.0, 1.0));
        let o = Obb::of_model(aabb, &tf);
        // every transformed AABB corner lies on the OBB
        for i in 0..8 {
            let p = Vec3::new(
                if i & 1 == 0 { aabb.0.x } else { aabb.1.x },
                if i & 2 == 0 { aabb.0.y } else { aabb.1.y },
                if i & 4 == 0 { aabb.0.z } else { aabb.1.z },
            );
            let w = tf.transform_point(p);
            let l = o.rot.inverse() * (w - o.center);
            assert!((l.abs() - o.half).length() < 1e-4);
        }
    }

    #[test]
    fn empty_library_covers_nothing() {
        let lib = ModelLibrary::default();
        assert!(!lib.covers(ModelKind::Building(BuildingKind::House)));
        assert!(lib.top_px(ModelKind::Prop(PropKind::Well), 0).is_none());
        assert!(
            lib.fire_anchor_world(&Transform::IDENTITY, ModelKind::Building(BuildingKind::Castle), 0, 3)
                .is_none()
        );
    }

    #[test]
    fn stages() {
        assert_eq!(ModelKind::gold_stage(0.0), ModelKind::GoldStage(1));
        assert_eq!(ModelKind::gold_stage(41.0), ModelKind::GoldStage(2));
        assert_eq!(ModelKind::gold_stage(1e6), ModelKind::GoldStage(6));
        assert_eq!(ModelKind::stone_stage(80.0), ModelKind::Stone(1));
        assert_eq!(ModelKind::stone_stage(81.0), ModelKind::Stone(2));
        assert_eq!(ModelKind::stone_stage(191.0), ModelKind::Stone(3));
        assert_eq!(ModelKind::of_building(BuildingKind::Wall), ModelKind::Wall);
        assert_eq!(ModelKind::of_prop(PropKind::Pumpkins), None);
        assert_eq!(ModelKind::of_prop(PropKind::Well), Some(ModelKind::Prop(PropKind::Well)));
    }
}
