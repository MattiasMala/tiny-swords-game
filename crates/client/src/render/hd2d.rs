// OWNER: HD-2D module LIGHT — shared HD-2D lighting contract (docs/hd2d/PLAN.md §3.1, §3.2, §7).
//
// * `Hd2dLightUniform`: the per-frame lighting terms every world material (terrain, water, models, sprites) adds to
//   Bevy's PBR lighting: hemispheric fill by place (open / enclosed), front fill on models, sprite emissive floor.
//   It is the LAST member of each material's binding-100 uniform struct (`#[uniform(100)] pub hd2d`), so it costs no
//   extra GL uniform block (§4.5). `misc.x` (fill scale) is 1 since the ambient switch (L7,
//   `light::HD2D_FILL_ACTIVE`); with the switch off it is 0 and the terms change nothing.
// * `Hd2dLight` (resource): the uniform + the ground light map (`Rg8Unorm`, R zone 1 = open, G contact AO; bound at
//   `HD2D_MAP_BINDING` = 121, sampler 122) + sun data for other modules. A 1×1 white map until LIGHT publishes the
//   real one (zone open, no contact AO).
// * `Hd2dLit` + `Hd2dLitPlugin::<M>`: copy the uniform and the map handle into every `M` asset when they change
//   (≥ 1 % relative, or any change after 0.5 s) and into newly added assets right away.
// * WESL library `shaders/hd2d.wesl`, import path `ts_client::render::shaders::hd2d` (`embedded://ts_client/render/
//   shaders/hd2d.wesl`, the module path Bevy derives from the embedded path, `bevy_shader/src/shader.rs` `from_wesl`):
//   `struct Hd2dLight`, `hd2d_fill`, `hd2d_front`, `hd2d_sprite_floor`, `hd2d_zone_uv`.
//
// * `GroundLightMap` (resource + `build_ground_map`, PLAN §3.2 / §3.6): the real ground light map, rebuilt once per
//   match (`Mirror::generation`) for the zone (R) and whenever MODELS' `ContactAoStamps` change (G, at most one
//   upload per second). Zone at 1 value per tile: `enclosed = clamp((trees within r 3 + 2·cliff-wall cells within
//   r 2) / 8)`, `zone = 1 − enclosed`, forced to 1 on sand and water, 5×5 box blur; then bilinearly upsampled to
//   `texels_per_tile` (4, fewer when the map would exceed 2048 texels). Contact AO: every drawn footprint OBB (XZ)
//   is 0.55 inside / on its edge, rising smoothly to 1 at 0.25 tile outside (min-combined). MODELS lists only drawn
//   instances, so nothing hidden by the fog of war darkens the ground. Each rebuild uploads a NEW image handle:
//   materials re-bind it through `Hd2dLitPlugin` (no stale bind group on a GPU texture re-creation).
//
// System sets (Update): `Hd2dSystems::Fill` (LIGHT writes `Hd2dLight`) → `Hd2dSystems::Push` (the per-material
// plugins copy it into the assets).

use crate::mirror::Mirror;
use crate::render::models::{ContactAoStamps, Obb};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use std::marker::PhantomData;
use ts_sim::map::{GenTree, Map, Surface};

/// Binding of the ground light map texture (`texture_2d<f32>`: .r zone, .g contact AO); the sampler is at +1 (122).
pub const HD2D_MAP_BINDING: u32 = 121;
/// Binding of the ground light map sampler.
pub const HD2D_MAP_SAMPLER_BINDING: u32 = HD2D_MAP_BINDING + 1;

/// Default map size in tiles (before a match is loaded).
const MAP_DIMS: Vec2 = Vec2::new(ts_sim::MAP_W as f32, ts_sim::MAP_H as f32);

