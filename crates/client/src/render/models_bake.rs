// OWNER: HD-2D module MODELS — CPU bake of the parsed GLBs (docs/hd2d/PLAN.md §4.4).
//
// * Recolour: team colours are built from the Blue textures with `assets/Models/_lib/palettes.json` (exact RGB
//   match, "core" / "extra" families, the same per-pixel map `Kit.c` used), D-L. A native test compares every
//   recoloured texture with the shipped `<K>_<Colour>.glb` byte for byte.
// * Texture arrays: one `texture_2d_array` per palette set (Neutral + Blue/Red/Yellow/Purple/Black), 64×64 layers.
//   Tiles (h > 2) get their own layer, filled periodically with the tile so mips do not bleed (critic, §4.4 3a);
//   palettes (h ≤ 2, N×1 strips) are packed by rows into shared layers and read with `textureLoad` (exact). The five
//   coloured sets share one layer layout (same indices), so one merged mesh serves every colour.
// * Vertex packing: `UV_0` = original UV, `UV_1 = (layer, packed)` with `packed = w + 256·h` for tiles and
//   `-(1 + w + 128·(h - 1) + 256·row)` for palettes, `COLOR = (ao, y_norm, emissive, hull)`.
// * Placement data per (kind, variant): yaw, fit scale, `front_z`, height, `top_px`, local AABB, fire anchors,
//   sockets, parts.

use super::SocketKind;
use super::glb::{GlbFile, GlbImage, GlbNode};
use super::table::{Family, ModelRow, part_motion};
use crate::render::terrain::atlas::{gl_safe_layers, rgba_mips};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use std::hash::{Hash, Hasher};
use ts_sim::defs::KingdomColor;

/// Texels of a layer side.
pub const LAYER_PX: usize = 64;
/// Mip levels of the arrays (64 → 1).
pub const MIPS: u32 = 7;
/// WebGL2 guarantees 256 array layers.
pub const MAX_LAYERS: usize = 255;
/// Outline colour of the inverted hull (`tsw.py` `OUT`).
pub const OUTLINE_RGB: [u8; 3] = [22, 28, 46];

/// Palette set index: 0 = neutral, `1 + KingdomColor::index()` = team colour.
pub const SETS: usize = 6;

pub fn set_of(color: Option<KingdomColor>) -> usize {
    color.map_or(0, |c| 1 + c.index())
}

// ---------------------------------------------------------------------------------------------------------------
// Recolour (palettes.json)
// ---------------------------------------------------------------------------------------------------------------

const PALETTES_JSON: &str = include_str!("../../../../assets/Models/_lib/palettes.json");

