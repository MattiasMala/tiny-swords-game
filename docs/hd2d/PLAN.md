# HD-2D plan: 3D GLB models + Octopath Traveler II lighting (contract for the implementers)

Date: 2026-11-19. Status: design, approved for implementation by the lead. Inputs: `docs/hd2d/USER-INPUT.md` (the
user's words), `research-octopath.md` (target look, checklist IDs C1–C5, L1–L8, P1–P6, M1–M2, W1, V1–V2),
`research-bevy.md` (Bevy 0.20.1 audit), `research-client.md` (model mapping tables §3, code sites §4, risks R1–R17).
This document decides; the research documents hold the measurements. Where they disagree, this document wins.

Rules for every implementer (in addition to `docs/IMPLEMENTATION-PLAN.md`):

- **Never write anything under `assets/Models/`.** Read-only (the user's Blender library). All derived data (merged
  meshes, texture arrays, recoloured textures) is built in memory at load time.
- No commits, no `git checkout/reset/stash/clean`. Keep your files compiling at every step (native and
  `--target wasm32-unknown-unknown`, both backend features once B1 lands).
- Verify every Bevy API in `C:/Users/User/.bevy-ref/bevy-0.20.1` before using it.
- Code and comments in English; every user-visible string in Italian. New strings in this plan:
  `Caricamento modelli {n}/{m}` (loading screen). No other new visible text.
- Shared files (`crates/client/src/lib.rs`, `crates/client/src/render/mod.rs`): one-line surgical edits only (a `mod`
  line, a plugin), re-read right before editing.

---

## 1. Decisions (summary)

| # | Decision | Why |
|---|---|---|
| D-A | **Two wasm builds** (`webgpu` and `webgl2`), `web/index.html` picks one with `navigator.gpu.requestAdapter()`; native dev = the WebGPU code path ("Full" tier). | Bevy fixes every WebGL2 limit at compile time, so one wasm cannot do both (research-bevy §1.2). The WebGPU wasm is smaller (19.7 vs 21.3 MB after `-Oz`), so no player downloads more. WebGL2 must stay a complete fallback (Firefox Linux/Android, older Safari, blocklisted GPUs). Cost: two fat-LTO links in `build-web.*`. |
| D-B | Two render **tiers** in code: `Full` (native, WebGPU) and `Compat` (WebGL2), plus capability flags. Native can render `Compat` (and "WebGPU-like Full") with `--tier`. | Native screenshots must show both web looks; the flags keep tier logic out of `cfg!` scattered in modules. |
| D-C | **Our own depth-driven tilt-shift DoF on both tiers**, not Bevy `DepthOfField`. | Bevy's CoC is linear in `|1/z − 1/z_f|` with no focal region. On our 45°-pitched ground, `1/z` is affine in screen Y, so Bevy gives a symmetric ramp with no sharp band (computed: band edges at 39 % of max blur). Octopath needs a pin-sharp middle band and a stronger near field (UE4 "focal region" + transition regions). A custom pass also runs on WebGL2 (Bevy's DoF does not), and native screenshots then test the same shader as the web. |
| D-D | **`Msaa::Off` + FXAA everywhere.** | Octopath uses FXAA at 100 % resolution. Reading depth on WebGL2 requires `Msaa::Off` (`core_3d/mod.rs:7-15`), and so does SSAO. Alpha-masked pixel art gains nothing from MSAA. |
| D-E | **Tonemapper `AcesFitted`** + Bevy `ColorGrading` (scalars) + our pre-tonemap grade pass (split tone, vignette, chromatic aberration, compat light shafts). Drop the LUT features at the end. | UE4 ACES filmic is what Octopath uses; analytic (no LUT) so `tonemapping_luts`/`ktx2`/`zstd_rust` can go (about −0.7 MB). Bevy's grading has no colour per range; split tone must be ours. |
| D-F | **All our post passes run before tonemapping**: DoF **before** bloom (`.before(bloom)`), grade after bloom (`.after(bloom).before(tonemapping)`) (critic: was DoF after bloom), and we do not use Bevy's effect stack (`Vignette`, `ChromaticAberration`) or `FullscreenMaterial` after tonemapping. | Bevy's `depth_of_field` and effect-stack systems are `pub(crate)` (`dof/mod.rs:764`, `effect_stack/mod.rs:243`), so we cannot order against them; two unordered post systems both ping-ponging the main texture garbled the frame before (see the old `DioramaPost` comment). `bevy::post_process::bloom::bloom` and `bevy::core_pipeline::tonemapping::tonemapping` are `pub` (verified), so (ours: DoF) → bloom → (ours: grade) → tonemapping → FXAA is orderable. (critic) DoF before bloom is UE4's/Octopath's order (research-octopath §7: "DoF → bloom → tonemap"): out-of-focus highlights become bokeh discs first and then bloom, instead of the bloom halo being blurred away. |
| D-G | **Overlay camera**: floating overlays (HP/construction/capture bars, brackets, labels, ribbons) render in a second camera (order 1, render layer 2, shared HDR target, `Tonemapping::None`), so they are not blurred, graded, vignetted or tonemapped. Ground overlays (selection ellipses, footprint fills) stay in the main camera. | RTS readability and exact UI colours under strong DoF + ACES. The sun's cascades are built only for views whose layers intersect the light's (`render/light.rs:1456-1460`), so the second camera adds no shadow pass. Gated by spike S3. |
| D-H | Lighting model: **one warm key (sun/moon) + hemispheric fill chosen by a place map ("zone": open vs enclosed) + a weak camera-side front fill on 3D models + a sprite emissive floor**; `GlobalAmbientLight` goes to `NONE` once every world material adds the HD-2D fill itself. | Octopath: shadow colour depends on place (olive/brown in forests and towns, blue in open areas and at night), ambient ≈ 15–30 % of the lit value, flat-lit sprites with an emissive floor. Bevy's ambient is one colour for everything. |
| D-I | **Sun stays in the north half of the sky** (shadows fall toward the camera, diagonally, like the JS game and Octopath) and swings east → west through the day; elevation 22–40° by day, 4–15° at golden hour. | Octopath: long diagonal shadows toward the viewer / lower-right. South-facing facades get the front fill instead of direct sun. |
| D-J | Sprite shadows: keep the vertical shadow-proxy quads, **yawed to face the sun azimuth** (not always south). | Proxies facing south become slivers when the sun is low in the east/west; facing the sun they always cast the full silhouette (`h·cot(elevation)` long). |
| D-K | **Custom GLB reader** (no `bevy_gltf`); **each GLB merged into one mesh**; textures packed into **one `texture_2d_array` per palette set** (neutral + 5 team colours); **one `PropMaterial` per palette set**; per-instance state in **`MeshTag`**; automatic instancing; no scene spawning. | The GLBs are uniform (u16 indices, POSITION/NORMAL/TEXCOORD_0, translation-only nodes, extras on `FX_*`), the merge/array bake needs raw access anyway, and it saves ~1 MB of wasm. Naive glTF scenes would cost 250–700 draws on WebGL2 (research-client §4.14). |
| D-L | Team colours: **load only the Blue/neutral GLBs and recolour on the CPU with `assets/Models/_lib/palettes.json`** (read via `include_str!`), gated by a byte-exact unit test against the shipped `_<Colour>.glb` textures; if the test fails, load the five files instead. | Saves about 28 MB raw (≈ 7 MB over the wire). |
| D-M | Scale: per-kind **fit-to-sprite scale computed at bake time** from the sprite's visible width and the chosen yaw, clamped to `[0.40, 0.70]` (pickups `[0.60, 0.85]`, tree stumps `[0.27, 0.40]`), models **front-aligned** to the sprite foot / footprint south edge (overhang goes north). | Keeps gameplay footprints and screen sizes while staying near the kit's 0.5 (1 texel ≈ 1 sprite px, outline ≈ 1 px). Yaw changes during review rescale automatically. |
| D-N | Grounding/AO: terrain vertex AO (exists) + per-vertex AO baked into models + a **contact-AO map** (models stamp soft footprints into a map texture the terrain shader reads) + **unit/sheep blob decals**; SSAO + contact shadows only on native Full (prepass). | SSAO/contact shadows need a depth prepass, impossible on WebGL2 and unverified on browser WebGPU; the baked path looks the same everywhere. |
| D-O | Point lights: unshadowed lamp pools everywhere (24 Compat / 48 Full), at the light's true position (no push toward the camera), **coloured VFX lights**; on Full the **2** strongest eligible VFX/fire lights get cube shadows. Compat: none. | Octopath shadows only VFX lights; WebGL2 allows one cube and it costs 6 extra passes. |
| D-P | Camera stays perspective FOV 30°, **pitch 45°** (unchanged). | RTS readability; the model fits and sprite basis are computed at 45°. A 40° test is out of scope. |
| D-Q | Volumetric sun shafts (`VolumetricFog`) on Full only at quality 2; Compat (and Full fallback) keeps screen-space shafts in our grade pass. | WebGPU-only in Bevy, no runtime guard. |

---

## 2. Backend strategy

### 2.1 Builds

| Build | Cargo | Output | Bevy backend | Tier |
|---|---|---|---|---|
| native dev | `cargo run -p ts-client -- ...` (default features) | — | Vulkan/DX12 | `Full` (+ prepass effects) |
| web WebGPU | `cargo build -p ts-client --lib --profile wasm-release --target wasm32-unknown-unknown --no-default-features --features webgpu` | `web/pkg-webgpu/ts_client{.js,_bg.wasm}` | `BROWSER_WEBGPU` | `Full` (no prepass effects) |
| web WebGL2 | same, default features (`webgl2`) | `web/pkg-webgl2/...` | `GL` | `Compat` |

`crates/client/Cargo.toml`: remove `"webgl2"` from the `bevy` feature list; add
`[features] default = ["webgl2"]`, `webgl2 = ["bevy/webgl2"]`, `webgpu = ["bevy/webgpu"]`. Native keeps `webgl2` on
(harmless: every Bevy WebGL2 cfg also requires `target_arch = "wasm32"`). `Cargo.lock` gains `termcolor` (expected).

`web/index.html` selection (inside the existing loader, before `fetchWasm`):

```js
const q = new URLSearchParams(location.search);
let gpu = false;
if (!q.has('gl')) {
  try { gpu = !!(navigator.gpu && await navigator.gpu.requestAdapter()); } catch (_) { gpu = false; }
}
if (q.has('gpu')) gpu = true;
const pkg = gpu ? './pkg-webgpu' : './pkg-webgl2';
// import(`${pkg}/ts_client.js`), fetchWasm(`${pkg}/ts_client_bg.wasm`) as today.
// If init() of the WebGPU build rejects, or the wasm aborts before the first frame: location.replace('?gl=1').
```

(critic) Details the loader must get right (today's `web/index.html` was read):

- `await init(...)` **rejects on success**: winit throws `Using exceptions for control flow` once the app runs (the
  current loader already treats that string as "running"). The WebGPU→WebGL2 fallback must **not** fire on it.
- A Bevy renderer failure (no device, pipeline validation error, panic) arrives as a window `error` event with
  `RuntimeError`/`unreachable`, not as an `init()` rejection. Fallback rule: if the WebGPU build is running, the boot
  screen has not been dismissed yet (canvas never sized), and either such an error arrives or 20 s pass, set
  `sessionStorage.ts_gl = 1` and `location.replace('?gl=1')`. The `?gl=1` / `sessionStorage` flag prevents a reload
  loop; after the first frame a crash shows today's Italian error message (no fallback: the match may be running).
- Order of checks: WebGPU adapter first; `hasWebGL2()` (and its Italian error) only on the WebGL2 path, and the error
  text is shown only if neither backend is available.
- `requestAdapter()` happens before the wasm download, so the progress bar starts after it (≤ 100 ms; acceptable).
- Serving: `ts-server` already serves any file under `web/` through `ServeDir` (`crates/server/src/main.rs:168`), so
  `web/pkg-webgpu/` and `web/pkg-webgl2/` need **no server change**; `.wasm` gets `application/wasm` from the
  extension (mime_guess), `.glb` gets `model/gltf-binary` and is compressed by `CompressionLayer` (only `image/*` is
  excluded). The server's header comment still says `pkg/*` (owner S6, doc-only, not in this plan's scope).
