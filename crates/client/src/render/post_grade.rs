// OWNER: HD-2D module LIGHT — HD-2D grade pass (docs/hd2d/PLAN.md §3.7 "Grade", checklist P2/P3/P4/P6 of
// research-octopath §15). Replaces the old `DioramaPost` / `light_post.wesl` (deleted).
//
// One fullscreen pass in HDR, after Bevy's bloom and before tonemapping (D-F), `shaders/grade.wesl`:
//   1. chromatic aberration: radial RGB offset `0.0015·ρ²` of the screen width (3 taps), quality 2 only;
//   2. split tone: `c *= mix(shadow_tint, highlight_tint, smoothstep(0.05, 0.6, luma(c)))`, tints of the key
//      (luminance 1) blended toward white by their key strength;
//   3. vignette: `c *= mix(1, corner_k, smoothstep(0.35, 1, ρ))` (ρ = aspect-corrected radius, 1 at the corners),
//      saturation × (1 + 0.15·vignette) so the dark corners keep the scene hue (multiplicative, P3);
//   4. screen-space sun shafts (5 drifting diagonal beams, additive in HDR) when the volumetric shafts are off
//      (Compat, Full below quality 2), driven by the sun azimuth and `(1 − night)`.
// Active whenever post is on (also at quality 0, where it is the only pass besides tonemapping); `--post off`
// removes it.

use crate::render::anim::WorldClock;
use crate::render::camera::RtsCamera;
use crate::render::light::LightState;
use crate::render::post::PostState;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d, tonemapping::tonemapping};
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderStartup, RenderSystems,
    extract_component::{
        ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
    },
    render_resource::{
        binding_types::{sampler, texture_2d, uniform_buffer},
        *,
    },
    renderer::{RenderContext, RenderDevice, ViewQuery},
    view::{ExtractedView, ViewTarget},
};
use bevy::shader::Shader;

/// Chromatic aberration at the corners (fraction of the screen width, × ρ²).
pub const ABERRATION: f32 = 0.0015;
/// Extra saturation of the vignetted corners.
pub const VIGNETTE_SATURATION: f32 = 0.15;
/// Peak of the screen-space shafts (HDR, added before tonemapping).
pub const SHAFT_GAIN: f32 = 0.12;

/// Grade settings on the game camera (extracted; also the shader uniform). All `vec4` (WebGL2 alignment).
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default, Debug, PartialEq)]
#[extract_app(RenderApp)]
pub struct Hd2dGrade {
    /// split tone: shadow tint (rgb), unused
    pub shadow_tint: Vec4,
    /// split tone: highlight tint (rgb), unused
    pub high_tint: Vec4,
    /// corner factor, corner saturation boost, aspect (w/h), chromatic aberration (0 = off)
    pub vignette: Vec4,
    /// shaft strength (0 = off), lean (x per y), time (s), unused
    pub shafts: Vec4,
    /// shaft colour (linear rgb × gain), unused
    pub shaft_color: Vec4,
}

pub struct GradePlugin;

impl Plugin for GradePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/grade.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<Hd2dGrade>::default(),
            UniformComponentPlugin::<Hd2dGrade>::default(),
        ))
        .add_systems(Update, update_grade.after(crate::render::hd2d::Hd2dSystems::Fill));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<SpecializedRenderPipelines<GradePipeline>>()
            .add_systems(RenderStartup, init_grade_pipeline)
            .add_systems(Render, prepare_grade_pipelines.in_set(RenderSystems::Prepare))
            .add_systems(
                Core3d,
                hd2d_grade
                    .in_set(Core3dSystems::PostProcess)
                    .after(bloom)
                    .before(tonemapping),
            );
    }
}

/// Grade values of the current look.
pub fn grade_for(ls: &LightState, aspect: f32, aberration: bool, shafts: bool, time: f32) -> Hd2dGrade {
    let l = &ls.look;
    let tint = |c: Vec3, s: f32| Vec3::ONE.lerp(c, s.clamp(0.0, 1.0)).extend(0.0);
    let horiz = Vec2::new(l.to_light.x, l.to_light.z).length().max(1e-3);
    // low sun → stronger shafts; none at night or while the light fades
    let sun = if shafts && !l.moon {
        (1.0 - l.night) * l.light_weight * (0.45 + 0.55 * (1.0 - l.to_light.y.clamp(0.0, 1.0)))
    } else {
        0.0
    };
    let sc = l.light_rgb / l.light_rgb.max_element().max(1e-3) * SHAFT_GAIN;
    Hd2dGrade {
        shadow_tint: tint(l.split_shadow, l.split_strength.x),
        high_tint: tint(l.split_high, l.split_strength.y),
        vignette: Vec4::new(
            l.vignette,
            VIGNETTE_SATURATION,
            aspect.max(0.1),
            if aberration { ABERRATION } else { 0.0 },
        ),
        shafts: Vec4::new(if sun > 0.05 { sun } else { 0.0 }, 0.5 * l.to_light.x / horiz, time, 0.0),
        shaft_color: sc.extend(0.0),
    }
}

