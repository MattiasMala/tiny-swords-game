// OWNER: C1 (terrain) — docs/ARCHITECTURE.md "Rendering HD-2D" (block terrain, 32x32 chunks, visible faces only,
// per-vertex AO, Tiny Swords tileset textures), spec 02-world.md §2 (map layers), 09-asset-inventory.md §3, §11
// (tiers, cliffs on south edges, stairs, foam, surfaces), 05 §12 (fog of war on the ground).
//
// * `terrain_atlas`: the texture array cut from `Tilemap_color1..5` at load time (228 layers + 1 spare: WebGL2 takes a
//   count multiple of 6 for a cube array), ≤ the 256 WebGL2 guarantees, mip-mapped.
// * `terrain_mesh`: heights (levels, beaches, cliff columns, stair slopes), exact `ground_height`, chunk mesher
//   (visible faces, AO, jitter, grass lips).
// * `terrain_fog`: `FogTexture` (contract) — per-cell fog of war, applied here, on the water and by C2 on sprites.
// * this file: the `TerrainMaterial` (StandardMaterial + array texture + fog + HD-2D fill / ground light map, WESL
//   shader `shaders/terrain.wesl`, embedded for wasm) and the chunk entities, rebuilt when `Mirror::generation`
//   changes; `spawn_flat_stage` (HD-2D gallery plate, docs/hd2d/PLAN.md §6.5 T4).
//
// HD-2D (docs/hd2d/PLAN.md §3.1, §3.6, §6.5 T1): `TerrainExt` carries the `Hd2dLightUniform` as the LAST member of
// its binding-100 uniform (one GL uniform block, critic R23) and LIGHT's `GroundLightMap` at 121/122 (R zone, G
// contact AO); `Hd2dLitPlugin::<TerrainMaterial>` keeps both in sync. The shader routes the vertex AO to the fill
// (and 30 % of the sun), the contact AO to the fill (and 35 % of the sun), and multiplies the fill by Bevy's
// `diffuse_occlusion` (SSAO on native Full).

#[path = "terrain_atlas.rs"]
pub mod atlas;
#[path = "terrain_fog.rs"]
pub mod fog;
#[path = "terrain_mesh.rs"]
pub mod mesh;

// flat re-exports used across the client
pub use fog::{EXPLORED_SHADE, FogTexture};
pub use mesh::{MAX_TERRAIN_Y, SAND_Y, corners, flat_top, ground_height};

use crate::AppState;
use crate::mirror::Mirror;
use crate::render::hd2d::{Hd2dLight, Hd2dLightUniform, Hd2dLit, Hd2dLitPlugin};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Terrain material: lit StandardMaterial base + texture array + fog of war.
pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainExt>;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TerrainExt {
    /// x, y = map size in cells; z = fog strength (1 on); w unused
    #[uniform(100)]
    pub map_size: Vec4,
    /// fog of war colour (linear rgb)
    #[uniform(100)]
    pub fog_color: Vec4,
    /// HD-2D lighting terms (LAST member of the binding-100 block; field order = `TerrainParams` in the shader)
    #[uniform(100)]
    pub hd2d: Hd2dLightUniform,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub tiles: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    pub fog: Handle<Image>,
    /// LIGHT's ground light map (`Rg8Unorm`: R zone, G contact AO)
    #[texture(121)]
    #[sampler(122)]
    pub hd2d_map: Handle<Image>,
}

impl MaterialExtension for TerrainExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://ts_client/render/shaders/terrain.wesl".into()
    }
}

impl Hd2dLit for TerrainMaterial {
    fn hd2d_slots(&mut self) -> (&mut Hd2dLightUniform, &mut Handle<Image>) {
        (&mut self.extension.hd2d, &mut self.extension.hd2d_map)
    }
}

/// `StandardMaterial::unlit` of every `ExtendedMaterial<StandardMaterial, E>` follows `Hd2dLight::lit` (quality
/// level 0 = unlit). Shared with the water / foam materials.
pub(crate) fn sync_unlit<E: MaterialExtension>(
    light: Res<Hd2dLight>,
    mut mats: ResMut<Assets<ExtendedMaterial<StandardMaterial, E>>>,
) {
    let unlit = !light.lit;
    let stale: Vec<_> = mats
        .iter()
        .filter(|(_, m)| m.base.unlit != unlit)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut m) = mats.get_mut(id) {
            m.base.unlit = unlit;
        }
    }
}