- `build-web.*` header comments and `.gitignore` (`/web/pkg` → `/web/pkg-*`) are updated by BUILD in B2;
  `docs/bevy-0.20-notes.md` still shows `./pkg/` (foundation's file: BUILD reports it to the lead).

Build time doubles (two fat-LTO links); `build-web.ps1 -Target webgl2|webgpu|both` (default `both`) lets developers
build one. Download per player is unchanged or smaller (WebGPU build is 1.6 MB smaller; WebGL2 build loses ~0.7 MB
when the LUT features go and gains nothing from glTF because we do not add `bevy_gltf`). Models add ≈ 11 MB raw /
≈ 3 MB compressed (Blue buildings + neutral set; the server's `CompressionLayer` compresses `/assets`).

### 2.2 `RenderTier` and `RenderCaps` (new `render/tier.rs`, module BUILD)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderTier { Full, Compat }

#[derive(Resource, Clone, Copy, Debug)]
pub struct RenderCaps {
    pub tier: RenderTier,
    pub prepass_effects: bool, // SSAO + ContactShadows: native Full only (false on WebGPU and Compat)
    pub volumetric: bool,      // VolumetricFog shafts: Full only
    pub cascades: usize,       // sun cascades: Full 2, Compat 1
    pub sun_map: u32,          // DirectionalLightShadowMap: native Full 4096, WebGPU 2048 (critic), Compat 2048
    pub point_shadows: usize,  // shadowed point lights: Full 2, Compat 0
    pub point_lights: usize,   // pooled point lights: Full 48, Compat 24
    pub depth_in_post: bool,   // DoF reads the real depth buffer (Compat: result of spike S1, a const)
    pub dof_taps: u32,         // gather taps at half res: Full 48, Compat 24
}
```

Default by compile target: `Compat` iff `cfg!(all(target_arch = "wasm32", not(feature = "webgpu")))`, else `Full`
(`prepass_effects = !cfg!(target_arch = "wasm32")`). Native override: `--tier full` (native defaults),
`--tier webgpu` (Full with `prepass_effects = false`), `--tier compat` (Compat values; the passes then run on
Vulkan/DX12, which tests our logic and shaders but not the WebGL2 driver). Inserted by `RenderTierPlugin`, added
first in `RenderPlugin`; every module reads `Res<RenderCaps>` and never uses `cfg!` for look decisions.

### 2.3 What runs where (final table)

| Element | Full (native) | Full (WebGPU) | Compat (WebGL2) |
|---|---|---|---|
| Tonemap | `AcesFitted` + `ColorGrading` | same | same |
| Bloom | Bevy `Bloom`, energy-conserving, wide | same | same (texture-per-mip fallback) |
| DoF | ours, real depth, 48 taps | ours, real depth, 48 taps | ours, 24 taps; real depth if S1 passes, else analytic ground-plane depth |
| Grade, vignette, chromatic aberration | ours (pre-tonemap) | same | same |
| Light shafts | `VolumetricFog` (quality 2) | `VolumetricFog` (quality 2) | screen-space shafts in grade pass |
| Distance haze | `DistanceFog` | same | same |
| Sun shadows | 2 cascades, 4096, `Gaussian` | 2 cascades, **2048** (critic), `Gaussian` | 1 cascade, 2048, `Hardware2x2` |
| Point lights | 48, 2 with shadows (512 cube) | same | 24, none shadowed |
| AO | vertex AO + contact map + blobs + **SSAO + ContactShadows** | vertex AO + contact map + blobs | same as WebGPU |
| AA | FXAA | FXAA | FXAA |
| Overlay camera | yes | yes | yes (S3) |

---

## 3. The Octopath look, element by element

All numbers are **starting values**; module LIGHT tunes them against the screenshot set (§9) and records the final
values in `render/light_keys.rs`. Units: "linear multiplier" = factor applied to the texture albedo before exposure,
calibrated so that `1.0` reproduces the art (current `EXPOSURE_LIT` convention: Bevy ambient `998·a`, sun `998π·s`).

### 3.1 Lighting equation (every world material: terrain, water, models, sprites)

```
colour = albedo · ( Sun · shadow · max(N·L, 0)                       // Bevy DirectionalLight (+cloud shadows in the map)
                  + Fill(zone, N) · ao                               // ours: hd2d_fill()
                  + Front(N)              [3D models only]           // ours: hd2d_front()
                  + Floor                 [sprites only] )           // ours: sprite emissive floor
       + Bevy point lights + emissive                                 // unchanged Bevy path
Fill(zone, N) = mix(ground_fill(zone), sky_fill(zone), 0.5 + 0.5·N.y)
sky_fill(zone)    = mix(sky_closed,    sky_open,    zone)            // zone 1 = open, 0 = enclosed
ground_fill(zone) = mix(ground_closed, ground_open, zone)
Front(N) = front_rgb · max(0, dot(N, normalize(0, 0.5, 0.866)))     // light from behind/above the camera
```

Implementation: each extension fragment calls Bevy's `apply_pbr_lighting` (sun, shadows, points; ambient = 0 after the
switch), then adds the HD-2D terms **before** `main_pass_post_lighting_processing` (so distance fog still applies).
The fill values are post-exposure multipliers (no `view.exposure` factor in our terms).

(critic) **SSAO must multiply our fill.** Bevy applies SSAO only to the indirect/ambient term
(`pbr_fragment.wesl:537-547` writes it into `pbr_input.diffuse_occlusion`, consumed only by the ambient/environment
terms of `apply_pbr_lighting`). Once `GlobalAmbientLight` is `NONE` (L7), SSAO would have **no visible effect**. Every
material that builds its `PbrInput` with `pbr_input_from_standard_material` therefore multiplies `Fill` and `Front` by
`pbr_input.diffuse_occlusion` as well (it is 1.0 when SSAO is off, so the code is the same on every tier).

### 3.2 Zone map ("where are we": olive/brown vs blue shadows)

(critic) Stored in the **R channel of one `GroundLightMap`** (`Rg8Unorm`, linear sampling, 4 texels per tile like the
contact AO in G, §3.6) instead of a separate zone texture: one texture binding (121/122) serves both terms in every
world material, which keeps terrain/water under the WebGL2 and browser-WebGPU per-stage texture limits (see §4.5
note). Zone content is computed at 1 texel per tile (288×192 on seed 7) and upsampled when written, built by LIGHT once per match
(`Mirror::generation`) from the map: `enclosed = clamp((trees_within_r3 + 2·cliff_wall_cells_within_r2) / 8, 0, 1)`,
`zone = 1 − enclosed`, then forced to 1 on sand/beach and water cells, then a 5×5 box blur. Trees come from the
mirror's tree nodes at match start (buildings are ignored in v1). At night both sets converge to navy (keys below).

### 3.3 Time-of-day keys (`render/light_keys.rs`, replaces the use of `DAY_KEYS` for lighting)

Phase timeline is the sim's (`ts_sim::defs::day_phase`): 0.00 dawn, 0.07–0.50 day, 0.60 golden, 0.67 dusk,
0.73–0.95 night. Colours are sRGB hex (convert with `Color::srgb_u8(..).to_linear()`); `L_lit` = linear multiplier of
sunlit flat ground (`Sun·sin(el) + Fill_up`); the sun intensity is solved from `L_lit`, the elevation and the fill.

| Key | phase | key light colour | elev | azimuth (° from north, + = east) | `L_lit` | fill: sky open / ground open | fill: sky closed / ground closed | sprite floor `k` | front fill | haze (fog colour) | split tone: shadows / highlights (strength) | post saturation | vignette corner factor | bloom |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| dawn | 0.00 | `#FFB98A` | 8° | +75 | 1.00 | `#8E8FB8`×0.20 / `#9C8A7A`×0.12 | `#6E6458`×0.16 / `#5A4A3A`×0.10 | 0.24 | `#FFD8B8`×0.30 | `#E8C8B8` | `#4E5A80` / `#FFD0A8` (0.20/0.12) | 0.88 | 0.24 | 0.18 |
| morning | 0.07 | `#FFE2B0` | 22° | +55 | 1.25 | `#9DB4D6`×0.21 / `#A89870`×0.12 | `#8C8A5E`×0.17 / `#6E5A3C`×0.10 | 0.20 | `#FFE8C8`×0.30 | `#D9D2B8` | `#5A6478` / `#FFE6C0` (0.15/0.10) | 0.86 | 0.25 | 0.15 |
| noon | 0.28 | `#FFE8BE` | 40° | −10 | 1.25 | same as morning | same as morning | 0.20 | same | `#DCD6BE` | same | 0.86 | 0.25 | 0.15 |
| afternoon | 0.50 | `#FFD9A0` | 24° | −45 | 1.20 | `#A0AECC`×0.20 / `#A88E68`×0.12 | `#8A7E52`×0.17 / `#6A5436`×0.10 | 0.20 | `#FFE0B8`×0.30 | `#E0CFAE` | `#58607A` / `#FFDDB0` (0.16/0.12) | 0.87 | 0.25 | 0.16 |
| golden | 0.60 | `#FFB060` | 12° | −62 | 1.10 | `#B49AA0`×0.18 / `#A07858`×0.11 | `#7A5E3E`×0.15 / `#5E4430`×0.09 | 0.22 | `#FFC890`×0.32 | `#E8B888` | `#4E4A6A` / `#FFC890` (0.20/0.18) | 0.90 | 0.22 | 0.20 |
| dusk | 0.67 | `#FF8A5C` | 4° | −72 | 0.70 | `#6E6A9A`×0.20 / `#5E4E5E`×0.12 | `#4E4048`×0.16 / `#3E3038`×0.10 | 0.26 | `#FFB080`×0.25 | `#8A6E8A` | `#3A3A66` / `#FFB080` (0.25/0.15) | 0.85 | 0.18 | 0.22 |
| night | 0.73–0.95 | moon `#9DB8FF` | 35° | −30 | 0.35 | `#22305A`×0.07 / `#1A2238`×0.04 | `#1E2438`×0.06 / `#161A28`×0.04 | 0.30 (tint `#8FA0D8`) | `#8FA0D8`×0.10 | `#141C38` | `#10183A` / `#FFD7A0` (0.30/0.10) | 0.80 | 0.15 | 0.28 |

- Sun/moon crossfade: sun intensity → 0 at phase 0.705 and moon intensity rises 0.705 → 0.74 (reverse at 0.95 →
  0.99); the light's **direction** is interpolated only while its intensity is below 2 % (no visible jump). The
  directional light keeps `shadow_maps_enabled` at night (moon shadows).
- `to_sun = (sin az·cos el, sin el, −cos az·cos el)`; the `DirectionalLight` transform looks along `−to_sun`
  centred on the camera focus (as today).
- Readability: the sprite floor `k` (Octopath's "emissive vs lit ratio") guarantees units in shadow or at night keep
  ≥ 20 % of their daylight display brightness (checked by test, L6).
- Unit tests in `light_keys.rs` (port Bevy's `AcesFitted` from `bevy_core_pipeline/src/tonemapping/tonemapping_shared.wesl`
  to Rust, then sRGB-encode):
  - **L1**: for albedo 0.35 (grass-like), `display(L_lit)/display(Fill_up)` ≥ 3.0 for every day/golden key, and the
    fill is 12–22 % of `L_lit` (linear).
  - **L6**: sprite display at night in shadow (`Fill_up + k`) ≥ 0.20 × sprite display at noon in sun.
  - continuity: sampling phase every 0.001, no colour channel jumps > 0.03 linear and no direction jump > 3° while
    the light is above 2 % intensity.
  - shadow length at noon: `cot(40°) = 1.19` (1–2× sprite height, L3).

### 3.4 Sprites among models (module SPRITES)

- Sprites stay billboards with **up normals** (lit exactly like the ground they stand on, so they read as paper
  cut-outs under the same sun) and receive model shadows at their world position.
- New `SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteExt>` for flavours `Lit`, `LitFlat`, `Translucent`
  (and the `Shadow` proxies, which share `Lit`): adds `Fill(zone, up)` and `Floor = k · floor_tint` (from the uniform).
  No normal maps, no rim light.
- Point lights are placed 0.5 world units above their source (LIGHT), so up-normal sprites near a fire get a strong
  `N·L` and turn warm (L5/L6).
- Shadow casting: the existing vertical proxies (`Flavor::Shadow`, alpha-mask cut-out, shadow-only render layer 1),
  **yawed to face the sun azimuth** (`Hd2dLight.sun_dir`), bottom edge 1 sprite px below the foot so the shadow
  touches the feet (L3). Trees keep leaf-cluster holes (alpha test).
- Contact blobs: a soft ellipse (2:1, width = 0.9 × the unit's hit half-width × 2) under every unit and sheep,
  `Translucent` dark decal, alpha 0.18 by day → 0.40 at night (Live A Live's per-map blob strength).
- Units near walls: the billboard lean (13.5°) can push a sprite top into a model wall within 0.24 tiles; use the
  existing `pull` (0.15–0.3 toward the camera) for units whose foot is within 0.5 tiles of a building footprint.
- (critic) **The user's 2D list also fixes how 2D things are presented** (USER-INPUT "In 2D"); the plan previously
  left them "unchanged". Today trees, bushes, grass and flat props are all upright billboards (`LitFlat` for the
  `FLAT_PROPS`). Required:
  - Trees and bushes: vertical billboards (unchanged). "Animazione al vento" is already provided by their 8-frame sway
    flipbooks (`Bushe*.png`, tree sheets); the shadow proxy uses the same frame, so the silhouette shadow sways too.
    No vertex wind is added.
  - **Ground decals** (horizontal quads at `ground_y + 0.002`, depth-tested, `LitFlat`, no shadow): puddle, pebbles,
    lilypads (at `WATER_Y + 0.002`), clover, flowers / flowers_red / flowers_blue / flowers_white. The quad's ground
    depth is the sprite height × `1/sin(45°)` so the art keeps its on-screen proportions at pitch 45°. They then
    receive model and unit shadows correctly and focus/blur with the ground in the DoF.
  - **Crossed quads** (two vertical quads at yaw ±30°, each widened by `1/cos 30°` so each projects to the sprite
    width, the second one mirrored in X so the copies do not coincide; alpha mask; cast silhouette shadows): grass,
    tall_grass, ferns, reeds, mushrooms. Pumpkins (no GLB) stay an upright billboard.
  - Painter API: `SpriteOpts { mode: Upright | Decal | Crossed, .. }` (SPRITES-internal). Gallery row (6) shows each
    kind in its mode next to the old billboard for the user's review (open question 6).

### 3.5 Shadows

| Item | Full | Compat |
|---|---|---|
| Sun map / cascades | 4096 native, 2048 WebGPU (critic: a 2-layer 4096² `Depth32Float` array is 128 MB of VRAM in a browser tab; 2048 still gives ≈ 1.6 shadow texels per sprite px in cascade 0) / 2 (`first_cascade_far_bound = 1.05·z_focus`, `maximum_distance = 2.4·rig.distance()`, overlap 0.2) | 2048 / 1 (`maximum_distance = 2.2·rig.distance()`) |
| Filtering (`ShadowFilteringMethod` on the camera) | `Gaussian` (≈ 1.5–2 px penumbra at zoom 1) | `Hardware2x2` (sharper and cheaper at 2048) |
| Biases (start) | `shadow_depth_bias 0.02`, `shadow_normal_bias 0.9` | `0.03` / `1.2` (today's) |
| Casters | terrain, models (incl. outline hull), sprite proxies, cloud quads, crossed-quad vegetation | same |
| Non-casters (critic) | every model instance whose `MeshTag` mode ≠ 0 (placement ghosts, construction remainder, depleted nodes, dying buildings) carries `NotShadowCaster`: a screen-door dither evaluated in a shadow view would cast a speckled shadow. The construction site's solid (mode 0, clipped) half keeps casting. Ground decals do not cast. | same |
| Point-light shadows | 2 cubes, `PointLightShadowMap { size: 512 }`, only `LightSrc.shadow` sources (burning buildings, explosions, campfires at night) nearest the screen centre, 0.5 s hysteresis | none |

Acceptance: no acne or peter-panning on the gallery close-up (V13/V14), thin posts (fence, signpost, palisade
stakes) keep a continuous shadow at zoom 1.

### 3.6 Ambient occlusion and grounding

1. Terrain vertex AO (exists, `terrain_mesh`): TERRAIN routes it to the fill term (`fill·ao`) and 30 % of the sun term.
2. Models: per-vertex AO baked by MODELS: `ao = mix(0.55, 1.0, smoothstep(0.0, 0.6 m, y_local))`, × 0.7 for faces
   with `N.y < −0.3`; stored in the vertex data, applied to fill and front fill.
3. **Contact-AO map** (critic: now the G channel of LIGHT's `GroundLightMap`, see §3.2/§7; MODELS publishes
   `ContactAoStamps`): 4 texels per tile (fewer if the map would exceed 2048 texels), white = no occlusion. Each static
   or building model stamps its footprint OBB (XZ) expanded by 0.25 tile with a smooth falloff to 0.55 at the edge
   contact line; rebuilt when the stamp list changes (whole re-upload, ≤ 1 per second). TERRAIN multiplies fill by
   it and the sun term by `mix(1, ao, 0.35)`. (critic) **Only instances that are currently drawn stamp** (own
   buildings, visible enemy buildings, remembered ghosts, visible-or-explored decor by the same rule as their
   `Visibility`): otherwise a new enemy building in explored-but-not-visible fog would darken the terrain and leak
   its position.
4. Unit/sheep blobs (§3.4).
5. Native Full only: `ScreenSpaceAmbientOcclusion { quality_level: Medium, .. }` + `ContactShadows` on the camera and
   `contact_shadows_enabled` on the sun (both need `DepthPrepass`/`NormalPrepass`, inserted by LIGHT).
   (critic) Consequences: (a) SSAO reaches our fill only through `pbr_input.diffuse_occlusion` (§3.1); (b) with
   `NormalPrepass` every custom `prepass_fragment_shader` (`prop.wesl`) must write `FragmentOutput.normal` under
   `@if(NORMAL_PREPASS)`; (c) up-normal billboards in the normal prepass make SSAO treat a standing unit as flat
   ground (dark halos around units/trees are likely): check V01 native, and if halos show, `SpriteExt::enable_prepass()
   -> false` (sprites then stay out of SSAO/contact-shadow input but still cast sun shadows; DoF reads the main depth
   buffer, so focus is unaffected).

### 3.7 Post chain (module LIGHT; order is exact)

```
MainPass → [Full: volumetric fog] → hd2d_dof (ours) → bloom (Bevy) → hd2d_grade (ours) → tonemapping (Bevy, AcesFitted
+ ColorGrading) → fxaa (Bevy) → upscaling → overlay camera (order 1, layer 2, Tonemapping::None, no post) → UI
```

(critic: DoF moved before bloom, D-F.) Our two systems:
`hd2d_dof.in_set(Core3dSystems::PostProcess).before(bevy::post_process::bloom::bloom)`,
`hd2d_grade.in_set(Core3dSystems::PostProcess).after(bevy::post_process::bloom::bloom).before(bevy::core_pipeline::tonemapping::tonemapping)`
(hand-written render systems, the
`examples/shader_advanced/custom_post_processing.rs` pattern, `view_target.post_process_write()` ping-pong). The camera
carries **no** Bevy `DepthOfField`, `Vignette`, `ChromaticAberration`, `TemporalAntiAliasing` or `FullscreenMaterial`
post components. `light_post.wesl` / `DioramaPost` are deleted when the grade pass lands.

**Bloom** (`Bloom` on the camera): `composite_mode: EnergyConserving`, no threshold, `intensity` per key (0.15 day →
0.28 night), `low_frequency_boost 0.8`, `low_frequency_boost_curvature 0.95`, `high_pass_frequency 1.0`,
`max_mip_dimension 512` (256 at quality 1). HDR sources that must bloom: flames ×3–6, sparkles ×5, motes ×2–4, water
glints ×3, gold `PaletteGlow` and monastery `T_mint_glow` emissive (rescaled, §4.5).

**DoF** (`render/post_dof.rs`, `shaders/dof.wesl`): signed circle of confusion from view depth `z` and focus depth
`z_f` (relative distance `r = (z − z_f)/z_f`, so the profile is identical at every zoom):

```
far  (r >  Rf): coc =  Cf · smoothstep(Rf, Rf + Tf,  r)          Rf = 0.10, Tf = 0.25, Cf =  8 px
near (r < −Rn): coc = −Cn · smoothstep(Rn, Rn + Tn, −r)          Rn = 0.085, Tn = 0.12, Cn = 16 px  (clamp |coc| ≤ 24)
px values are at 1080 rows; scale by viewport_height / 1080.
```

On flat ground at 45° pitch / 30° FOV this gives: rows 32–68 % of the screen sharp (C2), 16 px at the bottom edge
and 8 px at the top edge (C4, near > far), and standing objects blur along their real depth (C3). `z_f` = view depth
of the terrain hit of the screen-centre ray (`render::camera::ray_ground_hit`), eased with a 0.25 s time constant.
Passes (half resolution, `TextureCache`): (1) CoC + downsample (RGBA16F: premultiplied colour, signed CoC in alpha,
reading depth); (2) near-CoC tile max (1/8 res, 3×3 dilation) so near blur spreads over sharp background;
(3) golden-angle disc gather (`RenderCaps::dof_taps`), unweighted (no Karis weighting, which would suppress bokeh) so
bright HDR highlights spread into round discs (C5), with the input clamped to 16 to avoid single-pixel fireflies; (4) full-res composite `mix(sharp, blur, smoothstep(0.5, 1.5, |coc|))`.
Depth source by shader def: `DEPTH_TEXTURE` (Full: `texture_depth_2d`; Compat after S1: `texture_2d<f32>` unfilterable
via `ViewDepthStencilTexture`, `Camera3d::depth_texture_usages |= TEXTURE_BINDING`) or `DEPTH_ANALYTIC` (Compat if S1
fails: depth of the `y = ground_y(focus)` plane along the pixel ray; C3 then only holds for the ground). A Rust port
`fn coc(r: f32) -> f32` lives next to the system with a unit test of the screen-row profile above. `--dof off`
disables the pass (A/B metric).

**Grade** (`render/post_grade.rs`, `shaders/grade.wesl`, HDR, pre-tonemap): (1) split tone: `c *= mix(shadow_tint,
highlight_tint, smoothstep(0.05, 0.6, luma(c)))`, tints normalised to luma 1 and blended by their key strength;
(2) vignette: `c *= mix(1, corner_k, smoothstep(0.35, 1.0, ρ))`, ρ = aspect-corrected radius (1 at the corners),
plus saturation × (1 + 0.15·vignette) so dark corners keep the scene hue (P3); (3) chromatic aberration: radial RGB
offset `0.0015·ρ²` of the screen width (3 taps), off at quality 1; (4) Compat (and Full when volumetrics are off):
the existing 5 drifting screen-space sun shafts, driven by the sun azimuth and `(1 − night)`, additive in HDR.

**Tonemapping/grading**: `Tonemapping::AcesFitted`; `ColorGrading { global: { post_saturation: key value,
exposure: 0, temperature: 0, tint: 0 }, midtones: { contrast: 1.05 }, .. }` (colour casts come from lights and the
split tone, never twice).

**FXAA**: `Fxaa::default()`; raise `edge_threshold`/`edge_threshold_min` to `Sensitivity::High` if C2 fails
(softened pixel art).

**Overlay camera** (`render/post.rs`): child entity of the `RtsCamera` with `Transform::IDENTITY`, same `Projection`,
`Camera { order: 1, clear_color: ClearColorConfig::None, .. }`, `Camera3d` clearing depth, `Hdr`, `Msaa::Off`,
`Tonemapping::None`, `RenderLayers::layer(OVERLAY_LAYER)` (= 2), no bloom/fog/post. It must not carry `RtsCamera`
(every `RtsCamera` query uses `single()`). It becomes bevy_ui's default camera (highest order); check the UI is
unchanged. (critic) Also `ClusterConfig::None` (`bevy_light/src/cluster/mod.rs:107-109`): otherwise the second view
re-runs point-light clustering every frame, which is CPU clustering on WebGL2. Facts verified for S3: the depth
texture is cached per `(target, msaa)` (`bevy_core_pipeline/src/core_3d/mod.rs:700`), so both cameras share one depth buffer; the overlay
camera's depth clear happens after the main camera's whole post chain (DoF has already read it). Sun cascades are
only allocated for views whose `RenderLayers` intersect the light's (`bevy_pbr/src/render/light.rs:1456-1460`), so
the sun must keep the default layers 0|1 (proxies on layer 1), never 2.

**Distance haze** (`sky.rs`, TERRAIN): `DistanceFog` colour = key haze, `directional_light_color` = key light colour
× 0.25·(1 − night), `FogFalloff::Linear { start: 1.05·d, end: 3.2·d }`, max alpha 0.45 day / 0.6 night (d = camera
distance).

**Volumetric shafts** (Full, quality 2): `VolumetricFog { step_count: 16, ambient_intensity: 0, .. }` on the camera,
`VolumetricLight` on the sun, one `FogVolume` box following the focus (`scale = (1.6·view_w, 8, 1.6·view_h)`),
`density_factor 0.04`, `scattering 0.35`, `scattering_asymmetry 0.6`, intensity × `(1 − night)` and × 1.5 at golden
hour. Dropped (screen-space shafts instead) if it costs > 2 ms on the dev GPU at 1080p or reads as noise (P6).

### 3.8 Lights

- `LightSrc` gains `color: Vec3` (linear; default warm `(1.0, 0.72, 0.42)`) and `shadow: bool`.
- Placement at the real source + `0.5·Y` (sockets for models; flames for FX); **remove `basis.toward·0.4`**.
- Intensity `∝ power_eff · (0.15 + 0.85·night)` (pools are visible in shaded areas by day, L5); range = `r/64·1.1`
  with campfire `r = 200` px (3.1 tiles), shrine candle 120, forge 220, owned capture point 160, burning building
  `120 + 30·w`.
- VFX lights (SPRITES pushes them): explosions orange `(1.0, 0.55, 0.25)` 0.6 s, heals pale green `(0.6, 1.0, 0.7)`
  0.5 s, building fires flickering warm with `shadow = true`.
- Night halos (`draw_halos`): (critic) **off whenever `Bloom` is on** (quality 1 and 2); they are a JS-pipeline
  stand-in for bloom and Octopath has no sprite halos (research-octopath §4 "Rim light: none… bloom halation
  instead"). Kept only at quality 0 (no bloom), alpha unchanged.
- (critic) Light candidates follow the fog rule of their host (as today for decor lights): socket lights of a model
  whose `Visibility` is hidden are not pushed, so a campfire in unexplored fog never lights the black area.

### 3.9 Ambient motes, mist, water (SPRITES / TERRAIN)

- Motes (`render/fx_ambient.rs`): by day ≤ 30 dust specks in sunlit view, 1–2 px, `Emissive` HDR ×2; at night
  ≤ 25 fireflies near trees and water, yellow-green, ×4, blinking; embers rising from fire sockets ×3. Deterministic
  from `WorldClock`, frozen when paused. They turn into bokeh discs out of focus (V2).
- Water (`water.wesl`): darker, mostly opaque base per key, pixel-snapped HDR glints along the sun/moon reflection
  (×3, bloom), foam unchanged, HD-2D fill; water rocks lose their 2D ripple, replaced by SPRITES' animated ring decal
  at `WATER_Y + 0.004` (16 frames, 10 fps, per-rock phase) (W1).
- Mist cards and lens flare: out of scope (the sun is never on screen at 45° pitch).

---

## 4. Model integration architecture (module MODELS unless noted)

### 4.1 Coverage

3D (GLB): every row of research-client §3.2–§3.7 marked 3D: 13 coloured building kinds × 5 colours (critic: was "14";
`BuildingKind` has 14 values, one of them `Wall`), palisade (`Wall.glb`,
auto-tiled per §3.3), 5 capture points (incl. Outpost, the user's "Avamposto", which is a `PointKind` with one neutral
GLB), gold stages 1–6 + big, stone 1–3 + big, tree stumps 1–4 (felled trees), rocks
1–4, water rocks 1–4, map chests and opened chests, loot pickups (gold/wood/meat/stone), every non-vegetation
`PropKind` with a GLB except puddle/pebbles (33 of the 48 `PropKind`s, incl. `Chest`, which has 0 decor instances on seed 7; the other 15 are vegetation, dead tree, pumpkins, puddle, pebbles) (barrel … sticks,
including `scarecrow`, `stump`, `fallen_log`, `logs`, `sticks`, `campfire`, `windmill`, `dock`, `boat`, `shipwreck`,
`wagon_wreck`, `ruin_*`, `menhir`, `obelisk`, `grave`, `shrine`, `statue`, `column`, `stone_circle`, `boulder`,
`beehive`, `hay`, `well`, `tent`, `cart`, `crate`, `barrel`, `signpost`, `fence`, `bones`, `chest_open`).

2D (unchanged sprites): units, sheep, ducks, live trees, bushes, dead trees, all vegetation props, **pumpkins (no
GLB)**, **puddle and pebbles (user wants them flat)**, clouds, all FX/projectiles (incl. the catapult rock), damage
fires, socket flames/sparkles/smoke, overlays, UI thumbnails. `Nature/tree*` and `Resources/tool*` are never loaded.
(critic) The 2D kinds get the user's presentation modes (upright / crossed quads / ground decals, §3.4).

Terrain and natural architecture (user's first 3D line: island blocks, terraces, cliff walls, stairs): already 3D
voxel chunks (TERRAIN); the sim has no bridges, so there is nothing to model (critic: stated explicitly so the user
sees the line was not forgotten).

Fail-soft: if a kind's GLB fails to load or bake, `ModelLibrary::covers(kind)` stays false and the sprite path draws
it as today (`warn!` once). The sprite code for migrated kinds is therefore **kept**, gated by `covers()`.

### 4.2 Files

| File (all new) | Content |
|---|---|
| `render/models.rs` | `ModelsPlugin`, `ModelKind`, `ModelLibrary` + public API (§7), loading state machine, `PropMaterial` type alias + `MaterialPlugin`, `Hd2dLitPlugin::<PropMaterial>` registration |
| `render/models_table.rs` | data only: one row per `ModelKind`: GLB path (Blue or neutral), `coloured`, `yaw_deg` (per variant), `fit_sprite_w_px` or fixed scale, scale clamp, footprint anchor rule, light/sockets overrides |
| `render/models_glb.rs` | GLB reader + `GlbBytes` asset + `GlbBytesLoader` (extension `glb`) |
| `render/models_bake.rs` | merge, palette sets, recolour, texture arrays + CPU mips, vertex packing, AO, OBB, `front_z`, `top_px`, fire anchors, sockets, parts |
| `render/models_world.rs` | entity sync for every kind, parts rotation, socket requests, light candidates, pick hits, despawn |
| `render/models_contact.rs` | `ContactAoStamps` (drawn footprints only; LIGHT rasterises them into `GroundLightMap.g`, critic) |
| `render/models_gallery.rs` | `--gallery` stage |
| `render/shaders/prop.wesl` | `PropMaterial` forward + prepass fragment (and vertex if S2 requires it) |

### 4.3 Loading

- Fetch bytes with `asset_server.load::<GlbBytes>("Models/<path>.glb")` (asset root = `assets/`; native from disk, web
  from `GET /assets/Models/...`). Start at `Startup`, in parallel with the sprite atlas.
- Parse: 12-byte header, JSON chunk (`serde_json`), BIN chunk; read accessors (only `u16` SCALAR indices and `f32`
  VEC3/VEC2 attributes, tightly packed, mode 4); nodes (`name`, `translation`, `mesh`, `extras`); materials
  (`baseColorTexture.index`, `emissiveFactor`); images (embedded PNG via `bufferView`), decoded with
  `Image::from_buffer(.., ImageType::Extension("png"), ..)`. Anything outside this subset → `Err` → kind not covered.
- Native unit test (`models_glb.rs`): parse every GLB the table references directly from
  `CARGO_MANIFEST_DIR/../../assets/Models` and assert the subset, node naming (`body`, `part_*`, `FX_*`), and the
  triangle counts listed in `assets/Models/budget.md`.
- Loading progress: `ModelLibrary::progress() -> (done, total)` (GLBs fetched + baked); the loading screen (SPRITES,
  `assets.rs`) shows `Caricamento modelli {n}/{m}` after the sprites and does not leave loading before
  `ModelLibrary::ready()` (or a 20 s timeout → fail-soft with sprites).
- Bake budget: ≤ 1.5 s total in wasm on a desktop browser (it runs during the loading screen; spread over frames,
  ≤ 8 ms of work per frame).

### 4.4 Bake

1. **Merge** all `body` primitives into one `Mesh` per model (`RenderAssetUsages::RENDER_WORLD`). `part_*` nodes
   become separate meshes with their pivot (node translation) and axis from the table (`sails` Z, `saw` Z, `gear` X).
2. **Palette sets**: `Neutral` (every non-coloured model) and `Blue/Black/Purple/Red/Yellow` (building textures).
   Each set is a `texture_2d_array`, 64×64 layers, every source texture placed at the layer origin; palettes
   (≤ 16 px wide) packed by rows into shared layers. Layer count must stay `< 256` and not a multiple of 6
   (`terrain_atlas::gl_safe_layers`). Coloured sets are built from the Blue textures with the `palettes.json` map
   (`include_str!("../../../../assets/Models/_lib/palettes.json")`, "core" + "extra" pairs, exact RGB match).
   Native test: for every coloured building and colour, recoloured Blue texture == decoded texture of the shipped
   `<K>_<Colour>.glb` (RGBA byte-equal). If it fails, the table switches that building to "load 5 files".
3. **CPU mips** like `terrain_atlas::rgba_mips`; sampler: nearest mag, linear min, linear mip (trilinear on
   minification only), address `ClampToEdge` (wrapping is done in the shader).
   (critic) Mip bleeding: the embedded textures are mostly **not powers of two** (measured over the GLBs: 32×32 ×171,
   16×16 ×133, 32×64 ×117, 24×32 ×75, 40×30 ×35, 44×32, 48×32, 37×37, 21×20 …) and the palettes are N×1 strips
   (1×1 … 16×1). A tile placed at the layer origin with empty texels around it, or palettes packed row under row,
   bleed into each other from mip 1 on (dark seams on wrapped planks/roofs, wrong flat colours and outline colour
   at zoom 0.4). Rules: (a) each tile's layer is filled **periodically** with the tile (texel `(x mod w, y mod h)`)
   before the mips are built, and the shader clamps the LOD to `max(0, log2(min(w, h)) − 2)`; (b) palette fragments
   (tile `h ≤ 2`) are read with `textureLoad` at mip 0 (exact, unfiltered: flat colours need no mips); palettes may
   still share layers, packed by rows.
4. **Vertex packing**: `UV_0` = original UV (may exceed [0,1]); `UV_1 = (layer, packed tile size w + 256·h in texels)`;
   `COLOR = (ao, y_norm = y_local / H, emissive_flag, hull_flag)` (hull = faces sampling the palette's outline
   texel). The fragment shader overwrites `base_color` (it must not use Bevy's vertex-colour multiply).
   (critic) Never call `Mesh::compress_*` on these meshes: `UV_1` carries integers (layer, packed size) and
   compressed UVs are quantised (`MeshAttributeCompressionFlags`, off by default for `Mesh::new`).
5. **Placement data per (kind, variant)**: yaw from the table; scale `s = clamp((fit_w_px/64) / projected_width(yaw),
   lo, hi)` where `projected_width` projects every vertex with the game camera (pitch 45°, yaw 0, orthographic
   approximation) like research-client §2; `front_z = zmax(yaw)·s`; `H` = model height · s; `top_px` = projected screen
   height in sprite px; local OBB (AABB × s, yaw); **fire anchors**: 16 vertices with
   `dot(N, normalize(0, 0.7, 0.7)) > 0.3`, spread over the X range deterministically; sockets (`FX_*` extras: kind,
   frames, fps, `height_m`) transformed to scaled/yawed offsets.
6. **Emissive**: layers from materials with `emissiveFactor > 0` (`PaletteGlow`, `T_mint_glow`) get the emissive flag;
   the shader emits `albedo · 2.5` (HDR, blooms) — about the ×1000 rescale of research-client §4.11 in our units.

Scale/yaw starting table = research-client §3.1 with these decisions (all reviewed in the gallery, user may override):
House: `s` fit at 90° clamped (≈ 0.43) for all three variants, yaw by variant `[−35°, −20°, +90°]`; crate yaw 0
(`s ≈ 0.46`), well yaw 0 (`≈ 0.56`); fallen_log, boat, shipwreck yaw +90°; cart, sticks, logs, hay, dock,
wagon_wreck keep −35°; tree stumps fit (≈ 0.35, D4); Monastery 0.70 and Outpost 0.70 (clamp max; flagged to the user);
everything else the research "scale s" column. Placement origin = `(foot.x/64, ground_y, foot.y/64 − front_z)`; for
buildings the foot is the footprint's bottom-centre; capture points `((cx+1)·64, (cy+2)·64 − 4)`; big deposits
`((cx+1)·64, (cy+2)·64 − 6)`; small gold `y + 18`; small stone `y + 26`; decor `(x, y)`; chests `y + 8`. Never use
negative scale (it flips the winding and breaks the backface-culled outline).

### 4.5 `PropMaterial = ExtendedMaterial<StandardMaterial, PropExt>`

Base: `perceptual_roughness 1`, `metallic 0`, `reflectance 0`, `cull_mode Some(Back)` (outline hull), `fog_enabled`,
`alpha_mode Mask(0.5)` (so the prepass/shadow runs our fragment and can discard), `unlit = !Hd2dLight.lit`.
Six assets (one per palette set). Bindings: 100 uniform `PropParams { map_size: Vec4 (w, h, fog_on, time), fog_color:
Vec4, misc: Vec4, hd2d: Hd2dLight }` (critic: the HD-2D uniform is the **last member of the binding-100 struct**, not
a separate binding 120, §7); 101/102 texture array + sampler; 103/104 `FogTexture` + sampler; 121/122
`GroundLightMap` (§7).

(critic) Binding budget, why: on WebGL2 every `var<uniform>` is a GL uniform block and the fragment stage may only
have 12 active ones on the minimum (ANGLE/D3D11 class) devices; Bevy's mesh view group alone declares up to 9
uniform blocks (`mesh_view_bindings.wesl`: view, lights, 3 cluster buffers, globals, light_probes, fog,
visibility_ranges), plus the mesh uniform and the base `StandardMaterial` uniform. A second extension block (120)
would be the 13th. `AsBindGroup` merges every field tagged `#[uniform(100)]` into one block
(`bind_group.rs:254`; `TerrainExt` already does this), so the HD-2D data costs no extra block. Likewise sampled
textures: browser WebGPU's default is 16 per stage and the pipeline layout counts declared (not used) bindings, so
zone + contact AO share one texture. Spike S2 checks both on the real pipelines.

`MeshTag` (u32) per instance, decoded in WESL with `mesh_functions::get_tag(in.instance_index)`:

| bits | field |
|---|---|
| 0–1 | mode: 0 solid, 1 dither ghost (construction remainder, depleted node, dying), 2 placement ghost valid, 3 placement ghost invalid |
| 2–9 | value8: mode 0 → construction progress (255 = complete, no clip); mode 1 → dither coverage; modes 2/3 unused |
| 10–13 | highlight (0–15): selection/hover tint + damage flash |
| 14 | invert clip (mode 1: keep only fragments **above** the plane: the unbuilt remainder) |
| 15–24 | `H` in 1/64 world units (clip height) |
| 25–31 | reserved, 0 |

Fragment (forward and prepass): `uv_t = fract(uv0)·tile/64` sampled with `textureSampleGrad` (derivatives of the
unwrapped UV) → albedo; fog: `s = fog(world.xz/map)`; `s > 0.97` → `discard` (also in prepass: no silhouette, no
shadow leak, R5); clip: `y_local = world.y − world_from_local[3].y`, plane `= progress/255·H`; mode 1/2/3: 4×4 Bayer
screen-door at `coverage` (mode 2/3: 0.65), colour × green `(0.55, 1.0, 0.6)` / red `(1.0, 0.45, 0.4)` + emissive
0.25 so ghosts read at night; forward only: `apply_pbr_lighting` + `hd2d_fill·ao` + `hd2d_front·ao` + emissive layers
+ highlight `+ albedo·0.08·h`; then terrain-identical fog-of-war tint for explored-not-visible; then
`main_pass_post_lighting_processing`. Every instance with mode ≠ 0 carries `NotShadowCaster` (critic: was "ghost
instances" only; see §3.5). Prepass fragment: same discards; under `@if(NORMAL_PREPASS)` it writes the world normal
(native Full only, §3.6).

If spike S2 shows `instance_index`/`get_world_from_local` unavailable in the prepass or on WebGL2: construction sites,
ghosts and dying buildings (≤ 40 entities) use per-entity material clones with the same fields in `PropParams.misc`
instead of the tag (the static/neutral bulk still batches).

### 4.6 Entity sync (`models_world.rs`, runs in `SpriteSystems::Draw`, after `begin_frame`, before `DrawStage::Late`)

One entity per instance: `Mesh3d(merged) + MeshMaterial3d(set material) + Transform (origin, yaw) + MeshTag +
ModelInstance + Visibility`; parts are children. Everything despawned `OnExit(AppState::InGame)`.

| Source | Spawn / update rule |
|---|---|
| `map.decor` (props, rocks, water rocks) | once per `Mirror::generation`; never updated; `Visibility` by `Fog::knows` at 5 Hz |
| capture points (`GenPoint`) | once per generation; light candidate when owned; pennant stays 2D (SPRITES) at `top_px` |
| gold/stone nodes | spawn per node; on `node_amounts` change swap the `Mesh3d` handle (stage); depleted → mode 1, coverage 0.45 |
| tree stumps | spawn when a tree node's amount becomes 0, despawn when it regrows (variant `tree.variant % 4`) |
| buildings (`mirror.view.buildings` + remembered `ghosts`) | spawn on new id, despawn on removal (see dying); colour = `color_of(mirror, faction)`; `!done` → construction pair (solid mode 0 + remainder mode 1 inverted, coverage 0.3; palisades: coverage `0.35 + 0.65·prog`); `Ghost::moving` → hidden; visibility rule `own ∥ remembered ∥ fog.knows(fp.x, fp.y − 20)` |
| palisades | `Wall.glb` per cell, shape from the 4 neighbours (research-client §3.3: front yaw 0, vertical yaw 90, corner both); re-evaluated when the building set changes |
| pickups | map chests, loot (bob `Transform.y += lift/64`, blink = `Visibility` toggle); catapult rock stays 2D |
| event props (`EventProps`, `chest_open`) | spawn once per event, permanent |
| placement ghost (`Ghost` resource, read-only) | pool of entities for `kind` + `chain` cells, own colour, `ghost.variant` for houses, mode 2/3 |
| dying building | removed while its foot cell is visible: keep 0.6 s, sink `y −= H·t/0.6` with mode 1 coverage `1 − t/0.6`, then despawn (the Boom FX stays SPRITES') |

Per frame it also pushes, for visible instances: `SpriteHits` entries (screen rect = projected OBB corners via
`Basis::project`, depth = OBB centre view distance, existing `prio::*`, anchor/foot as today; buildings: union with
`pick.rs` footprint rect), `ModelObbs` entries, `SocketFxRequests` (fire/candle always while the host is visible;
sparkles only inside `gold_shine(i, t)` windows for gold, random 3–7 s windows for chests and the Mine), and
`LightSrc` candidates at sockets (campfire, shrine, Smith forge, Camp, Mine lantern, gold veins as today).
Parts rotate `Quat::from_axis_angle(axis, ω·WorldClock.t)` (sails 0.6 rad/s, saw 4 rad/s, gear 1 rad/s).

### 4.7 Damage fires and overlays (consumed by SPRITES)

- Damage fires (`hp/max_hp < 0.7`): SPRITES draws the same 2–4 `Fire_0x` flipbooks but anchors flame *i* at
  `ModelLibrary::fire_anchor_world(entity_transform, kind, variant, fire_hash(seed, i))` with `fold: false`,
  `pull 0.15`, `Flavor::Emissive`; the fire `LightSrc` goes to the anchors' centroid with `shadow = true`.
- Overlay heights: every use of `def.ay` for a model kind (bars `top + 18`, ribbon `top + 4`, capture bars `top + 22`,
  pennant `+ 34`) uses `ModelLibrary::top_px(kind, variant)` instead. Brackets stay footprint-based.

### 4.8 Gallery (`--gallery`, dev only)

With `--gallery` (plus `TS_NOFOG=1`), after the match starts MODELS asks TERRAIN for a flat stage
(`spawn_flat_stage(IRect 116..156 × 171..191, level 0)` — a fully-water 40×20 window on seed 7, camera `--cam 136,181`)
and spawns rows: (1) all neutral props/rocks/resources/stumps/points; (2) the 13 coloured buildings in Blue + a
palisade chain (front, vertical, corner), done;
(3) House, Barracks, Castle in all 5 colours; (4) state row for Barracks: construction 25 %/75 %, damaged with fires,
ghost valid, ghost invalid, dying (frozen at t = 0.3 s); (5) reference sprites for scale (Pawn, Warrior, a pine, a
bush) drawn through `Painter`; (6) (critic) the 2D vegetation/flat kinds in their presentation mode (decal / crossed
quads, §3.4) next to the old upright billboard, drawn through `Painter` with the mode option. Also used for the
vignette metric (uniform lit ground).

---

## 5. Performance budgets

Measured with `--stats` (module BUILD: estimated draws = Σ over visible `(mesh, material)` pairs of
`ceil(instances / batch)`, batch = 23 on Compat, unbounded on Full, plus sprite batches; shadow = same over
`CascadesVisibleEntities`/cubemap visible entities; triangles = Σ indices/3 × instances) and in the browser with the
in-game frame-time watchdog plus Chrome's performance panel.

| Budget | Compat (WebGL2) zoom 1 | Compat zoom 0.4 | Full zoom 1 | Full zoom 0.4 |
|---|---|---|---|---|
| main-pass draws | ≤ 90 | ≤ 160 | ≤ 120 | ≤ 220 |
| shadow-pass draws | ≤ 70 (1 cascade) | ≤ 130 | ≤ 200 (2 cascades + 2 cubes) | ≤ 380 |
| post passes | ≤ 30 (bloom ≈ 16, DoF 4, grade 1, tonemap 1, FXAA 1, overlay cam) | same | ≤ 34 (+ volumetric 1–2) | same |
| triangles main / shadow | ≤ 350 k / 350 k | ≤ 1.2 M / 1.2 M | ≤ 400 k / 700 k | ≤ 1.5 M / 2.5 M |
| point lights (shadowed) | 24 (0) | 24 (0) | 48 (2) | 48 (2) |
| frame time, 1920×1080, dev PC browser (Chrome) | ≤ 22 ms (≥ 45 fps) | ≤ 25 ms | ≤ 18 ms (≥ 55 fps) | ≤ 25 ms |
| added download (compressed) | ≤ 4 MB models | | same | |
| bake time (desktop browser) | ≤ 1.5 s | | same | |

If a budget fails: (1) static scenery chunk merge (one mesh per 16×16 chunk × palette set, research-client §4.4
phase 2), (2) shadow far bound −20 %, (3) Compat quality 1 drops DoF taps to 12 and the sun map to 1024. Never add
LODs ourselves (ask the user).

Quality levels (`GraphicsQuality.lights`, owned by CONTROL; implemented by each module through `RenderCaps` +
`LightState.level`): **2** = everything of the tier; **1** = DoF at 12 taps (critic: was "no DoF", which contradicted
fallback (3) above and removed the #1 diorama cue on exactly the WebGL2 laptops the watchdog demotes), no
volumetrics/SSAO/contact shadows/point shadows/chromatic aberration/motes, bloom mips 256, sun map 1024, 12 point
lights (tonemap, grade, vignette, bloom stay: the look stays HD-2D, only cheaper); **0** = unlit (as today), no
shadows, no DoF, tonemap + grade only.

---

## 6. Modules, file ownership, tasks

Six modules. "Owns" = only this module edits those files. Every module also adds its unit tests inside its own files.

### 6.1 BUILD — backend, dev tooling

Owns: `crates/client/Cargo.toml` (features, dev-dependencies), `build-web.ps1`, `build-web.sh`, `web/**`,
`.gitignore` (add `/web/pkg-*`), `crates/client/src/dev.rs`, new `render/tier.rs`, new `render/stats.rs`,
new `crates/client/examples/shot_stats.rs`.

- B1 (spike S4) Cargo features as §2.1; `cargo check -p ts-client` native, wasm default, wasm
  `--no-default-features --features webgpu`.
- B2 `build-web.*`: `-Target both|webgl2|webgpu` (sh: `--target`), outputs `web/pkg-webgl2/`, `web/pkg-webgpu/`,
  prints both sizes; remove the old `web/pkg` output.
- B3 `web/index.html`: selection + `?gl=1` / `?gpu=1` + fallback reload (§2.1); log the chosen backend to the console.
  Run the current game (before any HD-2D change) from both builds in Chrome; record sizes and errors.
- B4 `render/tier.rs`: `RenderTier`, `RenderCaps`, `RenderTierPlugin` (first plugin of `RenderPlugin`); `info!` the
  tier at startup.
- B5 `dev.rs`: `--tier full|webgpu|compat`, `--gallery`, `--stats`, `--dof on|off`, `--post on|off` (off = no bloom,
  DoF, grade; tonemap only) → new `DevArgs` fields `tier: Option<String>`, `gallery: bool`, `stats: bool`,
  `no_dof: bool`, `no_post: bool` (critic: was `dof`/`post` "default true", but `DevArgs` is
  `#[derive(Default)]` and **the wasm build always uses `DevArgs::default()`**, so those fields would have been
  `false` in the browser and switched DoF and the whole post chain off on the web); plus (critic)
  `--size WxH` (`size: Option<UVec2>`): window resolution with `scale_factor_override(1.0)`, so §9 screenshots are
  1920×1080 physical px on every machine (today the window is 1280×720 logical, `lib.rs:75`, i.e. 1600×900 at
  125 % Windows scaling, which would shift every px-based metric). Header doc updated.
- B6 `render/stats.rs`: `--stats` prints one line `HD2D-STATS {json}` at the screenshot frame (and every 5 s
  without `--screenshot`): tier, draws main/shadow (estimate), triangles main/shadow, instances per material type,
  visible point lights, average frame time of the last 60 frames.
- B7 `examples/shot_stats.rs` (`[dev-dependencies] png` at the version already in `Cargo.lock`):
  `cargo run -p ts-client --example shot_stats -- A.png [B.png]` prints JSON: mean luma (0–255, Rec.709 on sRGB
  values), centre luma (middle 20 %×20 %), corner luma (four 8 %×8 % boxes) and corner/centre ratio, centre mean HSV
  saturation, per-strip sharpness (variance of the Laplacian of luma divided by mean luma², 10 horizontal strips),
  and with B: per-strip sharpness ratio A/B.
- B8 (last) remove `tonemapping_luts`, `ktx2`, `zstd_rust` if `grep` finds no LUT tonemapper and no `.ktx2`; rebuild
  both wasm builds and report the sizes to the lead (the size comment in the root `Cargo.toml` is foundation's).

### 6.2 MODELS — GLB library, bake, material, entities, gallery

Owns the new files of §4.2. Reads (never writes): `Mirror`, `Fog`, `Ghost`, `Basis`, `SpriteHits` (pushes into it),
`LightCandidates` (pushes), `FogTexture`, `Hd2dLight`, `RenderCaps`, `DevArgs`, `WorldClock`.

- M1 (spike S5) GLB reader + native parse test; recolour byte test.
- M2 (spike S2) minimal `PropMaterial` with `MeshTag` decode in forward and prepass, clip + discard visible in the
  shadow; run native and in the WebGL2 build (one barrel model at the castle is enough).
- M3 table + bake (§4.4), `ModelLibrary` API, progress.
- M4 full `prop.wesl` (§4.5), six materials, `Hd2dLit` implementation.
- M5 `models_world.rs` (§4.6) kind by kind; flip `covers(kind)` to true per kind only when it renders correctly.
- M6 contact-AO stamps (`ContactAoStamps`, only drawn instances, §3.6; LIGHT rasterises them, critic), gallery,
  dying animation.

### 6.3 SPRITES — billboards, FX, atlas, overlays

Owns: `render/sprites*.rs`, `render/anim.rs`, `render/fx.rs`, `assets.rs`, new `render/sprite_material.rs`,
new `render/shaders/sprite.wesl`, new `render/fx_ambient.rs`.

- S1 contracts: `Flavor::Emissive` (alpha mask, unlit, HDR vertex colour, writes depth, `NotShadowCaster`, fogged)
  and `Flavor::OverlayTop` (unlit blend, `RenderLayers::layer(OVERLAY_LAYER)`, not fogged); `pub const
  OVERLAY_LAYER: usize = 2`. Move bars, brackets, labels, ribbons, capture bars to `OverlayTop`; selection ellipses,
  footprint fills, rally/attack markers on the ground stay `Overlay`.
- S2 `SpriteMaterial` + `sprite.wesl` (§3.4) for `Lit`/`LitFlat`/`Translucent`; `Hd2dLitPlugin::<SpriteMaterial>`.
- S3 shadow proxies yawed to the sun azimuth, foot contact (§3.4).
- S4 skip migrated kinds when `ModelLibrary::covers(k)` (decor, rocks, water rocks, nodes, stumps, points' bodies,
  buildings, palisades, pickups except catapult rock, event props, placement-ghost sprite); remove their pick hits and
  shadow proxies with them; keep the sprite code as fallback.
- S5 socket FX: draw `SocketFxRequests` with the four `Models/FX/*.png` sheets (added to the atlas through a
  supplementary list in `assets.rs`; `docs/spec/assets.json` unchanged): fire/candle `Emissive` ×3–4 HDR, sparkle
  `Emissive` ×5, smoke lit `Translucent`; sprite scale `= height_world·64 / frame_h`; frame `floor(t·fps + phase)`.
  Damage fires on model anchors (§4.7). Existing flames/explosions/heals → `Emissive` with HDR ×3.
- S6 overlay anchors from `top_px`; pennants at `top_px`.
- S7 `fx_ambient.rs`: motes, unit/sheep blobs, water-rock rings (§3.9); VFX `LightSrc` with colours (§3.8).
- S8 loading screen: models progress, `Caricamento modelli {n}/{m}`.
- S9 (critic) 2D presentation modes from the user's list (§3.4): ground decals (puddle, pebbles, lilypads, clover,
  flowers ×4) and crossed quads (grass, tall_grass, ferns, reeds, mushrooms); gallery row (6); shadow proxies for
  crossed quads use the same two quads (they cast directly, layer 0).
- S10 (critic) phase 0, before LIGHT adds fields to `LightSrc`: convert the 6 struct literals in `fx.rs:319` and
  `sprites_world.rs:671,741,757,1197,1213` to `LightSrc::warm(..)` (exists after LIGHT's phase-0 stub), so adding
  `color`/`shadow` does not break SPRITES-owned files.

### 6.4 LIGHT — light rig, HD-2D fill, post chain

Owns: `render/light.rs`, `render/shaders/light_post.wesl` (deleted at L6), new `render/hd2d.rs`,
`render/shaders/hd2d.wesl`, `render/light_keys.rs`, `render/post.rs`, `render/post_dof.rs`, `render/shaders/dof.wesl`,
`render/post_grade.rs`, `render/shaders/grade.wesl`.

- L1 spikes S1 (depth in a custom post pass on WebGL2) and S3 (overlay camera).
- L2 `hd2d.rs` + `hd2d.wesl` contracts (§7) and the `GroundLightMap` (R zone, G contact AO rasterised from MODELS'
  `ContactAoStamps`, critic); `Hd2dLight` resource filled every frame.
- L3 `light_keys.rs` + tests; `light.rs`: sun/moon path and colours, cascades/map/filtering per `RenderCaps`,
  point-light pool (size, colours, shadow slots, no camera push, day factor), halos, `LightSrc` fields;
  `GlobalAmbientLight` stays as today until L7.
- L4 `post.rs`: camera components per tier/level (`Hdr`, `Msaa::Off`, `Tonemapping::AcesFitted`, `ColorGrading`,
  `Bloom`, `Fxaa`, `ShadowFilteringMethod`; native: `DepthPrepass`, `NormalPrepass`, SSAO, `ContactShadows`; Full:
  `VolumetricFog`, `FogVolume`, `VolumetricLight`), overlay camera; honours `--post off`.
- L5 `post_dof.rs` + `dof.wesl` (§3.7), `--dof off`.
- L6 `post_grade.rs` + `grade.wesl`; delete `DioramaPost` and `light_post.wesl`.
- L7 integration switch: when TERRAIN T1/T2, SPRITES S2 and MODELS M4 add the fill, set `GlobalAmbientLight::NONE`
  and `Hd2dLightUniform.misc.x` (fill scale) from 0 to 1 in the same change. Then tune keys with §9 and record values.

### 6.5 TERRAIN — terrain, water, sky, camera

Owns: `render/terrain*.rs`, `render/water.rs`, `render/camera.rs`, `render/sky.rs`, `render/shaders/terrain.wesl`,
`render/shaders/water.wesl`, `render/shaders/foam.wesl`.

- T1 `TerrainExt` + `terrain.wesl`: HD-2D uniform as the last `#[uniform(100)]` field + `GroundLightMap` at 121/122
  (critic: replaces bindings 120 and 105/106; a 1×1 white image until LIGHT publishes the map), fill with vertex AO
  and `pbr_input.diffuse_occlusion`, contact AO from the G channel, `Hd2dLit` impl.
- T2 water (§3.9) + fill.
- T3 `sky.rs`: haze from `Hd2dLight` (drop its own `DAY_KEYS` copy).
- T4 `pub fn spawn_flat_stage(commands, meshes, mats, rect: IRect, level: u8) -> Entity` (grass tiles, same
  material, outside the chunk system; despawned with the match).
- T5 `camera.rs`: unchanged API; expose `pub fn focus_ray(&self) -> Ray3d` if `ray_ground_hit` needs it for LIGHT.

### 6.6 CONTROL — picking and quality

Owns: `crates/client/src/control/**`.

- C1 `ctx.rs` `pick_at`: if the best `SpriteHits` hit is a model target and `ModelObbs` has its OBB, require
  `Obb::ray(cursor_ray)` to hit, else drop it and take the next best. `pick.rs` fallback uses `ModelObbs` rects for
  3D kinds. Box selection unchanged (anchors).
- C2 `quality.rs`: document the new level semantics (§5); the watchdog thresholds stay; no new strings.
- C3 check `--place house`, `--place wall` (chain) and `--select castle` with models (V16).

---

## 7. Cross-module contracts (land as compiling stubs in phase 0)

```rust
// BUILD — render/tier.rs (§2.2), dev.rs
pub enum RenderTier { Full, Compat }
pub struct RenderCaps { /* §2.2 */ }                       // Resource
pub struct DevArgs { /* + */ pub tier: Option<String>, pub gallery: bool, pub stats: bool,
                     pub no_dof: bool, pub no_post: bool, pub size: Option<UVec2> }   // (critic) negative flags: Default = web

// LIGHT — render/hd2d.rs
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Hd2dLightUniform {
    pub sky_open: Vec4, pub ground_open: Vec4,             // rgb linear multipliers, a unused
    pub sky_closed: Vec4, pub ground_closed: Vec4,
    pub front: Vec4,                                       // rgb, a unused
    pub sprite: Vec4,                                      // rgb floor tint × k, a unused
    pub zone: Vec4,                                        // 1/map_w_tiles, 1/map_h_tiles, zone strength, night
    pub misc: Vec4,                                        // x fill scale (0 until L7, then 1), y time, zw unused
}
// (critic) the uniform is a member of each material's binding-100 struct (one GL uniform block); the map is 121/122
pub const HD2D_MAP_BINDING: u32 = 121;                    // 121 GroundLightMap texture_2d<f32>, 122 sampler
#[derive(Resource, Clone)]
pub struct Hd2dLight { pub uniform: Hd2dLightUniform, pub ground_map: Handle<Image> /* Rg8Unorm: R zone, G contact AO */,
                       pub ground_map_texels_per_tile: u32, pub sun_dir: Vec3 /* toward light */,
                       pub light_color: LinearRgba, pub haze: Color, pub night: f32, pub lit: bool }
pub trait Hd2dLit: Asset { fn hd2d_slots(&mut self) -> (&mut Hd2dLightUniform, &mut Handle<Image>); }
pub struct Hd2dLitPlugin<M: Hd2dLit>(PhantomData<M>);     // updates all M assets when the uniform changes (≥ 1 % or 0.5 s)
// light.rs  (critic) phase 0 lands `warm()` + `impl Default` FIRST, SPRITES S10 migrates its literals, then the fields
#[derive(Clone, Copy, Debug)]
pub struct LightSrc { pub pos: Vec3, pub r: f32, pub power: f32, pub seed: f32, pub flick: f32,
                      pub color: Vec3, pub shadow: bool }
impl LightSrc { pub fn warm(pos: Vec3, r: f32, power: f32, seed: f32, flick: f32) -> Self }
impl Default for LightSrc { /* warm colour (1.0, 0.72, 0.42), shadow false */ }
// post.rs
#[derive(Component)] pub struct OverlayCamera;
```

WESL library `ts_client::render::shaders::hd2d` (loaded with `bevy::shader::load_shader_library!`; verify the import
path once and record it in `hd2d.rs`): `struct Hd2dLight` (same layout), `fn hd2d_fill(u: Hd2dLight, zone: f32, n:
vec3<f32>) -> vec3<f32>`, `fn hd2d_front(u: Hd2dLight, n: vec3<f32>) -> vec3<f32>`, `fn hd2d_sprite_floor(u: Hd2dLight)
-> vec3<f32>`, `fn hd2d_zone_uv(u: Hd2dLight, world_xz: vec2<f32>) -> vec2<f32>`. (critic: all functions take the
struct by value, so callers pass `params.hd2d`.) Each material shader declares (critic: replaces the separate
binding-120 uniform):

```wgsl
struct TerrainParams { map_size: vec4<f32>, fog_color: vec4<f32>, /* own fields… */ hd2d: Hd2dLight, } // last member
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: TerrainParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var hd2d_map: texture_2d<f32>;   // .r zone, .g contact AO
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var hd2d_map_s: sampler;
```

and the Rust extension struct carries, **after** its other `#[uniform(100)]` fields, `#[uniform(100)] pub hd2d:
Hd2dLightUniform`, and `#[texture(121)] #[sampler(122)] pub hd2d_map: Handle<Image>`. Materials with no uniform of
their own (`SpriteExt`) have just `#[uniform(100)] pub hd2d`. Field order in WGSL must match the Rust field order.

```rust
// MODELS — render/models.rs
pub enum ModelKind { Building(BuildingKind), Wall, Point(PointKind), GoldStage(u8), GoldBig, Stone(u8), StoneBig,
                     Stump(u8), Rock(u8), WaterRock(u8), Pickup(PickupModel), Chest, ChestOpen, Prop(PropKind) }
#[derive(Resource)] pub struct ModelLibrary { /* … */ }
impl ModelLibrary {
    pub fn ready(&self) -> bool;
    pub fn progress(&self) -> (u32, u32);
    pub fn covers(&self, k: ModelKind) -> bool;
    pub fn top_px(&self, k: ModelKind, variant: u8) -> Option<f32>;
    pub fn fire_anchor_world(&self, tf: &Transform, k: ModelKind, variant: u8, pick: u32) -> Option<Vec3>;
}
#[derive(Component)] pub struct ModelInstance { pub kind: ModelKind, pub variant: u8 }
#[derive(Clone, Copy)] pub enum SocketKind { Fire, Candle, Sparkle, Smoke }
#[derive(Clone, Copy)] pub struct SocketFx { pub pos: Vec3, pub kind: SocketKind, pub height_world: f32,
                                             pub frames: u8, pub fps: f32, pub phase: f32 }
#[derive(Resource, Default)] pub struct SocketFxRequests { pub list: Vec<SocketFx> }   // cleared by MODELS in SpriteSystems::Prepare
// (critic) replaces `ContactAoTexture`: MODELS lists the drawn footprints, LIGHT rasterises them into GroundLightMap.g
#[derive(Resource, Default)] pub struct ContactAoStamps { pub list: Vec<Obb>, pub generation: u32 } // bumped on change
#[derive(Clone, Copy)] pub struct Obb { pub center: Vec3, pub half: Vec3, pub rot: Quat }
impl Obb { pub fn ray(&self, origin: Vec3, dir: Vec3) -> Option<f32> }
#[derive(Resource, Default)] pub struct ModelObbs { pub list: Vec<(HitTarget, Obb)> } // rebuilt every frame

// SPRITES — render/sprites.rs
pub const OVERLAY_LAYER: usize = 2;
pub enum Flavor { Lit, LitFlat, Translucent, Overlay, Glow, Shadow, Emissive, OverlayTop }
pub type SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteExt>;
// unchanged and relied upon: Basis, Painter, SpriteHits/SpriteHit/HitTarget/prio, Ghost, Fog, SpriteSystems, DrawStage

// TERRAIN — render/terrain.rs
pub fn spawn_flat_stage(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<TerrainMaterial>,
                        rect: IRect, level: u8) -> Entity;
// FogTexture (exists), CameraRig / ray_ground_hit (exist)
```

System ordering: `SocketFxRequests` and `ModelObbs` cleared (by MODELS, critic) in `SpriteSystems::Prepare`; MODELS sync in
`SpriteSystems::Draw` (`DrawStage::Fill`); SPRITES socket/fire drawing in `DrawStage::Late` before LIGHT's
`draw_halos`/`place_point_lights` (which stay last).

---

## 8. Order and dependencies

```
Phase 0 (parallel, small): contracts as stubs ─ B4 B5 · L2 (types only) · M (API stub, covers()=false) · S1 · T4 signature
                           (critic) LightSrc in 3 steps: L adds warm()+Default → S10 migrates literals → L adds fields
                           spikes ─ S1 depth-in-post WebGL2 (L) · S2 MeshTag/prepass (M) · S3 overlay camera (L)
                                    S4 dual build (B) · S5 GLB parse + recolour test (M)
Phase 1 (parallel): B2 B3 B6 B7 · M3 M4 M5 M6 · S2 S3 S5 S6 S7 S8 S9 · L3 L4 L5 L6 · T1 T2 T3 · C1 C2
                    (S4 per kind as soon as M5 covers it; C1 after M5 publishes ModelObbs)
Phase 2 (serial):   L7 ambient switch → tuning loop with §9 (L, with T/S/M fixing their parts) → performance check (B6,
                    all) → browser verification (B) → B8 LUT removal → final screenshot set for the user
```

| Spike | Pass criterion | If it fails |
|---|---|---|
| S1 | WebGL2 build (Chrome and Firefox): a post pass binding `ViewDepthStencilTexture` as unfilterable `texture_2d<f32>` (`Msaa::Off`, `TEXTURE_BINDING` usage) outputs a correct linear-depth visualisation, no console errors | `RenderCaps.depth_in_post = false` on Compat: DoF uses `DEPTH_ANALYTIC`; C3 relaxed to "ground only" on WebGL2 |
| S2 | native + WebGL2 **+ WebGPU (Chrome)** (critic): `get_tag(in.instance_index)` and `get_world_from_local(in.instance_index)` work in the forward **and** prepass fragment of an `ExtendedMaterial` with `AlphaMode::Mask` (source check done by the critic: the prepass always pushes `VERTEX_OUTPUT_INSTANCE_INDEX`, `bevy_pbr/src/prepass/mod.rs:449`, and its `VertexOutput` has `world_position`, `uv_b`, `color`, `prepass/io.wesl:107-134`, so the remaining risk is the GL/driver side); instances with different tags still batch (one draw); clipped/discarded fragments vanish from the shadow; (critic) the full `PropMaterial` **and** the extended `TerrainMaterial` (with the HD-2D member + `GroundLightMap`) create their pipelines without a validation/link error on WebGL2 (uniform-block and sampler limits) and on browser WebGPU (`maxSampledTexturesPerShaderStage`) | per-entity material clones for sites/ghosts/dying (§4.5); binding limits: drop the `FogTexture` binding from `PropMaterial` and read fog from `GroundLightMap.b` (LIGHT copies it, one more channel) |
| S3 | native, WebGPU, WebGL2: overlay camera draws on top of the post-processed frame with exact colours, no second tonemap, no extra shadow views (log `ViewLightEntities` count), UI unchanged | overlays stay in the main camera; overlay colours pre-compensated with inverse AcesFitted in an unlit `OverlayTop` shader; DoF far blur `Cf` capped at 6 px |
| S4 | both wasm builds compile, run the current game, sizes recorded | WebGL2-only shipping (Compat everywhere on the web) until fixed; native stays Full |
| S5 | every table GLB parses within the subset; recolour byte-equal for all coloured buildings | unsupported files fail soft (sprites); recolour off → five files per building |

---

## 9. Verification

### 9.1 Screenshot set (native; save under `target/hd2d/`; 1920×1080 window via `--size 1920x1080`, critic)

Base command: `cargo run -p ts-client -- --solo --seed 7 --size 1920x1080 --frames 150 --stats --screenshot target/hd2d/<ID>.png`
plus the arguments below. `TS_NOFOG=1` wherever noted (spots far from the own base are unexplored at frame 150).
Seed-7 spots were found with a mapgen probe: own castle at cell (200,120); Mine + big gold + campfire at (106,82);
forest + Sawmill + boats + water at (160,134); 24 water rocks at (236,84); dock + shipwreck + Outpost at (12,158);
15 props + 2 campfires at (64,180); windmill + Outpost at (196,84); open sea for the gallery at (136,181).

| ID | Args | Env | Checks |
|---|---|---|---|
| V01 | `--cam 200,121 --time 0.3` | | castle + town, noon: L1–L4, P1–P4, C1–C4, M1, M2 |
| V02 | `--cam 200,121 --time 0.6` | | golden hour: long shadows lower-right, warm grade, L2, P2 |
| V03 | `--cam 200,121 --time 0.82` | | night: L5, L6, L8, V2 fireflies, moon shadows |
| V04 | `--cam 106,82 --time 0.3` | `TS_NOFOG=1` | Mine model + sockets (candle, glints), gold stages, big gold, campfire G5 |
| V05 | `--cam 106,82 --time 0.82` | `TS_NOFOG=1` | night sockets: lantern pool, sparkle bloom, campfire pool L5/L7 |
| V06 | `--cam 160,134 --time 0.3` | `TS_NOFOG=1` | forest: olive/brown shadows (zone), tree silhouette shadows L3, water W1, Sawmill saw |
| V07 | `--cam 160,134 --time 0.67` | `TS_NOFOG=1` | dusk transition, bloom on water glints |
| V08 | `--cam 236,84 --time 0.3` | `TS_NOFOG=1` | open coast: cool shadows, water rocks + ripple rings, W1 |
| V09 | `--cam 12,158 --time 0.45` | `TS_NOFOG=1` | dock, shipwreck, Outpost, campfire; yaw review of long props |
| V10 | `--cam 64,180 --time 0.82` | `TS_NOFOG=1` | 15 props at night, 2 campfires: socket flames, light pools, no light through walls |
| V11 | `--cam 196,84 --time 0.3` | `TS_NOFOG=1` | windmill sails, Outpost, C3 (tall model in the far band blurred along its height) |
| V12 | `--cam 200,121 --zoom 0.5 --time 0.3` | `TS_NOFOG=1` | stress: budgets §5, no shimmer (mips) |
| V13 | `--cam 200,121 --zoom 0.4 --time 0.3` | `TS_NOFOG=1` | max zoom-out stress: budgets §5 |
| V14 | `--cam 200,121 --zoom 1.5 --time 0.6` | | close-up: outline ≈ 1 px, texel density = sprite px, no acne/peter-panning |
| V15 | `--gallery --cam 136,181 --time 0.3` | `TS_NOFOG=1` | all models, colours, states (G1–G9); vignette metric on the stage |
| V16 | `--gallery --cam 136,181 --time 0.82` | `TS_NOFOG=1` | gallery at night: emissive, ghosts readable, fires |
| V17 | `--cam 200,121 --place house --time 0.3` and `--place wall` | | placement ghost (G9), footprint fill |
| V18 | V01 args + `--dof off` | | DoF A/B metric (C2, C4) |
| V19 | V01, V03, V06, V10, V12 with `--tier compat` | as above | Compat look within the same criteria (C3 relaxed only if S1 failed) |
| V20 | V01, V06 with `--tier webgpu` | as above | WebGPU look (no SSAO/contact shadows) |

Browser (manual, by BUILD, after phase 2): `cargo run -p ts-server --release`, open `http://localhost:8000` in Chrome
(WebGPU build), Chrome `?gl=1` and Firefox (WebGL2 build); start a solo match, pan to the own castle at zoom 1 and 0.5,
cycle day/night with the in-game clock: no console errors for 5 minutes, frame-time budgets of §5, look
side-by-side with V01/V03 (WebGPU vs `--tier webgpu`, WebGL2 vs `--tier compat`).

### 9.2 Acceptance criteria

Look (IDs from research-octopath §15; metric via `shot_stats`):

| ID | Criterion |
|---|---|
| C1 | FOV 30° perspective (unchanged) |
| C2 | V01 vs V18: sharpness ratio ≥ 0.85 in strips 4–7 (rows 30–70 %); pixel art crisp at zoom 1 (visual) |
| C3 | V11/V01: a building in the top band is blurred over its whole height; a near object mid-screen is blurred (visual) |
| C4 | V01 vs V18: bottom strip ratio ≤ 0.35, top strip ratio ≤ 0.55 and > bottom ratio; `coc()` unit test: bottom ≥ 12 px, top ≥ 6 px |
| C5 | V03/V05/V16: out-of-focus flames, sparkles and motes form round discs |
| L1 | unit test (§3.3) and V01: sunlit vs cast-shadow ground of the same material ≥ 3× display luminance (sample two 20×20 px boxes by hand) |
| L2 | V01/V06 shadows olive/brown, V08 shadows blue/cyan, V03 navy; never neutral grey or pure black |
| L3 | unit and tree shadows are silhouettes along the sun direction, 1–2× sprite height at noon, touching the feet (V01, V14) |
| L4 | models cast crisp shadows on ground and sprites (V01, V15) |
| L5 | campfire/brazier pools 2–4 tiles at night, no light visible on the far side of a building (V05, V10) |
| L6 | unit test ≥ 20 %; units readable in V03 and in V01 building shadows |
| L7 | explosions/heals/fires light the ground in their colour (gallery fire row; in-game check) |
| L8 | V03 distinct night: blue key, warm lamps dominate |
| P1 | no flat clipped highlights on flames/sparkles (V05) |
| P2 | bloom halos on every flame, sparkle, glint (V03, V05, V16) |
| P3 | V15: corner/centre luma 0.15–0.35, corners keep hue |
| P4 | V01, V04, V06: frame mean luma 55–95/255; centre saturation 0.25–0.45 |
| P5 | haze grows toward the top of the frame (V01, V12) |
| P6 | shafts visible at V02 (Full volumetric or screen-space), subtle chromatic aberration only at the edges |
| M1 | models nearest-filtered, matte, texel ≈ sprite px (V14) |
| M2 | AO darkening at wall/ground contacts and under props (V01, V14, V15) |
| W1 | dark water, blooming glints, foam, rock rings (V06, V08) |
| V1 | every flame/spark/smoke is a 2D flipbook; socket flames sit on their `FX_` socket (V04, V10, V15) |
| V2 | dust by day, fireflies/embers at night, bokeh out of focus (V01, V03) |

Models:

| ID | Criterion |
|---|---|
| G1 | every 3D kind of §4.1 appears as a model in V15 and in-game; every 2D kind is still a sprite |
| G2 | bake test: on-screen width within ±20 % of the sprite's visible width for every kind not clamped; clamped kinds listed in the log |
| G3 | outline ≈ 1 px at zoom 1 (V14), no texture shimmer at zoom 0.4 (V13) |
| G4 | five distinct team colours identical to the shipped textures (recolour test or five-file fallback) |
| G5 | socket flames: flame base within 2 px of the socket on screen, not hidden by the model's own front faces at zoom 1, light at the socket |
| G6 | windmill sails, sawmill saw, siege gear rotate; frozen while paused |
| G7 | construction: clip rises with progress, shadow follows the clip, remainder dithered |
| G8 | damage fires sit on roof/wall surfaces |
| G9 | placement ghost green/red, dithered, no shadow, readable at night (V16, V17) |
| G10 | `TS_NOFOG` off: no model or model shadow inside unexplored cells; explored-not-visible models tinted like terrain (V01) |
| G11 | picking: model click selects it; a unit in front of a building wins; a click in the empty corner of a yawed House rect selects what is behind (`Obb::ray` unit test + manual) |
| G12 | leaving the match despawns every model entity (entity count back to the menu baseline) |
| G13 | loading screen shows `Caricamento modelli n/m`; deleting one GLB copy in a scratch asset dir (never in `assets/Models`) falls back to its sprite with one `warn!`, no panic |
| G14 (critic) | 2D presentation (§3.4): decals lie flat and receive model/unit shadows; crossed-quad vegetation casts silhouette shadows; no vegetation is a mesh from `assets/Models` (`Nature/tree*` never requested: assert in the loader table test) |
| G15 (critic) | HUD, minimap and big map are pixel-identical before/after the overlay camera lands (V01 crop of the HUD at the same game state; the minimap is CPU-painted UI images, `ui/minimap.rs`, so only the camera change can affect it) |
| G16 (critic) | no information leak through lighting: with `TS_NOFOG` off, no socket light, contact-AO darkening or model shadow appears for an entity that is not drawn (V01, V10 without `TS_NOFOG`) |
| G17 (critic) | browser fallback: Chrome with WebGPU disabled (`--disable-features=WebGPU`) loads the WebGL2 build directly; a forced WebGPU init failure (`?gpu=1` on a browser without WebGPU) reloads once to `?gl=1` and starts; the normal WebGPU start never reloads |

Performance: F1 `--stats` on V01, V12, V13 (native, each tier) within §5; F2 browser frame times within §5; F3 added
download ≤ 4 MB compressed (Chrome network panel); F4 bake ≤ 1.5 s (log `info!` timing).

Tests that must pass: `cargo test -p ts-client` (light keys, CoC profile, GLB parse, recolour, bake invariants,
`Obb::ray`), `cargo check` native + both wasm builds. (critic) Added: `DevArgs::default()` keeps DoF and post on
(guards the wasm defaults); bake invariant "every palette layer is read with `textureLoad`, every tile layer is
periodic" (CPU check of the built arrays); model table test "no entry references `Nature/tree*`, `Resources/tool*`,
`Props/puddle`, `Props/pebbles`"; `GroundLightMap` contact-AO stamping ignores undrawn instances; `cargo test -p
ts-server` still passes (no server change expected).

---

## 10. Risks and questions for the user

Risks beyond research-client §5 (R1–R17, all still apply with the mitigations above):

| # | Risk | Mitigation |
|---|---|---|
| R18 | Our DoF on WebGL2 depends on depth sampling (Naga GLSL issues noted by Bevy for SSR) | spike S1 first; analytic fallback |
| R19 | Overlay camera sharing the HDR target behaves differently on one backend | spike S3; fallback keeps overlays in the main camera |
| R20 | Low-key Octopath grading hurts RTS readability (dark corners, dark shadows) | sprite floor `k`, vignette strength per key, quality level 1 keeps the grade but the user can ask for a lighter grade (single constants in `light_keys.rs`) |
| R21 | South facades rely on the front fill (sun in the north half) and may look flat | tune `front` per key on V01/V15; option: allow the noon azimuth to swing to ±20° south (one constant) |
| R22 | Dual build doubles web build time | `-Target` switch; CI-less project so only release builds pay it (cargo keys dependency artifacts by feature set, so alternating builds reuse both caches; only the fat-LTO link repeats) |
| R23 (critic) | Per-stage binding limits (WebGL2 uniform blocks / samplers, browser WebGPU sampled textures) once terrain/props carry fog + HD-2D data | HD-2D uniform merged into binding 100, zone + contact AO packed in one map (§4.5); S2 tests the real pipelines on all three backends |
| R24 (critic) | Crossed quads and ground decals change how familiar 2D art reads (doubled tufts, squashed flowers) | gallery row (6) A/B; per-kind mode is one table entry; user decides (question 6) |

Questions to put to the user (none blocks the work; defaults in brackets):
1. Pumpkins are on the 3D list but have no GLB: model them in the Blender library? [stay 2D]
2. Monastery and Outpost are much narrower than their sprites (fit scale 0.70): widen them in Blender? [use 0.70]
3. House orientation/variants [yaws −35°, −20°, +90° at s ≈ 0.43] and tree-stump size [match the 2D, ≈ 0.35].
4. LOD variants for buildings (zoom-out cost) and per-building rubble models? [none]
5. Octopath's low-key look darkens the frame noticeably; confirm after seeing V01–V03. [as specified]
6. (critic) Your 2D list asks for crossed quads (grass, tall grass, ferns, reeds, mushrooms) and flat ground decals
   (puddles, pebbles, lilypads, clover, low flowers). Keep them after seeing gallery row (6), or go back to upright
   billboards for some kinds? [as in your list]
7. (critic) With the sun kept in the north half of the sky (shadows toward the camera, like Octopath), the building
   fronts the camera sees are lit only by the front fill at noon. Accept, or let the noon sun swing up to 20° south
   so fronts catch direct light (shadows then fall slightly away from the camera)? [north, R21]
8. (critic) Loot pickups (gold/wood/meat/stone on the ground) are not on your list; the plan makes them 3D because
   they are solid non-vegetation props with a GLB. Keep 3D? [3D]

---

## 11. Critic notes

Adversarial review of this plan against `USER-INPUT.md`, the three research reports, the Bevy 0.20.1 source at
`C:/Users/User/.bevy-ref/bevy-0.20.1` and the current client/server code. Every change in the text above is marked
`(critic)`.

### 11.1 Verified as correct (no change)

- Bevy APIs used by the plan exist with the stated names/fields: `Core3dSystems::PostProcess`, `pub fn bloom`
  (`bevy_post_process/src/bloom/mod.rs:88`), `pub fn tonemapping` (re-exported in `core_pipeline::tonemapping`),
  `ViewTarget::post_process_write`, `ViewDepthStencilTexture`, `Camera3d::depth_texture_usages`, `MeshTag` +
  `mesh_functions::get_tag`/`get_world_from_local`, `GlobalAmbientLight::NONE`, `ShadowFilteringMethod::{Hardware2x2,
  Gaussian}`, `ContactShadows` (`#[require(DepthPrepass)]`), `VolumetricFog{step_count, ambient_intensity}`,
  `FogVolume{density_factor, scattering, scattering_asymmetry}`, `Bloom{max_mip_dimension, composite_mode, ..}`,
  `ColorGrading{global.post_saturation, midtones.contrast}`, `Fxaa` + `Sensitivity::High`, `DistanceFog{
  directional_light_color, falloff}`, `PointLightShadowMap{size}`, `ClusterConfig::None`,
  `load_shader_library!`, `WindowResolution::with_scale_factor_override`.
- Bevy's `depth_of_field` and effect-stack systems are `pub(crate)` (D-F holds); DoF self-disables on WebGL2;
  reading depth on WebGL2 needs `Msaa::Off` + unfilterable `texture_2d<f32>` (`core_3d/mod.rs:7-31`); the prepass
  always outputs `instance_index` (S2's shader-side risk is gone, the driver side remains).
- Coverage of the user's 3D list: every kind with a GLB is 3D; pumpkins (no GLB) and puddle/pebbles (user: flat) stay
  2D; no vegetation and no `Nature/tree*` in 3D; all VFX incl. socket flames/sparkles/smoke, damage fires, water-rock
  ripples and the catapult rock stay 2D. The minimap is CPU-painted UI (`ui/minimap.rs`), unaffected by the renderer.
- Server: `ServeDir(web/)` already serves both `pkg-*` folders with the right MIME types; no server change needed.

### 11.2 Problems found and fixed

1. **Browser fallback logic would always fire** (§2.1): `init()` rejects with winit's `Using exceptions for control
   flow` on success, and renderer failures arrive as window `error` events, not rejections. Rewritten with a
   first-frame/timeout rule, a reload guard and the WebGL2 check moved to the WebGL2 path. Acceptance G17.
2. **`DevArgs` defaults would have disabled DoF and all post on the web** (`dof`/`post` "default true" on a
   `#[derive(Default)]` struct that wasm always uses as default): renamed to `no_dof`/`no_post`, plus a test.
3. **SSAO would be invisible after the ambient switch** (Bevy applies SSAO to ambient only; L7 sets ambient to NONE):
   our fill/front now multiply `pbr_input.diffuse_occlusion`; normal-prepass output and sprite-SSAO halo check added.
4. **WebGL2/WebGPU binding limits**: a separate binding-120 uniform block per material and separate zone/contact-AO
   textures risked the 12-uniform-block (WebGL2) and 16-sampled-texture (browser WebGPU) per-stage limits. HD-2D
   uniform merged into binding 100 (`AsBindGroup` merges same-index fields), zone + contact AO packed into one
   `GroundLightMap` (LIGHT owns it; MODELS publishes `ContactAoStamps`). S2 now checks the real pipelines on all
   three backends. Contracts in §7 updated.
5. **Mip bleeding of the texture arrays**: the GLB textures are mostly non-power-of-two tiles and N×1 palettes
   (measured); periodic layer fill + LOD clamp for tiles, `textureLoad` for palettes.
6. **Information leaks through lighting**: contact-AO stamps and socket lights now follow the drawn/visible rule.
7. **Speckled shadows** from dithered instances: every `MeshTag` mode ≠ 0 is `NotShadowCaster` (was ghosts only).
8. **Octopath fidelity**: DoF moved before bloom (UE4/OT order, bokeh discs then bloom); the JS-era night halos are
   off whenever bloom is on; quality level 1 keeps DoF (12 taps) instead of dropping the #1 diorama cue
   (it also contradicted §5's own fallback list).
9. **User's 2D presentation list was ignored** ("unchanged sprites"): ground decals and crossed quads added (S9,
   gallery row 6, G14); tree/bush wind is already the 8-frame sway flipbooks.
10. **Cross-module break**: adding `LightSrc` fields would break 6 struct literals in SPRITES-owned files; phase 0 now
    sequences `warm()`/`Default` → S10 migration → new fields.
11. **Overlay camera**: `ClusterConfig::None` (avoid a second CPU light clustering on WebGL2); shared depth texture
    and sun-layer facts recorded for S3.
12. **WebGPU sun map** 4096 → 2048 (128 MB → 32 MB VRAM, still ≈ 1.6 texels per sprite px); native keeps 4096.
13. **Screenshots** were specified at 1920×1080 but the window is 1280×720 logical (DPI-dependent): `--size WxH`
    with scale factor 1.
14. Counts: 13 coloured building kinds (not 14), 33 3D `PropKind`s; terrain/stairs/bridges line of the user's list
    addressed explicitly; `Mesh::compress_*` forbidden on model meshes (`UV_1` carries integers).
15. Extra acceptance/tests: G14–G17, `DevArgs` default test, table test against forbidden GLBs, server tests.

### 11.3 Open questions for the user (also in §10)

- Q6 crossed quads / ground decals for the 2D vegetation and flat kinds — keep as in your list after the gallery?
- Q7 north-only sun (fronts lit by fill at noon) vs a noon sun up to 20° south.
- Q8 loot pickups in 3D (not on your list, but solid non-vegetation props with a GLB).
- Q1–Q5 unchanged (pumpkin GLB, narrow Monastery/Outpost, House yaw/variants and stump size, LODs/rubble, low-key
  look).

### 11.4 Residual risks the critic could not close by reading source

- S1 (depth sampling in a custom pass on WebGL2) and the uniform-block/sampler counts on real ANGLE/driver stacks
  can only be settled in a browser; both have fallbacks.
- SSAO on browser WebGPU stays off by decision (adapter-limit dependent); revisit only if the user asks.
- The CPU cost of ~1,300–3,000 mesh entities (visibility per view, extraction on change) on single-threaded wasm is
  estimated, not measured; the chunk-merge fallback of §5 covers it.
