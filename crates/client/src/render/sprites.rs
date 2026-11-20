// OWNER: C2 (sprites) — docs/ARCHITECTURE.md (2D sprites standing in the 3D world, alpha-masked camera-facing quads that
// cast shadows, batched per texture), spec 01 (sheets, anchors, folder rules), 03a §anims, 07 §3/§8 (draw rules,
// shadows, overlays), 09 (inventory, anchors, baked shadows), `defs.rs` render anchors/crops.
//
// DESIGN
// * Every world sprite (units, buildings, trees, deposits, decor, FX, overlays) is a quad in ONE dynamic mesh per
//   (layer, atlas page, flavour) — see `assets::SpriteAtlas` (frames cropped + packed into a few pages). A frame is a
//   handful of draw calls for the whole world. Meshes are re-uploaded only when their content changed (hash).
//   * `Layer::Static` = scenery (trees, stumps, gold/stone, big deposits, decor, capture points): rebuilt only when
//     the visible chunk set, an animation tick (8/10 Hz), the fog or a node amount changes.
//   * `Layer::Dynamic` = everything that moves (units, buildings, sheep, projectiles, pickups, FX, overlays): rebuilt
//     every frame for what is in view.
//   * `Flavor`: `Lit` alpha mask, lit, casts shadows · `LitFlat` same without shadow casting (flat props, decals) ·
//     `Translucent` lit alpha blend (construction ghosts, depleted nodes, placement ghost) · `Overlay` unlit blend
//     (rings, bars, brackets, pennants) · `Glow` additive (night halos) · `Shadow` shadow casters only (below).
// * Shadows: a leaning billboard would cast a thin sliver (the sun is behind it, on the north side). Every `Lit` quad
//   therefore also emits a VERTICAL, unstretched proxy quad (same frame, same size in sprite px) into the `Shadow`
//   batches, which live on the shadow-only render layer: the sun sees them, the camera does not. A vertical plane
//   facing south under the light ray `(lx, -1, ly)` projects exactly like the 2D `Light.shadows` shear (silhouette
//   squashed by `ly`, sheared by `lx`, spec 07 §3). The visible billboards cast nothing themselves.
// * Billboards (Octopath style): quads facing the camera yaw, leaning back by `LEAN` × the camera pitch and stretched
//   vertically by `1 / cos(pitch − lean)` so the projected pixel art keeps its native proportions (not foreshortened)
//   while staying upright enough not to sink into cliffs behind them. Content BELOW the anchor (ripples, feet) is
//   folded onto the ground towards the camera. Normals point up: sprites are lit like the ground they stand on and
//   receive the shadows of other sprites.
// * Pixel (ax, ay) of a frame lands on the foot point; 1 sprite px = 1/64 world unit (`consts::PX`).
// * Picking: every pickable sprite in view is projected to a screen rect (`SpriteHits`, rebuilt each frame) using the
//   JS hit boxes of `control.js pick()` (units first, then buildings / points, sheep, nodes, trees).
//
// HD-2D (docs/hd2d/PLAN.md §3.4, §6.3)
// * `Lit` / `LitFlat` / `Translucent` (+ `Shadow`) batches use `SpriteMaterial` (HD-2D fill + sprite floor,
//   `sprite_material.rs`); `Overlay`, `Glow`, `Emissive` and `OverlayTop` stay unlit `StandardMaterial`s. `OverlayTop`
//   batches move to `OVERLAY_LAYER` as soon as an `OverlayCamera` exists (before that they render like `Overlay`).
// * Shadow proxies face the sun azimuth (`Basis::shadow_right`, from the `Sun` transform) and reach 1 sprite px
//   below the foot, so a shadow is always the full silhouette and touches the feet.
// * `SpriteOpts::mode`: `Upright` billboards (default), `Decal` (flat on the ground, art proportions kept on screen at
//   the camera pitch, no shadow) and `Crossed` (two vertical-ish quads at yaw ±30°, the second mirrored; they cast
//   their own silhouette shadows through copies in the `Shadow` batch).

use crate::AppState;
use crate::assets::{AtlasFrame, SheetId, SpriteAtlas};
use crate::mirror::Mirror;
use crate::render::camera::{CameraRig, RtsCamera};
use crate::render::consts::PX;
use crate::render::hd2d::Hd2dLight;
use crate::render::light::Sun;
use crate::render::post::OverlayCamera;
use crate::render::sprite_material::{SpriteExt, SpriteMaterial, SpriteMaterialPlugin};
use bevy::pbr::ExtendedMaterial;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::hash::{Hash, Hasher};
use ts_sim::TILE;
use ts_sim::defs::BuildingKind;
use ts_sim::map::Map;
use ts_sim::slab::{BuildingId, UnitId};

// ---------------------------------------------------------------------------------------------------------------
// Cross-module contract (C2): picking hits + placement ghost.
// ---------------------------------------------------------------------------------------------------------------

/// What a sprite on screen stands for (picking).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitTarget {
    Unit(UnitId),
    Building(BuildingId),
    /// tree / gold / stone (small or big)
    Node(ts_sim::slab::NodeId),
    Point(ts_sim::slab::PointId),
    Sheep(ts_sim::slab::SheepId),
    Pickup(ts_sim::slab::PickupId),
}

impl HitTarget {
    /// The sim `EntityRef` (pickups have none).
    pub fn entity_ref(self) -> Option<ts_sim::cmd::EntityRef> {
        use ts_sim::cmd::EntityRef as E;
        Some(match self {
            HitTarget::Unit(i) => E::Unit(i),
            HitTarget::Building(i) => E::Building(i),
            HitTarget::Node(i) => E::Node(i),
            HitTarget::Point(i) => E::Point(i),
            HitTarget::Sheep(i) => E::Sheep(i),
            HitTarget::Pickup(_) => return None,
        })
    }
}

/// Pick priority classes of `control.js pick()` (lower wins).
pub mod prio {
    pub const UNIT: u8 = 0;
    pub const BUILDING: u8 = 1;
    pub const POINT: u8 = 2;
    pub const SHEEP: u8 = 3;
    pub const DEPOSIT: u8 = 4;
    pub const TREE: u8 = 5;
    pub const PICKUP: u8 = 6;
}