/// Fog of war colour as linear RGBA.
pub fn fog_color_linear() -> Vec4 {
    let c = Color::srgb_u8(fog::FOG_RGB[0], fog::FOG_RGB[1], fog::FOG_RGB[2]).to_linear();
    Vec4::new(c.red, c.green, c.blue, 1.0)
}

/// Marker of terrain chunk entities.
#[derive(Component)]
pub struct TerrainMesh;

/// Source sheets, the built texture array and the shared material.
#[derive(Resource, Default)]
pub struct TerrainTextures {
    pub sources: Vec<Handle<Image>>,
    /// the `texture_2d_array` (None until the sources are loaded)
    pub array: Option<Handle<Image>>,
    pub material: Option<Handle<TerrainMaterial>>,
}

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wesl");
        app.add_plugins((
            MaterialPlugin::<TerrainMaterial>::default(),
            Hd2dLitPlugin::<TerrainMaterial>::default(),
            fog::FogPlugin,
        ))
        .init_resource::<TerrainTextures>()
        .add_systems(Startup, load_sources)
        .add_systems(Update, (build_atlas, sync_unlit::<TerrainExt>))
        .add_systems(
            Update,
            (rebuild_terrain, sync_fog_strength).run_if(in_state(AppState::InGame)),
        );
    }
}

fn load_sources(server: Res<AssetServer>, mut tt: ResMut<TerrainTextures>) {
    tt.sources = atlas::TILESET_PATHS
        .iter()
        .map(|p| server.load::<Image>(*p))
        .collect();
}

/// Builds the texture array once all five tilesets are loaded (CPU copies available).
fn build_atlas(
    mut tt: ResMut<TerrainTextures>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<TerrainMaterial>>,
    fog: Res<FogTexture>,
    light: Res<Hd2dLight>,
) {
    if tt.array.is_some() || tt.sources.len() != 5 {
        return;
    }
    // all five sheets must be loaded with their CPU pixels (RGBA8); cut the layers from borrowed data (no copies)
    let layers = {
        let mut sheets: Vec<atlas::Sheet> = Vec::with_capacity(5);
        for h in &tt.sources {
            let Some(img) = images.get(h) else { return };
            let Some(data) = img.data.as_deref() else {
                warn_once!("tileset senza dati CPU: terreno non texturizzato");
                return;
            };
            let (w, hh) = (img.width() as usize, img.height() as usize);
            // only RGBA8 sheets are supported (PNG default)
            if data.len() < w * hh * 4 {
                warn_once!("tileset in formato inatteso: terreno non texturizzato");
                return;
            }
            sheets.push(atlas::Sheet {
                data,
                width: w,
                height: hh,
            });
        }
        let Ok(sheets) = <[atlas::Sheet; 5]>::try_from(sheets) else {
            return;
        };
        atlas::build_layers(&sheets)
    };
    let array = images.add(atlas::array_image(&layers));
    let mat = mats.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.92,
            metallic: 0.0,
            reflectance: 0.08,
            unlit: !light.lit,
            ..default()
        },
        extension: TerrainExt {
            map_size: Vec4::new(ts_sim::MAP_W as f32, ts_sim::MAP_H as f32, 1.0, 0.0),
            fog_color: fog_color_linear(),
            hd2d: light.uniform,
            tiles: array.clone(),
            fog: fog.image.clone(),
            hd2d_map: light.ground_map.clone(),
        },
    });
    info!("terreno: atlante di {} strati pronto", layers.len());
    tt.array = Some(array);
    tt.material = Some(mat);
    // the sheets were only needed to cut the layers: release their CPU and GPU copies
    tt.sources.clear();
}

/// Mesh of one chunk.
fn chunk_to_mesh(c: mesh::ChunkMesh) -> Mesh {
    let n = c.pos.len();
    let indices = if n <= u16::MAX as usize {
        Indices::U16(c.idx.iter().map(|&i| i as u16).collect())
    } else {
        Indices::U32(c.idx)
    };
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, c.pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, c.nrm)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, c.uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c.uv1)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c.col)
    .with_inserted_indices(indices)
}