/// GPU layout of `struct Hd2dLight` in `shaders/hd2d.wesl` (same field order).
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Hd2dLightUniform {
    /// rgb linear multipliers, a unused
    pub sky_open: Vec4,
    pub ground_open: Vec4,
    pub sky_closed: Vec4,
    pub ground_closed: Vec4,
    /// camera-side front fill on 3D models (rgb), a unused
    pub front: Vec4,
    /// sprite emissive floor: tint × k (rgb), a unused
    pub sprite: Vec4,
    /// 1/map_w_tiles, 1/map_h_tiles, zone strength, night
    pub zone: Vec4,
    /// x fill scale (0 until L7, then 1), y coarse time (s, refreshed only when the lighting changes), zw unused
    pub misc: Vec4,
}

impl Hd2dLightUniform {
    /// Noon key of `light_keys`; fill scale 1 once the L7 switch is on (0 before: the terms then change nothing).
    pub fn initial() -> Hd2dLightUniform {
        let fill = if crate::render::light::HD2D_FILL_ACTIVE { 1.0 } else { 0.0 };
        Hd2dLightUniform::from_look(&crate::render::light_keys::look(0.28), MAP_DIMS, fill, 0.0)
    }

    /// Uniform of a time-of-day look; `map_tiles` = map size in tiles, `fill_scale` = `misc.x`.
    pub fn from_look(
        l: &crate::render::light_keys::Look,
        map_tiles: Vec2,
        fill_scale: f32,
        time: f32,
    ) -> Hd2dLightUniform {
        let v = |c: Vec3| c.extend(1.0);
        Hd2dLightUniform {
            sky_open: v(l.sky_open),
            ground_open: v(l.ground_open),
            sky_closed: v(l.sky_closed),
            ground_closed: v(l.ground_closed),
            front: v(l.front),
            sprite: v(l.sprite_floor),
            zone: Vec4::new(1.0 / map_tiles.x.max(1.0), 1.0 / map_tiles.y.max(1.0), 1.0, l.night),
            misc: Vec4::new(fill_scale, time, 0.0, 0.0),
        }
    }

    fn lanes(&self) -> [Vec4; 8] {
        [
            self.sky_open,
            self.ground_open,
            self.sky_closed,
            self.ground_closed,
            self.front,
            self.sprite,
            self.zone,
            self.misc,
        ]
    }

    /// Largest relative component change between two uniforms (0 = identical). The time lane (`misc.y`) is ignored:
    /// it ticks every second and would re-push (re-prepare) every material asset all game long, also through the long
    /// constant plateaus of the day keys (morning → noon, the whole night). It is refreshed whenever the lighting
    /// itself changes, so it is a coarse clock only (no shader animates with it).
    pub fn rel_change(&self, other: &Hd2dLightUniform) -> f32 {
        let mut m = 0.0f32;
        for (lane, (a, b)) in self.lanes().iter().zip(other.lanes().iter()).enumerate() {
            for i in 0..4 {
                if lane == 7 && i == 1 {
                    continue;
                }
                let (x, y) = (a[i], b[i]);
                let d = (x - y).abs();
                if d > 0.0 {
                    m = m.max(d / x.abs().max(y.abs()).max(1e-3));
                }
            }
        }
        m
    }
}

/// HD-2D light state for this frame (filled by LIGHT in `Hd2dSystems::Fill`).
#[derive(Resource, Clone, Debug)]
pub struct Hd2dLight {
    pub uniform: Hd2dLightUniform,
    /// `Rg8Unorm`: R zone (1 open, 0 enclosed), G contact AO (1 = none); linear sampling
    pub ground_map: Handle<Image>,
    pub ground_map_texels_per_tile: u32,
    /// unit vector toward the sun / moon
    pub sun_dir: Vec3,
    /// key light colour × intensity (linear)
    pub light_color: LinearRgba,
    /// distance haze colour
    pub haze: Color,
    /// 0 day .. 1 night
    pub night: f32,
    /// lighting on (quality level > 0); materials set `unlit = !lit`
    pub lit: bool,
}

