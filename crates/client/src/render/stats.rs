// OWNER: HD-2D module BUILD — render statistics for the performance budgets (docs/hd2d/PLAN.md §5, §6.1 B6).
//
// `--stats` (native dev only; `DevArgs::stats`) prints one line `HD2D-STATS {json}`:
// * with `--screenshot`: at the screenshot frame (`dev::DevShot::fired`);
// * without: every 5 s.
//
// Counted (estimates, the definition of PLAN §5):
// * draws main / shadow = Σ over visible (mesh, material) pairs of `ceil(instances / batch)`, batch = 23 on Compat
//   (WebGL2 per-object uniform array), unbounded on Full. Main = the main 3D camera's `VisibleEntities`; shadow =
//   the sun's `CascadesVisibleEntities` (every cascade) + the 6 faces of every shadowed, visible point light. Sprite
//   batches are mesh entities too, so they are included. Transparent items only batch when adjacent after sorting,
//   so `transparent_instances` is reported separately (their real draw count lies between the estimate and it).
// * triangles = Σ indices / 3 × instances (non-indexed meshes: vertices / 3).
// * instances per material type (main view), keyed by the material's bind-group label (`StandardMaterial`, or the
//   extension's name for an `ExtendedMaterial`).
// * point lights: pool size (enabled `PointLight`s), visible (sphere in the main camera frustum), shadowed.
// * frame time: mean and max of the last 60 frames (real time).
//
// The geometry part runs in the render world's `ExtractSchedule` (it needs the type-erased material ids of
// `RenderMaterialInstances` and the uploaded meshes); it only runs on frames the main world requests a sample.

use crate::dev::{DevArgs, DevShot};
use crate::render::post::OverlayCamera;
use crate::render::tier::RenderCaps;
use bevy::asset::UntypedAssetId;
use bevy::camera::primitives::{Frustum, Sphere};
use bevy::camera::visibility::{CascadesVisibleEntities, CubemapVisibleEntities, VisibleEntities};
use bevy::material::RenderPhaseType;
use bevy::pbr::{MaterialExtractionSystems, PreparedMaterial, RenderMaterialInstances};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::erased_render_asset::ErasedRenderAssets;
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::RenderAssets;
use bevy::render::sync_world::MainEntity;
use bevy::render::{ExtractSchedule, MainWorld, RenderApp};
use core::any::TypeId;
use std::collections::VecDeque;

/// Instances per WebGL2 batch (Bevy's per-object uniform array on WebGL2); Full batches without limit.
pub const COMPAT_BATCH: u32 = 23;
/// Interval between lines without `--screenshot`.
const PERIOD_SECS: f32 = 5.0;
/// Frame-time window.
const FRAME_WINDOW: usize = 60;

pub struct StatsPlugin;

impl Plugin for StatsPlugin {
    fn build(&self, app: &mut App) {
        let on = app
            .world()
            .get_resource::<DevArgs>()
            .is_some_and(|d| d.stats);
        if !on {
            return;
        }
        app.init_resource::<StatsRequest>()
            .init_resource::<FrameTimes>()
            .add_systems(First, request_sample)
            .add_systems(Last, (track_frame_time, report).chain());
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, sample_geometry.after(MaterialExtractionSystems));
        }
    }
}

/// Main world: `true` = the next extraction measures the geometry.
#[derive(Resource, Default)]
struct StatsRequest(bool);

/// Main world: last measured geometry (written by the render world during extraction).
#[derive(Resource, Clone, Debug, Default)]
pub struct GeometrySample {
    /// main-world frame (`FrameCount`) whose visibility was measured
    pub frame: u32,
    pub draws_main: u32,
    pub draws_shadow: u32,
    pub tris_main: u64,
    pub tris_shadow: u64,
    pub instances_main: u32,
    pub instances_shadow: u32,
    pub transparent_instances: u32,
    /// label -> (instances, draws), main view
    pub materials: Vec<(String, u32, u32)>,
    /// main-view entities with a mesh but no extracted material / mesh (not ready yet)
    pub unresolved: u32,
    pub point_pool: u32,
    pub point_visible: u32,
    pub point_shadowed: u32,
    pub cascades: u32,
}