/// Largest flat stage side (tiles): bounds the synthetic map of `spawn_flat_stage` on bad input.
const STAGE_MAX: i32 = 256;

/// HD-2D contract (docs/hd2d/PLAN.md §6.5 T4, used by the MODELS gallery): a flat grass island covering the cells of
/// `rect` (min inclusive, max exclusive, in tiles; clamped to 256×256) at the top of terrain level `level` (0..=2),
/// outside the chunk system, with the terrain material (the shared one when it exists). Meshed by the chunk mesher
/// from a synthetic map (the plate surrounded by one ring of water), so it looks exactly like a real coast: autotile
/// rim, grass lip, cliff walls down to a wet foot at the sea, AO and colour jitter. Despawned when the match ends.
pub fn spawn_flat_stage(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<TerrainMaterial>,
    rect: IRect,
    level: u8,
) -> Entity {
    let c = flat_stage_mesh(rect, level);
    let mut e = commands.spawn((
        Name::new("flat stage"),
        DespawnOnExit(AppState::InGame),
        Transform::IDENTITY,
        Visibility::default(),
    ));
    if !c.is_empty() {
        e.insert(Mesh3d(meshes.add(chunk_to_mesh(c))));
        // the terrain's own material is the only `TerrainMaterial` asset
        let first = mats.ids().next();
        if let Some(mat) = first.and_then(|id| mats.get_strong_handle(id)) {
            e.insert(MeshMaterial3d(mat));
        } else {
            warn!("palco piatto: materiale del terreno non ancora pronto");
        }
    }
    e.id()
}

/// World-space mesh of a flat stage (see `spawn_flat_stage`).
fn flat_stage_mesh(rect: IRect, level: u8) -> mesh::ChunkMesh {
    use ts_sim::map::{Map, Surface};
    // saturating: `IRect::width` overflows (debug panic) on extreme rects
    let (w, h) = (
        rect.max.x.saturating_sub(rect.min.x).clamp(0, STAGE_MAX),
        rect.max.y.saturating_sub(rect.min.y).clamp(0, STAGE_MAX),
    );
    let mut out = mesh::ChunkMesh::default();
    if w == 0 || h == 0 {
        return out;
    }
    let level = level.min(2);
    let surface = match level {
        0 => Surface::GrassLow,
        1 => Surface::GrassMid,
        _ => Surface::GrassTop,
    };
    // synthetic map: the plate at (1, 1) inside one ring of water
    let mut map = Map::with_size(w + 2, h + 2);
    for y in 1..=h {
        for x in 1..=w {
            let i = map.idx(x, y) as usize;
            map.land[i] = 1;
            map.level[i] = level;
            map.surface[i] = surface;
        }
    }
    let (ox, oz) = (rect.min.x as f32 - 1.0, rect.min.y as f32 - 1.0);
    for ccy in 0..(map.h + mesh::CHUNK - 1) / mesh::CHUNK {
        for ccx in 0..(map.w + mesh::CHUNK - 1) / mesh::CHUNK {
            let c = mesh::build_chunk(&map, ccx, ccy);
            let base = out.pos.len() as u32;
            out.pos.extend(c.pos.iter().map(|p| [p[0] + ox, p[1], p[2] + oz]));
            out.nrm.extend(c.nrm);
            out.uv.extend(c.uv);
            out.uv1.extend(c.uv1);
            out.col.extend(c.col);
            out.idx.extend(c.idx.iter().map(|i| i + base));
        }
    }
    out
}