fn hex_rgb(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Blue → colour maps per (family, colour); Blue has none.
#[derive(Clone, Debug, Default)]
pub struct Recolour {
    /// `maps[family][colour index]`: (from, to) pairs
    maps: [[Vec<([u8; 3], [u8; 3])>; 5]; 2],
}

impl Recolour {
    pub fn load() -> Recolour {
        let mut r = Recolour::default();
        let Ok(j) = serde_json::from_str::<serde_json::Value>(PALETTES_JSON) else {
            warn!("palettes.json non leggibile: colori di squadra disattivati");
            return r;
        };
        for (fi, fam) in ["core", "extra"].iter().enumerate() {
            for c in KingdomColor::ALL {
                let Some(obj) = j.get(fam).and_then(|f| f.get(c.key())).and_then(|m| m.as_object()) else {
                    continue;
                };
                r.maps[fi][c.index()] = obj
                    .iter()
                    .filter_map(|(k, v)| Some((hex_rgb(k)?, hex_rgb(v.as_str()?)?)))
                    .collect();
            }
        }
        r
    }

    fn map(&self, family: Family, color: KingdomColor) -> &[([u8; 3], [u8; 3])] {
        &self.maps[family as usize][color.index()]
    }

    /// Whether the maps for every family and non-Blue colour are present.
    pub fn complete(&self) -> bool {
        KingdomColor::ALL
            .iter()
            .filter(|c| **c != KingdomColor::Blue)
            .all(|c| !self.map(Family::Core, *c).is_empty() && !self.map(Family::Extra, *c).is_empty())
    }

    /// Recoloured copy of a Blue RGBA8 buffer (alpha kept).
    pub fn apply(&self, rgba: &[u8], family: Family, color: KingdomColor) -> Vec<u8> {
        let m = self.map(family, color);
        let mut out = rgba.to_vec();
        if m.is_empty() {
            return out;
        }
        for p in out.chunks_exact_mut(4) {
            let c = [p[0], p[1], p[2]];
            if let Some((_, to)) = m.iter().find(|(from, _)| *from == c) {
                p[..3].copy_from_slice(to);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Texture packing
// ---------------------------------------------------------------------------------------------------------------

/// Where an image lives in its array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Tile { layer: u16, w: u16, h: u16 },
    Palette { layer: u16, w: u16, row: u16, h: u16 },
}

impl Slot {
    pub fn layer(self) -> u16 {
        match self {
            Slot::Tile { layer, .. } | Slot::Palette { layer, .. } => layer,
        }
    }

    /// `UV_1` of the vertices using this image.
    pub fn uv1(self) -> [f32; 2] {
        match self {
            Slot::Tile { layer, w, h } => [layer as f32, w as f32 + 256.0 * h as f32],
            Slot::Palette { layer, w, row, h } => [
                layer as f32,
                -(1.0 + w as f32 + 128.0 * (h as f32 - 1.0).max(0.0) + 256.0 * row as f32),
            ],
        }
    }
}

#[derive(Clone, Debug)]
struct Entry {
    /// Blue (or neutral) image
    img: GlbImage,
    family: Option<Family>,
    slot: Slot,
}

/// Packs the images of one array group (neutral, or the five coloured sets sharing one layout).
#[derive(Default, Debug)]
pub struct Packer {
    entries: Vec<Entry>,
    dedup: HashMap<(Option<Family>, u64), Slot>,
    layers: usize,
    /// current palette layer and next free row
    pal: Option<(u16, u16)>,
}

fn image_hash(img: &GlbImage) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    img.w.hash(&mut h);
    img.h.hash(&mut h);
    img.rgba.hash(&mut h);
    h.finish()
}

impl Packer {
    pub fn layers(&self) -> usize {
        self.layers
    }

    /// Slot of an image (added on first use). `Err` when it cannot be packed (too big, array full).
    pub fn add(&mut self, img: &GlbImage, family: Option<Family>) -> Result<Slot, String> {
        let key = (family, image_hash(img));
        if let Some(s) = self.dedup.get(&key) {
            return Ok(*s);
        }
        let (w, h) = (img.w as usize, img.h as usize);
        if w == 0 || h == 0 || w > LAYER_PX || h > LAYER_PX || img.rgba.len() < w * h * 4 {
            return Err(format!("texture {w}×{h} non supportata"));
        }
        let slot = if h <= 2 {
            let (layer, row) = match self.pal {
                Some((l, r)) if r as usize + h <= LAYER_PX => (l, r),
                _ => {
                    if self.layers >= MAX_LAYERS {
                        return Err("troppi strati".into());
                    }
                    self.layers += 1;
                    ((self.layers - 1) as u16, 0)
                }
            };
            self.pal = Some((layer, row + h as u16));
            Slot::Palette {
                layer,
                w: w as u16,
                row,
                h: h as u16,
            }
        } else {
            if self.layers >= MAX_LAYERS {
                return Err("troppi strati".into());
            }
            self.layers += 1;
            Slot::Tile {
                layer: (self.layers - 1) as u16,
                w: w as u16,
                h: h as u16,
            }
        };
        self.dedup.insert(key, slot);
        self.entries.push(Entry {
            img: img.clone(),
            family,
            slot,
        });
        Ok(slot)
    }

    /// Level-0 RGBA8 layers of the array, recoloured for `color` (`None` = as packed).
    pub fn build_layers(&self, recolour: &Recolour, color: Option<KingdomColor>) -> Vec<Vec<u8>> {
        let mut layers = vec![vec![0u8; LAYER_PX * LAYER_PX * 4]; self.layers];
        for e in &self.entries {
            let px = match (color, e.family) {
                (Some(c), Some(f)) if c != KingdomColor::Blue => recolour.apply(&e.img.rgba, f, c),
                _ => e.img.rgba.clone(),
            };
            let (w, h) = (e.img.w as usize, e.img.h as usize);
            match e.slot {
                Slot::Tile { layer, .. } => {
                    // periodic fill: texel (x mod w, y mod h), so mips see the wrapped neighbours
                    let l = &mut layers[layer as usize];
                    for y in 0..LAYER_PX {
                        for x in 0..LAYER_PX {
                            let s = ((y % h) * w + (x % w)) * 4;
                            let d = (y * LAYER_PX + x) * 4;
                            l[d..d + 4].copy_from_slice(&px[s..s + 4]);
                        }
                    }
                }
                Slot::Palette { layer, row, .. } => {
                    let l = &mut layers[layer as usize];
                    for y in 0..h {
                        let d = ((row as usize + y) * LAYER_PX) * 4;
                        l[d..d + w * 4].copy_from_slice(&px[y * w * 4..(y + 1) * w * 4]);
                    }
                }
            }
        }
        layers
    }

    /// The mip-mapped GPU array of this group for `color`.
    pub fn build_image(&self, recolour: &Recolour, color: Option<KingdomColor>) -> Image {
        array_image(&self.build_layers(recolour, color))
    }
}

/// Assembles level-0 layers into a mip-mapped `texture_2d_array` (sampler: linear, clamp; the shader wraps and keeps
/// texels crisp, like the terrain).
pub fn array_image(layers: &[Vec<u8>]) -> Image {
    let count = gl_safe_layers(layers.len());
    let mut data = Vec::with_capacity(count * LAYER_PX * LAYER_PX * 4 * 4 / 3 + 64);
    for l in layers {
        data.extend(rgba_mips(l, LAYER_PX, MIPS));
    }
    let blank = vec![0u8; LAYER_PX * LAYER_PX * 4];
    for _ in layers.len()..count {
        data.extend(rgba_mips(&blank, LAYER_PX, MIPS));
    }
    let mut img = Image::new_uninit(
        Extent3d {
            width: LAYER_PX as u32,
            height: LAYER_PX as u32,
            depth_or_array_layers: count as u32,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.mip_level_count = MIPS;
    img.data_order = TextureDataOrder::LayerMajor;
    img.data = Some(data);
    img.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

// ---------------------------------------------------------------------------------------------------------------
// Meshes and placement
// ---------------------------------------------------------------------------------------------------------------

/// CPU vertex data of one merged mesh.
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv0: Vec<[f32; 2]>,
    pub uv1: Vec<[f32; 2]>,
    /// (ao, y_norm, emissive, hull)
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl MeshData {
    pub fn to_mesh(&self) -> Mesh {
        let indices = if self.pos.len() <= u16::MAX as usize {
            Indices::U16(self.idx.iter().map(|&i| i as u16).collect())
        } else {
            Indices::U32(self.idx.clone())
        };
        // never compressed: UV_1 carries integers (critic, §4.4 step 4)
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv0.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uv1.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col.clone())
            .with_inserted_indices(indices)
    }

    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }
}

/// An animated part (child entity at `pivot`, rotating about `axis`).
#[derive(Clone, Debug)]
pub struct PartData {
    pub name: String,
    /// pivot in model space (metres)
    pub pivot: Vec3,
    pub axis: Vec3,
    pub omega: f32,
    pub mesh: MeshData,
}

/// An FX socket in model space (metres).
#[derive(Clone, Copy, Debug)]
pub struct SocketData {
    pub pos: Vec3,
    pub kind: SocketKind,
    pub height_m: f32,
    pub frames: u8,
    pub fps: f32,
}

/// Placement of one (kind, variant).
#[derive(Clone, Copy, Debug, Default)]
pub struct Placement {
    pub yaw: f32,
    /// world units per model metre
    pub scale: f32,
    /// world units the front-most point lies south (+Z) of the origin
    pub front_z: f32,
    /// model height in world units
    pub height: f32,
    /// projected screen height above the foot, sprite px (overlay anchors)
    pub top_px: f32,
    /// projected screen width, sprite px
    pub width_px: f32,
    /// the scale hit the clamp (G2: listed in the log)
    pub clamped: bool,
}

impl Placement {
    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.yaw.to_radians())
    }

    /// Entity transform for a foot point (world): front-aligned, so the overhang goes north.
    pub fn transform(&self, foot: Vec3) -> Transform {
        Transform {
            translation: Vec3::new(foot.x, foot.y, foot.z - self.front_z),
            rotation: self.rot(),
            scale: Vec3::splat(self.scale),
        }
    }
}

/// Everything baked from one GLB (geometry shared by every variant and colour).
#[derive(Clone, Debug, Default)]
pub struct BakedModel {
    pub body: MeshData,
    pub parts: Vec<PartData>,
    pub sockets: Vec<SocketData>,
    /// model-space AABB (metres), body + parts at rest
    pub aabb_min: Vec3,
    pub aabb_max: Vec3,
    /// fire-anchor candidates: model-space position + normal (upward / camera-facing body surface, not the hull)
    pub anchor_cands: Vec<(Vec3, Vec3)>,
    /// every vertex of body + parts in model space (placement fits)
    pub hull_pts: Vec<Vec3>,
}

fn socket_kind(s: &str) -> Option<SocketKind> {
    match s {
        "fire" => Some(SocketKind::Fire),
        "candle" => Some(SocketKind::Candle),
        "sparkle" => Some(SocketKind::Sparkle),
        "smoke" => Some(SocketKind::Smoke),
        _ => None,
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Per-vertex AO (PLAN §3.6 2): darker near the ground, ×0.7 on downward faces.
pub fn vertex_ao(y_model: f32, ny: f32) -> f32 {
    let a = 0.55 + 0.45 * smoothstep(0.0, 0.6, y_model);
    if ny < -0.3 { a * 0.7 } else { a }
}

/// Bakes a parsed GLB. `slot_of(material)` places the material's image in the group's array.
pub fn bake_model(
    g: &GlbFile,
    mut slot_of: impl FnMut(usize) -> Result<Slot, String>,
) -> Result<BakedModel, String> {
    let mut m = BakedModel::default();
    // material → (uv1, emissive, palette image for the hull test)
    let mut mats: Vec<Option<([f32; 2], bool)>> = vec![None; g.materials.len()];
    let mut mat_info = |mi: usize, mats: &mut Vec<Option<([f32; 2], bool)>>| -> Result<([f32; 2], bool), String> {
        if let Some(v) = mats.get(mi).copied().flatten() {
            return Ok(v);
        }
        let s = slot_of(mi)?;
        let v = (s.uv1(), g.materials[mi].emissive);
        if let Some(e) = mats.get_mut(mi) {
            *e = Some(v);
        }
        Ok(v)
    };
    // model height first (y_norm)
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for n in g.nodes.iter().filter(|n| !n.prims.is_empty()) {
        for p in &n.prims {
            for v in &p.pos {
                let q = Vec3::from_array(*v) + n.translation;
                lo = lo.min(q);
                hi = hi.max(q);
                m.hull_pts.push(q);
            }
        }
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return Err("modello vuoto".into());
    }
    m.aabb_min = lo;
    m.aabb_max = hi;
    let height = hi.y.max(1e-3);
    let mut bake_node = |n: &GlbNode, pivot: Vec3, md: &mut MeshData, cands: Option<&mut Vec<(Vec3, Vec3)>>| -> Result<(), String> {
        let mut cands = cands;
        for p in &n.prims {
            let (uv1, emissive) = mat_info(p.material, &mut mats)?;
            let mat = &g.materials[p.material];
            // palette primitives: is a triangle the outline hull? (palette texel == OUTLINE_RGB)
            let pal = g.images.get(mat.image).filter(|i| i.h <= 2);
            let base = md.pos.len() as u32;
            let mut hull_v = vec![false; p.pos.len()];
            if let Some(img) = pal {
                for t in p.idx.chunks_exact(3) {
                    let u = (p.uv[t[0] as usize][0] + p.uv[t[1] as usize][0] + p.uv[t[2] as usize][0]) / 3.0;
                    let x = ((u.rem_euclid(1.0)) * img.w as f32).floor().clamp(0.0, img.w as f32 - 1.0) as usize;
                    let c = &img.rgba[x * 4..x * 4 + 3];
                    if c == OUTLINE_RGB {
                        for &i in t {
                            hull_v[i as usize] = true;
                        }
                    }
                }
            }
            for (i, v) in p.pos.iter().enumerate() {
                let q = Vec3::from_array(*v) + n.translation;
                let nn = Vec3::from_array(p.nrm[i]).normalize_or(Vec3::Y);
                let ao = vertex_ao(q.y, nn.y);
                let local = q - pivot;
                md.pos.push(local.to_array());
                md.nrm.push(nn.to_array());
                md.uv0.push(p.uv[i]);
                md.uv1.push(uv1);
                md.col.push([ao, (q.y / height).clamp(0.0, 1.0), emissive as u8 as f32, hull_v[i] as u8 as f32]);
                if let Some(c) = cands.as_deref_mut()
                    && !hull_v[i]
                    && q.y > 0.2 * height
                {
                    c.push((q, nn));
                }
            }
            md.idx.extend(p.idx.iter().map(|&i| base + i as u32));
        }
        Ok(())
    };
    for n in &g.nodes {
        if n.name == "body" {
            let mut cands = Vec::new();
            bake_node(n, Vec3::ZERO, &mut m.body, Some(&mut cands))?;
            m.anchor_cands = cands;
        } else if n.name.starts_with("part_") && !n.prims.is_empty() {
            let Some((axis, omega)) = part_motion(&n.name) else {
                continue;
            };
            let mut md = MeshData::default();
            bake_node(n, n.translation, &mut md, None)?;
            m.parts.push(PartData {
                name: n.name.clone(),
                pivot: n.translation,
                axis,
                omega,
                mesh: md,
            });
        } else if let Some(s) = n.socket() {
            if let Some(kind) = socket_kind(&s.kind) {
                m.sockets.push(SocketData {
                    pos: n.translation,
                    kind,
                    height_m: s.height_m,
                    frames: s.frames,
                    fps: s.fps,
                });
            }
        }
    }
    if m.body.idx.is_empty() {
        return Err("body vuoto".into());
    }
    Ok(m)
}

/// Screen-up of the game camera at pitch 45° (orthographic approximation, research-client §2).
const COS45: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Placement of a model for one yaw, with the scale fitted at the row's `fit_yaw`.
pub fn placement(m: &BakedModel, row: &ModelRow, yaw: f32) -> Placement {
    let extent = |yaw: f32| -> (f32, f32, f32, f32) {
        let r = Quat::from_rotation_y(yaw.to_radians());
        let (mut x0, mut x1, mut zmax) = (f32::MAX, f32::MIN, f32::MIN);
        for p in &m.hull_pts {
            let q = r * *p;
            x0 = x0.min(q.x);
            x1 = x1.max(q.x);
            zmax = zmax.max(q.z);
        }
        let mut top = 0.0f32;
        for p in &m.hull_pts {
            let q = r * *p;
            top = top.max(q.y * COS45 - (q.z - zmax) * COS45);
        }
        ((x1 - x0).max(1e-3), zmax, top, 0.0)
    };
    let (fit_w, ..) = extent(row.fit_yaw);
    let raw = (row.fit_w_px / 64.0) / fit_w;
    let scale = raw.clamp(row.lo, row.hi);
    let (w, zmax, top, _) = extent(yaw);
    Placement {
        yaw,
        scale,
        front_z: zmax * scale,
        height: m.aabb_max.y * scale,
        top_px: top * scale * 64.0,
        width_px: w * scale * 64.0,
        clamped: (raw - scale).abs() > 1e-4,
    }
}

/// 16 fire anchors (model space): candidate vertices facing up / toward the camera (in the yawed frame), spread over
/// the screen X range deterministically (§4.4 step 5).
pub fn fire_anchors(m: &BakedModel, yaw: f32) -> Vec<Vec3> {
    let r = Quat::from_rotation_y(yaw.to_radians());
    let d = Vec3::new(0.0, 0.7, 0.7).normalize();
    let mut c: Vec<(f32, Vec3)> = m
        .anchor_cands
        .iter()
        .filter(|(_, n)| (r * *n).dot(d) > 0.3)
        .map(|(p, _)| ((r * *p).x, *p))
        .collect();
    if c.is_empty() {
        return Vec::new();
    }
    c.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = 16.min(c.len());
    (0..n)
        .map(|i| {
            let k = if n == 1 { 0 } else { i * (c.len() - 1) / (n - 1) };
            c[k].1
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::glb::{parse, tests::read};
    use super::super::table::{MODEL_TABLE, paths};
    use super::*;

    /// Every triangle of every primitive using image `img` samples the same colour in `a` (recoloured palette `rec`)
    /// and `b` (the shipped colour file).
    fn palette_faces_match(a: &GlbFile, b: &GlbFile, img: usize, rec: &[u8]) -> bool {
        let texel = |pal: &[u8], w: u32, u: f32| -> [u8; 4] {
            let x = ((u.rem_euclid(1.0)) * w as f32).floor().clamp(0.0, w as f32 - 1.0) as usize;
            [pal[x * 4], pal[x * 4 + 1], pal[x * 4 + 2], pal[x * 4 + 3]]
        };
        let (wa, wb) = (a.images[img].w, b.images[img].w);
        let bimg = &b.images[img].rgba;
        let mut faces = 0;
        for (na, nb) in a.nodes.iter().zip(&b.nodes) {
            for (pa, pb) in na.prims.iter().zip(&nb.prims) {
                if a.materials[pa.material].image != img {
                    continue;
                }
                if b.materials[pb.material].image != img || pa.idx.len() != pb.idx.len() {
                    return false;
                }
                for (ta, tb) in pa.idx.chunks_exact(3).zip(pb.idx.chunks_exact(3)) {
                    let ua = ta.iter().map(|&i| pa.uv[i as usize][0]).sum::<f32>() / 3.0;
                    let ub = tb.iter().map(|&i| pb.uv[i as usize][0]).sum::<f32>() / 3.0;
                    if texel(rec, wa, ua) != texel(bimg, wb, ub) {
                        return false;
                    }
                    faces += 1;
                }
            }
        }
        faces > 0
    }

    /// D-L / S5: the CPU recolour of every Blue building texture equals the shipped colour file's texture, byte for
    /// byte (geometry identical too). If this fails, those buildings must load the five files instead.
    #[test]
    fn recolour_matches_shipped_colours() {
        let rc = Recolour::load();
        assert!(rc.complete());
        let mut bad = Vec::new();
        for row in MODEL_TABLE.iter().filter(|r| r.family.is_some()) {
            let Some(blue) = read(row.path).and_then(|b| parse(&b, true).ok()) else {
                panic!("{}", row.path);
            };
            for c in KingdomColor::ALL.iter().filter(|c| **c != KingdomColor::Blue) {
                let path = row.path.replace("_Blue.glb", &format!("_{}.glb", c.key()));
                let Some(other) = read(&path).and_then(|b| parse(&b, true).ok()) else {
                    panic!("{path}");
                };
                assert_eq!(blue.images.len(), other.images.len(), "{path}");
                assert_eq!(blue.triangles(), other.triangles(), "{path}");
                for (i, (a, b)) in blue.images.iter().zip(&other.images).enumerate() {
                    let fam = row.family.unwrap_or(Family::Core);
                    let rec = rc.apply(&a.rgba, fam, *c);
                    if (a.w, a.h) == (b.w, b.h) && rec == b.rgba {
                        continue;
                    }
                    // palettes are de-duplicated by the recoloured colour in the Blender kit, so a colour file's
                    // palette can be narrower (two Blue entries → one team colour) with other UVs: what must match is
                    // the colour every triangle samples (G4)
                    if a.h <= 2 && palette_faces_match(&blue, &other, i, &rec) {
                        continue;
                    }
                    bad.push(format!("{path} image {i}"));
                }
            }
        }
        assert!(bad.is_empty(), "recolour mismatch: {bad:?}");
    }

    /// Bake invariants: every table model bakes, arrays stay < 256 layers (and not 6k), every tile layer is periodic,
    /// palettes are single rows read exactly, G2 widths match the sprites within ±20 % unless clamped.
    #[test]
    fn bake_every_model() {
        let rc = Recolour::load();
        let mut neutral = Packer::default();
        let mut coloured = Packer::default();
        let mut clamped = Vec::new();
        for p in paths() {
            let g = parse(&read(p).expect(p), true).expect(p);
            let row = MODEL_TABLE.iter().find(|r| r.path == p).unwrap();
            let pk = if row.family.is_some() { &mut coloured } else { &mut neutral };
            let m = bake_model(&g, |mi| pk.add(&g.images[g.materials[mi].image], row.family)).expect(p);
            assert_eq!(m.body.triangles() + m.parts.iter().map(|q| q.mesh.triangles()).sum::<usize>(), g.triangles());
            assert!(m.body.idx.iter().all(|&i| (i as usize) < m.body.pos.len()));
            for r in MODEL_TABLE.iter().filter(|r| r.path == p) {
                let pl = placement(&m, r, r.fit_yaw);
                assert!(pl.scale >= r.lo && pl.scale <= r.hi && pl.top_px > 0.0 && pl.front_z.is_finite());
                if pl.clamped {
                    clamped.push(format!("{:?} {:.2}", r.kind, pl.scale));
                } else {
                    let ratio = pl.width_px / r.fit_w_px;
                    assert!((0.8..=1.2).contains(&ratio), "{:?} width {ratio}", r.kind);
                }
                for &y in r.yaws {
                    let pl = placement(&m, r, y);
                    assert!(pl.top_px > 0.0);
                }
            }
            if p.contains("Castle") || p.contains("House") {
                assert_eq!(fire_anchors(&m, 0.0).len(), 16);
            }
        }
        println!("clamped kinds: {clamped:?}");
        for pk in [&neutral, &coloured] {
            assert!(pk.layers() < 256 && gl_safe_layers(pk.layers()) % 6 != 0, "{}", pk.layers());
            let layers = pk.build_layers(&rc, Some(KingdomColor::Red));
            for e in &pk.entries {
                match e.slot {
                    Slot::Tile { layer, w, h } => {
                        let l = &layers[layer as usize];
                        let (w, h) = (w as usize, h as usize);
                        for y in 0..LAYER_PX {
                            for x in 0..LAYER_PX {
                                let a = (y * LAYER_PX + x) * 4;
                                let b = ((y % h) * LAYER_PX + (x % w)) * 4;
                                assert_eq!(l[a..a + 4], l[b..b + 4]);
                            }
                        }
                    }
                    Slot::Palette { h, w, .. } => assert!(h <= 2 && w as usize <= LAYER_PX),
                }
            }
            println!("layers {}", pk.layers());
        }
    }

    #[test]
    fn ao_profile() {
        assert!((vertex_ao(0.0, 1.0) - 0.55).abs() < 1e-5);
        assert!((vertex_ao(1.0, 0.0) - 1.0).abs() < 1e-5);
        assert!((vertex_ao(1.0, -1.0) - 0.7).abs() < 1e-5);
    }
}
