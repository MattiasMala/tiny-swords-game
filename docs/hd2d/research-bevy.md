# Bevy 0.20.1 audit for an HD-2D renderer (native / WebGPU / WebGL2)

Research for the HD-2D rework (3D GLB props and buildings, 2D vegetation, characters and VFX, Octopath Traveler II
lighting). Design input only: no source code was changed.

**Source of truth.** The Bevy 0.20.1 clone at `C:/Users/User/.bevy-ref/bevy-0.20.1`. Every `file:line` below is
relative to that clone unless it starts with `wgpu-30.0.2/` (the crate in `~/.cargo/registry/src/*/`) or with
`tiny-swords-game/`. Facts marked **(measured)** were run on this machine. Facts marked **(inferred)** follow from
the code but were not run in a browser. Everything else was read in the source.

**Backend names used below.**

- **Native**: Vulkan / DX12 / Metal (dev builds, `cargo run -p ts-client`).
- **WebGPU**: wasm32 built with the Bevy `webgpu` feature (`Cargo.toml:661`).
- **WebGL2**: wasm32 built with the Bevy `webgl2` feature, which is the current build (`tiny-swords-game/crates/client/Cargo.toml:28`).

In Bevy every WebGL2 restriction is a **compile-time** `cfg(all(feature = "webgl", target_arch = "wasm32",
not(feature = "webgpu")))`. A WebGPU wasm build therefore gets the same code paths as native, and the limits
come from the browser adapter at runtime.

---

## 0. Summary table

| Feature | Native | WebGPU (browser) | WebGL2 | API / notes |
|---|---|---|---|---|
| HDR target + Bloom | yes | yes | yes (one texture per mip, `bloom/mod.rs:286-310`) | `Hdr`, `Bloom` (`#[require(Hdr)]`) |
| Tonemapping (all 10) | yes | yes | yes | LUT ones need `tonemapping_luts` |
| ColorGrading | yes | yes | yes | applied in the tonemapping pass |
| Vignette / ChromaticAberration / LensDistortion | yes | yes | yes (Vignette already runs in our WebGL2 build) | effect stack, before tonemapping |
| DistanceFog | yes | yes | yes | per-camera component |
| DepthOfField Gaussian / Bokeh | yes | **yes** | **no** (turned off at extract) | `dof/mod.rs:669-673` |
| DepthPrepass / NormalPrepass | yes | yes | **no** (copying depth fails) | `prepass/node.rs:248` |
| SSAO | yes (Msaa::Off) | only if the adapter has ≥ 5 storage textures per stage; the docs say "not supported on WebGPU" (needs a test) | **no** (plugin not loaded) | `ssao/mod.rs:61-70,110` |
| Contact shadows | yes | yes (inferred) | **no** (needs DepthPrepass) | `ContactShadows` + `*.contact_shadows_enabled` |
| Shadow filtering Hardware2x2 / Gaussian / Temporal | yes | yes | yes | `ShadowFilteringMethod` |
| PCSS soft shadows | feature `experimental_pbr_pcss` | same | **no** (blocker search returns 0) | `shadow_sampling.wesl:34,343` |
| Directional lights / cascades | 10 / 4 | 10 / 4 | **1 / 1** | `render/light.rs:229-244` |
| Point lights with shadows | max_tex_array_layers/6 (≈42) | ≈42 (256 layers) | **1** | `render/light.rs:1164-1174,1229-1233` |
| Spot lights with shadows | layers − 4·dir | same | **0 while the sun casts shadows** | `render/light.rs:1261-1267` |
| Clustered point+spot lights | storage buffer, GPU clustering | storage buffer, GPU clustering | **204**, CPU clustering, uniform buffers | `cluster/mod.rs:31,61-104` |
| VolumetricFog / FogVolume / light shafts | yes | yes | **no** (documented: "requires WebGPU on Wasm"; no graceful fallback) | `bevy_light/src/volumetric.rs:22` |
| Light textures (cookies) | binding arrays only | **no** (no binding arrays in WebGPU) | **no** | `decal/clustered.rs:575-584` |
| SSR | deferred only | deferred only | **no** | `ssr/mod.rs:54,75-82` |
| TAA | yes (Msaa::Off) | yes (inferred) | **no** (needs DepthPrepass) | `taa/mod.rs:152` |
| FXAA / SMAA / CAS | yes | yes | yes | SMAA needs `smaa_luts` |
| MSAA | yes | yes | yes, but prepass textures are not bound with MSAA | `mesh_view_bindings.rs:404,884` |
| OIT | yes (MSAA off, or it panics) | storage buffers + atomics (inferred ok) | **no** | `oit/mod.rs:136-142` |
| AutoExposure | yes | yes | **no** (compute) | `auto_exposure/settings.rs:26` |
| Automatic instancing (same mesh + material) | multi-draw indirect + GPU culling | instanced draws, GPU preprocessing, CPU culling | instanced draws, **≤ 23 instances per draw** (computed) | §7 |
| Per-instance data | MeshTag, GpuComponentArrayBuffer | MeshTag, GpuComponentArrayBuffer | **MeshTag only** | §8 |
| glTF loading | feature `bevy_gltf` | same | same | §6 |
| Custom fullscreen post | `FullscreenMaterial` | same | same (no depth input) | §9 |

---

## 1. Backend selection, one wasm vs two

### 1.1 What the features do

- `webgl2 = ["bevy_internal/webgl"]` and `webgpu = ["bevy_internal/webgpu"]` (`Cargo.toml:658-661`). The comment at `Cargo.toml:660` says: "When enabled, this feature will override the `webgl2` feature and you won't be able to run Wasm builds with WebGL2, only with WebGPU."
- `examples/README.md:878-887` says the same: WebGPU "is currently experimental", and "builds with the `webgpu` feature enabled won't be able to run on browsers that don't support WebGPU".
- Default backend (`crates/bevy_render/src/settings.rs:72-84`):

  | Build | Backend |
  |---|---|
  | `webgl` without `webgpu` on wasm | `Backends::GL` |
  | `webgpu` on wasm | `Backends::BROWSER_WEBGPU` |
  | native | `Backends::all()` |

  The `WGPU_BACKEND` env var can override this.
- Limits (`settings.rs:91-99`):
  - The WebGL2 build uses `Limits::downlevel_webgl2_defaults()`.
  - Every other build uses `Limits::default()`, then **the adapter's real limits** when `priority == Functionality`, which is the default (`renderer/mod.rs:319-332`).
  - So on WebGPU, every limit-based check below (storage textures, array layers…) uses whatever the browser adapter reports.

### 1.2 Can one wasm do both?

**wgpu can. Bevy cannot.**

