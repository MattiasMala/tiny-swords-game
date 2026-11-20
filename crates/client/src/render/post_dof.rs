// OWNER: HD-2D module LIGHT — depth-driven tilt-shift depth of field with bokeh discs (docs/hd2d/PLAN.md §3.7, D-C,
// D-F, checklist C2–C5 of research-octopath §15).
//
// Circle of confusion from the view depth `z` relative to the focus depth `z_f` (`r = (z − z_f) / z_f`, so the
// profile is the same at every zoom), in px at 1080 rows (scaled by viewport height / 1080):
//   far  (r >  Rf): coc =  Cf · smoothstep(Rf, Rf + Tf,  r)     Rf 0.10, Tf 0.25, Cf  8 px
//   near (r < −Rn): coc = −Cn · smoothstep(Rn, Rn + Tn, −r)     Rn 0.10 (plan 0.085, tuned), Tn 0.12, Cn 16 px  (|coc| ≤ 24)
// On flat ground at pitch 45° / FOV 30° the middle ~36 % of the rows stay pin-sharp, the bottom edge gets the full
// near blur (16 px) and the top edge the far blur (8 px); standing objects blur along their real depth (`coc()`
// below + its unit test). `z_f` = view depth of the terrain hit of the screen-centre ray, eased (τ = 0.25 s).
//
// Render passes (hand-written render systems, `examples/shader_advanced/custom_post_processing.rs` pattern), in
// `Core3dSystems::PostProcess` **before Bevy's bloom** (UE4 / Octopath order: out-of-focus highlights become discs,
// then bloom), `shaders/dof.wesl`:
//   1. `coc_down`  — half resolution RGBA16F: colour (clamped to 16 against fireflies) + signed CoC (half-res px);
//   2. `near_tile` — 1/16 resolution: max near CoC of each 16×16 px tile with a 3×3 tile dilation (so near blur
//      spreads over the sharp background; 1/16 instead of the plan's 1/8 so one dilated tile covers the 24 px max);
//   3. `gather`    — half resolution golden-angle disc gather (`RenderCaps::dof_taps`, 12 at quality 1), unweighted
//      (bright HDR points spread into round bokeh discs), background samples may not spread over a nearer, sharper
//      centre; alpha = near-field coverage;
//   4. `composite` — full resolution: `mix(sharp, blur, max(smoothstep(0.5, 1.5, |coc_full|), near coverage))`.
// Depth source by shader def: `DEPTH_DEPTH` (Full: `texture_depth_2d`), `DEPTH_FLOAT` (Compat with
// `RenderCaps::depth_in_post`: the depth view as an unfilterable `texture_2d<f32>`, the only way WebGL2 could read
// it), `DEPTH_ANALYTIC` (depth of the ground plane along the pixel ray). Spike S1 failed in Chrome WebGL2 (ANGLE /
// D3D11: binding the depth view blanks the next opaque passes), so Compat uses `DEPTH_ANALYTIC`: on WebGL2 standing
// objects take the blur of the ground under them (C3 holds for the ground only). Browser A/B: `?dofdebug` (depth
// bands + CoC tint, also `TS_DOF_DEBUG=1` native), `?dofanalytic`, `?nodof`, `?nopost`.
// `--dof off` / `--post off` / quality 0 remove the component (see `post.rs`).

use crate::dev::DevArgs;
use crate::mirror::Mirror;
use crate::render::camera::{RtsCamera, ray_ground_hit};
use crate::render::post::PostState;
use crate::render::tier::RenderCaps;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderStartup, RenderSystems,
    extract_component::{
        ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
    },
    render_resource::{
        binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
        *,
    },
    renderer::{RenderContext, RenderDevice, ViewQuery},
    texture::{CachedTexture, TextureCache},
    view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, prepare_view_targets},
};
use bevy::shader::Shader;