/// (Re)builds all chunks when a new match is loaded (the map geometry never changes during a match).
fn rebuild_terrain(
    mut commands: Commands,
    mirror: Res<Mirror>,
    tt: Res<TerrainTextures>,
    old: Query<Entity, With<TerrainMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut built: Local<Option<(u32, usize)>>,
) {
    // rebuild for a new generation, or when the chunks were despawned (left `InGame` and came back to the same
    // match without a new `Init`)
    if let Some((g, n)) = *built
        && g == mirror.generation
        && (n == 0 || !old.is_empty())
    {
        return;
    }
    let Some(map) = mirror.map() else { return };
    let Some(mat) = tt.material.clone() else {
        return;
    };
    let mut spawned = 0;
    for e in &old {
        commands.entity(e).despawn();
    }
    info!("terreno: costruzione chunk (generazione {})", mirror.generation);
    let (ncx, ncy) = (
        (map.w + mesh::CHUNK - 1) / mesh::CHUNK,
        (map.h + mesh::CHUNK - 1) / mesh::CHUNK,
    );
    for ccy in 0..ncy {
        for ccx in 0..ncx {
            let c = mesh::build_chunk(map, ccx, ccy);
            if c.is_empty() {
                continue;
            }
            commands.spawn((
                TerrainMesh,
                Name::new(format!("terrain {ccx},{ccy}")),
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(chunk_to_mesh(c))),
                MeshMaterial3d(mat.clone()),
                Transform::IDENTITY,
            ));
            spawned += 1;
        }
    }
    *built = Some((mirror.generation, spawned));
}

/// Keeps the material's fog switch and map size in sync (fog off for spectators / end of match is already in the
/// texture; this only handles non-standard map sizes).
fn sync_fog_strength(
    mirror: Res<Mirror>,
    tt: Res<TerrainTextures>,
    mut mats: ResMut<Assets<TerrainMaterial>>,
    mut last: Local<Option<(i32, i32)>>,
) {
    let Some(map) = mirror.map() else { return };
    let Some(h) = tt.material.as_ref() else {
        return;
    };
    if *last == Some((map.w, map.h)) {
        return;
    }
    if let Some(mut m) = mats.get_mut(h) {
        m.extension.map_size = Vec4::new(map.w as f32, map.h as f32, 1.0, 0.0);
        *last = Some((map.w, map.h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::consts::{WATER_Y, level_y};

    #[test]
    fn flat_stage_is_an_island_with_walls() {
        let rect = IRect::new(116, 171, 156, 191);
        let c = flat_stage_mesh(rect, 0);
        assert!(!c.is_empty());
        assert_eq!(c.pos.len(), c.col.len());
        assert!(c.idx.iter().all(|&i| (i as usize) < c.pos.len()));
        let top = level_y(0);
        // top faces cover the rect exactly, at the level-0 ground height
        let tops: Vec<&[f32; 3]> = c
            .pos
            .iter()
            .zip(&c.nrm)
            .filter(|(_, n)| n[1] > 0.99)
            .map(|(p, _)| p)
            .collect();
        assert!(tops.iter().all(|p| (p[1] - top).abs() < 1e-4));
        let (minx, maxx) = tops.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let (minz, maxz) = tops.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
        assert_eq!((minx, maxx, minz, maxz), (116.0, 156.0, 171.0, 191.0));
        // a south wall facing the camera reaches down to the water
        assert!(
            c.pos
                .iter()
                .zip(&c.nrm)
                .any(|(p, n)| n[2] > 0.9 && (p[2] - 191.0).abs() < 1e-4 && (p[1] - WATER_Y).abs() < 1e-4)
        );
        // vertex AO and jitter in their ranges (col.r jitter, col.b AO)
        assert!(c.col.iter().all(|k| (0.95..=1.05).contains(&k[0]) && (0.5..=1.0).contains(&k[2])));
    }

    #[test]
    fn flat_stage_bad_input_is_empty_or_bounded() {
        assert!(flat_stage_mesh(IRect::new(10, 10, 10, 30), 0).is_empty());
        let c = flat_stage_mesh(IRect::new(0, 0, 10_000, 4), 9);
        let maxx = c.pos.iter().fold(f32::MIN, |a, p| a.max(p[0]));
        assert!(maxx <= STAGE_MAX as f32 + 1.0);
        assert!(c.pos.iter().all(|p| p[1] <= level_y(2) + 1e-4));
        // extreme rects neither overflow nor panic
        let c = flat_stage_mesh(IRect::new(i32::MIN, i32::MIN, i32::MAX, 3), 0);
        assert!(!c.is_empty());
    }
}