/// One pickable sprite drawn this frame.
#[derive(Clone, Copy, Debug)]
pub struct SpriteHit {
    pub target: HitTarget,
    /// hit box in window logical pixels (origin top-left, like `Window::cursor_position`)
    pub screen_rect: Rect,
    /// distance from the camera (smaller = in front)
    pub depth: f32,
    /// pick class (`prio::*`): `SpriteHits::at` prefers the lowest class, then the front-most sprite
    pub priority: u8,
    /// screen point of the entity used by box selection (`(x, y - 26)` for units, spec 05 `boxSelect`)
    pub anchor: Vec2,
    /// sim position (px) of the entity foot
    pub foot: Vec2,
}

/// Sprites drawn this frame, rebuilt every frame.
#[derive(Resource, Default, Debug)]
pub struct SpriteHits {
    pub hits: Vec<SpriteHit>,
}

impl SpriteHits {
    /// Best hit under `p` (logical window px): lowest `priority` class, then front-most.
    pub fn at(&self, p: Vec2) -> Option<&SpriteHit> {
        self.hits
            .iter()
            .filter(|h| h.screen_rect.contains(p))
            .min_by(|a, b| {
                a.priority
                    .cmp(&b.priority)
                    .then(a.depth.total_cmp(&b.depth))
            })
    }

    /// Every hit whose `anchor` lies inside `r` (box selection helper).
    pub fn inside(&self, r: Rect) -> impl Iterator<Item = &SpriteHit> {
        self.hits.iter().filter(move |h| r.contains(h.anchor))
    }

    /// Screen rect of a target drawn this frame.
    pub fn rect_of(&self, t: HitTarget) -> Option<Rect> {
        self.hits
            .iter()
            .find(|h| h.target == t)
            .map(|h| h.screen_rect)
    }
}

/// Placement / move preview set by control (C4) and drawn by the sprite renderer.
#[derive(Resource, Debug, Clone, Default)]
pub struct Ghost {
    /// `None` = no ghost
    pub kind: Option<BuildingKind>,
    /// top-left footprint cell
    pub cell: IVec2,
    /// placement allowed (green) or refused (red)
    pub valid: bool,
    /// sprite variant (houses 0..2)
    pub variant: u8,
    /// building being moved (its sprite is hidden while the ghost shows), if any
    pub moving: Option<BuildingId>,
    /// extra footprints (shift + drag palisade rows), each `(cell, valid)`
    pub chain: Vec<(IVec2, bool)>,
}

#[derive(Component)]
pub struct UnitVisual(pub UnitId);

#[derive(Component)]
pub struct BuildingVisual(pub BuildingId);

// ---------------------------------------------------------------------------------------------------------------
// Batching
// ---------------------------------------------------------------------------------------------------------------

/// Leaning of billboards, as a fraction of the camera pitch from vertical (1 = fully camera-facing).
pub const LEAN: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Layer {
    Static = 0,
    Dynamic = 1,
}
pub const LAYERS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Flavor {
    /// alpha mask, lit, casts shadows
    Lit = 0,
    /// alpha mask, lit, no shadow casting
    LitFlat = 1,
    /// alpha blend, lit
    Translucent = 2,
    /// alpha blend, unlit, not fogged (overlays)
    Overlay = 3,
    /// additive, unlit (halos)
    Glow = 4,
    /// vertical shadow-caster proxies of `Lit` quads (shadow-only render layer, filled by `Painter`)
    Shadow = 5,
    /// alpha mask, unlit, HDR vertex colour (flames, sparkles: bloom), writes depth, no shadow casting, fogged
    /// (HD-2D §6.3 S1)
    Emissive = 6,
    /// floating overlays (bars, brackets, labels, ribbons): unlit blend, not fogged. HD-2D: rendered by the overlay
    /// camera on `OVERLAY_LAYER` (no DoF/grade/tonemap); until that camera exists, identical to `Overlay`.
    OverlayTop = 7,
}
pub const FLAVORS: usize = 8;

/// Render layer of the overlay camera (`render::post::OverlayCamera`, HD-2D D-G). Layer 1 is the shadow-only layer
/// (`fx::SHADOW_ONLY_LAYER`); the sun must never be on this layer.
pub const OVERLAY_LAYER: usize = 2;

/// System sets of the sprite pipeline (Update): prepare (clock, camera basis) → draw (fill batches) → upload.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum SpriteSystems {
    Prepare,
    Draw,
    Upload,
}

#[derive(Default)]
pub struct QuadBuf {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl QuadBuf {
    fn clear(&mut self) {
        self.pos.clear();
        self.nrm.clear();
        self.uv.clear();
        self.col.clear();
        self.idx.clear();
    }

    fn hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.pos.len().hash(&mut h);
        let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |v: f32| {
            acc ^= v.to_bits() as u64;
            acc = acc.wrapping_mul(0x0100_0000_01b3);
        };
        for p in &self.pos {
            mix(p[0]);
            mix(p[1]);
            mix(p[2]);
        }
        for u in &self.uv {
            mix(u[0]);
            mix(u[1]);
        }
        for c in &self.col {
            mix(c[0]);
            mix(c[1]);
            mix(c[2]);
            mix(c[3]);
        }
        acc.hash(&mut h);
        h.finish()
    }

