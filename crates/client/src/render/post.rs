// OWNER: HD-2D module LIGHT — camera post chain per tier / quality level and the overlay camera (docs/hd2d/PLAN.md
// §3.7, D-D/D-E/D-F/D-G, §5 quality levels).
//
// Game camera (`RtsCamera`), every tier: `Hdr`, `Msaa::Off` (depth readable on WebGL2, SSAO; pixel art gains nothing
// from MSAA), `Tonemapping::AcesFitted` + `ColorGrading` (post saturation per key, midtone contrast 1.05), `Fxaa`,
// `ShadowFilteringMethod` (Full `Gaussian`, Compat `Hardware2x2`), depth texture bindable when our DoF reads it
// (`RenderCaps::depth_in_post`; not on WebGL2, spike S1). Browser switches (no argv on wasm): `?nodof`, `?nopost`.
//   * quality ≥ 1 and not `--post off`: `Bloom` (energy-conserving, no threshold, intensity per key, mips 512 / 256
//     at quality 1), our DoF (`post_dof`, not with `--dof off`) and grade (`post_grade`);
//   * quality 0: tonemapping + grade only (unless `--post off`);
//   * native Full (`RenderCaps::prepass_effects`), quality 2: `DepthPrepass` + `NormalPrepass`, SSAO (Medium),
//     `ContactShadows` (the sun gets `contact_shadows_enabled` in `light.rs`);
//   * volumetric sun shafts (`VolumetricFog` + one `FogVolume` box over the view + `VolumetricLight` on the sun):
//     implemented for Full but OFF by default (`VOLUMETRIC_SHAFTS`, native dev override `TS_VOLUMETRIC=1`): at our
//     45° pitch the box only darkens / hazes the ground, no beams read (measured on V02 at densities 0.04–0.4, PLAN
//     §3.7 "dropped if it reads as noise"); the grade pass draws the screen-space shafts on every tier instead.
// The camera never carries Bevy's `DepthOfField`, `Vignette`, `ChromaticAberration`, TAA or a `FullscreenMaterial`:
// our passes are ordered DoF → bloom → grade → tonemapping (D-F).
//
// Overlay camera (`OverlayCamera`, spike S3): child of the `RtsCamera` with `Transform::IDENTITY` and the same
// projection, `Camera { order: 1, clear_color: None }`, `Camera3d` (clears depth after the main camera's whole post
// chain), `Hdr`, `Msaa::Off`, `Tonemapping::None`, `RenderLayers::layer(OVERLAY_LAYER)`, `ClusterConfig::Single`
// (one cluster: almost no clustering work; `ClusterConfig::None` crashes Bevy 0.20.1's GPU clustering, which creates
// a 0×0 "clustering dummy texture", `bevy_pbr/src/cluster/gpu.rs:1433`), `DebandDither::Disabled`, no post. It draws `Flavor::OverlayTop` sprites (bars, brackets, labels) on top of the
// finished frame in their exact colours; being the highest-order camera it is also bevy_ui's default camera. It never
// carries `RtsCamera` (every `RtsCamera` query uses `single()`). The sun keeps layers 0|1, so this view gets no
// shadow cascades.

use crate::dev::DevArgs;
use crate::render::camera::{CameraRig, RtsCamera};
use crate::render::consts::{GROUND_Y, PX};
use crate::render::hd2d::Hd2dSystems;
use crate::render::light::{LightState, Sun};
use crate::render::light_keys::Look;
use crate::render::sprites::OVERLAY_LAYER;
use crate::render::tier::RenderCaps;
use bevy::anti_alias::fxaa::Fxaa;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, Hdr};
use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::cluster::ClusterConfig;
use bevy::light::{FogVolume, ShadowFilteringMethod, VolumetricFog, VolumetricLight};
use bevy::pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode};
use bevy::prelude::*;
use bevy::render::render_resource::TextureUsages;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Marker of the overlay camera (floating overlays: bars, brackets, labels, ribbons; `Flavor::OverlayTop`).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct OverlayCamera;

/// Volumetric sun shafts on the Full tier (see the header: off, the screen-space shafts read better at 45°).
pub const VOLUMETRIC_SHAFTS: bool = false;

fn volumetric_shafts() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        VOLUMETRIC_SHAFTS || *ON.get_or_init(|| std::env::var("TS_VOLUMETRIC").is_ok_and(|v| v == "1"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        VOLUMETRIC_SHAFTS
    }
}

/// Browser A/B switches (the wasm build has no argv): `?nodof` = `--dof off`, `?nopost` = `--post off`.
/// Always false on native (use the CLI flags there).
pub fn web_flag(name: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        static SEARCH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        SEARCH
            .get_or_init(|| web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default())
            .split(['?', '&'])
            .any(|p| p == name)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = name;
        false
    }
}

/// Marker of the volumetric fog box that follows the view (Full tier, quality 2).
#[derive(Component)]
struct ShaftVolume;