- With both `webgpu` and `webgl` on, `wgpu::Instance::new` tries the browser WebGPU first and falls back to wgpu-core/GL when `navigator.gpu` is missing (`wgpu-30.0.2/src/api/instance.rs:71-91`).
- Bevy turns on `not(feature = "webgpu")` everywhere as soon as `webgpu` is on. A fallback to GL at runtime would then run the WebGPU code paths on GL:
  - cube-array point shadows (`render/light.rs:1513-1525`, `mesh_view_bindings.rs:265-282`);
  - `D2Array` directional shadow views (`render/light.rs:1561-1567`);
  - `MAX_DIRECTIONAL_LIGHTS = 10` and `MAX_CASCADES_PER_LIGHT = 4` (`render/light.rs:229-244`);
  - 1 MB uniform batches instead of 4 KB (`batched_uniform_buffer.rs:18-31`);
  - no `WEBGL2` shader def (`prepass/mod.rs:447`, `render/mesh.rs:3620`);
  - `DEPTH_PREPASS_TEXTURE_SUPPORTED = true` (`core_3d/mod.rs:17-31`).
- On top of that, Bevy's default backends are `BROWSER_WEBGPU` only.

**Conclusion: a single wasm is not practical. Use a dual build.**

### 1.3 Dual build (recommended)