    /// Appends a quad (corners bl, br, tr, tl; uv rect u0,v0 = top-left texel corner).
    #[inline]
    pub fn quad(&mut self, c: [Vec3; 4], uv: [f32; 4], col: [f32; 4], flip: bool) {
        let base = self.pos.len() as u32;
        let (ul, ur) = if flip { (uv[2], uv[0]) } else { (uv[0], uv[2]) };
        self.pos.extend(c.iter().map(|v| v.to_array()));
        self.nrm.extend([[0.0, 1.0, 0.0]; 4]);
        self.uv
            .extend([[ul, uv[3]], [ur, uv[3]], [ur, uv[1]], [ul, uv[1]]]);
        self.col.extend([col; 4]);
        self.idx
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

pub struct Batch {
    pub entity: Entity,
    pub mesh: Handle<Mesh>,
    pub buf: QuadBuf,
    last_hash: u64,
    /// content may have changed since the last upload (set by `clear_layer`)
    dirty: bool,
    shown: bool,
}

/// Material of one batch: lit billboards use `SpriteMaterial`, unlit flavours a plain `StandardMaterial`.
#[derive(Clone, Debug)]
pub enum BatchMat {
    Sprite(Handle<SpriteMaterial>),
    Std(Handle<StandardMaterial>),
}

/// Whether a flavour is drawn with `SpriteMaterial` (HD-2D lit) rather than an unlit `StandardMaterial`.
#[inline]
pub fn uses_sprite_material(fl: Flavor) -> bool {
    matches!(
        fl,
        Flavor::Lit | Flavor::LitFlat | Flavor::Translucent | Flavor::Shadow
    )
}

/// All batches + their materials (created once the atlas is ready).
#[derive(Resource, Default)]
pub struct SpriteBatches {
    pub pages: usize,
    pub batches: Vec<Batch>,
    /// `page * FLAVORS + flavour`
    pub materials: Vec<BatchMat>,
    /// static layer key of the last rebuild (`None` = rebuild)
    pub static_key: Option<u64>,
    /// whether lighting is enabled (`Hd2dLight::lit`, quality level > 0); part of the static key
    pub lit: bool,
    /// `OverlayTop` batches are on `OVERLAY_LAYER` (an `OverlayCamera` exists)
    overlay_layer: bool,
}

impl SpriteBatches {
    #[inline]
    fn index(&self, layer: Layer, page: usize, flavor: Flavor) -> usize {
        ((layer as usize) * self.pages + page) * FLAVORS + flavor as usize
    }

    #[inline]
    pub fn buf(&mut self, layer: Layer, page: usize, flavor: Flavor) -> Option<&mut QuadBuf> {
        if page >= self.pages {
            return None;
        }
        let i = self.index(layer, page, flavor);
        self.batches.get_mut(i).map(|b| &mut b.buf)
    }

    pub fn clear_layer(&mut self, layer: Layer) {
        let n = self.pages * FLAVORS;
        let start = layer as usize * n;
        for b in self.batches.iter_mut().skip(start).take(n) {
            b.buf.clear();
            b.dirty = true;
        }
    }
}

/// Camera-derived billboard basis and projection for this frame.
#[derive(Resource, Clone, Debug)]
pub struct Basis {
    pub valid: bool,
    /// world offset of one sprite px to the right
    pub right: Vec3,
    /// world offset of one sprite px up the billboard (lean + anti-foreshortening stretch included)
    pub up: Vec3,
    /// world offset of one sprite px "down" folded onto the ground (towards the camera)
    pub down_ground: Vec3,
    /// unit vector from the scene towards the camera (horizontal)
    pub toward: Vec3,
    /// world offset of one sprite px along the shadow proxies: horizontal, perpendicular to the sun azimuth (the
    /// proxies face the sun, HD-2D D-J), oriented like `right` so silhouettes are not mirrored
    pub shadow_right: Vec3,
    pub eye: Vec3,
    pub clip_from_world: Mat4,
    /// logical viewport size
    pub viewport: Vec2,
    /// visible ground area (sim px), with margins for tall sprites: `[x0, y0, x1, y1]`
    pub cull: [f32; 4],
}

impl Default for Basis {
    fn default() -> Self {
        Basis {
            valid: false,
            right: Vec3::X * PX,
            up: Vec3::Y * PX,
            down_ground: Vec3::Z * PX,
            toward: Vec3::Z,
            shadow_right: Vec3::X * PX,
            eye: Vec3::new(0.0, 30.0, 30.0),
            clip_from_world: Mat4::IDENTITY,
            viewport: Vec2::new(1280.0, 720.0),
            cull: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl Basis {
    /// World point → logical screen px + view distance.
    #[inline]
    pub fn project(&self, p: Vec3) -> Option<(Vec2, f32)> {
        let c = self.clip_from_world * p.extend(1.0);
        if c.w <= 1e-4 {
            return None;
        }
        let ndc = c.truncate() / c.w;
        let s = Vec2::new(
            (ndc.x * 0.5 + 0.5) * self.viewport.x,
            (0.5 - ndc.y * 0.5) * self.viewport.y,
        );
        Some((s, c.w))
    }

    /// Whether a sim point (px) is inside the culling rect, with an extra margin (px).
    #[inline]
    pub fn in_view(&self, x: f32, y: f32, margin: f32) -> bool {
        x >= self.cull[0] - margin
            && x <= self.cull[2] + margin
            && y >= self.cull[1] - margin
            && y <= self.cull[3] + margin
    }

    /// Screen rect of a billboard box: foot world position, horizontal half-width (px) and vertical px range
    /// `[bottom, top]` above the foot.
    pub fn box_rect(&self, foot: Vec3, half_w: f32, bottom: f32, top: f32) -> Option<(Rect, f32)> {
        let a = foot + self.right * -half_w + self.up * bottom;
        let b = foot + self.right * half_w + self.up * top;
        let (pa, d) = self.project(a)?;
        let (pb, _) = self.project(b)?;
        Some((Rect::from_corners(pa, pb), d))
    }
}

/// Horizontal axis of the sun-facing shadow proxies: perpendicular to the sun azimuth, oriented like the camera's
/// `right` (unit vector; falls back to `right` when the sun is straight overhead).
pub fn shadow_axis(to_sun: Vec3, right: Vec3) -> Vec3 {
    let h = Vec3::new(to_sun.x, 0.0, to_sun.z);
    let r = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X);
    if h.length_squared() < 1e-6 {
        return r;
    }
    let a = h.normalize().cross(Vec3::Y);
    if a.dot(r) < 0.0 { -a } else { a }
}

/// How far (sprite px) shadow proxies reach below the foot so the shadow touches the feet (PLAN §3.4).
pub const FOOT_CONTACT: f32 = 1.0;
/// Largest gap (frame px) between a sheet's lowest opaque row and its anchor that grounded billboards close (the
/// stripped baked shadows under units, sheep, trees, bushes: 3–7 px). Larger gaps are deliberate and kept.
pub const MAX_FOOT_GAP: f32 = 12.0;

/// Frame px a grounded upright billboard is lowered by so its art (and therefore its shadow proxy) stands ON the
/// ground: the sheet-wide gap between the lowest opaque row and the anchor (one value per sheet, so animations keep
/// their foot motion). In 2D the stripped baked shadow filled that gap; in 3D the feet would float above their own
/// shadow (L3). Only lit, folded, unlifted, unrotated upright draws; FX, overlays and lifted sprites are untouched.
#[inline]
pub fn foot_gap(f: &AtlasFrame, ay: f32, flavor: Flavor, o: &SpriteOpts) -> f32 {
    let grounded = matches!(o.mode, SpriteMode::Upright | SpriteMode::Crossed)
        && o.fold
        && o.lift <= 0.0
        && o.rot == 0.0
        && matches!(flavor, Flavor::Lit | Flavor::LitFlat | Flavor::Translucent);
    if !grounded || f.sheet_bottom == 0 {
        return 0.0;
    }
    let gap = ay - f.sheet_bottom as f32;
    if gap > 0.0 && gap <= MAX_FOOT_GAP { gap } else { 0.0 }
}
/// Yaw of each crossed quad (radians, ±).
pub const CROSS_YAW: f32 = std::f32::consts::FRAC_PI_6;
/// Height of ground decals above the ground (world units).
pub const DECAL_LIFT: f32 = 0.002;

/// How a sprite is presented in the 3D world (HD-2D §3.4, the user's 2D list).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SpriteMode {
    /// camera-facing billboard (units, trees, bushes, FX)
    #[default]
    Upright,
    /// flat on the ground, art proportions kept on screen (puddles, pebbles, lilypads, clover, low flowers); the
    /// quad lies at `foot.y + DECAL_LIFT` and extends from the anchor away from the camera; never casts a shadow
    Decal,
    /// two crossed quads at yaw ±`CROSS_YAW` (each widened so it projects to the sprite width, the second mirrored);
    /// with `Flavor::Lit` they cast their own silhouette shadows (copies in the `Shadow` batch, no proxy)
    Crossed,
}

/// Options of one sprite draw.
#[derive(Clone, Copy, Debug)]
pub struct SpriteOpts {
    pub flip: bool,
    pub scale: f32,
    pub color: [f32; 4],
    /// lift above the foot, sprite px (2D `y - h` offsets)
    pub lift: f32,
    /// only the frame rows `[y0, y1)` (frame px)
    pub rows: Option<(f32, f32)>,
    /// only the frame columns `[x0, x1)` (frame px)
    pub cols: Option<(f32, f32)>,
    /// rotation in the billboard plane (radians, counter-clockwise on screen) around the anchor
    pub rot: f32,
    /// fold the part below the anchor onto the ground
    pub fold: bool,
    /// pull towards the camera (world units) without changing the projection (overlays)
    pub pull: f32,
    /// presentation (upright billboard / ground decal / crossed quads)
    pub mode: SpriteMode,
}

impl Default for SpriteOpts {
    fn default() -> Self {
        SpriteOpts {
            flip: false,
            scale: 1.0,
            color: [1.0; 4],
            lift: 0.0,
            rows: None,
            cols: None,
            rot: 0.0,
            fold: true,
            pull: 0.0,
            mode: SpriteMode::Upright,
        }
    }
}

/// Mutable drawing context for one system.
pub struct Painter<'a> {
    pub batches: &'a mut SpriteBatches,
    pub basis: &'a Basis,
    pub atlas: &'a SpriteAtlas,
}

impl Painter<'_> {
    #[inline]
    fn pull_corners(&self, c: &mut [Vec3; 4], k: f32) {
        if k <= 0.0 {
            return;
        }
        for v in c.iter_mut() {
            let d = self.basis.eye - *v;
            let len = d.length();
            if len > k * 1.5 {
                *v += d / len * k;
            }
        }
    }

    /// Vertical, unstretched shadow-caster copy of a quad (local px `[x0, x1, ybot, ytop]` around the anchor, y up),
    /// facing the sun azimuth (`Basis::shadow_right`). Rows more than `FOOT_CONTACT` px below the anchor of a
    /// grounded sprite are dropped (they lie on / under the ground); the bottom edge reaches `FOOT_CONTACT` px under
    /// the foot so the shadow touches the feet.
    #[allow(clippy::too_many_arguments)]
    fn shadow_proxy(
        &mut self,
        layer: Layer,
        page: usize,
        foot: Vec3,
        lift: f32,
        rect: [f32; 4],
        mut uv: [f32; 4],
        flip: bool,
    ) {
        let [x0, x1, mut ybot, ytop] = rect;
        if lift <= 0.0 && ybot < -FOOT_CONTACT {
            if ytop <= -FOOT_CONTACT {
                return;
            }
            uv[3] = uv[1] + (uv[3] - uv[1]) * ((ytop + FOOT_CONTACT) / (ytop - ybot));
            ybot = -FOOT_CONTACT;
        }
        let r = self.basis.shadow_right;
        let up = Vec3::Y * PX;
        let base = foot + up * lift;
        let c = [
            base + r * x0 + up * ybot,
            base + r * x1 + up * ybot,
            base + r * x1 + up * ytop,
            base + r * x0 + up * ytop,
        ];
        if let Some(buf) = self.batches.buf(layer, page, Flavor::Shadow) {
            buf.quad(c, uv, [1.0; 4], flip);
        }
    }

    /// Crossed quads (`SpriteMode::Crossed`): the camera `right` axis yawed by ±`CROSS_YAW` and widened by
    /// `1/cos(CROSS_YAW)` (each quad projects to the sprite width), the billboard `up`; the second quad is mirrored.
    /// With `Flavor::Lit` the same quads also go to the `Shadow` batch (they cast their own silhouettes).
    #[allow(clippy::too_many_arguments)]
    fn crossed(
        &mut self,
        layer: Layer,
        flavor: Flavor,
        page: usize,
        base: Vec3,
        rect: [f32; 4],
        uv: [f32; 4],
        col: [f32; 4],
        flip: bool,
        pull: f32,
    ) {
        let [x0, x1, ybot, ytop] = rect;
        let b = self.basis;
        let (s, c) = CROSS_YAW.sin_cos();
        let right = b.right.normalize_or(Vec3::X);
        let fwd = -b.toward;
        let casts = flavor == Flavor::Lit;
        let visible = if casts { Flavor::LitFlat } else { flavor };
        for (sign, mirror) in [(1.0f32, false), (-1.0f32, true)] {
            let r = (right * c + fwd * (s * sign)) * (PX / c);
            let (qx0, qx1) = if mirror { (-x1, -x0) } else { (x0, x1) };
            let mut q = [
                base + r * qx0 + b.up * ybot,
                base + r * qx1 + b.up * ybot,
                base + r * qx1 + b.up * ytop,
                base + r * qx0 + b.up * ytop,
            ];
            self.pull_corners(&mut q, pull);
            let fl = flip ^ mirror;
            if let Some(buf) = self.batches.buf(layer, page, visible) {
                buf.quad(q, uv, col, fl);
            }
            if casts && let Some(buf) = self.batches.buf(layer, page, Flavor::Shadow) {
                buf.quad(q, uv, [1.0; 4], fl);
            }
        }
    }

    /// Draws frame `frame` of `sheet` with its anchor on `foot` (world). Returns the drawn frame-space rect.
    pub fn sprite(
        &mut self,
        layer: Layer,
        flavor: Flavor,
        sheet: SheetId,
        frame: i64,
        foot: Vec3,
        o: SpriteOpts,
    ) -> Option<[f32; 4]> {
        let s = *self.atlas.sheet(sheet);
        let f = *self.atlas.frame(sheet, frame);
        self.frame(layer, flavor, &f, s.ax, s.ay, foot, o)
    }

    /// Draws an atlas frame with anchor `(ax, ay)` on `foot`.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        layer: Layer,
        flavor: Flavor,
        f: &AtlasFrame,
        ax: f32,
        ay: f32,
        foot: Vec3,
        o: SpriteOpts,
    ) -> Option<[f32; 4]> {
        let (rx0, rx1) = o.cols.unwrap_or((0.0, f32::MAX));
        let (ry0, ry1) = o.rows.unwrap_or((0.0, f32::MAX));
        let (r, uv) = f.sub(rx0, ry0, rx1, ry1)?;
        let ay = ay - foot_gap(f, ay, flavor, &o);
        let page = f.page as usize;
        let b = self.basis;
        let sc = o.scale;
        // local px: x right of the anchor, y up from the anchor
        let (mut lx0, mut lx1) = ((r[0] - ax) * sc, (r[2] - ax) * sc);
        if o.flip {
            (lx0, lx1) = (-lx1, -lx0);
        }
        let ytop = (ay - r[1]) * sc;
        let ybot = (ay - r[3]) * sc;
        let lift = b.up * o.lift;
        let base = foot + lift;
        let col = o.color;
        match o.mode {
            SpriteMode::Upright => {}
            SpriteMode::Decal => {
                // flat on the ground, away from the camera: one sprite px covers one screen px like the art
                let g = foot + Vec3::Y * DECAL_LIFT;
                let n = -b.down_ground;
                let mut c = [
                    g + b.right * lx0 + n * ybot,
                    g + b.right * lx1 + n * ybot,
                    g + b.right * lx1 + n * ytop,
                    g + b.right * lx0 + n * ytop,
                ];
                self.pull_corners(&mut c, o.pull);
                let buf = self.batches.buf(layer, page, flavor)?;
                buf.quad(c, uv, col, o.flip);
                return Some(r);
            }
            SpriteMode::Crossed => {
                self.crossed(layer, flavor, page, base, [lx0, lx1, ybot, ytop], uv, col, o.flip, o.pull);
                return Some(r);
            }
        }
        if o.rot != 0.0 {
            let (sn, cs) = o.rot.sin_cos();
            let rot = |x: f32, y: f32| -> Vec3 {
                let (rx, ry) = (x * cs - y * sn, x * sn + y * cs);
                base + b.right * rx + b.up * ry
            };
            let mut c = [rot(lx0, ybot), rot(lx1, ybot), rot(lx1, ytop), rot(lx0, ytop)];
            self.pull_corners(&mut c, o.pull);
            let buf = self.batches.buf(layer, page, flavor)?;
            buf.quad(c, uv, col, o.flip);
            return Some(r);
        }
        if flavor == Flavor::Lit {
            self.shadow_proxy(layer, page, foot, o.lift, [lx0, lx1, ybot, ytop], uv, o.flip);
        }
        if o.fold && ybot < 0.0 && o.lift <= 0.0 {
            // part above the anchor stands up, the rest lies on the ground towards the camera
            if ytop > 0.0 {
                let vsplit = uv[1] + (uv[3] - uv[1]) * (ytop / (ytop - ybot));
                let mut c = [
                    base + b.right * lx0,
                    base + b.right * lx1,
                    base + b.right * lx1 + b.up * ytop,
                    base + b.right * lx0 + b.up * ytop,
                ];
                self.pull_corners(&mut c, o.pull);
                let uv_up = [uv[0], uv[1], uv[2], vsplit];
                let gd = -ybot;
                let g = base + Vec3::Y * 0.004;
                let mut cg = [
                    g + b.right * lx0 + b.down_ground * gd,
                    g + b.right * lx1 + b.down_ground * gd,
                    g + b.right * lx1,
                    g + b.right * lx0,
                ];
                self.pull_corners(&mut cg, o.pull);
                let uv_dn = [uv[0], vsplit, uv[2], uv[3]];
                let buf = self.batches.buf(layer, page, flavor)?;
                buf.quad(c, uv_up, col, o.flip);
                buf.quad(cg, uv_dn, col, o.flip);
            } else {
                let g = base + Vec3::Y * 0.004;
                let mut cg = [
                    g + b.right * lx0 + b.down_ground * (-ybot),
                    g + b.right * lx1 + b.down_ground * (-ybot),
                    g + b.right * lx1 + b.down_ground * (-ytop),
                    g + b.right * lx0 + b.down_ground * (-ytop),
                ];
                self.pull_corners(&mut cg, o.pull);
                let buf = self.batches.buf(layer, page, flavor)?;
                buf.quad(cg, uv, col, o.flip);
            }
            return Some(r);
        }
        let mut c = [
            base + b.right * lx0 + b.up * ybot,
            base + b.right * lx1 + b.up * ybot,
            base + b.right * lx1 + b.up * ytop,
            base + b.right * lx0 + b.up * ytop,
        ];
        self.pull_corners(&mut c, o.pull);
        let buf = self.batches.buf(layer, page, flavor)?;
        buf.quad(c, uv, col, o.flip);
        Some(r)
    }