/// Which post features the game camera has this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PostFlags {
    pub bloom: bool,
    pub dof: bool,
    pub grade: bool,
    pub prepass: bool,
    pub volumetric: bool,
    /// quality level the flags were computed for
    pub level: u8,
}

impl PostFlags {
    pub fn compute(caps: &RenderCaps, dev: &DevArgs, level: u8) -> PostFlags {
        let post = !dev.no_post && !web_flag("nopost");
        PostFlags {
            bloom: post && level >= 1,
            dof: post && !dev.no_dof && !web_flag("nodof") && level >= 1,
            grade: post,
            prepass: caps.prepass_effects && level >= 2,
            volumetric: caps.volumetric && volumetric_shafts() && level >= 2 && post,
            level,
        }
    }
}

/// Post features currently applied to the game camera (read by `post_dof` / `post_grade`).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct PostState {
    pub flags: PostFlags,
    applied: Option<PostFlags>,
}

pub struct PostPlugin;

impl Plugin for PostPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((crate::render::post_dof::DofPlugin, crate::render::post_grade::GradePlugin));
        app.init_resource::<PostState>().add_systems(
            Update,
            (setup_game_camera, update_grading, update_volumetric, spawn_overlay_camera)
                .chain()
                .after(Hd2dSystems::Fill),
        );
    }
}

/// Bloom of a key (PLAN §3.7): energy-conserving, no threshold, wide.
fn bloom_for(look: &Look, level: u8) -> Bloom {
    Bloom {
        intensity: look.bloom,
        low_frequency_boost: 0.8,
        low_frequency_boost_curvature: 0.95,
        high_pass_frequency: 1.0,
        composite_mode: BloomCompositeMode::EnergyConserving,
        max_mip_dimension: if level >= 2 { 512 } else { 256 },
        ..Bloom::NATURAL
    }
}

fn grading_for(look: &Look) -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal {
            post_saturation: look.saturation,
            exposure: 0.0,
            temperature: 0.0,
            tint: 0.0,
            ..default()
        },
        midtones: ColorGradingSection {
            contrast: 1.05,
            ..default()
        },
        ..default()
    }
}

/// Adds / removes the camera components when the tier flags or the quality level change.
#[allow(clippy::too_many_arguments)]
fn setup_game_camera(
    mut commands: Commands,
    caps: Res<RenderCaps>,
    dev: Res<DevArgs>,
    ls: Res<LightState>,
    mut st: ResMut<PostState>,
    mut cams: Query<(Entity, &mut Camera3d), With<RtsCamera>>,
) {
    let Ok((e, mut cam3d)) = cams.single_mut() else {
        return;
    };
    let flags = PostFlags::compute(&caps, &dev, ls.level);
    st.flags = flags;
    if st.applied == Some(flags) {
        return;
    }
    let first = st.applied.is_none();
    st.applied = Some(flags);
    let mut ec = commands.entity(e);
    if first {
        // our DoF samples the main depth buffer (not on WebGL2: spike S1, `tier::COMPAT_DEPTH_IN_POST`)
        if caps.depth_in_post {
            let usages = TextureUsages::from(cam3d.depth_texture_usages) | TextureUsages::TEXTURE_BINDING;
            cam3d.depth_texture_usages = usages.into();
        }
        ec.insert((
            Hdr,
            Msaa::Off,
            Tonemapping::AcesFitted,
            grading_for(&ls.look),
            Fxaa::default(),
            if caps.is_full() {
                ShadowFilteringMethod::Gaussian
            } else {
                ShadowFilteringMethod::Hardware2x2
            },
        ));
        info!(
            "post: tier {:?}, bloom {}, DoF {}, grade {}, SSAO/contact shadows {}, volumetric {}",
            caps.tier, flags.bloom, flags.dof, flags.grade, flags.prepass, flags.volumetric
        );
    }
    if flags.bloom {
        ec.insert(bloom_for(&ls.look, flags.level));
    } else {
        ec.remove::<Bloom>();
    }
    if flags.prepass {
        ec.insert((
            DepthPrepass,
            NormalPrepass,
            ScreenSpaceAmbientOcclusion {
                quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium,
                ..default()
            },
            ContactShadows::default(),
        ));
    } else {
        ec.remove::<(ScreenSpaceAmbientOcclusion, ContactShadows, NormalPrepass, DepthPrepass)>();
    }
    if flags.volumetric {
        ec.insert(VolumetricFog {
            step_count: 16,
            ambient_intensity: 0.0,
            ..default()
        });
    } else {
        ec.remove::<VolumetricFog>();
    }
}