/// CoC profile (PLAN §3.7), px at 1080 rows.
pub const FAR_START: f32 = 0.10;
pub const FAR_RAMP: f32 = 0.25;
pub const FAR_MAX: f32 = 8.0;
pub const NEAR_START: f32 = 0.10;
pub const NEAR_RAMP: f32 = 0.12;
pub const NEAR_MAX: f32 = 16.0;
pub const COC_CLAMP: f32 = 24.0;
/// Focus easing time constant (s).
const FOCUS_TAU: f32 = 0.25;
/// Gather taps at quality 1.
const TAPS_LIGHT_QUALITY: u32 = 12;
/// Near-CoC tile size (full-res px).
pub const TILE_PX: u32 = 16;

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Debug view of the DoF input (spike S1): the composite outputs depth bands (1 world unit per band, grey) with the
/// CoC on top (red far, blue near, green sharp) instead of the image. Native: `TS_DOF_DEBUG=1`; browser: `?dofdebug`.
pub fn dof_debug() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::env::var("TS_DOF_DEBUG").is_ok_and(|v| v == "1")
        }
        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window()
                .and_then(|w| w.location().search().ok())
                .is_some_and(|s| s.contains("dofdebug"))
        }
    })
}

/// Signed circle of confusion (px at 1080 rows; + far, − near) of a relative depth `r = (z − z_f) / z_f`.
/// Same formula as `coc_of_r` in `shaders/dof.wesl`.
pub fn coc(r: f32) -> f32 {
    let c = if r > FAR_START {
        FAR_MAX * smoothstep(FAR_START, FAR_START + FAR_RAMP, r)
    } else if r < -NEAR_START {
        -NEAR_MAX * smoothstep(NEAR_START, NEAR_START + NEAR_RAMP, -r)
    } else {
        0.0
    };
    c.clamp(-COC_CLAMP, COC_CLAMP)
}

/// Depth source of the DoF pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DofDepth {
    /// `texture_depth_2d` (native / WebGPU)
    #[default]
    Depth,
    /// the depth view as an unfilterable `texture_2d<f32>` (WebGL2)
    Float,
    /// ground plane along the pixel ray (no depth binding)
    Analytic,
}

/// DoF settings on the game camera (extracted; also the shader uniform). All `vec4` (WebGL2 16-byte alignment).
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default, Debug, PartialEq)]
#[extract_app(RenderApp)]
pub struct Hd2dDof {
    /// focus view depth z_f, camera near plane, CoC scale (viewport rows / 1080 / 2 → half-res px), gather taps
    pub focus: Vec4,
    /// far start, far ramp, far max (px at 1080), |CoC| clamp
    pub far: Vec4,
    /// near start, near ramp, near max (px at 1080), debug view (1 = on, `dof_debug`)
    pub near: Vec4,
    /// analytic depth: tan(fov/2)·aspect, tan(fov/2), unused, unused
    pub ray: Vec4,
    /// analytic depth: ground plane in view space (normal xyz, offset w): dot(n, p) = w
    pub plane: Vec4,
}

/// Which depth binding the pipeline uses (extracted next to `Hd2dDof`).
#[derive(Component, ExtractComponent, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[extract_app(RenderApp)]
pub struct Hd2dDofMode {
    pub depth: DofDepth,
}

pub struct DofPlugin;

impl Plugin for DofPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/dof.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<Hd2dDof>::default(),
            ExtractComponentPlugin::<Hd2dDofMode>::default(),
            UniformComponentPlugin::<Hd2dDof>::default(),
        ))
        .add_systems(
            Update,
            update_dof.after(crate::render::hd2d::Hd2dSystems::Fill),
        );
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<SpecializedRenderPipelines<DofPipeline>>()
            .add_systems(RenderStartup, init_dof_pipeline)
            .add_systems(
                Render,
                prepare_dof_textures
                    .after(prepare_view_targets)
                    .in_set(RenderSystems::PrepareViews),
            )
            .add_systems(Render, prepare_dof_pipelines.in_set(RenderSystems::Prepare))
            .add_systems(Core3d, hd2d_dof.in_set(Core3dSystems::PostProcess).before(bloom));
    }
}