    /// A flat quad lying on the ground (rings, footprints): centre `c` (world), half sizes in px along X and along
    /// the ground towards the camera (`hz` is the on-screen half height: stretched by the pitch).
    pub fn ground_quad(
        &mut self,
        layer: Layer,
        flavor: Flavor,
        f: &AtlasFrame,
        c: Vec3,
        hx: f32,
        hz: f32,
        color: [f32; 4],
    ) {
        let Some((_, uv)) = f.full() else { return };
        let b = self.basis;
        let r = b.right * hx;
        let d = b.down_ground * hz;
        let c = c + Vec3::Y * 0.02;
        let q = [c - r + d, c + r + d, c + r - d, c - r - d];
        if let Some(buf) = self.batches.buf(layer, f.page as usize, flavor) {
            buf.quad(q, uv, color, false);
        }
    }

    /// A flat world-aligned rect on the ground (footprints): world xz rect at height `y`, optionally pulled `pull` world
    /// units towards the camera (drawn over the sprites around it, like the 2D overlays).
    pub fn ground_rect(
        &mut self,
        layer: Layer,
        flavor: Flavor,
        f: &AtlasFrame,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        y: f32,
        color: [f32; 4],
        pull: f32,
    ) {
        let Some((_, uv)) = f.full() else { return };
        let mut q = [
            Vec3::new(x0, y, z1),
            Vec3::new(x1, y, z1),
            Vec3::new(x1, y, z0),
            Vec3::new(x0, y, z0),
        ];
        self.pull_corners(&mut q, pull);
        if let Some(buf) = self.batches.buf(layer, f.page as usize, flavor) {
            buf.quad(q, uv, color, false);
        }
    }