impl FromWorld for Hd2dLight {
    fn from_world(world: &mut World) -> Self {
        let ground_map = world
            .get_resource_mut::<Assets<Image>>()
            .map(|mut images| images.add(white_ground_map()))
            .unwrap_or_default();
        Hd2dLight {
            uniform: Hd2dLightUniform::initial(),
            ground_map,
            ground_map_texels_per_tile: 1,
            sun_dir: Vec3::new(-0.5, 1.0, -0.6).normalize(),
            light_color: LinearRgba::WHITE,
            haze: Color::srgb_u8(0xD9, 0xD2, 0xB8),
            night: 0.0,
            lit: true,
        }
    }
}

/// 1×1 `Rg8Unorm` (255, 255): zone open, no contact AO.
pub fn white_ground_map() -> Image {
    Image::new_fill(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255, 255],
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::default(),
    )
}

/// A material asset carrying the HD-2D uniform member + ground light map binding.
pub trait Hd2dLit: Asset {
    fn hd2d_slots(&mut self) -> (&mut Hd2dLightUniform, &mut Handle<Image>);
}

/// Update ordering: LIGHT fills `Hd2dLight`, then the material plugins push it into their assets.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Hd2dSystems {
    Fill,
    Push,
}

/// Registers the `Hd2dLight` resource, the WESL library and the system sets. Added by `render::RenderPlugin`.
pub struct Hd2dPlugin;

impl Plugin for Hd2dPlugin {
    fn build(&self, app: &mut App) {
        bevy::shader::load_shader_library!(app, "shaders/hd2d.wesl");
        app.init_resource::<Hd2dLight>()
            .init_resource::<GroundLightMap>()
            .configure_sets(Update, (Hd2dSystems::Fill, Hd2dSystems::Push).chain())
            .add_systems(Update, build_ground_map.in_set(Hd2dSystems::Fill));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ground light map (R zone, G contact AO)

/// Texels per tile of the ground light map (fewer when the map would exceed `MAX_MAP_TEXELS`).
pub const GROUND_MAP_TEXELS_PER_TILE: u32 = 4;
const MAX_MAP_TEXELS: u32 = 2048;
/// Contact AO: value inside / on the edge of a footprint, and the width of the falloff outside it (tiles).
pub const CONTACT_AO_EDGE: f32 = 0.55;
pub const CONTACT_AO_REACH: f32 = 0.25;
/// Minimum time between two contact-AO uploads (s).
const AO_UPLOAD_INTERVAL: f64 = 1.0;

/// State of the ground light map builder.
#[derive(Resource, Default)]
pub struct GroundLightMap {
    /// match generation the zone was built for
    generation: Option<u32>,
    /// `ContactAoStamps::generation` the AO was built for
    stamps: Option<u32>,
    /// texels (width, height) and texels per tile
    size: UVec2,
    tpt: u32,
    /// R channel (zone), row-major, `size.x × size.y`
    zone: Vec<u8>,
    /// G channel (contact AO)
    ao: Vec<u8>,
    dirty: bool,
    uploaded_at: f64,
}

/// Texels per tile for a map (`GROUND_MAP_TEXELS_PER_TILE`, fewer for huge maps).
pub fn ground_map_tpt(w_tiles: u32, h_tiles: u32) -> u32 {
    let mut t = GROUND_MAP_TEXELS_PER_TILE;
    while t > 1 && w_tiles.max(h_tiles) * t > MAX_MAP_TEXELS {
        t -= 1;
    }
    t
}

/// Zone per cell (1 open .. 0 enclosed), PLAN §3.2.
pub fn zone_cells(map: &Map, trees: &[GenTree]) -> Vec<f32> {
    let (w, h) = (map.w.max(0) as usize, map.h.max(0) as usize);
    let n = w * h;
    let mut tree_n = vec![0u16; n];
    for t in trees {
        if let Some(c) = usize::try_from(t.cell).ok().filter(|&c| c < n) {
            tree_n[c] += 1;
        }
    }
    let cliff = |i: usize| map.cliff.get(i).copied().unwrap_or(0) == 1;
    let mut raw = vec![1.0f32; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let land = map.land.get(i).copied().unwrap_or(0) > 0;
            let surf = map.surface.get(i).copied().unwrap_or_default();
            if !land || matches!(surf, Surface::Water | Surface::Sand) {
                continue;
            }
            let (mut trees_r3, mut cliffs_r2) = (0u32, 0u32);
            for dy in -3i32..=3 {
                for dx in -3i32..=3 {
                    let d2 = dx * dx + dy * dy;
                    if d2 > 9 {
                        continue;
                    }
                    let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                    if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                        continue;
                    }
                    let j = yy as usize * w + xx as usize;
                    trees_r3 += tree_n[j] as u32;
                    if d2 <= 4 && cliff(j) {
                        cliffs_r2 += 1;
                    }
                }
            }
            let enclosed = ((trees_r3 + 2 * cliffs_r2) as f32 / 8.0).clamp(0.0, 1.0);
            raw[i] = 1.0 - enclosed;
        }
    }
    // 5×5 box blur (separable, clamped at the borders)
    let blur = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let (mut s, mut c) = (0.0, 0.0);
                for d in -2i32..=2 {
                    let (xx, yy) = if horizontal { (x as i32 + d, y as i32) } else { (x as i32, y as i32 + d) };
                    if xx >= 0 && yy >= 0 && xx < w as i32 && yy < h as i32 {
                        s += src[yy as usize * w + xx as usize];
                        c += 1.0;
                    }
                }
                out[y * w + x] = s / c;
            }
        }
        out
    };
    blur(&blur(&raw, true), false)
}