fn update_grade(
    mut commands: Commands,
    st: Res<PostState>,
    ls: Res<LightState>,
    clock: Res<WorldClock>,
    mut cams: Query<(Entity, &Camera, Option<&mut Hd2dGrade>), With<RtsCamera>>,
) {
    let Ok((e, cam, grade)) = cams.single_mut() else {
        return;
    };
    if !st.flags.grade {
        if grade.is_some() {
            commands.entity(e).remove::<Hd2dGrade>();
        }
        return;
    }
    let aspect = cam
        .logical_viewport_size()
        .map(|s| s.x / s.y.max(1.0))
        .unwrap_or(16.0 / 9.0);
    let want = grade_for(
        &ls,
        aspect,
        st.flags.level >= 2,
        !st.flags.volumetric && st.flags.level >= 1,
        (clock.t % 100_000.0) as f32,
    );
    match grade {
        Some(mut g) => {
            if *g != want {
                *g = want;
            }
        }
        None => {
            commands.entity(e).insert(want);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Render world

#[derive(Resource)]
pub struct GradePipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
    fullscreen: FullscreenShader,
}

fn init_grade_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "hd2d_grade_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<Hd2dGrade>(true),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor {
        label: Some("hd2d_grade_sampler"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    commands.insert_resource(GradePipeline {
        layout,
        sampler,
        shader: load_embedded_asset!(asset_server.as_ref(), "shaders/grade.wesl"),
        fullscreen: fullscreen.clone(),
    });
}

impl SpecializedRenderPipeline for GradePipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("hd2d_grade".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                entry_point: Some("grade".into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

#[derive(Component)]
pub struct GradePipelineId(CachedRenderPipelineId);

fn prepare_grade_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<GradePipeline>>,
    pipeline: Option<Res<GradePipeline>>,
    views: Query<(Entity, &ExtractedView), With<Hd2dGrade>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    for (e, view) in &views {
        let id = pipelines.specialize(&pipeline_cache, &pipeline, view.target_format);
        commands.entity(e).insert(GradePipelineId(id));
    }
}

fn hd2d_grade(
    view: ViewQuery<(&ViewTarget, &GradePipelineId, &DynamicUniformIndex<Hd2dGrade>)>,
    pipeline: Option<Res<GradePipeline>>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Hd2dGrade>>,
    mut ctx: RenderContext,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let (target, id, index) = view.into_inner();
    let (Some(rp), Some(binding)) = (pipeline_cache.get_render_pipeline(id.0), uniforms.uniforms().binding())
    else {
        return;
    };
    let post = target.post_process_write();
    let bg = ctx.render_device().create_bind_group(
        "hd2d_grade_bg",
        &pipeline_cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((binding, post.source, &pipeline.sampler)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("hd2d_grade"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(rp);
    pass.set_bind_group(0, &bg, &[index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::light_keys;

    #[test]
    fn shader_validates() {
        let src = include_str!("shaders/grade.wesl");
        crate::render::post_dof::tests::validate_wgsl(&crate::render::post_dof::tests::wesl_variant(src, &[]));
    }

    #[test]
    fn grade_values() {
        let mut ls = LightState::default();
        ls.look = light_keys::look(0.6);
        let g = grade_for(&ls, 16.0 / 9.0, true, true, 1.0);
        assert!(g.shafts.x > 0.3, "golden hour shafts {}", g.shafts.x);
        assert!(g.shafts.y < 0.0, "evening sun in the west: shafts lean left");
        assert_eq!(g.vignette.w, ABERRATION);
        ls.look = light_keys::look(0.85);
        let n = grade_for(&ls, 16.0 / 9.0, false, true, 1.0);
        assert_eq!(n.shafts.x, 0.0, "no shafts at night");
        assert_eq!(n.vignette.w, 0.0);
        let off = grade_for(&ls, 1.0, true, false, 1.0);
        assert_eq!(off.shafts.x, 0.0);
    }
}