    /// Screen-aligned overlay rect in billboard px around `foot`: local px `[x0, x1] × [ybot, ytop]` (y up) of the
    /// frame region `uvsrc` (frame px rect inside `f`), pulled towards the camera. Floating overlay (bars, brackets,
    /// ribbons): `Flavor::OverlayTop`, i.e. the overlay camera once it exists (no DoF / grade / tonemap).
    #[allow(clippy::too_many_arguments)]
    pub fn overlay_rect(
        &mut self,
        f: &AtlasFrame,
        src: [f32; 4],
        foot: Vec3,
        x0: f32,
        x1: f32,
        ybot: f32,
        ytop: f32,
        color: [f32; 4],
        pull: f32,
    ) {
        if x1 - x0 <= 0.01 || ytop - ybot <= 0.01 {
            return;
        }
        let Some((_, uv)) = f.sub(src[0], src[1], src[2], src[3]) else {
            return;
        };
        let b = self.basis;
        let mut c = [
            foot + b.right * x0 + b.up * ybot,
            foot + b.right * x1 + b.up * ybot,
            foot + b.right * x1 + b.up * ytop,
            foot + b.right * x0 + b.up * ytop,
        ];
        self.pull_corners(&mut c, pull);
        if let Some(buf) = self
            .batches
            .buf(Layer::Dynamic, f.page as usize, Flavor::OverlayTop)
        {
            buf.quad(c, uv, color, false);
        }
    }
}