/// Bilinear upsample of per-cell values to `tpt` texels per tile (texel centres sample between cell centres).
pub fn upsample_cells(cells: &[f32], w: usize, h: usize, tpt: u32) -> Vec<u8> {
    let t = tpt.max(1) as usize;
    let (tw, th) = (w * t, h * t);
    let mut out = vec![255u8; tw * th];
    if w == 0 || h == 0 || cells.len() < w * h {
        return out;
    }
    let at = |x: i32, y: i32| cells[y.clamp(0, h as i32 - 1) as usize * w + x.clamp(0, w as i32 - 1) as usize];
    for ty in 0..th {
        let fy = (ty as f32 + 0.5) / t as f32 - 0.5;
        let (y0, ky) = (fy.floor() as i32, fy - fy.floor());
        for tx in 0..tw {
            let fx = (tx as f32 + 0.5) / t as f32 - 0.5;
            let (x0, kx) = (fx.floor() as i32, fx - fx.floor());
            let top = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * kx;
            let bot = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * kx;
            let v = top + (bot - top) * ky;
            out[ty * tw + tx] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    out
}

/// Stamps one footprint into the contact-AO channel (`tw × th` texels, `tpt` per tile; min-combined).
pub fn stamp_contact_ao(ao: &mut [u8], tw: usize, th: usize, tpt: u32, obb: &Obb) {
    let t = tpt.max(1) as f32;
    let ax = obb.rot * Vec3::X;
    let az = obb.rot * Vec3::Z;
    let (ax, az) = (Vec2::new(ax.x, ax.z), Vec2::new(az.x, az.z));
    let (ax, az) = (ax.normalize_or(Vec2::X), az.normalize_or(Vec2::Y));
    let (hx, hz) = (obb.half.x.abs(), obb.half.z.abs());
    if !(hx.is_finite() && hz.is_finite() && obb.center.is_finite()) {
        return;
    }
    let c = Vec2::new(obb.center.x, obb.center.z);
    let reach = hx.hypot(hz) + CONTACT_AO_REACH;
    let x0 = ((c.x - reach) * t).floor().max(0.0) as usize;
    let y0 = ((c.y - reach) * t).floor().max(0.0) as usize;
    let x1 = (((c.x + reach) * t).ceil().max(0.0) as usize).min(tw);
    let y1 = (((c.y + reach) * t).ceil().max(0.0) as usize).min(th);
    for ty in y0..y1 {
        for tx in x0..x1 {
            let q = Vec2::new((tx as f32 + 0.5) / t, (ty as f32 + 0.5) / t) - c;
            let dx = q.dot(ax).abs() - hx;
            let dz = q.dot(az).abs() - hz;
            let outside = Vec2::new(dx.max(0.0), dz.max(0.0)).length();
            let k = (outside / CONTACT_AO_REACH).clamp(0.0, 1.0);
            let v = CONTACT_AO_EDGE + (1.0 - CONTACT_AO_EDGE) * (k * k * (3.0 - 2.0 * k));
            let b = (v * 255.0 + 0.5) as u8;
            let i = ty * tw + tx;
            if b < ao[i] {
                ao[i] = b;
            }
        }
    }
}

/// `Rg8Unorm` image of the two channels, linear filtering, clamped.
fn ground_map_image(size: UVec2, zone: &[u8], ao: &[u8]) -> Image {
    let mut data = Vec::with_capacity(zone.len() * 2);
    for (z, a) in zone.iter().zip(ao.iter()) {
        data.push(*z);
        data.push(*a);
    }
    let mut img = Image::new(
        Extent3d {
            width: size.x.max(1),
            height: size.y.max(1),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Nearest,
        ..default()
    });
    img
}

/// Rebuilds the ground light map when the match or the drawn footprints change (see the module header).
fn build_ground_map(
    mirror: Res<Mirror>,
    stamps: Res<ContactAoStamps>,
    time: Res<Time<Real>>,
    mut st: ResMut<GroundLightMap>,
    mut images: ResMut<Assets<Image>>,
    mut light: ResMut<Hd2dLight>,
) {
    let Some(world) = mirror.world.as_ref().filter(|_| mirror.active) else {
        return;
    };
    let map = &world.map;
    let now = time.elapsed_secs_f64();
    let mut force = false;
    if st.generation != Some(mirror.generation) {
        let (w, h) = (map.w.max(1) as u32, map.h.max(1) as u32);
        let tpt = ground_map_tpt(w, h);
        let cells = zone_cells(map, &world.trees);
        st.zone = upsample_cells(&cells, w as usize, h as usize, tpt);
        st.size = UVec2::new(w * tpt, h * tpt);
        st.tpt = tpt;
        st.ao = vec![255u8; st.zone.len()];
        st.stamps = None;
        st.generation = Some(mirror.generation);
        st.dirty = true;
        force = true;
    }
    if st.stamps != Some(stamps.generation) && (force || now - st.uploaded_at >= AO_UPLOAD_INTERVAL) {
        let (tw, th, tpt) = (st.size.x as usize, st.size.y as usize, st.tpt);
        let mut ao = vec![255u8; tw * th];
        for obb in &stamps.list {
            stamp_contact_ao(&mut ao, tw, th, tpt, obb);
        }
        st.ao = ao;
        st.stamps = Some(stamps.generation);
        st.dirty = true;
    }
    if st.dirty {
        st.dirty = false;
        st.uploaded_at = now;
        light.ground_map = images.add(ground_map_image(st.size, &st.zone, &st.ao));
        light.ground_map_texels_per_tile = st.tpt;
    }
}

/// Keeps every `M` asset's HD-2D slots in sync with `Hd2dLight`. Add after `M`'s `MaterialPlugin`.
pub struct Hd2dLitPlugin<M: Hd2dLit>(PhantomData<M>);

impl<M: Hd2dLit> Default for Hd2dLitPlugin<M> {
    fn default() -> Self {
        Hd2dLitPlugin(PhantomData)
    }
}

impl<M: Hd2dLit> Plugin for Hd2dLitPlugin<M> {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, push_hd2d::<M>.in_set(Hd2dSystems::Push));
    }
}