#[derive(Resource, Default)]
struct FrameTimes {
    ms: VecDeque<f32>,
}

fn request_sample(
    dev: Res<DevArgs>,
    time: Res<Time<Real>>,
    mut req: ResMut<StatsRequest>,
    mut next: Local<f32>,
) {
    // with --screenshot: every frame (short runs; the shot frame prints the freshest sample)
    if dev.screenshot.is_some() {
        req.0 = true;
        return;
    }
    let now = time.elapsed_secs();
    if now >= *next {
        req.0 = true;
        *next = now + PERIOD_SECS;
    }
}

fn track_frame_time(time: Res<Time<Real>>, mut ft: ResMut<FrameTimes>) {
    let ms = time.delta_secs() * 1000.0;
    if ms > 0.0 {
        if ft.ms.len() == FRAME_WINDOW {
            ft.ms.pop_front();
        }
        ft.ms.push_back(ms);
    }
}

/// Prints a line when a fresh sample exists and it is time (shot frame, or the periodic sample just arrived).
fn report(
    dev: Res<DevArgs>,
    shot: Option<Res<DevShot>>,
    caps: Res<RenderCaps>,
    sample: Option<Res<GeometrySample>>,
    ft: Res<FrameTimes>,
    windows: Query<&Window>,
    mut last_printed: Local<Option<u32>>,
    mut shot_done: Local<bool>,
) {
    let Some(sample) = sample else { return };
    if dev.screenshot.is_some() {
        if *shot_done || !shot.is_some_and(|s| s.fired) {
            return;
        }
        *shot_done = true;
    } else if *last_printed == Some(sample.frame) {
        return;
    }
    *last_printed = Some(sample.frame);
    let size = windows
        .iter()
        .next()
        .map(|w| [w.physical_width(), w.physical_height()]);
    info!("HD2D-STATS {}", stats_json(&caps, &sample, &ft, size));
    // stdout too: scripts grep the line without the log formatting
    println!("HD2D-STATS {}", stats_json(&caps, &sample, &ft, size));
}

fn stats_json(caps: &RenderCaps, s: &GeometrySample, ft: &FrameTimes, size: Option<[u32; 2]>) -> String {
    let n = ft.ms.len().max(1) as f32;
    let mean = ft.ms.iter().sum::<f32>() / n;
    let max = ft.ms.iter().copied().fold(0.0f32, f32::max);
    let mut materials = serde_json::Map::new();
    for (label, inst, draws) in &s.materials {
        materials.insert(label.clone(), serde_json::json!({ "instances": inst, "draws": draws }));
    }
    let round = |v: f32| (v * 100.0).round() / 100.0;
    serde_json::json!({
        "tier": format!("{:?}", caps.tier),
        "prepass_effects": caps.prepass_effects,
        "frame": s.frame,
        "window": size,
        "batch": if caps.is_compat() { Some(COMPAT_BATCH) } else { None },
        "draws": { "main": s.draws_main, "shadow": s.draws_shadow },
        "triangles": { "main": s.tris_main, "shadow": s.tris_shadow },
        "instances": {
            "main": s.instances_main,
            "shadow": s.instances_shadow,
            "transparent": s.transparent_instances,
            "unresolved": s.unresolved,
        },
        "materials": materials,
        "cascades": s.cascades,
        "point_lights": { "pool": s.point_pool, "visible": s.point_visible, "shadowed": s.point_shadowed },
        "frame_ms": { "mean": round(mean), "max": round(max), "frames": ft.ms.len() },
    })
    .to_string()
}

/// Draw / triangle accumulator for one view.
#[derive(Default)]
struct ViewCount {
    /// (mesh, material) -> instances
    pairs: HashMap<(AssetId<Mesh>, UntypedAssetId), u32>,
    tris: u64,
    instances: u32,
    unresolved: u32,
}

impl ViewCount {
    fn draws(&self, batch: Option<u32>) -> u32 {
        match batch {
            Some(b) => self.pairs.values().map(|n| n.div_ceil(b.max(1))).sum(),
            None => self.pairs.len() as u32,
        }
    }
}