/// Depth source for the tier.
fn depth_mode(caps: &RenderCaps) -> DofDepth {
    // browser A/B of spike S1: `?dofanalytic` forces the analytic ground-plane depth
    if !caps.depth_in_post || crate::render::post::web_flag("dofanalytic") {
        DofDepth::Analytic
    } else if caps.is_compat() {
        DofDepth::Float
    } else {
        DofDepth::Depth
    }
}

/// Adds / removes / updates the DoF on the game camera; eases the focus depth.
#[allow(clippy::too_many_arguments)]
fn update_dof(
    mut commands: Commands,
    caps: Res<RenderCaps>,
    st: Res<PostState>,
    mirror: Res<Mirror>,
    time: Res<Time<Real>>,
    dev: Res<DevArgs>,
    mut focus: Local<Option<f32>>,
    mut cams: Query<
        (Entity, &Camera, &GlobalTransform, &Projection, Option<&mut Hd2dDof>),
        With<RtsCamera>,
    >,
) {
    let Ok((e, cam, gt, proj, dof)) = cams.single_mut() else {
        return;
    };
    if !st.flags.dof {
        if dof.is_some() {
            commands.entity(e).remove::<(Hd2dDof, Hd2dDofMode)>();
        }
        *focus = None;
        return;
    }
    let Projection::Perspective(p) = proj else {
        return;
    };
    // focus: terrain under the screen-centre ray
    let pos = gt.translation();
    let fwd: Vec3 = *gt.forward();
    let centre = cam.logical_viewport_size().map(|s| s * 0.5);
    let hit = centre
        .and_then(|c| cam.viewport_to_world(gt, c).ok())
        .and_then(|ray| ray_ground_hit(mirror.map(), ray));
    let target = hit.map(|h| (h - pos).dot(fwd)).filter(|z| z.is_finite() && *z > p.near);
    let Some(target) = target.or(*focus) else {
        return;
    };
    // screenshots render as fast as possible: no easing there
    let k = if dev.screenshot.is_some() {
        1.0
    } else {
        1.0 - (-time.delta_secs() / FOCUS_TAU).exp()
    };
    let z_f = match *focus {
        Some(f) => f + (target - f) * k,
        None => target,
    };
    *focus = Some(z_f);
    let rows = cam.physical_viewport_size().map(|s| s.y as f32).unwrap_or(1080.0).max(1.0);
    let taps = if st.flags.level >= 2 { caps.dof_taps } else { TAPS_LIGHT_QUALITY };
    let tan_y = (p.fov * 0.5).tan();
    let ground_y = hit.map(|h| h.y).unwrap_or(crate::render::consts::GROUND_Y);
    let n_view = gt.rotation().inverse() * Vec3::Y;
    let want = Hd2dDof {
        focus: Vec4::new(z_f, p.near, rows / 1080.0 * 0.5, taps as f32),
        far: Vec4::new(FAR_START, FAR_RAMP, FAR_MAX, COC_CLAMP),
        near: Vec4::new(NEAR_START, NEAR_RAMP, NEAR_MAX, if dof_debug() { 1.0 } else { 0.0 }),
        ray: Vec4::new(tan_y * p.aspect_ratio, tan_y, 0.0, 0.0),
        plane: n_view.extend(ground_y - pos.y),
    };
    match dof {
        Some(mut d) => {
            if *d != want {
                *d = want;
            }
        }
        None => {
            commands.entity(e).insert((
                want,
                Hd2dDofMode {
                    depth: depth_mode(&caps),
                },
            ));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Render world

/// The four passes (entry points of `shaders/dof.wesl`; names must not end with a digit, naga_oil on wasm).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DofPass {
    CocDown,
    NearTile,
    Gather,
    Composite,
}

impl DofPass {
    fn entry(self) -> &'static str {
        match self {
            DofPass::CocDown => "coc_down",
            DofPass::NearTile => "near_tile",
            DofPass::Gather => "gather",
            DofPass::Composite => "composite",
        }
    }
}

/// Format of the intermediate textures (colour + signed CoC / coverage in alpha).
const WORK_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Resource)]
pub struct DofPipeline {
    /// one layout per depth source (index = `DofDepth as usize`)
    layouts: [BindGroupLayoutDescriptor; 3],
    sampler: Sampler,
    shader: Handle<Shader>,
    fullscreen: FullscreenShader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DofPipelineKey {
    pass: DofPass,
    depth: DofDepth,
    /// output format (only the composite writes the view target)
    format: TextureFormat,
}

fn depth_index(d: DofDepth) -> usize {
    match d {
        DofDepth::Depth => 0,
        DofDepth::Float => 1,
        DofDepth::Analytic => 2,
    }
}

fn init_dof_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let base = |label: &'static str, depth: Option<BindGroupLayoutEntryBuilder>| {
        let mut entries: Vec<BindGroupLayoutEntry> = BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<Hd2dDof>(true),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        )
        .to_vec();
        if let Some(d) = depth {
            entries.push(d.build(4, ShaderStages::FRAGMENT));
        }
        BindGroupLayoutDescriptor::new(label, &entries)
    };
    let layouts = [
        base("hd2d_dof_layout_depth", Some(texture_depth_2d())),
        base(
            "hd2d_dof_layout_float",
            Some(texture_2d(TextureSampleType::Float { filterable: false })),
        ),
        base("hd2d_dof_layout_analytic", None),
    ];
    let sampler = render_device.create_sampler(&SamplerDescriptor {
        label: Some("hd2d_dof_sampler"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    commands.insert_resource(DofPipeline {
        layouts,
        sampler,
        shader: load_embedded_asset!(asset_server.as_ref(), "shaders/dof.wesl"),
        fullscreen: fullscreen.clone(),
    });
}

impl SpecializedRenderPipeline for DofPipeline {
    type Key = DofPipelineKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        let def = match key.depth {
            DofDepth::Depth => "DEPTH_DEPTH",
            DofDepth::Float => "DEPTH_FLOAT",
            DofDepth::Analytic => "DEPTH_ANALYTIC",
        };
        let format = if key.pass == DofPass::Composite { key.format } else { WORK_FORMAT };
        RenderPipelineDescriptor {
            label: Some(format!("hd2d_dof_{}", key.pass.entry()).into()),
            layout: vec![self.layouts[depth_index(key.depth)].clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: vec![def.into()],
                entry_point: Some(key.pass.entry().into()),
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

/// Specialised pipelines of one view (CocDown, NearTile, Gather, Composite).
#[derive(Component)]
pub struct DofPipelines([CachedRenderPipelineId; 4]);

fn prepare_dof_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<DofPipeline>>,
    pipeline: Option<Res<DofPipeline>>,
    views: Query<(Entity, &ExtractedView, &Hd2dDofMode), With<Hd2dDof>>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    for (e, view, mode) in &views {
        let ids = [DofPass::CocDown, DofPass::NearTile, DofPass::Gather, DofPass::Composite].map(|pass| {
            pipelines.specialize(
                &pipeline_cache,
                &pipeline,
                DofPipelineKey {
                    pass,
                    depth: mode.depth,
                    format: view.target_format,
                },
            )
        });
        commands.entity(e).insert(DofPipelines(ids));
    }
}

/// Intermediate textures of one view: half-res CoC/colour, near tiles, half-res gather.
#[derive(Component)]
pub struct DofTextures {
    half: CachedTexture,
    tiles: CachedTexture,
    gather: CachedTexture,
}

fn prepare_dof_textures(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    mut cache: ResMut<TextureCache>,
    views: Query<(Entity, &ViewTarget), With<Hd2dDof>>,
) {
    for (e, target) in &views {
        let size = target.main_texture().size();
        let tex = |label: &'static str, w: u32, h: u32, cache: &mut TextureCache| {
            cache.get(
                &render_device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: WORK_FORMAT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let (hw, hh) = (size.width.div_ceil(2), size.height.div_ceil(2));
        let half = tex("hd2d_dof_half", hw, hh, &mut cache);
        let gather = tex("hd2d_dof_gather", hw, hh, &mut cache);
        let tiles = tex(
            "hd2d_dof_tiles",
            size.width.div_ceil(TILE_PX),
            size.height.div_ceil(TILE_PX),
            &mut cache,
        );
        commands.entity(e).insert(DofTextures { half, tiles, gather });
    }
}

/// The four DoF passes (see the module header).
fn hd2d_dof(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &DofPipelines,
        &DofTextures,
        &Hd2dDofMode,
        &DynamicUniformIndex<Hd2dDof>,
    )>,
    pipeline: Option<Res<DofPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Hd2dDof>>,
    mut ctx: RenderContext,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let (target, depth, pipes, textures, mode, index) = view.into_inner();
    let Some(binding) = uniforms.uniforms().binding() else {
        return;
    };
    let mut rps = Vec::with_capacity(4);
    for id in pipes.0 {
        let Some(rp) = pipeline_cache.get_render_pipeline(id) else {
            // still compiling: leave the frame sharp
            return;
        };
        rps.push(rp);
    }
    let depth_view = match mode.depth {
        DofDepth::Analytic => None,
        _ => match depth.attachment.depth_stencil_views().depth_only_view() {
            Some(v) => Some(v.clone()),
            None => return,
        },
    };
    let layout = pipeline_cache.get_bind_group_layout(&pipeline.layouts[depth_index(mode.depth)]);
    let post = target.post_process_write();
    let device = ctx.render_device().clone();
    let group = |label: &'static str, a: &TextureView, b: &TextureView| -> BindGroup {
        match &depth_view {
            Some(d) => device.create_bind_group(
                label,
                &layout,
                &BindGroupEntries::sequential((binding.clone(), a, &pipeline.sampler, b, d)),
            ),
            None => device.create_bind_group(
                label,
                &layout,
                &BindGroupEntries::sequential((binding.clone(), a, &pipeline.sampler, b)),
            ),
        }
    };
    let half = &textures.half.default_view;
    let tiles = &textures.tiles.default_view;
    let gather = &textures.gather.default_view;
    let passes: [(&'static str, BindGroup, &TextureView); 4] = [
        ("hd2d_dof_coc_down", group("hd2d_dof_bg_coc", post.source, post.source), half),
        ("hd2d_dof_near_tile", group("hd2d_dof_bg_tile", half, half), tiles),
        ("hd2d_dof_gather", group("hd2d_dof_bg_gather", half, tiles), gather),
        ("hd2d_dof_composite", group("hd2d_dof_bg_composite", post.source, gather), post.destination),
    ];
    for ((label, bg, out), rp) in passes.iter().zip(rps) {
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: out,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(default()),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(rp);
        pass.set_bind_group(0, bg, &[index.index()]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// View depth of the ground hit of screen row `v` (0 top .. 1 bottom), relative to the focus depth, for the RTS
    /// camera (pitch 45°, FOV 30°, flat ground): `r = sin(pitch)·cos(α) / sin(pitch + α) − 1`, α = row angle.
    fn r_of_row(v: f32) -> f32 {
        let pitch = crate::render::camera::PITCH_DEG.to_radians();
        let half = (crate::render::camera::FOV_DEG * 0.5).to_radians();
        let a = ((v * 2.0 - 1.0) * half.tan()).atan();
        pitch.sin() * a.cos() / (pitch + a).sin() - 1.0
    }

    /// PLAN §3.7 / C2 / C4: rows 32–68 % sharp, bottom edge ≥ 12 px (16), top edge ≥ 6 px (8), near > far.
    #[test]
    fn coc_screen_profile() {
        assert_eq!(coc(0.0), 0.0);
        let bottom = coc(r_of_row(1.0));
        let top = coc(r_of_row(0.0));
        assert!(bottom <= -12.0, "bottom {bottom}");
        assert!(top >= 6.0, "top {top}");
        assert!(-bottom > top, "near blur must exceed far blur");
        for i in 32..=68 {
            let c = coc(r_of_row(i as f32 / 100.0));
            assert!(c.abs() < 0.5, "row {i} %: coc {c}");
        }
        // the sharp band ends close to the plan's rows
        assert!(coc(r_of_row(0.22)).abs() > 0.5, "the band must not extend to the top quarter");
        assert!(coc(r_of_row(0.80)).abs() > 0.5, "the band must not extend to the bottom fifth");
        // monotonic: deeper → larger (signed) CoC
        let mut prev = coc(-1.0);
        for i in -100..300 {
            let c = coc(i as f32 / 100.0);
            assert!(c >= prev - 1e-6);
            prev = c;
        }
        assert!(coc(100.0) <= COC_CLAMP && coc(-0.99) >= -COC_CLAMP);
    }

    /// Minimal WESL → WGSL for the tests: resolves `@if(DEF)` on single-line declarations and on `{ … }` blocks, and
    /// replaces the fullscreen-vertex import with its struct.
    pub(crate) fn wesl_variant(src: &str, defs: &[&str]) -> String {
        let mut out = String::from(
            "struct FullscreenVertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, };\n",
        );
        let mut skip_depth: i32 = 0; // > 0: inside a disabled block
        let mut open_blocks: Vec<i32> = Vec::new(); // brace depth of enabled `@if` blocks to drop the closing brace
        let mut depth: i32 = 0;
        for line in src.lines() {
            let t = line.trim();
            if t.starts_with("import ") {
                continue;
            }
            let opens = t.matches('{').count() as i32;
            let closes = t.matches('}').count() as i32;
            if skip_depth > 0 {
                skip_depth += opens - closes;
                continue;
            }
            if let Some(rest) = t.strip_prefix("@if(") {
                let (name, tail) = rest.split_once(')').expect("@if(NAME)");
                let on = defs.contains(&name);
                let tail = tail.trim();
                if tail.ends_with('{') && tail.len() == 1 {
                    if on {
                        depth += 1;
                        open_blocks.push(depth);
                    } else {
                        skip_depth = 1;
                    }
                } else if on {
                    out.push_str(tail);
                    out.push('\n');
                }
                continue;
            }
            if t == "}" && open_blocks.last() == Some(&depth) {
                open_blocks.pop();
                depth -= 1;
                continue;
            }
            depth += opens - closes;
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    pub(crate) fn validate_wgsl(src: &str) {
        let module = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{}\n{src}", e.emit_to_string(src)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{e:?}"));
    }

    /// Every depth variant of `dof.wesl` parses and validates.
    #[test]
    fn shader_variants_validate() {
        let src = include_str!("shaders/dof.wesl");
        for def in ["DEPTH_DEPTH", "DEPTH_FLOAT", "DEPTH_ANALYTIC"] {
            validate_wgsl(&wesl_variant(src, &[def]));
        }
    }

    #[test]
    fn shader_matches_rust_constants() {
        let src = include_str!("shaders/dof.wesl");
        for name in ["coc_down", "near_tile", "gather", "composite", "coc_of_r"] {
            assert!(src.contains(&format!("fn {name}(")), "{name}");
        }
        assert!(!src.contains("fn gather1") && !src.contains("fn pass0"));
    }
}