/// Per-frame values of the key: grading, bloom intensity.
fn update_grading(
    ls: Res<LightState>,
    st: Res<PostState>,
    mut cams: Query<(&mut ColorGrading, Option<&mut Bloom>), With<RtsCamera>>,
) {
    let Ok((mut cg, bloom)) = cams.single_mut() else {
        return;
    };
    let want = grading_for(&ls.look);
    if (cg.global.post_saturation - want.global.post_saturation).abs() > 1e-3
        || cg.midtones.contrast != want.midtones.contrast
    {
        *cg = want;
    }
    if let Some(mut b) = bloom {
        let w = bloom_for(&ls.look, st.flags.level);
        if (b.intensity - w.intensity).abs() > 1e-3 || b.max_mip_dimension != w.max_mip_dimension {
            b.intensity = w.intensity;
            b.max_mip_dimension = w.max_mip_dimension;
        }
    }
}

/// Volumetric sun shafts (Full, quality 2): one fog box over the visible ground, `VolumetricLight` on the sun.
fn update_volumetric(
    mut commands: Commands,
    st: Res<PostState>,
    ls: Res<LightState>,
    rig: Res<CameraRig>,
    suns: Query<(Entity, Has<VolumetricLight>), With<Sun>>,
    mut boxes: Query<(Entity, &mut FogVolume, &mut Transform), With<ShaftVolume>>,
) {
    let on = st.flags.volumetric;
    for (e, has) in &suns {
        if on && !has {
            commands.entity(e).insert(VolumetricLight);
        } else if !on && has {
            commands.entity(e).remove::<VolumetricLight>();
        }
    }
    if !on {
        for (e, _, _) in &boxes {
            commands.entity(e).despawn();
        }
        return;
    }
    // visible ground extent (world units) from the screen-corner ground points
    let c = rig.view_corners;
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in c {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let size = ((hi - lo) * PX).max(Vec2::splat(8.0)).min(Vec2::splat(400.0));
    let centre = (lo + hi) * 0.5 * PX;
    let golden = 1.0 + 0.5 * (1.0 - ((ls.phase - 0.6) / 0.06).abs()).clamp(0.0, 1.0);
    let k = (1.0 - ls.night).clamp(0.0, 1.0) * golden;
    let fog = FogVolume {
        density_factor: 0.04,
        scattering: 0.35,
        scattering_asymmetry: 0.6,
        absorption: 0.3,
        light_intensity: k,
        fog_color: Color::WHITE,
        light_tint: Color::WHITE,
        ..default()
    };
    let tf = Transform::from_translation(Vec3::new(centre.x, GROUND_Y + 3.0, centre.y))
        .with_scale(Vec3::new(size.x * 1.6, 8.0, size.y * 1.6));
    match boxes.single_mut() {
        Ok((_, mut f, mut t)) => {
            if (f.light_intensity - fog.light_intensity).abs() > 1e-3 {
                *f = fog;
            }
            if t.translation.distance_squared(tf.translation) > 0.01 || t.scale.distance_squared(tf.scale) > 0.25 {
                *t = tf;
            }
        }
        Err(_) => {
            commands.spawn((ShaftVolume, fog, tf));
        }
    }
}

/// Spawns the overlay camera once the game camera exists (spike S3).
fn spawn_overlay_camera(
    mut commands: Commands,
    main: Query<(Entity, &Projection), With<RtsCamera>>,
    overlay: Query<(), With<OverlayCamera>>,
) {
    if !overlay.is_empty() {
        return;
    }
    let Ok((e, proj)) = main.single() else {
        return;
    };
    let child = commands
        .spawn((
            OverlayCamera,
            Camera3d::default(),
            Camera {
                order: 1,
                clear_color: ClearColorConfig::None,
                ..default()
            },
            proj.clone(),
            Hdr,
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            RenderLayers::layer(OVERLAY_LAYER),
            ClusterConfig::Single,
            Transform::IDENTITY,
        ))
        .id();
    commands.entity(e).add_child(child);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_per_tier_and_level() {
        let dev = DevArgs::default();
        let full = PostFlags::compute(&RenderCaps::full_native(), &dev, 2);
        assert!(full.bloom && full.dof && full.grade && full.prepass);
        assert_eq!(full.volumetric, VOLUMETRIC_SHAFTS);
        let web = PostFlags::compute(&RenderCaps::full_webgpu(), &dev, 2);
        assert!(web.dof && !web.prepass);
        let gl = PostFlags::compute(&RenderCaps::compat(), &dev, 2);
        assert!(gl.bloom && gl.dof && gl.grade && !gl.prepass && !gl.volumetric);
        let q1 = PostFlags::compute(&RenderCaps::full_native(), &dev, 1);
        assert!(q1.bloom && q1.dof && !q1.prepass && !q1.volumetric);
        let q0 = PostFlags::compute(&RenderCaps::full_native(), &dev, 0);
        assert!(!q0.bloom && !q0.dof && q0.grade);
        let off = PostFlags::compute(&RenderCaps::full_native(), &DevArgs { no_post: true, ..default() }, 2);
        assert!(!off.bloom && !off.dof && !off.grade && !off.volumetric);
        let nodof = PostFlags::compute(&RenderCaps::compat(), &DevArgs { no_dof: true, ..default() }, 2);
        assert!(nodof.bloom && !nodof.dof && nodof.grade);
    }
}