/// Ground height (world units) under a sim point (px).
#[inline]
pub fn ground_at(map: &Map, x: f32, y: f32) -> f32 {
    crate::render::terrain::ground_height(map, x * PX, y * PX)
}

/// World position of a sim foot point.
#[inline]
pub fn foot_world(map: &Map, x: f32, y: f32) -> Vec3 {
    Vec3::new(x * PX, ground_at(map, x, y), y * PX)
}

// ---------------------------------------------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------------------------------------------

pub struct SpritesPlugin;

impl Plugin for SpritesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpriteHits>()
            .init_resource::<Ghost>()
            .init_resource::<SpriteBatches>()
            .init_resource::<Basis>()
            .configure_sets(
                Update,
                (
                    SpriteSystems::Prepare,
                    SpriteSystems::Draw,
                    SpriteSystems::Upload,
                )
                    .chain(),
            )
            .add_plugins((
                SpriteMaterialPlugin,
                super::fx_ambient::FxAmbientPlugin,
                super::anim::AnimPlugin,
                super::sprites_world::SpritesWorldPlugin,
                super::sprites_overlay::SpritesOverlayPlugin,
            ))
            .add_systems(
                Update,
                (
                    (ensure_batches, compute_basis, sync_overlay_layer)
                        .chain()
                        .in_set(SpriteSystems::Prepare),
                    begin_frame
                        .in_set(SpriteSystems::Draw)
                        .before(DrawStage::Fill),
                    upload_batches.in_set(SpriteSystems::Upload),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .configure_sets(
                Update,
                (
                    DrawStage::Fill.in_set(SpriteSystems::Draw),
                    DrawStage::Late.in_set(SpriteSystems::Draw).after(DrawStage::Fill),
                ),
            )
            .add_systems(OnExit(AppState::InGame), hide_all);
    }
}

/// Inner ordering of the draw set: everything that fills batches runs in `Fill`, after `begin_frame`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum DrawStage {
    Fill,
    /// after every world draw (overlays, halos, point lights)
    Late,
}

/// Every flavour in batch order.
pub const ALL_FLAVORS: [Flavor; FLAVORS] = [
    Flavor::Lit,
    Flavor::LitFlat,
    Flavor::Translucent,
    Flavor::Overlay,
    Flavor::Glow,
    Flavor::Shadow,
    Flavor::Emissive,
    Flavor::OverlayTop,
];