/// Minimum relative change pushed at once; smaller changes wait `PUSH_INTERVAL` seconds.
const PUSH_REL: f32 = 0.01;
const PUSH_INTERVAL: f64 = 0.5;

struct PushState {
    last: Option<(Hd2dLightUniform, AssetId<Image>)>,
    at: f64,
}

impl Default for PushState {
    fn default() -> Self {
        PushState {
            last: None,
            at: f64::NEG_INFINITY,
        }
    }
}

/// Writes the slots of one asset if they differ (no change event otherwise).
fn write_slots<M: Hd2dLit>(assets: &mut Assets<M>, id: AssetId<M>, u: &Hd2dLightUniform, map: &Handle<Image>) {
    let differs = match assets.get_mut_untracked(id) {
        Some(m) => {
            let (cu, ch) = m.hd2d_slots();
            *cu != *u || ch.id() != map.id()
        }
        None => false,
    };
    if differs && let Some(mut m) = assets.get_mut(id) {
        let (cu, ch) = m.hd2d_slots();
        *cu = *u;
        *ch = map.clone();
    }
}

fn push_hd2d<M: Hd2dLit>(
    light: Res<Hd2dLight>,
    time: Res<Time<Real>>,
    mut assets: ResMut<Assets<M>>,
    mut events: MessageReader<AssetEvent<M>>,
    mut st: Local<PushState>,
) {
    let (u, map) = (light.uniform, &light.ground_map);
    // new assets get the current values right away
    for ev in events.read() {
        if let AssetEvent::Added { id } = ev {
            write_slots(&mut *assets, *id, &u, map);
        }
    }
    let now = time.elapsed_secs_f64();
    let push = match &st.last {
        None => true,
        Some((lu, lm)) => {
            *lm != map.id() || {
                let d = lu.rel_change(&u);
                d >= PUSH_REL || (d > 0.0 && now - st.at >= PUSH_INTERVAL)
            }
        }
    };
    if !push {
        return;
    }
    let ids: Vec<AssetId<M>> = assets.ids().collect();
    for id in ids {
        write_slots(&mut *assets, id, &u, map);
    }
    st.last = Some((u, map.id()));
    st.at = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WESL library is plain WGSL: parse + validate it with naga.
    #[test]
    fn wesl_library_validates() {
        let src = include_str!("shaders/hd2d.wesl");
        let module = naga::front::wgsl::parse_str(src).expect("hd2d.wesl parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("hd2d.wesl validates");
        for f in ["hd2d_fill", "hd2d_front", "hd2d_sprite_floor", "hd2d_zone_uv"] {
            assert!(module.functions.iter().any(|(_, g)| g.name.as_deref() == Some(f)), "{f}");
        }
    }

    /// Rust and WGSL layouts agree: 8 × vec4 = 128 bytes, 16-byte aligned (WebGL2 uniform blocks).
    #[test]
    fn uniform_layout() {
        assert_eq!(Hd2dLightUniform::min_size().get(), 128);
        let a = Hd2dLightUniform::initial();
        let want = if crate::render::light::HD2D_FILL_ACTIVE { 1.0 } else { 0.0 };
        assert_eq!(a.misc.x, want, "fill scale follows the L7 switch");
        assert_eq!(a.rel_change(&a), 0.0);
        let mut b = a;
        b.sky_open.x *= 1.02;
        assert!(a.rel_change(&b) > PUSH_REL);
        // the coarse clock alone never re-pushes the materials
        let mut c = a;
        c.misc.y += 7.0;
        assert_eq!(a.rel_change(&c), 0.0);
    }

    fn grass_map(w: i32, h: i32) -> Map {
        let mut m = Map::with_size(w, h);
        for i in 0..(w * h) as usize {
            m.land[i] = 1;
            m.surface[i] = Surface::GrassLow;
        }
        m
    }

    /// Zone: open meadow 1, a dense wood or a cliff gorge goes towards 0, sand / water stay open.
    #[test]
    fn zone_map() {
        let mut m = grass_map(40, 20);
        // a 7×7 wood centred on (10, 10)
        let mut trees = Vec::new();
        for y in 7..14 {
            for x in 7..14 {
                trees.push(GenTree { cell: m.idx(x, y), variant: 0 });
            }
        }
        // cliff walls around (30, 10), sand at (30, 3)
        for y in 8..13 {
            let (a, b) = (m.idx(28, y) as usize, m.idx(32, y) as usize);
            m.cliff[a] = 1;
            m.cliff[b] = 1;
        }
        let sand = m.idx(30, 3) as usize;
        m.surface[sand] = Surface::Sand;
        let z = zone_cells(&m, &trees);
        let at = |x: i32, y: i32| z[(y * 40 + x) as usize];
        assert!(at(10, 10) < 0.05, "wood centre {}", at(10, 10));
        assert!(at(30, 10) < 0.6, "gorge {}", at(30, 10));
        assert!(at(20, 2) > 0.99, "meadow {}", at(20, 2));
        assert!(at(30, 3) > 0.99, "sand {}", at(30, 3));
        // upsample keeps the range and the size
        let up = upsample_cells(&z, 40, 20, 4);
        assert_eq!(up.len(), 160 * 80);
        assert!(up[(10 * 4 + 2) * 160 + 10 * 4 + 2] < 20);
        assert_eq!(ground_map_tpt(288, 192), 4);
        assert_eq!(ground_map_tpt(1000, 192), 2);
    }

    /// Contact AO: 0.55 inside / on the footprint, 1 beyond 0.25 tile, nothing for an empty stamp list (MODELS
    /// lists drawn instances only, so an undrawn building never darkens the ground).
    #[test]
    fn contact_ao_stamps() {
        let (tw, th, tpt) = (40usize, 40usize, 4u32);
        let mut ao = vec![255u8; tw * th];
        let obb = Obb {
            center: Vec3::new(5.0, 0.5, 5.0),
            half: Vec3::new(1.0, 0.5, 0.5),
            rot: Quat::IDENTITY,
        };
        stamp_contact_ao(&mut ao, tw, th, tpt, &obb);
        let at = |x: f32, z: f32| ao[(z * 4.0) as usize * tw + (x * 4.0) as usize];
        let edge = (CONTACT_AO_EDGE * 255.0 + 0.5) as u8;
        assert_eq!(at(5.0, 5.0), edge);
        assert_eq!(at(5.9, 5.4), edge);
        assert_eq!(at(6.5, 5.0), 255, "beyond the reach");
        let mid = at(6.1, 5.0);
        assert!(mid > edge && mid < 255, "falloff {mid}");
        // yawed 90°: the long side runs along Z
        let mut ao2 = vec![255u8; tw * th];
        let obb2 = Obb { rot: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), ..obb };
        stamp_contact_ao(&mut ao2, tw, th, tpt, &obb2);
        assert_eq!(ao2[(5.9 * 4.0) as usize * tw + 20], edge);
        assert_eq!(ao2[20 * tw + (5.9 * 4.0) as usize], 255);
        // off-map / NaN stamps are ignored without panicking
        let bad = Obb { center: Vec3::new(f32::NAN, 0.0, 0.0), ..obb };
        stamp_contact_ao(&mut ao2, tw, th, tpt, &bad);
        let far = Obb { center: Vec3::new(-50.0, 0.0, 900.0), ..obb };
        stamp_contact_ao(&mut ao2, tw, th, tpt, &far);
    }
}