1. Build `ts_client_webgpu.wasm` with `features = [..., "webgpu"]`, and `ts_client_webgl2.wasm` with `"webgl2"` (today's list).
2. Make the Bevy backend feature a crate feature of `ts-client` (`webgpu = ["bevy/webgpu"]`, `webgl2 = ["bevy/webgl2"]`). Native dev ignores both.
3. In `index.html`, choose the build at runtime:

   ```js
   const gpu = navigator.gpu && await navigator.gpu.requestAdapter().catch(() => null);
   const mod = gpu ? './pkg-webgpu/ts_client.js' : './pkg-webgl2/ts_client.js';
   (await import(mod)).default();
   ```

   Check `requestAdapter()`, not just `navigator.gpu`. The adapter can be `null` on blocklisted GPUs, and Firefox on Linux exposes the API behind prefs.
4. The game code has to know which path it is on, so it can choose effects (DoF, SSAO, sun shafts, shadowed torches) or fallbacks (the screen-space tilt-shift bands of today's `DioramaPost`). Use `cfg!(feature = "webgpu")` or `cfg!(not(target_arch = "wasm32"))`, the same predicate Bevy uses.
5. Cost: two wasm files on the server and two `cargo build` runs in `build-web.ps1`. The user only downloads one.
6. Size: see §10. **(measured)**

### 1.4 WebGPU in browsers, late 2026

Web search (Nov 2026). Sources disagree in places, so check the "WebGPU Implementation Status" page before shipping.

| Browser | Status |
|---|---|
| Chrome / Edge, desktop | Windows, macOS and ChromeOS since 113 |
| Chrome / Edge, Linux | rollout from Chrome 144 (Jan 2026), only on some GPUs (Intel Gen12+ first) |
| Chrome, Android | since 121, on Android 12+ with Qualcomm/ARM GPUs |
| Safari | Safari 26: macOS 26, iOS/iPadOS 26, visionOS. Reported as off on macOS 15 even with Safari 26 |
| Firefox | Windows since 141; Apple-silicon macOS since 147 (Jan 2026). Linux, Intel Macs and Android are not on by default; Android was announced for late 2026 |

So WebGPU covers most desktop players, but a real share still needs WebGL2: Firefox on Linux, older iOS and macOS, older Android, and blocklisted drivers. **The WebGL2 build must stay a complete, good-looking fallback.**

Sources:

- [web.dev — WebGPU is now supported in major browsers](https://web.dev/blog/webgpu-supported-major-browsers)
- [enterno.io — WebGPU adoption 2026](https://enterno.io/en/s/research-webgpu-adoption-browsers-2026)
- [webo360 — WebGPU browser support 2026](https://webo360solutions.com/blog/webgpu-browser-support)

---

## 2. Camera post-processing

### 2.1 Hdr, Bloom

- `Hdr` is a marker at `crates/bevy_camera/src/components.rs:89`.
- `Bloom` is at `crates/bevy_post_process/src/bloom/settings.rs:33`. It has `#[require(Hdr)]` (:32), and its extract runs only `With<Hdr>`.
- Fields:
  - `intensity`
  - `low_frequency_boost` and `low_frequency_boost_curvature`
  - `high_pass_frequency`
  - `prefilter: BloomPrefilter { threshold, threshold_softness }` (:201-214)
  - `composite_mode: EnergyConserving | Additive` (:218)
  - `max_mip_dimension` (default 512)
  - `scale: Vec2`
- Presets (:132-180): `NATURAL` (intensity 0.15, energy-conserving, no threshold, the default), `ANAMORPHIC` (scale 4×1), `OLD_SCHOOL` (0.05, threshold 0.6 / 0.2, Additive), `SCREEN_BLUR`.
- Order: `bloom.before(tonemapping).in_set(Core3dSystems::PostProcess)` (`bloom/mod.rs:78-79`).
- WebGL2: the mip chain is a `Vec<CachedTexture>` because "WebGL does not support binding specific mip levels for sampling" (`bloom/mod.rs:286-310`). It works the same, with a bit more overhead.
- Cost: one downsample and one upsample pass per mip, from half resolution, about 9 mips at 1080p. Cheap.
- HD-2D: Octopath's glow is a thresholded, soft, warm bloom on light sources and on the sky. Use `OLD_SCHOOL`-style settings: `Additive`, threshold about 0.8–1.0 in linear HDR, and emissive flames or light halos above 1.0. With `EnergyConserving` and no threshold, the whole frame gets soft, which is not the HD-2D look.

### 2.2 Tonemapping

- The enum is at `crates/bevy_render/src/view/mod.rs:283-336` and is re-exported as `bevy::core_pipeline::tonemapping::Tonemapping`. Values: `None`, `Linear`, `Reinhard`, `ReinhardLuminance`, `AcesFitted`, `AgX`, `SomewhatBoringDisplayTransform`, `TonyMcMapface` (default), `BlenderFilmic`, `KhronosPbrNeutral`.
- **LUT needed:** `AgX`, `TonyMcMapface`, `BlenderFilmic`. Without `tonemapping_luts` they log an error and sample a placeholder (`tonemapping/mod.rs:73-83,226-250`).
- **Analytic, no LUT:** `Linear`, `Reinhard`, `ReinhardLuminance`, `AcesFitted`, `SomewhatBoringDisplayTransform`, `KhronosPbrNeutral` (:216-252).
- **The LUTs are `include_bytes!` into the wasm** (`tonemapping/mod.rs:55-70`). File sizes (`luts/`): `tony_mc_mapface.ktx2` 354 320 B, `Blender_-11_12.ktx2` 308 985 B, `AgX-default_contrast.ktx2` 17 922 B. That is **681 KB raw**, and it is already zstd-compressed, so brotli barely shrinks it.
- The feature also pulls the `ktx2` crate and the `ruzstd` decoder (`zstd_rust`). The client already ships all of this (`tiny-swords-game/crates/client/Cargo.toml:34`).
- Option: `AcesFitted` or `KhronosPbrNeutral` with `tonemapping_luts` off saves roughly 0.7 MB plus the decoder code, at the cost of losing TonyMcMapface/AgX. **Our build uses `Tonemapping::Linear` today** (`tiny-swords-game/crates/client/src/render/light.rs:357`), so the LUT bytes are currently dead weight.
- Gemini's point 1 is correct in substance. With `Hdr` and `Linear`, anything above 1.0 clips per channel and shifts hue (bright flames turn yellow or white abruptly). A filmic curve plus `ColorGrading` is what an HD-2D grade needs.
- `Tonemapping::None` is a full passthrough: no grading, no dither (`tonemapping/mod.rs:120-147` warns about this).

### 2.3 ColorGrading

`bevy::render::view::ColorGrading` (`view/mod.rs:490`) is a component on the camera. It is applied inside the tonemapping shader, so it costs nothing extra and works on every backend. It has no effect with `Tonemapping::None`.

- `global: ColorGradingGlobal` (:519): `exposure` (EV), `temperature`, `tint`, `hue`, `post_saturation`, `midtones_range: Range<f32>`.
- `shadows` / `midtones` / `highlights: ColorGradingSection` (:585): `saturation`, `contrast`, `gamma`, `gain`, `lift`. **All are scalar `f32`, not per-channel.**

**Caveat for HD-2D:** Bevy's grading cannot tint shadows and highlights with different hues. There is no lift/gain color and no 3D LUT input. Octopath's cool-shadow / warm-highlight split must come from the lighting itself (warm sun, cool ambient, which is Gemini's point 2) or from our own post pass (§9).

### 2.4 DepthOfField

`bevy::post_process::dof::DepthOfField` (`crates/bevy_post_process/src/dof/mod.rs:78`), added by `PostProcessPlugin` (`bevy_post_process/src/lib.rs:35`).

- Fields:
  - `mode: DepthOfFieldMode::{Bokeh, Gaussian (default)}` (:122-139)
  - `focal_distance` (m, default 10)
  - `sensor_height` (default Super35, 18.66 mm)
  - `aperture_f_stops`
  - `max_circle_of_confusion_diameter` (px, default 64)
  - `max_depth` (default ∞)
- `DepthOfField::from_physical_camera(..)` also exists.
- Needs a perspective projection. It is removed for orthographic cameras (:682-687).
- Reads the **main depth buffer** (`ViewDepthStencilTexture`), not a prepass: `depth_view` at :790-794. It adds `TEXTURE_BINDING` to `Camera3d::depth_texture_usages` itself (:436-441). MSAA works: it uses `texture_depth_2d_multisampled` when `Msaa != Off` (:387-391).
- Order: `depth_of_field.after(bloom).before(tonemapping)` (:236), so it runs in HDR, before the effect stack.
- Cost:
  - Gaussian = 2 fullscreen passes, each looping up to the CoC radius.
  - Bokeh = 2 passes with 2 render targets (MRT) plus an auxiliary texture (:470-497).
  - About 0.3–1 ms at 1080p on a mid GPU (estimate). Keep `max_circle_of_confusion_diameter` around 12–20 px.
- **WebGL2: off.** `extract_depth_of_field_settings` returns at once when `!DEPTH_PREPASS_TEXTURE_SUPPORTED` and logs "Disabling depth of field on this platform…" (:669-673). The constant is false only for wasm32 without `webgpu` (`core_3d/mod.rs:7-31`).
- HD-2D: Octopath's tilt-shift is real DoF by depth. With our fixed 45° camera, `focal_distance` = distance to the ground at the screen centre gives the diorama look, and standing sprites and buildings blur correctly along their height (the current screen-Y bands cannot).
  - Billboards with `AlphaMode::Mask` write depth, so they focus correctly.
  - Alpha-**blended** VFX do not write depth. They take the depth of what is behind them, which is fine for flames on a prop.

### 2.5 Vignette, ChromaticAberration, LensDistortion

- `effect_stack/vignette.rs:31`: `intensity`, `radius`, `smoothness`, `roundness`, `center`, `edge_compensation`, `color`.
- `chromatic_aberration.rs:46`, `lens_distortion.rs:24`.
- One fullscreen pass, `post_processing.after(depth_of_field).before(tonemapping)` (`effect_stack/mod.rs:169-170`). Works on every backend; the client already uses `Vignette` on WebGL2.

### 2.6 DistanceFog

`bevy_pbr::DistanceFog` (`fog.rs:56`):

- Fields: `color`, `directional_light_color`, `directional_light_exponent` (the sun-glare in the fog), `falloff: FogFalloff::{Linear, Exponential, ExponentialSquared, Atmospheric}` (:103).
- Applied per fragment in the PBR shader, with no extra pass. All backends. Our `sky.rs` already uses it.
- HD-2D: Octopath uses a light, warm-tinted depth haze. It is cheap and stays.

### 2.7 VolumetricFog, FogVolume, light shafts

Types in `bevy_light` (`volumetric.rs`):

- `VolumetricFog { ambient_color, ambient_intensity, jitter, step_count (64) }` on the camera (:25).
- `FogVolume { fog_color, density_factor, density_texture (3D), density_texture_offset, absorption, scattering, scattering_asymmetry, light_tint, light_intensity }` (:78), an entity with a `Transform` (unit cube).
- `VolumetricLight` marker on a `DirectionalLight` with `shadow_maps_enabled` (:16). Point and spot lights can also be volumetric (`render/light.rs:1223-1227,1255-1259`).

Behaviour:

- Raymarching in screen space against the shadow map, always hardware 2×2 (`volumetric_fog/render.rs:468`).
- Order: `.after(Core3dSystems::MainPass).before(EarlyPostProcess)` (`volumetric_fog/mod.rs:100-103`). It reads the depth buffer (it sets `TEXTURE_BINDING`, `render.rs:702-712`).
- Cost: `step_count` × fragments covered by the volume. 64 steps fullscreen is the most expensive effect in this list (several ms on integrated GPUs). Use a low `step_count` (16–24), a volume that covers only the play area, or render at reduced cost by limiting the volume.
- **WebGL2: not supported.** The docs say "Requires using WebGPU on Wasm builds" (`volumetric.rs:22`), and the plugin has **no runtime guard**, so never add the component in the WebGL2 build.
- HD-2D: these are real sun shafts, the signature Octopath effect (light beams between trees and buildings). WebGPU/native only. WebGL2 keeps our screen-space shafts in `light_post.wesl`.

### 2.8 SSAO

`ScreenSpaceAmbientOcclusion { quality_level: Low|Medium|High (default)|Ultra|Custom{..}, radius (0.7285), constant_object_thickness (0.25) }` (`crates/bevy_pbr/src/ssao/mod.rs:117-145`).

- `#[require(DepthPrepass, NormalPrepass)]` (:113).
- Plugin: `ScreenSpaceAmbientOcclusionPlugin`, already in `PbrPlugin` (`lib.rs:221`).
- Requirements and limits:
  - Needs **`Msaa::Off`**: the extract logs an error and skips the camera otherwise (:505-511).
  - Uses compute and storage textures. In `finish()` the plugin **does not load** when `max_storage_textures_per_shader_stage < 5` (:61-70). WebGL2 has 0, so never.
  - Runs after the prepass and before the main pass (:85-89).
  - SSAO only darkens **indirect / ambient** light, not the sun (:96-98). TAA is "strongly recommended" against noise (:106-107).
  - Depth mips use R16Float if it is a storage format, else R32Float (:300-311).
- The doc comment says "not supported on WebGL2, and is not currently supported on WebGPU" (:110). In the code, WebGPU only fails if the adapter limit is < 5. WebGPU's default is 4 (`wgpu-types-30.0.2/src/limits.rs:435`), but Bevy asks for the adapter's limits, and desktop adapters usually report more. **Treat SSAO on WebGPU as unverified and test it in Chrome.**
- Cost: depth-mip compute + GTAO compute + denoise. 18 spp at High; 0.5–1.5 ms at 1080p (estimate). It also forces a depth + normal prepass, which redraws all geometry.
- HD-2D: our terrain already has per-vertex AO. The GLB models have baked outlines and flat palettes. SSAO is a "nice to have" on native/WebGPU, not essential (Octopath's AO is subtle).

### 2.9 Contact shadows (new in 0.20)

- `bevy::pbr::ContactShadows { linear_steps (16), thickness (0.1), length (0.3) }` on the camera (`contact_shadows.rs:36-58`), `#[require(DepthPrepass)]`. Plugin in `PbrPlugin` (`lib.rs:234`).
- Per light: `DirectionalLight.contact_shadows_enabled`, `PointLight.contact_shadows_enabled` (`point_light.rs:74`), and the same on `SpotLight`.
- Shader: screen-space raymarch in `pbr_functions.wesl:288-316,483-488,544-549`, only `@if(CONTACT_SHADOWS && DEPTH_PREPASS)`, only on shadow receivers.
- **WebGL2: no**, because `DepthPrepass` cannot work there. The depth copy after the prepass fails on WebGL2: `prepass/node.rs:248` ("TODO: Copy depth texture fails for WebGL2"), and the comment at `core_3d/mod.rs:10`. There is a `#[cfg(feature = "webgl")] _padding` in the uniform (:66), but that only affects layout.
- HD-2D: very useful for grounding sprites and props (Octopath's dark contact line under characters). On WebGL2, use a blob/decal shadow under units or a sprite-shaped shadow.

### 2.10 SSR

- `ScreenSpaceReflections` needs `DepthPrepass` + `DeferredPrepass` and works "only with deferred rendering" (`ssr/mod.rs:54,75-82`).
- Not on WebGL2 because of a Naga GLSL depth-sampling bug (:75-77).
- Our water, billboards and terrain use custom forward materials, so **not recommended**. Do water reflections in the water shader.

### 2.11 Anti-aliasing

- **MSAA**: the `Msaa` component on the camera (`view/mod.rs:248`), default `Sample4`, all backends. Restrictions:
  - SSAO, TAA and OIT need `Off` (OIT **panics**, `oit/mod.rs:136-142`).
  - Deferred forces `Off` (`core_3d/mod.rs:754-760`).
  - On WebGL2 the prepass textures are not bound when MSAA > 1 (`mesh_view_bindings.rs:404-406,884`).
  - DoF supports MSAA.
- **FXAA**: `Fxaa { enabled, edge_threshold, edge_threshold_min }` (`fxaa/mod.rs:58`), after tonemapping, all backends.
- **SMAA**: `Smaa { preset }` (`smaa/mod.rs:93`). Needs the `smaa_luts` feature (`SMAAAreaLUT.ktx2` 36 KB + `SMAASearchLUT.ktx2` 0.3 KB embedded, :294-330). All backends.
- **TAA**: `TemporalAntiAliasing { reset }`, `#[require(TemporalJitter, MipBias, DepthPrepass, MotionVectorPrepass)]` (`taa/mod.rs:113-115`), needs `Msaa::Off` (:152), runs in `EarlyPostProcess`.
  - Not on WebGL2 (needs DepthPrepass).
  - **Caveat for pixel art:** TAA blurs nearest-sampled pixel textures and ghosts on billboards that do not write motion vectors. Not recommended for HD-2D.
- **CAS** sharpening (`contrast_adaptive_sharpening/mod.rs:39`), all backends.
- Recommendation: MSAA 4× everywhere (geometry edges of the 3D props; alpha-masked sprites stay hard). Optionally `AlphaMode::AlphaToCoverage` on sprites for soft cut-outs when MSAA is on.

### 2.12 OIT

`OrderIndependentTransparencySettings { sorted_fragment_max_count (8), fragments_per_pixel_average (4.0), alpha_threshold }` (`oit/mod.rs:44-66`), plus `Material::enable_oit`.

- Storage buffers and per-pixel linked lists. Not WebGL2 (inferred: storage buffers).
- MSAA panics.
- Not needed: sprites use `Mask`, and VFX can use additive or sorted blend.

### 2.13 AutoExposure, MotionBlur

- `AutoExposure`: "requires compute shaders and is not compatible with WebGL2" (`auto_exposure/settings.rs:26`). Not added by default.
- `MotionBlur` needs the motion-vector prepass.
- Neither fits the HD-2D look.

---

## 3. Lights and shadows

### 3.1 Limits per backend

From `crates/bevy_pbr/src/render/light.rs`:

| Item | WebGL2 | Native / WebGPU | Where |
|---|---|---|---|
| `MAX_DIRECTIONAL_LIGHTS` | 1 | 10 | :229-236 (comment: "Adreno … any value above 1 will result in a crash") |
| `MAX_CASCADES_PER_LIGHT` | 1 | 4 | :237-244 |
| Shadow texture array layers | `max_texture_array_layers = 1`, `max_texture_cubes = 1` | from device limits (WebGPU default 256 → 42 cubes) | :1160-1174 |
| Point lights with shadows | ≤ 1 | ≤ layers / 6 | :1229-1233 |
| Spot lights with shadows | `layers − dir_shadow·cascades`, so **0** when the sun has shadows | `256 − 4·n_dir` | :1261-1267 |
| Point shadow view | `texture_cube` | `texture_cube_array` | `mesh_view_bindings.rs:265-282` |
| Directional shadow view | `texture_2d` | `texture_2d_array` | `mesh_view_bindings.rs:285-297`, `light.rs:1561-1567` |

Shadow casters are chosen with "shadow enabled lights first" (`:1270-1272,1577-1582`): "this should select lights based on relevance to the view instead of the first ones that show up in a query". So **we must turn `shadow_maps_enabled` on only for the N lights nearest the view ourselves.** Our pooled-light system in `light.rs` already does the choosing.

### 3.2 Clustered lights

- `MAX_UNIFORM_BUFFER_CLUSTERABLE_OBJECTS = 204` (`cluster/mod.rs:31`). This applies when storage buffers are not available, i.e. WebGL2. `ViewClusterBindings::MAX_INDICES = 16384` (:584-587).
- Storage buffers and **GPU clustering** are on when the adapter has compute shaders and `max_storage_buffers_per_shader_stage > 0` (:61-104). Native and WebGPU have both; WebGL2 falls back to CPU clustering.
- `ClusterConfig` on the camera (`bevy_light/src/cluster/mod.rs:107-140`). The default is `FixedZ { total: 4096, z_slices: 24, .. }` (:297-307). The docs suggest few Z slices for top-down games (:123-127), e.g. `FixedZ { total: 4096, z_slices: 4..8, .. }` for our narrow depth range.

### 3.3 Light components (fields)

- `DirectionalLight` (`bevy_light/src/directional_light.rs:73`):
  - `color`, `illuminance`, `shadow_maps_enabled`, `contact_shadows_enabled`
  - `soft_shadow_size: Option<f32>` (only with `experimental_pbr_pcss`)
  - `affects_lightmapped_mesh_diffuse`
  - `shadow_depth_bias` (0.02), `shadow_normal_bias` (1.8)
- `PointLight` (`point_light.rs:49`):
  - `color`, `intensity` (lm), `range`, `radius`, `shadow_maps_enabled`, `contact_shadows_enabled`
  - `soft_shadows_enabled` (PCSS)
  - `shadow_depth_bias` (0.08), `shadow_normal_bias` (0.6), `shadow_map_near_z` (0.1)
- `SpotLight` (`spot_light.rs:34`).
- `DirectionalLightShadowMap { size }`: resource, default 2048, power of two (`directional_light.rs:193-204`). `PointLightShadowMap { size }`: default 1024 (`point_light.rs:180-191`).
- `CascadeShadowConfigBuilder` (`cascade.rs:60`): defaults are 1 cascade on WebGL2 and 4 elsewhere, min 0.1, max 150, first bound 10, overlap 0.2 (:136-157). Cascades are texel-stable: power-of-two texel sizes (:189-192,223,280-290).
- `NotShadowCaster`, `NotShadowReceiver`, `TransmittedShadowReceiver` are in `bevy::light` (`bevy_light/src/lib.rs:264,272,282`).
- `ShadowFilteringMethod` is a camera component (`lib.rs:291-318`):
  - `Hardware2x2` (fast, 4 taps)
  - `Gaussian` (default; Castaño 13-tap via 9 samples)
  - `Temporal` (Jimenez spiral, noisy without TAA)

  All three use comparison sampling and work on WebGL2 (`shadow_sampling.wesl:252-272`).
- PCSS (`experimental_pbr_pcss`, `Cargo.toml:652`): the blocker search returns 0 on WebGL2 (`shadow_sampling.wesl:34-37,343-346`), so no soft shadows there.

### 3.4 Light textures (cookies)

`DirectionalLightTexture { image, tiled }` (`directional_light.rs:176`), `PointLightTexture`, `SpotLightTexture`. Feature `pbr_light_textures`.

- They run through the clustered-decal machinery (`decal/clustered.rs:35,282,410`), which needs binding arrays (`clustered_decals_are_usable` → `binding_arrays_are_usable`, `light_probe/mod.rs:775-790`).
- Browser WebGPU has no binding arrays, so cookies are **native only**.
- Moving cloud shadows (an HD-2D staple) must be done in our own terrain/prop shader: a scrolling noise that multiplies the sun term. That works on every backend.

### 3.5 Recommended shadow setup (verified constraints)

- **WebGL2:**
  - 1 sun with 1 cascade fitted tightly to the visible area (camera FOV 30°, 45° pitch, so the frustum footprint is small).
  - `DirectionalLightShadowMap { size: 2048 or 4096 }`. WebGL2's max texture is usually ≥ 4096; Bevy clamps to `max_texture_dimension_2d` (`light.rs:1537-1539`).
  - `Gaussian` filtering.
  - At most **one** shadowed point light (cube). Use it for the nearest fire at night, or not at all.
- **WebGPU / native:**
  - Sun with 2–3 cascades.
  - 4–8 shadowed point lights (torches, campfires, forges) nearest the view. Each costs 6 shadow-map renders of the casters in range, so keep `range` small (3–6 tiles) and use `NotShadowCaster` on terrain chunks far away if needed.
  - Contact shadows.
  - Volumetric sun shafts.

### 3.6 Alpha-masked billboards in shadows

- The shadow pipeline adds `MAY_DISCARD` for `Mask`, `Blend`, `Premultiplied`, `Add` and `AlphaToCoverage` (`render/light.rs:2585-2591`). The prepass/shadow shader then discards by alpha, so masked sprites cast **cut-out shadows** (`prepass/mod.rs:461-462`).
- Cull mode comes from the material in every pass, including shadows (`pbr_material.rs:1604-1612`).
- Billboards facing the camera cast shadows as seen from the sun, i.e. a card rotated toward the camera. Octopath does the same.
- For an `ExtendedMaterial` that discards in a custom `fragment_shader`, also provide `prepass_fragment_shader`. Otherwise the shadow uses the base material's alpha only.

---

## 4. Prepasses and depth access

- Markers in `bevy_core_pipeline::prepass` (`prepass/mod.rs:65-97`): `DepthPrepass`, `NormalPrepass`, `MotionVectorPrepass`, `DeferredPrepass`, `DepthPrepassDoubleBuffer`, `DeferredPrepassDoubleBuffer`.
- After the prepass, the depth buffer is **copied** into the prepass depth texture (`prepass/node.rs:245-253`). That copy is what breaks on WebGL2. So on WebGL2: no DepthPrepass, and with it no SSAO, contact shadows, TAA or motion blur.
- On WebGL2, reading depth is still possible in a custom pass, with `Msaa::Off`, binding `ViewDepthStencilTexture` as an unfilterable texture (`core_3d/mod.rs:13-15`). But Bevy turned DoF/SSR off on WebGL2 because Naga's GLSL depth sampling is buggy (`ssr/mod.rs:75-77`). **High risk; do not plan on it.**
- Cost of a depth+normal prepass on native/WebGPU: every opaque and masked mesh is drawn twice (all billboards and all 3D props). It gives early-Z in the main pass. Measure it; with many alpha-masked billboards it is usually a wash.

---

## 5. Batching and instancing

### 5.1 How Bevy batches

- Binned phases: an item is `MultidrawableMesh` only under `GpuPreprocessingMode::Culling`, `BatchableMesh` otherwise (`render_phase/mod.rs:979-1000,2299-2309`).
- Same mesh asset + same material instance (bind group) + same pipeline → one instanced draw.
- `GpuPreprocessingSupport::from_world` (`batching/gpu_preprocessing.rs:1545-1601`):

  | Mode | When |
  |---|---|
  | `None` (CPU) | `backend == Gl` or no compute (:1583-1590) |
  | `PreprocessingOnly` | the device lacks `INDIRECT_FIRST_INSTANCE | IMMEDIATES`, or has fewer than 12 storage textures / 10 storage buffers per stage (:1563-1575,1591-1595) |
  | `Culling` | otherwise, i.e. native desktop (multi-draw indirect + GPU occlusion/frustum culling) |

  Browser WebGPU has no immediates (push constants) and low storage-texture limits, so it is **expected to be `PreprocessingOnly`** (inferred).

### 5.2 WebGL2 batch size

- Mesh data lives in a `BatchedUniformBuffer`, capped at **4 KB** on WebGL2 because of slow shader compiles (`batched_uniform_buffer.rs:25-31`). The cap is 1 MB elsewhere.
- `MeshUniform` (`render/mesh.rs:527-570`) is 168 B, padded to a 176 B stride, so **4096 / 176 ≈ 23 instances per draw call** on WebGL2 (computed, not measured). 100 identical barrels on WebGL2 are therefore about 5 draws per pass.

### 5.3 Consequences for the GLB models

- Each GLB has **its own embedded PNGs** (`Palette`, `T_*`; checked with the GLB JSON, §6.4). Bevy loads them as separate `Image` assets, so **materials are never shared between different GLB files**.
- Instancing only works between entities of the **same** GLB, provided they use the same `Handle<StandardMaterial>` per primitive. Spawning the scene N times reuses the GLB's labelled material handles, so this holds automatically.
- Draws per model = primitives (materials): 1–10, see `assets/Models/budget.md`. Each pass draws them again: main, plus each shadow view that sees them.
- Different team colours are different GLBs, so separate batches.
- To share more batches on native, a texture atlas or array across models would be a build-side change. **Do not touch `assets/Models`; it would have to be done at load time in Bevy, if ever.**

---

## 6. glTF loading

### 6.1 Features and plugins

- `bevy_gltf = ["bevy_internal/bevy_gltf"]` (`Cargo.toml:320`) → `bevy_internal`: `bevy_gltf = ["dep:bevy_gltf", "bevy_world_serialization", "bevy_pbr?/bevy_gltf"]` (`crates/bevy_internal/Cargo.toml:286`).
- `bevy_gltf` itself forces `bevy_mesh` features `serialize`, `morph` and `bevy_mikktspace` (`crates/bevy_gltf/Cargo.toml:30-34`). It also brings the `gltf` 1.4 crate (KHR_lights_punctual, materials_*, `KHR_texture_transform`, `extras`, `names`, `utils`; :46-59), `serde_json`, `base64`, `percent-encoding`, `itertools`, `fixedbitset` and `async-lock`.
- `gltf_animation` (`Cargo.toml:581`) is only needed for animation clips. **Our models have no animations**: the windmill sails are a `part_sails` node rotated by the game.
- `GltfPlugin` is added by `DefaultPlugins` when the feature is on. `bevy_pbr`'s `bevy_gltf` feature registers `GltfExtensionHandlerPbr`, which turns each `GltfMaterial` into a `StandardMaterial` labelled `"Material{i}/std"` (`crates/bevy_pbr/src/gltf.rs:13-31,33-98,104-158`).
- Size cost: §10.

### 6.2 Spawning: scene vs manual

- **Scene:** `commands.spawn(WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/x.glb"))))`. It is `WorldAssetRoot`, not `SceneRoot`, in 0.20 (`examples/gltf/load_gltf_extras.rs:28-30`).
  - Each node becomes an entity with `Name`, a `Transform` and `GltfExtras` if it has extras (`loader/mod.rs:1574-1578`).
  - Each primitive becomes a child with `Mesh3d`, `MeshMaterial3d<StandardMaterial>`, `Aabb`, `GltfMaterialName` / `GltfMeshName` and the primitive's `GltfExtras` (:1690-1745).
  - Pro: no code. Con: about 2 + primitives entities per model.
  - Our FX sockets (`FX_fire`, `FX_sparkle`) are empty nodes with extras, so they show up as entities with `GltfExtras { value: String }` (JSON) and can be found with `Query<(&Name, &GltfExtras, &GlobalTransform)>`.
- **Manual (recommended for an RTS with hundreds of props):**
  - Load `Handle<Gltf>` (`bevy_gltf/src/assets.rs:18`), which has `nodes`, `named_nodes`, `meshes`, `materials`, `default_scene`.
  - `GltfNode { name, children, mesh: Option<Handle<GltfMesh>>, transform, extras }` (:98-115).
  - `GltfMesh { primitives: Vec<GltfPrimitive { mesh: Handle<Mesh>, material: Option<Handle<GltfMaterial>>, extras, material_extras }> }` (:56-64,164-178).
  - Get the `StandardMaterial` with `asset_server.load(GltfAssetLabel::Material{index, is_scale_inverted:false}.from_asset(path) + "/std")`. Label format: `label.rs:68-88` plus `gltf.rs:132`.
  - Or build our **own** material, e.g. an `ExtendedMaterial` with a tint, cloud shadow or team-colour index, from the `GltfMaterial` fields (`bevy_gltf/src/material.rs:14-189`).
  - Spawn one entity per (model, primitive) with a flat `Mesh3d` + `MeshMaterial3d` + `Transform`, and record the FX socket transforms from `GltfNode.extras` once per model type.
  - Animated parts (`part_*`) are separate `GltfNode`s: spawn them as children and rotate them.
- **Custom material while still using scenes:** register a `GltfExtensionHandler` (`loader/extensions/mod.rs:62-280`; `on_spawn_mesh_and_material` at :197) that inserts our material instead of `MeshMaterial3d<StandardMaterial>`. This is how `bevy_pbr` does it (`gltf.rs:140-158`). `GltfPlugin::add_custom_vertex_attribute` exists too.

### 6.3 Samplers, texture transform, coordinates

- `GltfPlugin::default_sampler` defaults to `ImageSamplerDescriptor::linear()` (`lib.rs:228,250`). The glTF sampler is layered on top (`loader/gltf_ext/texture.rs:7-47`):
  - `magFilter NEAREST` → `mag_filter Nearest`.
  - `minFilter NEAREST_MIPMAP_NEAREST (9984)` → `min Nearest`, `mipmap Nearest`.
  - Only when `anisotropy_clamp == 1`.
- **Our GLBs declare `magFilter 9728 (NEAREST)`, `minFilter 9984`, so they load as nearest without any setting.**
- `GltfLoaderSettings` (`loader/mod.rs:188-224`): `load_meshes`, `load_materials` (`RenderAssetUsages`), `load_cameras`, `load_lights`, `load_animations`, `include_source`, `default_sampler`, `override_sampler`, `validate`, `convert_coordinates`, `mesh_compression`. Pass them with `asset_server.load_builder().with_settings(|s: &mut GltfLoaderSettings| ..)`.
  - `load_meshes = RENDER_WORLD` frees the CPU copy.
- `KHR_texture_transform` is supported and read into `StandardMaterial::uv_transform` (`loader/mod.rs:1291-1293,1476`, `texture.rs:58`). Our models **do not use it** (`extensionsUsed: None`).
- The material conversion keeps `double_sided`, `cull_mode`, `unlit`, `alpha_mode` and `uv_transform` (`gltf.rs:92-96`). Our materials are single-sided, which the inverted-hull outline needs.
  - Bevy's `reflectance` default stays 0.5, because there is no `KHR_materials_specular`. On an HD-2D matte look, set `reflectance` to about 0.1–0.2 (or `perceptual_roughness` 1 is already set) to avoid a grey specular sheen.
- Coordinates: our GLBs face +Z with Y up, which is glTF = Bevy. `GltfConvertCoordinates` default (`lib.rs:230-252`) leaves them as they are.

### 6.4 What the user's GLBs contain (read-only check of the JSON chunk)

| File | Nodes | Materials | Images |
|---|---|---|---|
| `Props/campfire/Campfire.glb` (75 KB) | `body` (mesh, 4 primitives), `FX_fire` (extras `{"tsw_fx":"fire","sprite":"FX/fire.png","frames":8,"fps":10,"height_m":0.9,...}`) | `Palette`, `T_greystone`, `T_warmwood`, `T_warmend`, all `OPAQUE`, single-sided | 4 PNGs embedded |
| `Buildings/House/House_Blue.glb` (510 KB) | `body` (7 primitives) | — | 7 PNGs |
| `Props/windmill/Windmill.glb` | `body` + `part_sails` (mesh) | — | — |
| `Props/chest_open/chest_open.glb` | `body` + `FX_sparkle` + `FX_sparkle.001` (extras) | — | — |

- Attributes are always `POSITION`, `NORMAL` and `TEXCOORD_0`: no tangents, no vertex colours, no skin.
- Texture memory is small, but there are many separate images (one copy of the palette per GLB).

---

## 7. Per-instance tint and data

| Option | Backends | API | Notes |
|---|---|---|---|
| **`MeshTag(u32)`** | all, WebGL2 included | `bevy::mesh::MeshTag::new(v)` (`crates/bevy_mesh/src/components.rs:205-226`) | Stored in `MeshUniform.tag` (`render/mesh.rs:561-562`). Read in WESL with `mesh_functions::get_tag(instance_index)` (`mesh_functions.wesl:154-157`). `instance_index` is always in the fragment `VertexOutput` (`VERTEX_OUTPUT_INSTANCE_INDEX` pushed unconditionally, `render/mesh.rs:3401`; `forward_io.wesl:112-113`). **Does not break batching.** Example: `examples/shader/automatic_instancing.rs` (wasm = true). |
| `ExtendedMaterial<StandardMaterial, Ext>` + MeshTag | all | `MaterialExtension` (`extended_material.rs:31`), `ExtendedMaterial` (:151) | Fragment: `let tag = mesh_functions::get_tag(in.instance_index);` → index into a small uniform palette (team colour, highlight, flash, fog-of-war dim). Keeps PBR lighting, shadows and fog. Bind slots ≥ 100. Pad uniforms to 16 B on WebGL2. |
| `GpuComponentArrayBuffer` | native + WebGPU (storage buffer) | `bevy::render::gpu_component_array_buffer::{GpuComponentArrayBuffer, GpuComponentArrayBufferPlugin}` (`gpu_component_array_buffer.rs:30-60`) | Bevy manages the `MeshTag` as the index into a per-component storage array. `BufferUsages::STORAGE`, so **not WebGL2** (inferred). Example `examples/shader/gpu_component_array_buffer.rs`. |
| One material per tint | all | separate `Handle<StandardMaterial>` | Breaks instancing; fine for a few states such as selected or under construction. |
| Vertex colours | all | `ATTRIBUTE_COLOR` multiplies `base_color` | Per-mesh, not per-instance. |

**Recommendation:** one `ExtendedMaterial` type for all 3D props and buildings, with a `MeshTag` that encodes small per-instance flags (selection highlight, damage flash, construction progress, fog dim). It works on all three backends and keeps batching.

---

## 8. Custom post-process nodes (0.20 = render systems, no render graph)

- **`FullscreenMaterial`** (`crates/bevy_core_pipeline/src/fullscreen_material.rs:49,80-133`). This is what `DioramaPost` uses today.
  - Binds only `screen_texture` + a filtering sampler + `uniform T` (:145-150). **No depth, no prepass, no previous frame.**
  - Default order: `in_set(Core3dSystems::PostProcess).before(tonemapping)`, which can be overridden with `schedule_configs` (:93-101).
  - All backends.
- **Hand-written render system** (`examples/shader_advanced/custom_post_processing.rs`, wasm = true):
  - Add a system to the `Core3d` schedule in `Core3dSystems::PostProcess` (:64-72).
  - Use `ViewQuery<..>` + `RenderContext`, and `view_target.post_process_write()` for ping-pong (:140-200).
  - It can bind anything: `ViewDepthStencilTexture` (native/WebGPU), `ViewPrepassTextures`, a LUT, a history texture.
  - Use this for an HD-2D grade pass that needs depth (a 3D LUT split-tone or depth-aware haze) on WebGPU/native.
- Effect order in `Core3d`: Prepass → (SSAO) → MainPass (opaque, SSR, transparent, OIT resolve) → volumetric fog → EarlyPostProcess (TAA) → PostProcess: bloom → DoF → effect stack → **tonemapping** → FXAA/SMAA → CAS → our after-tonemapping passes.
  - Sources: `ssao/mod.rs:85-89`, `volumetric_fog/mod.rs:100-103`, `taa/mod.rs:71`, `bloom/mod.rs:78`, `dof/mod.rs:236`, `effect_stack/mod.rs:169`, `fxaa/mod.rs:104`, `contrast_adaptive_sharpening/mod.rs:121-124`.

---

## 9. Mapping Octopath Traveler II's HD-2D look to Bevy, per backend

| HD-2D element | Native / WebGPU | WebGL2 fallback |
|---|---|---|
| Tilt-shift by depth (strong DoF top and bottom) | `DepthOfField` Gaussian (or Bokeh for highlights), focus on the ground at the screen centre | keep the screen-Y band blur (`DioramaPost`) |
| Warm key light, cool ambient, long shadows | `DirectionalLight` (warm) + `GlobalAmbientLight`/`AmbientLight` (cool), low sun elevation | same |
| Soft shadow edges | `ShadowFilteringMethod::Gaussian`, 2–3 cascades, optional PCSS (native) | Gaussian, 1 cascade, 2048–4096 map |
| Torches and fires that cast shadows | 4–8 shadowed `PointLight`s nearest the view | 1 shadowed point light at most; the rest unshadowed (204 max) |
| Grounding / contact shadows | `ContactShadows` + SSAO (if available) | blob shadows under units; vertex AO on terrain |
| Light shafts | `VolumetricFog` + `VolumetricLight` on the sun | screen-space shafts in `light_post.wesl` |
| Bloom on lights | `Bloom` Additive with threshold, emissive flames > 1.0 | same |
| Filmic curve + grade | `TonyMcMapface`/`AgX`/`AcesFitted` + `ColorGrading` (+ a custom LUT pass for split tone) | same (all work) |
| Vignette, slight chromatic aberration | effect stack | same |
| Depth haze | `DistanceFog` | same |
| Cloud shadows | custom shader term (cookies are native only) | same custom shader term |
| Pixel-crisp textures | nearest samplers (GLB already nearest), MSAA for geometry edges, no TAA | same |

---

## 10. Wasm size (measured)

The project numbers in `tiny-swords-game/Cargo.toml:25-30` are for the full client after `wasm-bindgen` + `wasm-opt`: "z" gives 28.0 MB (-O3) / 25.4 MB (-Oz), about 8 MB over the wire with br/gzip. `web/pkg/ts_client_bg.wasm` is 25.6 MB.

**Probe method.**

- Scratch crate at `C:/Users/User/AppData/Local/Temp/claude/16e3dd9b4f8bcb4c/2cf28c8e-a4db-43b9-b20f-bce43fe3b44e/scratchpad/sizeprobe`.
- Bevy 0.20.1 with the client's exact feature list, the same `wasm-release` profile ("z", fat LTO, 1 CGU, panic abort) and the project `Cargo.lock`.
- A minimal app: `DefaultPlugins`, a camera with `Bloom`, a sun with shadows, a cube with `StandardMaterial`, a UI `Text`. With `gltf`, it also spawns a `WorldAssetRoot`.
- Then `wasm-bindgen` and `wasm-opt -Oz`. Sizes in bytes:

| Variant | rustc .wasm | after wasm-bindgen | after `wasm-opt -Oz` | gzip -9 of the -Oz file |
|---|---|---|---|---|
| A: `webgl2` (today's list) | 51 308 603 | 56 847 400 | **21 277 512** | **6 739 594** |
| B: A + `bevy_gltf` | 53 216 205 | 58 758 201 | **22 279 524** (+1 002 012, +4.7 %) | **7 059 829** (+320 235) |
| C: `webgpu` instead of `webgl2` | 49 062 241 | 54 571 201 | **19 697 152** (−1 580 360) | **6 090 942** (−648 652) |

**Conclusions.**

- Adding `bevy_gltf` costs about **+1.0 MB raw / +0.32 MB gzip**, about 4–5 % of the client. Brotli will be a little smaller.
  - It includes the `gltf`/`gltf-json` parser, `bevy_world_serialization` and the `bevy_mesh` morph/mikktspace/serialize code.
  - `gltf_animation` (`bevy_animation`) is **not** needed and was not measured.
  - The other route avoids the loader entirely: convert the GLBs offline into a tiny custom mesh format read with our own loader. The cost of that is losing `GltfExtras`/sockets unless we export them ourselves. Given +0.3 MB on the wire, keep `bevy_gltf`.
- The WebGPU build is **smaller** than WebGL2: no wgpu-core GLES backend, glow or GLSL writer; it uses the browser's WGSL compiler. A dual build adds no download for any one user.
- The `webgpu` feature needed one crate that was not cached (`termcolor 1.4.1`, a naga/codespan dependency). The project `Cargo.lock` will gain it when the feature is added.
- The `tonemapping_luts` LUT bytes (681 KB raw, already compressed) are inside all three numbers.

---

## 11. Corrections to the Gemini report (USER-INPUT.md)

1. "`Linear` with `Hdr` cuts above 1.0; use TonyMcMapface or ACESFitted": **correct.** Both are available; TonyMcMapface needs the LUT feature, which we already ship.
2. Warm sun / cool ambient: correct as an art direction. Bevy supports it directly: `DirectionalLight.color` vs `GlobalAmbientLight`/`AmbientLight.color`.
3. Ambient share and sun height: an art choice. Nothing in Bevy limits it.
4. "Enable shadows on the 4–6 nearest PointLights": **only possible on WebGPU/native.** On WebGL2 Bevy renders **at most one** point-light cube shadow (`render/light.rs:1174,1229-1233`). With 6 shadowed point lights each draws the casters 6 times, so 36 extra shadow views; keep ranges short.
5. "Add SSAO and a real DepthOfField": both are **impossible on WebGL2** in Bevy 0.20 (DoF self-disables, SSAO plugin not loaded).
   - DoF works on WebGPU.
   - SSAO on WebGPU depends on the adapter limit (`ssao/mod.rs:61-70`), and Bevy's docs call it unsupported. Needs a test.
