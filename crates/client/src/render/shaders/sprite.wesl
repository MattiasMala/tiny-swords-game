// OWNER: HD-2D module SPRITES — lit billboards (`SpriteMaterial`, docs/hd2d/PLAN.md §3.1, §3.4).
//
// Sprites are flat-lit paper cut-outs with UP normals: Bevy's PBR path gives them the sun (with the shadows of models,
// terrain and other sprites' proxies) and the point lights exactly like the ground under them; on top we add the
// HD-2D terms for an up normal:
//     colour += albedo · (Fill(zone, up) + Floor)          (no SSAO: sprites are outside the prepass)
// `Floor` is the sprite emissive floor (units stay readable in shadow and at night). Both terms are scaled by the
// uniform's fill scale (0 until the ambient switch), and are added before distance fog.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

import ts_client::render::shaders::hd2d::{Hd2dLight, hd2d_fill, hd2d_sprite_floor, hd2d_zone_uv};

// Field order = `SpriteExt`'s `#[uniform(100)]` fields; the HD-2D block is the last member.
struct SpriteParams {
    // x share of the sprite floor (0 on ground decals / flat vegetation)
    misc: vec4<f32>,
    hd2d: Hd2dLight,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sprite_params: SpriteParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var hd2d_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var hd2d_map_s: sampler;

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Billboards are not in the depth/normal prepass (`SpriteExt::enable_prepass`), so the SSAO texel at this pixel
    // belongs to whatever stands BEHIND the sprite (a castle gate printed its AO stripes onto the units' heads):
    // sprites take no screen-space occlusion (their grounding is the contact blob).
    pbr_input.diffuse_occlusion = vec3<f32>(1.0);
    pbr_input.specular_occlusion = 1.0;
    // place map (zone) under the sprite: sampled before any discard (level 0: the map is low resolution)
    let ground = textureSampleLevel(hd2d_map, hd2d_map_s, hd2d_zone_uv(sprite_params.hd2d, in.world_position.xz), 0.0);

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
        let albedo = pbr_input.material.base_color.rgb;
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let fill = hd2d_fill(sprite_params.hd2d, ground.r, up);
        let hd2d = albedo * (fill + hd2d_sprite_floor(sprite_params.hd2d) * sprite_params.misc.x);
        // alpha-blended flavours: the lighting output is not premultiplied yet (done in post processing)
        out.color = vec4<f32>(out.color.rgb + hd2d, out.color.a);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