/// Creates the batch meshes / materials once the atlas is packed.
#[allow(clippy::too_many_arguments)]
fn ensure_batches(
    mut commands: Commands,
    atlas: Res<SpriteAtlas>,
    light: Res<Hd2dLight>,
    mut batches: ResMut<SpriteBatches>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sprite_mats: ResMut<Assets<SpriteMaterial>>,
) {
    if !atlas.ready || !batches.batches.is_empty() {
        return;
    }
    let pages = atlas.pages.len();
    batches.pages = pages;
    batches.lit = light.lit;
    batches.overlay_layer = false;
    let mut mats: Vec<BatchMat> = Vec::with_capacity(pages * FLAVORS);
    for page in &atlas.pages {
        for fl in ALL_FLAVORS {
            let alpha_mode = match fl {
                Flavor::Lit | Flavor::LitFlat | Flavor::Emissive => AlphaMode::Mask(0.5),
                Flavor::Translucent | Flavor::Overlay | Flavor::OverlayTop => AlphaMode::Blend,
                Flavor::Glow => AlphaMode::Add,
                // shadow proxies share the `Lit` material (same pipeline, only the shadow pass sees them)
                Flavor::Shadow => {
                    let lit = mats[mats.len() - Flavor::Shadow as usize].clone();
                    mats.push(lit);
                    continue;
                }
            };
            // every batch mesh sits at the origin, so the transparent phase cannot sort them by distance: the bias
            // fixes the order translucent sprites → glow halos → overlays (bars, rings, footprints stay on top)
            let depth_bias = match fl {
                Flavor::Overlay | Flavor::OverlayTop => 200.0,
                Flavor::Glow => 100.0,
                _ => 0.0,
            };
            let overlay = matches!(fl, Flavor::Overlay | Flavor::OverlayTop);
            let base = StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(page.clone()),
                alpha_mode,
                unlit: !uses_sprite_material(fl) || !light.lit,
                cull_mode: None,
                double_sided: false,
                perceptual_roughness: 1.0,
                metallic: 0.0,
                reflectance: 0.0,
                fog_enabled: !overlay && fl != Flavor::Glow,
                depth_bias,
                ..default()
            };
            mats.push(if uses_sprite_material(fl) {
                BatchMat::Sprite(sprite_mats.add(ExtendedMaterial {
                    base,
                    // ground decals / flat vegetation (`LitFlat`) are lit like the ground: no emissive floor
                    extension: SpriteExt::with_floor(&light, if fl == Flavor::LitFlat { 0.0 } else { 1.0 }),
                }))
            } else {
                BatchMat::Std(materials.add(base))
            });
        }
    }
    for layer in 0..LAYERS {
        for page in 0..pages {
            for fl in 0..FLAVORS {
                let mesh = meshes.add(empty_mesh());
                let mut e = commands.spawn((
                    Mesh3d(mesh.clone()),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NoFrustumCulling,
                    Name::new(format!("sprites l{layer} p{page} f{fl}")),
                ));
                match &mats[page * FLAVORS + fl] {
                    BatchMat::Sprite(h) => e.insert(MeshMaterial3d(h.clone())),
                    BatchMat::Std(h) => e.insert(MeshMaterial3d(h.clone())),
                };
                if fl == Flavor::Shadow as usize {
                    e.insert((
                        RenderLayers::layer(crate::render::fx::SHADOW_ONLY_LAYER),
                        NotShadowReceiver,
                    ));
                } else {
                    e.insert(NotShadowCaster);
                }
                let entity = e.id();
                batches.batches.push(Batch {
                    entity,
                    mesh,
                    buf: QuadBuf::default(),
                    last_hash: 0,
                    dirty: true,
                    shown: false,
                });
            }
        }
    }
    batches.materials = mats;
    batches.static_key = None;
}

fn empty_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32, 0.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0f32, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1f32, 1.0, 1.0, 1.0]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

/// `OverlayTop` batches render on `OVERLAY_LAYER` (the overlay camera, HD-2D D-G) once an `OverlayCamera` exists;
/// until then they stay on the default layer like `Overlay`. Also mirrors `Hd2dLight::lit` (static layer key).
fn sync_overlay_layer(
    mut commands: Commands,
    light: Res<Hd2dLight>,
    cams: Query<(), With<OverlayCamera>>,
    mut batches: ResMut<SpriteBatches>,
) {
    if batches.lit != light.lit {
        batches.lit = light.lit;
    }
    let want = !cams.is_empty();
    if batches.batches.is_empty() || batches.overlay_layer == want {
        return;
    }
    batches.overlay_layer = want;
    let top = Flavor::OverlayTop as usize;
    for (i, b) in batches.batches.iter().enumerate() {
        if i % FLAVORS != top {
            continue;
        }
        let Ok(mut ec) = commands.get_entity(b.entity) else {
            continue;
        };
        if want {
            ec.insert(RenderLayers::layer(OVERLAY_LAYER));
        } else {
            ec.remove::<RenderLayers>();
        }
    }
}

/// Billboard basis, projection and culling rect from the camera.
fn compute_basis(
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
    sun: Query<&Transform, With<Sun>>,
    light: Res<Hd2dLight>,
    rig: Res<CameraRig>,
    mut basis: ResMut<Basis>,
) {
    let Ok((cam, tf)) = cams.single() else {
        basis.valid = false;
        return;
    };
    let fwd: Vec3 = *tf.forward();
    let mut fh = Vec3::new(fwd.x, 0.0, fwd.z);
    if fh.length_squared() < 1e-6 {
        fh = Vec3::NEG_Z;
    }
    let fh = fh.normalize();
    let right = Vec3::new(-fh.z, 0.0, fh.x);
    // camera pitch below the horizon
    let pitch = (-fwd.y).clamp(-1.0, 1.0).asin().max(0.05);
    let lean = LEAN * pitch;
    let up_dir = (Vec3::Y * lean.cos() + fh * lean.sin()).normalize();
    let stretch = 1.0 / (pitch - lean).cos().max(0.2);
    let ground_stretch = 1.0 / pitch.sin().max(0.2);
    basis.right = right * PX;
    basis.up = up_dir * (PX * stretch);
    basis.down_ground = -fh * (PX * ground_stretch);
    basis.toward = -fh;
    // the real light direction (the sun / moon entity) so proxies always match the shadow being cast
    let to_sun = sun
        .iter()
        .next()
        .map(|t| -*t.forward())
        .filter(|d| d.is_finite())
        .unwrap_or(light.sun_dir);
    basis.shadow_right = shadow_axis(to_sun, right) * PX;
    basis.eye = tf.translation();
    let view = tf.to_matrix().inverse();
    basis.clip_from_world = cam.clip_from_view() * view;
    basis.viewport = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
    // culling rect from the ground points under the screen corners (+ room for tall sprites to the north)
    let c = rig.view_corners;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in c {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) || x1 <= x0 {
        let f = rig.cur_focus;
        (x0, y0, x1, y1) = (f.x - 1500.0, f.y - 1000.0, f.x + 1500.0, f.y + 1000.0);
    }
    basis.cull = [x0 - 96.0, y0 - 64.0, x1 + 96.0, y1 + 6.0 * TILE];
    basis.valid = true;
}

