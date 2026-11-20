// OWNER: HD-2D module LIGHT — HD-2D grade pass (docs/hd2d/PLAN.md §3.7): chromatic aberration at the edges, split
// tone, multiplicative vignette with a corner saturation boost, screen-space sun shafts. HDR, before tonemapping
// (after Bevy's bloom). See `render/post_grade.rs`.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Hd2dGrade {
    // split tone shadow tint (rgb)
    shadow_tint: vec4<f32>,
    // split tone highlight tint (rgb)
    high_tint: vec4<f32>,
    // corner factor, corner saturation boost, aspect (w/h), chromatic aberration (fraction of the width at ρ = 1)
    vignette: vec4<f32>,
    // shaft strength (0 = off), lean (x per y), time (s), unused
    shafts: vec4<f32>,
    // shaft colour (linear rgb × gain)
    shaft_color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> grade_u: Hd2dGrade;
@group(0) @binding(1) var screen: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// One drifting diagonal beam (the 2D game's `Light.shafts`): horizontal profile 0 → 1 → 0, fading downwards.
fn shaft(px: vec2<f32>, dims: vec2<f32>, i: f32) -> f32 {
    let w = dims.x;
    let h = dims.y;
    let t = grade_u.shafts.z;
    let lean = grade_u.shafts.y;
    var x = (i * 0.19 + t * 0.006 + sin(i * 12.7) * 0.08) % 1.2;
    x = ((x + 1.2) % 1.2 - 0.1) * w;
    let sw = (0.1 + 0.07 * sin(i * 3.1)) * w;
    let a = grade_u.shafts.x * (0.6 + 0.4 * sin(t * 0.35 + i * 2.1));
    let lx = px.x - x + lean * h * 0.5 - lean * px.y;
    let u = (lx + sw * 0.5) / sw;
    if (u <= 0.0 || u >= 1.0) {
        return 0.0;
    }
    let v = (px.y + 0.05 * h) / (1.1 * h);
    var vm = 0.0;
    if (v < 0.7) {
        vm = mix(1.0, 0.5, clamp(v / 0.7, 0.0, 1.0));
    } else {
        vm = mix(0.5, 0.0, clamp((v - 0.7) / 0.3, 0.0, 1.0));
    }
    let edge = 1.0 - abs(2.0 * u - 1.0);
    return a * edge * edge * vm;
}

@fragment
fn grade(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(screen));
    let aspect = grade_u.vignette.z;
    // aspect-corrected radius: 0 at the centre, 1 at the corners
    let p = (in.uv - 0.5) * 2.0;
    let q = p * vec2<f32>(aspect, 1.0) / length(vec2<f32>(aspect, 1.0));
    let rho = length(q);

    // 1. chromatic aberration (radial, 3 taps), only near the edges (ρ²)
    let base = textureSampleLevel(screen, samp, in.uv, 0.0);
    var col = base.rgb;
    let ca = grade_u.vignette.w;
    if (ca > 0.0) {
        let dir = select(vec2<f32>(0.0), normalize(p), rho > 1e-4);
        let off = dir * ca * rho * rho * vec2<f32>(1.0, aspect);
        col.r = textureSampleLevel(screen, samp, in.uv + off, 0.0).r;
        col.b = textureSampleLevel(screen, samp, in.uv - off, 0.0).b;
    }

    // 2. split tone (shadows cool, highlights warm), by the pre-tonemap luminance
    let t = smoothstep(0.05, 0.6, luma(col));
    col = col * mix(grade_u.shadow_tint.rgb, grade_u.high_tint.rgb, t);

    // 3. multiplicative vignette; dark corners keep (and slightly deepen) the scene hue
    let v = smoothstep(0.35, 1.0, rho);
    col = col * mix(1.0, grade_u.vignette.x, v);
    let l = luma(col);
    col = max(vec3<f32>(l) + (col - vec3<f32>(l)) * (1.0 + grade_u.vignette.y * v), vec3<f32>(0.0));

    // 4. screen-space sun shafts (additive HDR)
    if (grade_u.shafts.x > 0.0) {
        let px = in.uv * dims;
        var s = 0.0;
        for (var i = 0; i < 5; i = i + 1) {
            s = s + shaft(px, dims, f32(i));
        }
        // light scatters over the scene, never over the black of the unexplored fog (or the void past the map edge):
        // there the beams read as streak artefacts on an empty screen
        let lit = smoothstep(0.002, 0.03, luma(col));
        col = col + grade_u.shaft_color.rgb * s * (1.0 - 0.6 * v) * lit;
    }
    return vec4<f32>(col, base.a);
}