/// What the render world knows about one material asset.
struct MatInfo {
    label: String,
    transparent: bool,
}

/// Render world, `ExtractSchedule`: measures the main world's current visibility lists when requested.
fn sample_geometry(
    mut main: ResMut<MainWorld>,
    mat_instances: Res<RenderMaterialInstances>,
    materials: Res<ErasedRenderAssets<PreparedMaterial>>,
    meshes: Res<RenderAssets<RenderMesh>>,
) {
    let requested = main
        .get_resource_mut::<StatsRequest>()
        .is_some_and(|mut r| core::mem::take(&mut r.0));
    if !requested {
        return;
    }
    let world: &mut World = &mut main;
    let caps = world.get_resource::<RenderCaps>().copied().unwrap_or_default();
    let batch = caps.is_compat().then_some(COMPAT_BATCH);
    let frame = world.get_resource::<bevy::diagnostic::FrameCount>().map_or(0, |f| f.0);

    let mat_info = |id: UntypedAssetId| -> Option<MatInfo> {
        let m = materials.get(id)?;
        let label = m
            .properties
            .material_layout
            .as_ref()
            .map_or_else(|| "?".to_string(), |l| l.label.to_string());
        Some(MatInfo {
            label,
            transparent: matches!(m.properties.render_phase_type, RenderPhaseType::Transparent),
        })
    };
    let tris_of = |id: AssetId<Mesh>| -> Option<u64> {
        let m = meshes.get(id)?;
        Some(match m.buffer_info {
            RenderMeshBufferInfo::Indexed { count, .. } => count as u64 / 3,
            RenderMeshBufferInfo::NonIndexed => m.vertex_count as u64 / 3,
        })
    };
    // counts one visible entity into `vc`; returns its material id when resolved
    let count = |world: &World, vc: &mut ViewCount, e: Entity| -> Option<UntypedAssetId> {
        let mesh = world.get::<Mesh3d>(e)?.id();
        let Some(mat) = mat_instances.instances.get(&MainEntity::from(e)).map(|m| m.asset_id) else {
            vc.unresolved += 1;
            return None;
        };
        let Some(tris) = tris_of(mesh) else {
            vc.unresolved += 1;
            return None;
        };
        *vc.pairs.entry((mesh, mat)).or_default() += 1;
        vc.tris += tris;
        vc.instances += 1;
        Some(mat)
    };

    // ---- main view: the active 3D camera with the lowest order that is not the overlay camera
    let mut cams = world.query_filtered::<
        (Entity, &Camera, &VisibleEntities, Option<&Frustum>),
        (With<Camera3d>, Without<OverlayCamera>),
    >();
    let main_cam = cams
        .iter(world)
        .filter(|(_, c, _, _)| c.is_active)
        .min_by_key(|(_, c, _, _)| c.order)
        .map(|(e, _, v, f)| (e, v.get(TypeId::of::<Mesh3d>()).to_vec(), f.cloned()));
    let (cam_entity, visible, frustum) = match main_cam {
        Some((e, v, f)) => (Some(e), v, f),
        None => (None, Vec::new(), None),
    };
    let mut main_vc = ViewCount::default();
    for &e in &visible {
        count(world, &mut main_vc, e);
    }
    // material labels: instances and draws per label
    let mut by_label: HashMap<String, (u32, u32)> = HashMap::default();
    let mut transparent = 0u32;
    for (&(_, mat), &n) in &main_vc.pairs {
        let info = mat_info(mat);
        let label = info.as_ref().map_or_else(|| "?".to_string(), |i| i.label.clone());
        if info.as_ref().is_some_and(|i| i.transparent) {
            transparent += n;
        }
        let entry = by_label.entry(label).or_default();
        entry.0 += n;
        entry.1 += batch.map_or(1, |b| n.div_ceil(b));
    }
    let mut mats: Vec<(String, u32, u32)> = by_label.into_iter().map(|(k, (i, d))| (k, i, d)).collect();
    mats.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    // ---- shadow views: every cascade of every shadowed directional light, as built for the main camera
    let mut draws_shadow = 0u32;
    let mut tris_shadow = 0u64;
    let mut inst_shadow = 0u32;
    let mut cascades = 0u32;
    let mut suns = world.query::<(&DirectionalLight, &CascadesVisibleEntities)>();
    let lists: Vec<Vec<Entity>> = suns
        .iter(world)
        .filter(|(l, _)| l.shadow_maps_enabled)
        .flat_map(|(_, c)| {
            c.entities
                .iter()
                .filter(|(view, _)| cam_entity.is_none_or(|m| **view == m))
                .flat_map(|(_, v)| v.iter().map(|m| m.entities.clone()))
        })
        .collect();
    for list in &lists {
        cascades += 1;
        let mut vc = ViewCount::default();
        for &e in list {
            count(world, &mut vc, e);
        }
        draws_shadow += vc.draws(batch);
        tris_shadow += vc.tris;
        inst_shadow += vc.instances;
    }

    // ---- point lights: pool, visible in the main frustum, shadowed (+ their 6 cube faces)
    let mut points = world.query::<(&PointLight, &GlobalTransform, &InheritedVisibility, &CubemapVisibleEntities)>();
    let mut pool = 0u32;
    let mut vis = 0u32;
    let mut cube_lists: Vec<Vec<Entity>> = Vec::new();
    for (l, tf, inh, cube) in points.iter(world) {
        if !inh.get() || l.intensity <= 0.0 {
            continue;
        }
        pool += 1;
        let sphere = Sphere {
            center: tf.translation().into(),
            radius: l.range.max(0.0),
        };
        if frustum.as_ref().is_none_or(|f| f.intersects_sphere(&sphere, true)) {
            vis += 1;
            if l.shadow_maps_enabled {
                cube_lists.extend(cube.iter().map(|f| f.entities.clone()));
            }
        }
    }
    let shadowed = (cube_lists.len() / 6) as u32;
    for list in &cube_lists {
        let mut vc = ViewCount::default();
        for &e in list {
            count(world, &mut vc, e);
        }
        draws_shadow += vc.draws(batch);
        tris_shadow += vc.tris;
        inst_shadow += vc.instances;
    }

    let sample = GeometrySample {
        frame,
        draws_main: main_vc.draws(batch),
        draws_shadow,
        tris_main: main_vc.tris,
        tris_shadow,
        instances_main: main_vc.instances,
        instances_shadow: inst_shadow,
        transparent_instances: transparent,
        materials: mats,
        unresolved: main_vc.unresolved,
        point_pool: pool,
        point_visible: vis,
        point_shadowed: shadowed,
        cascades,
    };
    world.insert_resource(sample);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_estimate() {
        let mut vc = ViewCount::default();
        let mesh_a = AssetId::<Mesh>::default();
        let mat = AssetId::<StandardMaterial>::default().untyped();
        vc.pairs.insert((mesh_a, mat), 50);
        // Full: one draw per pair; Compat: ceil(50 / 23) = 3
        assert_eq!(vc.draws(None), 1);
        assert_eq!(vc.draws(Some(COMPAT_BATCH)), 3);
        assert_eq!(vc.draws(Some(0)), 50);
    }

    #[test]
    fn json_line() {
        let caps = RenderCaps::compat();
        let s = GeometrySample {
            draws_main: 7,
            materials: vec![("StandardMaterial".into(), 10, 1)],
            ..default()
        };
        let mut ft = FrameTimes::default();
        ft.ms.extend([10.0, 20.0]);
        let j: serde_json::Value = serde_json::from_str(&stats_json(&caps, &s, &ft, Some([1920, 1080]))).unwrap();
        assert_eq!(j["tier"], "Compat");
        assert_eq!(j["batch"], 23);
        assert_eq!(j["draws"]["main"], 7);
        assert_eq!(j["materials"]["StandardMaterial"]["instances"], 10);
        assert_eq!(j["frame_ms"]["mean"], 15.0);
        assert_eq!(j["window"][0], 1920);
    }
}