/// Clears the dynamic layer (the static one is cleared by its owner when rebuilt) and the hits.
fn begin_frame(mut batches: ResMut<SpriteBatches>, mut hits: ResMut<SpriteHits>) {
    batches.clear_layer(Layer::Dynamic);
    hits.hits.clear();
}

/// Uploads changed batches.
fn upload_batches(
    mut batches: ResMut<SpriteBatches>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility>,
) {
    for b in batches.batches.iter_mut() {
        // untouched since the last upload (static layer between rebuilds): nothing to hash or send
        if !b.dirty {
            continue;
        }
        b.dirty = false;
        let empty = b.buf.idx.is_empty();
        if empty {
            if b.shown {
                b.shown = false;
                b.last_hash = 0;
                if let Ok(mut v) = vis.get_mut(b.entity) {
                    *v = Visibility::Hidden;
                }
            }
            continue;
        }
        let h = b.buf.hash();
        if h != b.last_hash {
            b.last_hash = h;
            if let Some(mut m) = meshes.get_mut(&b.mesh) {
                m.insert_attribute(Mesh::ATTRIBUTE_POSITION, b.buf.pos.clone());
                m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, b.buf.nrm.clone());
                m.insert_attribute(Mesh::ATTRIBUTE_UV_0, b.buf.uv.clone());
                m.insert_attribute(Mesh::ATTRIBUTE_COLOR, b.buf.col.clone());
                m.insert_indices(Indices::U32(b.buf.idx.clone()));
            }
        }
        if !b.shown {
            b.shown = true;
            if let Ok(mut v) = vis.get_mut(b.entity) {
                *v = Visibility::Inherited;
            }
        }
    }
}

/// Leaving the match: hide every batch, forget the static layer.
fn hide_all(
    mut batches: ResMut<SpriteBatches>,
    mut vis: Query<&mut Visibility>,
    mut hits: ResMut<SpriteHits>,
) {
    for b in batches.batches.iter_mut() {
        b.buf.clear();
        b.shown = false;
        b.last_hash = 0;
        if let Ok(mut v) = vis.get_mut(b.entity) {
            *v = Visibility::Hidden;
        }
    }
    batches.static_key = None;
    hits.hits.clear();
}

/// Convenience: is the mirror in a drawable state?
pub fn drawable<'a>(mirror: &'a Mirror, atlas: &SpriteAtlas, basis: &Basis) -> Option<&'a Map> {
    if !atlas.ready || !basis.valid {
        return None;
    }
    mirror.map()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_axis_faces_the_sun() {
        let right = Vec3::X;
        // sun in the north (shadows toward the camera): proxies span east-west like the billboards
        let a = shadow_axis(Vec3::new(0.0, 0.7, -0.7), right);
        assert!((a - Vec3::X).length() < 1e-5);
        // sun low in the east (dawn): the proxy plane turns to face it, still oriented like `right`
        let to_sun = Vec3::new(0.9, 0.14, -0.25).normalize();
        let a = shadow_axis(to_sun, right);
        assert!(a.dot(Vec3::new(to_sun.x, 0.0, to_sun.z)).abs() < 1e-5, "perpendicular to the azimuth");
        assert!(a.y.abs() < 1e-6 && (a.length() - 1.0).abs() < 1e-5);
        assert!(a.dot(right) > 0.0);
        // west side (golden hour) too
        let a = shadow_axis(Vec3::new(-0.8, 0.2, -0.4), right);
        assert!(a.dot(right) > 0.0);
        // straight overhead: fall back to the camera right
        assert_eq!(shadow_axis(Vec3::Y, right), Vec3::X);
    }

    #[test]
    fn grounded_billboards_close_the_stripped_shadow_gap() {
        let f = AtlasFrame {
            w: 40,
            h: 60,
            oy: 68,
            sheet_bottom: 128,
            ..default()
        };
        let o = SpriteOpts::default();
        // pawn: feet at row 128, anchor 134 -> lowered by 6 px, shadow proxy included
        assert_eq!(foot_gap(&f, 134.0, Flavor::Lit, &o), 6.0);
        assert_eq!(foot_gap(&f, 134.0, Flavor::Translucent, &o), 6.0);
        // FX / overlays / lifted or rotated sprites keep their anchor
        assert_eq!(foot_gap(&f, 134.0, Flavor::Emissive, &o), 0.0);
        assert_eq!(foot_gap(&f, 134.0, Flavor::Lit, &SpriteOpts { lift: 4.0, ..o }), 0.0);
        assert_eq!(foot_gap(&f, 134.0, Flavor::Lit, &SpriteOpts { fold: false, ..o }), 0.0);
        assert_eq!(foot_gap(&f, 134.0, Flavor::LitFlat, &SpriteOpts { mode: SpriteMode::Decal, ..o }), 0.0);
        // art reaching below the anchor, or a deliberate large gap: unchanged
        assert_eq!(foot_gap(&f, 120.0, Flavor::Lit, &o), 0.0);
        assert_eq!(foot_gap(&f, 150.0, Flavor::Lit, &o), 0.0);
    }

    #[test]
    fn crossed_quads_project_to_sprite_width() {
        // the widened, yawed axis keeps its component along `right` equal to one sprite px
        let (s, c) = CROSS_YAW.sin_cos();
        let r = (Vec3::X * c + Vec3::NEG_Z * s) * (PX / c);
        assert!((r.dot(Vec3::X) - PX).abs() < 1e-6);
    }
}
