// OWNER: HD-2D module SPRITES — `SpriteMaterial` (docs/hd2d/PLAN.md §3.4, §6.3 S2): the lit billboard material.
//
// * `SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteExt>` for the `Lit`, `LitFlat` and `Translucent`
//   flavours (and the `Shadow` proxies, which share `Lit`). Bevy's PBR path still does the sun, its shadows and the
//   point lights; `shaders/sprite.wesl` adds the HD-2D terms of §3.1 for an up normal: `Fill(zone, up)` (sprites are
//   lit exactly like the ground they stand on) and the sprite emissive floor (readability at night / in shadow).
//   No normal maps, no rim light. The prepass / shadow pass keeps StandardMaterial's (alpha-masked silhouettes).
// * The HD-2D uniform is the only `#[uniform(100)]` member (one GL uniform block); the ground light map is bound at
//   121/122 (§7). `Hd2dLitPlugin::<SpriteMaterial>` keeps both in sync with `Hd2dLight`.
// * `unlit` follows `Hd2dLight::lit` (quality level 0 = unlit).

use crate::render::hd2d::{Hd2dLight, Hd2dLightUniform, Hd2dLit, Hd2dLitPlugin};
use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::{ShaderDefVal, ShaderRef};

/// Lit billboard material (HD-2D fill + sprite floor on top of Bevy's PBR lighting).
pub type SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteExt>;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SpriteExt {
    /// x = share of the sprite emissive floor (1 standing sprites, 0 ground decals / flat vegetation: the floor is a
    /// readability lift for units, on art lying on the ground it made puddles and flowers glow at night); yzw unused
    #[uniform(100)]
    pub params: Vec4,
    /// HD-2D lighting terms (LIGHT fills them every frame through `Hd2dLitPlugin`); LAST member of the binding-100
    /// block (field order = `SpriteParams` in the shader)
    #[uniform(100)]
    pub hd2d: Hd2dLightUniform,
    /// ground light map: .r zone (1 open, 0 enclosed), .g contact AO
    #[texture(121)]
    #[sampler(122)]
    pub hd2d_map: Handle<Image>,
}

impl SpriteExt {
    pub fn new(light: &Hd2dLight) -> SpriteExt {
        SpriteExt::with_floor(light, 1.0)
    }

    /// `floor`: share of the sprite emissive floor (see `params`).
    pub fn with_floor(light: &Hd2dLight, floor: f32) -> SpriteExt {
        SpriteExt {
            params: Vec4::new(floor, 0.0, 0.0, 0.0),
            hd2d: light.uniform,
            hd2d_map: light.ground_map.clone(),
        }
    }
}

impl MaterialExtension for SpriteExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://ts_client/render/shaders/sprite.wesl".into()
    }

    /// Billboards stay out of the camera depth/normal prepass (PLAN §3.6 (c)): with their up normals, SSAO read a
    /// standing sprite as a wall of "ground" and blackened it and the ground around its base (seen on the gallery
    /// row 6 uprights). They still cast sun shadows (shadow pass) and write the main depth buffer (DoF focus).
    fn enable_prepass() -> bool {
        false
    }

    /// Billboards are outside the camera prepass, but on native Full (camera with `NormalPrepass` + `DepthPrepass`)
    /// Bevy still specialises every main-pass pipeline with `LOAD_PREPASS_NORMALS` and `CONTACT_SHADOWS`: the sprite
    /// fragment then took the NORMAL of whatever stands behind it from the normal prepass, and ray-marched contact
    /// shadows through the prepass depth, which has no sprites. A unit at a castle gate was lit with the gate's
    /// normals (dark hair with light plank stripes). Both defs are dropped from the fragment stage, as Bevy itself does
    /// for transmissive materials (`pbr_material.rs`): sprites use their own up normal, the sun shadow map and their
    /// contact blobs.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            strip_prepass_reads(&mut fragment.shader_defs);
        }
        Ok(())
    }
}

/// Removes the view shader defs that make the main pass read the camera prepass (`LOAD_PREPASS_NORMALS`,
/// `CONTACT_SHADOWS`). The view bind group keeps its bindings; the shader just does not use them.
fn strip_prepass_reads(defs: &mut Vec<ShaderDefVal>) {
    defs.retain(|d| {
        !matches!(d, ShaderDefVal::Bool(name, _) if name == "CONTACT_SHADOWS" || name == "LOAD_PREPASS_NORMALS")
    });
}

impl Hd2dLit for SpriteMaterial {
    fn hd2d_slots(&mut self) -> (&mut Hd2dLightUniform, &mut Handle<Image>) {
        (&mut self.extension.hd2d, &mut self.extension.hd2d_map)
    }
}

pub struct SpriteMaterialPlugin;

impl Plugin for SpriteMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/sprite.wesl");
        app.add_plugins((
            MaterialPlugin::<SpriteMaterial>::default(),
            Hd2dLitPlugin::<SpriteMaterial>::default(),
        ))
        .add_systems(Update, sync_unlit);
    }
}

/// `unlit = !Hd2dLight::lit` on every sprite material (only when it changes: no asset events otherwise).
fn sync_unlit(light: Res<Hd2dLight>, mut mats: ResMut<Assets<SpriteMaterial>>, mut last: Local<Option<bool>>) {
    let lit = light.lit;
    if *last == Some(lit) && !mats.is_changed() {
        return;
    }
    let ids: Vec<AssetId<SpriteMaterial>> = mats
        .iter()
        .filter(|(_, m)| m.base.unlit == lit)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = mats.get_mut(id) {
            m.base.unlit = !lit;
        }
    }
    *last = Some(lit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepass_read_defs_are_stripped() {
        let mut defs: Vec<ShaderDefVal> = vec![
            "DEPTH_PREPASS".into(),
            "CONTACT_SHADOWS".into(),
            "LOAD_PREPASS_NORMALS".into(),
            "VERTEX_UVS".into(),
        ];
        strip_prepass_reads(&mut defs);
        assert_eq!(defs, vec!["DEPTH_PREPASS".into(), ShaderDefVal::from("VERTEX_UVS")]);
    }

    /// `sprite.wesl` imports Bevy modules (validated at runtime by Bevy); here: it references the HD-2D library with
    /// the documented import path and declares the bindings of `SpriteExt`.
    #[test]
    fn shader_bindings_match_ext() {
        let src = include_str!("shaders/sprite.wesl");
        assert!(src.contains("import ts_client::render::shaders::hd2d::"));
        assert!(src.contains("@binding(100) var<uniform> sprite_params: SpriteParams"));
        // the HD-2D block is the last member of the binding-100 struct (Rust field order)
        let params = src.split("struct SpriteParams {").nth(1).and_then(|s| s.split('}').next()).unwrap_or("");
        assert!(params.trim_end().ends_with("hd2d: Hd2dLight,"));
        assert!(src.contains("@binding(121) var hd2d_map: texture_2d<f32>"));
        assert!(src.contains("@binding(122) var hd2d_map_s: sampler"));
    }
}
