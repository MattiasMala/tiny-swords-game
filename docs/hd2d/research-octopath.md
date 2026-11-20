# Research: how Octopath Traveler II and the HD-2D games render their look

Date: 2026-11-19. Scope: Octopath Traveler (OT1, 2018), Octopath Traveler II (OT2, 2023), Triangle Strategy (2022),
Live A Live HD-2D (2022). All are Unreal Engine 4 games. This is a design-phase research note: it describes the target
look and how it is most likely built, and maps it to our Bevy 0.20 client (WebGL2 in the browser, native for dev).

## 0. Sources and confidence

No Square Enix / Acquire talk breaks the OT renderer down pass by pass. The facts below come from four kinds of source,
and each claim is tagged with one of them:

| Tag | Meaning |
|---|---|
| **[DEV]** | A developer said it (interview or conference slides). |
| **[DF]** | Digital Foundry analysis, or press summaries of it. |
| **[OBS]** | My own observation of official 1920x1080 Steam screenshots (section 13), with luminance measurements I took myself. |
| **[INF]** | Inference: standard UE4 practice plus what the screenshots show. Treat it as likely, not confirmed. |

Primary sources used:

- Unreal Engine spotlight, OT1 (2019): "we decided to add a point light simultaneously with the visual effects ... By
  adding a point light together with the visual effects, the light could create shadows" of the characters on the
  environment. Also: "we looked at a lot of classic games from the PlayStation one era as a reference."
  https://www.unrealengine.com/en-US/spotlights/octopath-traveler-s-hd-2d-art-style-and-story-make-for-a-jrpg-dream-come-true
- Unreal Engine developer interview, OT2 (2023): dynamic day and night lighting built with **Sequencer**. The exploration
  camera is fixed. Battle cameras rotate up to about 90 degrees, and some events rotate 180 degrees. In OT1 the team used
  "lighting tricks, combining 2D and 3D approaches" so characters and backgrounds fit together. Quality settings are
  tuned per platform with console variables.
  https://www.unrealengine.com/en-US/developer-interviews/octopath-traveler-ii-builds-a-bigger-bolder-world-in-its-stunning-hd-2d-style
- UNREAL FEST WEST '22, Live A Live HD-2D (Square Enix + Historia). Slides:
  https://docswell.com/s/EpicGamesJapan/Z32GJ5-UE_UFE22W_SQEX_Historia . Report:
  https://gamemakers.jp/article/2023_02_21_30973/ . This is the most technical primary source on HD-2D. Its key
  statements:
  - The talk describes Octopath, "the progenitor of HD-2D", as **「強いDoF＋ビネット＋トーンの浅いカラー」**, that is,
    *strong DoF + vignette + shallow-toned (low-contrast, muted) colour*, used to push 「情緒」 (mood, emotion). Live A Live
    deliberately reduced DoF and vignette and added chromatic aberration.
  - Outdoors, the pixel-art characters' shadows come from the **DirectionalLight**. Indoors there is no directional
    light, and a **round blob shadow decal** gives grounding. Its strength is adjustable per map.
  - A **common ratio between the "emissive" part of the pixel art and the part that receives lighting** applies to
    sprites, and characters can be brightened per map so they do not get too dark in caves.
  - The camera looks down from above and uses a **telephoto lens**, so the screen edges do not distort.
  - Characters that go behind walls make the occluding background **fade**.
  - The renderer started deferred, and the team kept screen percentage at 100% because lower values visibly broke the
    pixel art. Turning off AA made the background unstable, so FXAA stayed on.
  - Battle hits flash a light that hits the floor, and a PointLight recreates the original's full-screen colour flash.
- 4Gamer interview, Triangle Strategy (Asano): the method is to "prepare materials at a deformed level, then add
  realistic effects on top", not to start photoreal and reduce. "Realistic lighting on deformed characters" is what
  makes the diorama feel. https://www.4gamer.net/games/553/G055388/20220228038/
- Digital Foundry on OT1 (2018), via press summaries: alpha transparency, particles, advanced (real-time) lighting,
  **screen-space reflections**, **high-quality bokeh depth of field**. It ran at 720p docked and 1024x576 portable, at
  30 fps. Commenters noted "constant hexagon lens flares".
  https://www.nintendolife.com/news/2018/07/video_octopath_traveler_earns_digital_foundryrs_respect_for_blending_old_with_new ,
  https://mynintendonews.com/2018/07/18/digital-foundry-take-on-octopath-traveler-for-nintendo-switch/ ,
  https://www.resetera.com/threads/digital-foundry-vs-octopath-traveler-a-90s-style-jprg-brought-to-life-with-cutting-edge-tech.56138/
- OT2 PC tweak guide: Engine.ini `r.DepthOfFieldQuality=0`, `r.BloomQuality=0` remove DoF and bloom. This confirms both
  are standard UE4 post-process features, not baked into the art. https://gamepretty.com/octopath-traveler-ii-how-to-turn-off-depth-of-field/
  PCGamingWiki lists FXAA as the AA method.
- Wikipedia "HD-2D": dynamic lighting, depth of field, tilt-shift, bloom, volumetric lighting and fog, particles.
  https://en.wikipedia.org/wiki/HD-2D
- Community recreations (useful for implementation, not as proof of what Square Enix does): DX12 HD-2D pipeline with
  alpha-tested sprite shadow maps (alpha < 0.9 discarded), screen-space contact shadows to ground sprites, and a
  64-tap golden-angle bokeh DoF, then ACES. https://dev.to/gaurav_de/creating-an-hd-2d-rendering-pipeline-on-dx12-205k .
  Unity forum thread on the "billboard vs shadow angle" problem:
  https://discussions.unity.com/t/how-do-games-like-octopath-traveler-handle-the-angle-of-shadows-and-is-this-even-possible-in-unity-urp/246459

## 1. The formula in one paragraph

HD-2D is **low-resolution, unfiltered pixel art on blocky low-poly 3D geometry, plus flat sprite characters, viewed
through a fixed, high, telephoto perspective camera, and lit like a theatre stage**. That means one strong warm key
light with long, dark, sharp-edged shadows, deep low-key shadow areas, and pools of local light from lamps, braziers and
effects. On top of that sits a heavy filmic post stack: tilt-shift **bokeh DoF** that blurs foreground and background
hard, a **strong vignette** that sinks the corners close to black, wide **bloom** with HDR glows, volumetric haze and
light shafts, muted "shallow" colour grading, and lots of floating particle motes. The result reads as a lit miniature
diorama filmed with a macro lens. The art itself stays crisp: nearest filtering, 100% resolution, no blur on the
in-focus band.

## 2. Camera

| Element | What it looks like | How it is likely built | Importance |
|---|---|---|---|
| Projection | Perspective, but almost no convergence: vertical edges of buildings lean only slightly toward the bottom of the frame. | UE4 CineCamera or a regular camera with a **narrow FOV (telephoto)** [DEV, Live A Live: 「カメラを望遠に」]. From the screenshots I estimate about 20 to 30 degrees vertical FOV [OBS]. | must |
| Pitch | High 3/4 view. Building facades are clearly visible, and the ground plane is compressed to about 0.5 to 0.6 of its true depth. | Pitch about **30 to 40 degrees below the horizon** in exploration [OBS estimate from facade-to-ground foreshortening]. Battles use a lower, more frontal camera of about 15 to 25 degrees. | must (but see the RTS note) |
| Heading | Fixed, looking "north". No free rotation in exploration [DEV]. | Sequencer moves it only in events and battle skills. | must |
| Framing | The camera sits close above the action, and **foreground props (fences, bushes, roof edges, pillars) are deliberately placed between camera and subject** so they appear as huge blurred shapes at the bottom and sides of the frame (ot1_1, ot1_2, ot2_1, ot2_3). | Level design: near-camera "framing" geometry. | should |
| Occluder fade | Walls and cliffs between the camera and the character fade out. | UE4 Layers plus material opacity fade [DEV, Live A Live]. OT uses similar cut-aways. | nice (RTS: units behind tall buildings) |

**RTS note.** Our camera is pitch 45 degrees with FOV 30 degrees (`crates/client/src/render/camera.rs`). FOV 30 is
already in the HD-2D range. A 45 degree pitch shows more ground than Octopath, which is good for RTS readability but
shows less facade. The look gets closer to OT at **38 to 42 degrees**. Treat this as an option to test with
screenshots, not a requirement. The focal plane must follow the camera target (screen centre), because the RTS has no
single "player".

## 3. Depth of field (tilt-shift), bokeh and lens

| Element | What it looks like | How it is likely built | Importance |
|---|---|---|---|
| Focus band | A horizontal band of about 30 to 45% of the screen height around the subject is pin-sharp. Above it, distant terrain blurs progressively. Below it, near-camera objects blur **very strongly**, with radii of 20 to 40 px at 1080p on the nearest props, more than the background [OBS: ot1_1, ot1_2, ot2_1, ot2_3]. | UE4 **Bokeh/Gaussian DoF driven by real scene depth** with a short focal distance and a wide aperture [DF "high quality bokeh DoF"; PC cvar `r.DepthOfFieldQuality`]. Because the camera looks down at the ground, depth varies with screen Y. This produces the tilt-shift look **for free**: it is not a screen-space band, it follows geometry. A tall building in the far band is blurred top to bottom, and a near pillar is blurred even where it crosses the middle of the screen. | **must** |
| Focus distance | Locked to the controlled character / scene subject. It does not hunt or animate during exploration. Battle and menus use a very shallow focus, so the background behind the UI is fully blurred (ot2_2). | Fixed focal distance per camera setup. Aperture changes are used for scene transitions [DEV, Live A Live]. | must |
| Bokeh shape | Out-of-focus highlights (lamps, sparkles, sunlit leaves) become soft discs or **hexagons**. You can see them in the cave battle foreground (ot1_3) and in the fireflies (ot2_4). | UE4 bokeh DoF with a shape texture. | should (bokeh shape); must (bright highlights spread into discs rather than smears) |
| Near/far asymmetry | The near field is blurrier than the far field at equal screen distance from the focus band. | A physically based circle of confusion: CoC grows faster in front of the focal plane. | should |
| Lens flare | Translucent hexagonal ghosts and a big soft glare across the frame when the sun or a bright source is on screen (ot1_10). | UE4 **image-based lens flare** (bloom-buffer ghosts with a hexagon bokeh texture). | nice |
| Chromatic aberration | Subtle colour fringing at the screen edges in OT. Stronger and hit-pulsed in Live A Live [DEV]. | UE4 "Scene Fringe". | nice (subtle, edges only) |

## 4. Lighting

| Element | What it looks like | How it is likely built | Importance |
|---|---|---|---|
| Sun / key light | One strong, **warm (golden, about 3500 to 4500 K look)** directional light at a **low-to-mid elevation**. Shadows are long, diagonal and fall toward the camera or lower-right. A character's shadow on the ground is about 1 to 2 times the sprite height (ot1_1, ot1_10, ot2_3, ot2_6). | A stationary or movable UE4 DirectionalLight with cascaded shadows [DEV: directional light casts the sprite shadows, Live A Live]. | **must** |
| Key-to-shadow ratio | Very high. Sunlit ground versus shadowed ground of the same material differs by about **3:1 to 6:1 in display luminance** [OBS]. Shadowed areas are allowed to go nearly black at the frame edges. The images are **low-key**: the mean frame luminance is only about 50 to 85 / 255 in exploration shots, while the lit centre is 100 to 155 / 255. | Low skylight intensity, strong sun, plus filmic tonemapping. | **must** |
| Ambient / fill colour | Depends on the area. In forests and towns, shadows are dark olive or brown with low saturation (ot2_1, ot1_1): the fill is a dim, warm-neutral bounce. In open bright areas (desert, snow), cast shadows turn **cool blue/cyan** from the sky fill (ot1_9). At night the fill is deep blue (ot2_6, ot1_8). So "warm sun + cool sky" is right for open, bright and night scenes, but forests and towns keep warm, dark shadows. | UE4 SkyLight (captured or flat colour) at low intensity, tinted per area, plus height fog inscattering. | must |
| Time of day (OT2) | Two states, **Day and Night**, toggled by the player with a smooth crossfade [DEV]. Day: golden key, olive shadows, bright haze. Night: a cool, low-intensity moon key (blue-white), deep navy ambient, **warm lamps and windows become the dominant lights**, glowing motes, stars in the sky (ot2_6). No dusk state exists as a separate mode, though transitions pass through warm tones. | Sequencer animates light colour, intensity and angle, skylight, fog, post-process volume (grade), and emissive toggles [DEV]. | must (our game has a continuous cycle: interpolate between keyframes built from these two poles plus a dusk key) |
| Point lights (lamps, torches, braziers, windows) | Each brazier or lantern makes a **tight warm pool** on the ground and nearby walls with a fast falloff (radius about 2 to 4 tiles). The flame sprite itself blooms (ot1_2, ot1_5, ot2_3, ot2_6). The pools are bright enough to read in daylight inside shaded streets. Flicker is subtle. | UE4 point lights with inverse-square falloff and a small attenuation radius. Shadows from these lights are rare. You cannot see clear lamp-cast character shadows in the town shots [OBS]. | **must** (pools); nice (lamp shadows) |
| VFX lights | Every skill or hit effect **spawns a coloured point light** that lights the ground and **casts character shadows** [DEV, OT1]. The light flashes on hits [DEV, Live A Live]. Example: blue magic lights the whole battlefield blue (ot2_5). | A point light attached to the Niagara/Cascade emitter with an animated intensity curve. | should (big VFX: spells, explosions, building destruction, fires) |
| Light on sprites | Sprites **receive** light colour and intensity. They go warm near braziers, blue at night and dark in shadow, but they are **flat-lit**: the whole sprite gets one value. There are no visible normal-mapped highlights and no self-shading [OBS]. A floor keeps them readable: the **emissive vs lit ratio** [DEV, Live A Live], plus a per-map brightness lift. | Lit translucent or masked material whose normal faces the camera (or up), with emissive = albedo x k (k about 0.2 to 0.4), lit = albedo x lighting x (1 - k). Normal maps are not confirmed for any HD-2D title. | **must** |
| Rim light | None as a systematic effect. Bright sprites against dark backgrounds get bloom halation instead. | none | not needed |
| Gobos / dappled light | Large moving patches of light and shadow on the ground from canopy and clouds (ot2_1, ot2_3, ot2_4: bright "spotlight" pools in the middle of darker squares). This gives the theatre-stage feel: **the subject area is lit, the surroundings fall into shadow**. | Directional light **light function** (cloud or canopy texture), shadow-only foliage cards, and level-designed light pools. | should |

## 5. Shadows

| Element | What it looks like | How it is likely built | Importance |
|---|---|---|---|
| Sprite cast shadows (outdoors) | Every character, tree and sprite prop casts its **silhouette** onto the 3D ground in the sun direction. The shadow is a skewed, stretched copy of the pixel shape, legs included. It is fairly **sharp** (PCF-soft by only 1 to 2 screen px) and **dark** (about 25 to 40% of the lit ground luminance) [OBS ot1_1, ot1_10, ot2_3, ot2_4]. | The directional light's shadow map rendered from a **masked (alpha-tested) sprite** [DEV: Live A Live outdoors]. The sprite card probably casts while not facing the light. HD-2D sprites are camera-facing quads that only yaw (or do not rotate at all with the fixed camera). With a fixed heading, the silhouette stays consistent. | **must** |
| Blob shadows (indoors / no sun) | A soft round dark ellipse under each character. | A decal, with strength per map [DEV, Live A Live]. | should (night: when the moon key is too weak, add blob shadows under units so they stay grounded) |
| Environment shadows | 3D buildings, cliffs and props cast long, crisp shadows. Tree sprites cast shadows with leaf-cluster holes. | The same shadow map. The cascade is focused on the visible area. | **must** |
| Contact / ambient occlusion | Darkening where walls meet the ground, under eaves, in stair crevices and under props. It is strong and helps the miniature read. Some is painted into the pixel textures, some is **SSAO** (UE4 default; user tweak files touch `r.AmbientOcclusionLevels`) [INF]. Sprites look firmly "planted": no visible gap between feet and shadow. | SSAO, painted AO in textures, and a sprite shadow start that touches the feet (small depth bias). | should |
| Shadow colour | Not black. It takes the fill colour: olive/brown in forests, blue-cyan in deserts and snow, navy at night. | Skylight fill plus the grade. | must |

## 6. Materials and textures

| Element | What it looks like | How it is likely built | Importance |
|---|---|---|---|
| Environment | Low-poly blocky geometry (terraces, stone steps, cliffs as stacked slabs) textured with **low-resolution pixel-art tiles**. Texels are visibly square and roughly the same density as the sprites' pixels (ot1_10, ot2_1). Some brick and roof patterns are geometry-modelled (bevelled stones). | Point/nearest sampling, few mips or none. The texel density is matched to the sprite pixel size. | **must** |
| Specular | Mostly matte. Water, wet stone, metal and the sea get specular glints. | Low specular on terrain. | must (keep the terrain matte) |
| Emissive | Windows, lamps, flames, magic and floating motes are HDR-bright so they bloom. | Emissive materials over 1.0. | must |
| Sprites | Crisp pixel art with no smoothing, rendered at 100% screen percentage [DEV]. FXAA stays on but only softens 3D edges slightly. Sprite resolution in OT2 is higher than OT1 (taller characters) [DEV]. | Nearest filtering, a lit-with-emissive-floor material. | **must** |
| Foliage | Trees and bushes are **pixel-art cards** (sometimes several crossed or layered planes) with alpha masks. They cast holey shadows and sway gently. | Masked foliage cards with vertex wind. | must (matches our 2D vegetation decision) |

## 7. Post-processing stack

Order: lighting → fog/volumetrics → translucency + VFX → DoF → bloom → tonemap (ACES filmic) and LUT grade → vignette
and fringe → FXAA → UI.

| Element | What it looks like | Likely implementation | Importance |
|---|---|---|---|
| Tonemapping | Filmic. Highlights roll off softly into warm white, there is no hard clip, and shadows get a toe that crushes the deepest values. | UE4 default **ACES filmic tonemapper** (UE 4.15+). | **must**: a filmic curve with a highlight shoulder. TonyMcMapface or AgX, or ACES as the closest match. |
| Bloom | **Wide and strong**. Every bright area (sunlit stone, sky, lamps, magic, white clothing) gets a large soft halo. Bright areas bleed into dark neighbours, which gives the hazy, dreamy glow. Two components: a tight glow on emissives and a very wide, low-level haze across the frame (ot1_10, ot2_1, ot2_4, ot1_9). | UE4 convolution or standard bloom with a raised intensity. The threshold is close to UE4's energy-conserving default, so moderately bright surfaces also bloom. | **must** |
| Vignette | **Strong**. In exploration shots, corners sit at roughly **10 to 25% of the centre luminance** (ot1_1: centre 155, corners about 19 to 37 / 255; ot2_1: centre 156, corners 9 to 34; ot2_3: centre 80, corners 3 to 39) [OBS]. Part of that is dark scene content, but the falloff is visible on every exploration shot. Corners also become **highly saturated** and take the scene hue: dark red-brown in towns, dark green in forests (corner saturation 0.6 to 0.95). So it is a multiplicative darkening, not a grey overlay. | UE4 Vignette Intensity set well above the default 0.4 [DEV: "strong vignette" is an OT trait]. | **must** |
| Colour grading | **"Shallow tone"** (トーンの浅いカラー): mid-tones are slightly desaturated and warm. The whole frame is pulled toward amber/sepia in towns and at dusk (ot1_1, ot1_2, ot2_4), toward olive in forests, and toward teal-navy at night. The deep shadows are dark but still tinted. The overall image looks like an aged photograph or film print, not a saturated cartoon. Mean saturation of the lit centre is about 0.2 to 0.4 even in colourful scenes [OBS]. | Per-area post-process volumes with a LUT or colour-grading controls (white balance, shadow/mid/high tints), animated by Sequencer for day and night [DEV + INF]. | **must** |
| Volumetric fog / height fog | Haze fills the air, thicker toward the top (far) part of the frame, with warm inscattering. Mist sheets float near waterfalls and rivers (ot2_1). Caves have blue fog banks catching lamp light (ot1_3, ot1_8). | UE4 Exponential Height Fog with volumetric fog, plus hand-placed **fog cards** (soft, scrolling translucent planes). | **must** (the distance haze); should (local fog cards) |
| Light shafts / god rays | Clearly visible diagonal sun shafts in forests and towns, and backlit dust (ot1_1 top, ot1_10, ot2_1). | Volumetric fog that the directional light shadow-masks, plus authored light-shaft cards. | should |
| Lens flare | Hexagon ghosts when bright light enters the frame. | UE4 image-based lens flare. | nice |
| Chromatic aberration | Subtle at the edges. | Scene fringe. | nice |
| Film grain | Not noticeable in OT. | none | not needed |
| Heat haze | Only in specific fire and desert scenes, if at all. | Refraction distortion material. | nice |
| Anti-aliasing | FXAA. No TAA blur on the pixel art; the art must stay crisp [DEV]. | FXAA | must (no temporal smear on sprites) |

## 8. Water

- **Looks:** Rivers and the sea are **dark and fairly opaque**: deep green-brown in forests (ot2_1), navy at night
  (ot2_6). Small animated pixel ripples cross the surface. The main feature is **many tiny bright specular sparkles**
  that bloom: sun or moon glitter on the open sea (ot2_6). There is white foam and splash around rocks and boats.
  Waterfalls are scrolling streaks topped with a big **mist cloud** sprite that catches the light (ot2_1). Reflections
  are hinted at (DF lists **SSR**), but they are dim and broken by ripples. You never see a mirror.
- **Likely implementation:** A translucent or opaque water material with panning normal maps (quantised or low-res),
  high-roughness reflection, a sharp specular lobe on the sun/moon direction, and SSR at low intensity. Plus foam
  flipbooks and mist cards.
- **Importance:** must: dark water, sun/moon glitter, and foam at the shores. Nice: actual reflections. On WebGL2 SSR
  is unavailable, so fake it with sky colour plus sparkles.

## 9. Particles and VFX

- **Ambient motes (must):** Small, slowly drifting bright specks (dust in sunbeams, pollen, fireflies at night, embers
  near fires). They show in almost every OT2 screenshot (ot2_1, ot2_4, ot2_6, ot1_10). They are HDR-bright, so they
  bloom, and DoF turns them into bokeh discs when out of focus. They are the cheapest single cue that sells
  "miniature under lights".
- **Effects (must):** 2D flipbook sprites and additive glow cards: slashes, sparks, flames, magic swirls. Brightness
  well above 1.0, so they bloom hard (ot1_3: orange slash arcs; ot2_5: cyan magic). Large effects spawn a **point light**
  of their colour [DEV].
- **Flames (must):** Animated pixel flame sprites on braziers and torches. Additive core, bloom, and a warm point light
  beneath. This matches our rule: the 3D brazier or campfire model stays solid, the flame is a 2D sprite at the FX_
  socket.
- **Smoke and mist (should):** Soft alpha cards, slowly scrolling, lit by the scene.
- **Weather (should):** Falling snow and leaves in specific regions, and wind-blown sand haze in deserts. These are
  regional, not a global rain system with wet surfaces. If we add weather: 2D particle sheets in front of the camera
  with DoF blur, plus fog density changes.

## 10. What makes it feel like a diorama (ranked)

1. **Real-depth DoF on a high, telephoto camera**: shallow focus at a short distance is the strongest single "macro
   photo of a miniature" cue.
2. **Stage lighting**: a lit subject area, dark surroundings, a strong vignette, long sharp shadows, and pools of lamp
   light.
3. **Blocky pixel-textured terrain with clear terraces and steps**, with visible geometry edges catching the key light.
   It looks hand-built.
4. **Flat sprites lit by the same lights and casting proper silhouette shadows**: the "paper cut-out on a model set"
   effect.
5. **Air**: haze, light shafts, floating glowing motes, bloom.
6. **Blurred foreground framing objects** at the bottom of the frame.
7. **Restrained, warm, filmic grading** (shallow tone) instead of saturated game colours.

## 11. Differences between HD-2D titles (what "exactly OT2" means)

| | OT1 / OT2 | Triangle Strategy | Live A Live HD-2D |
|---|---|---|---|
| DoF | strong | moderate (rotatable map camera) | weak (deep scenes) [DEV] |
| Vignette | strong | moderate | none or weak [DEV] |
| Colour | shallow tone, warm, filmic | slightly cooler, cleaner | punchy, "theatrical" purple and red lights [DEV] |
| Chromatic aberration | subtle | subtle | used, pulsed on hits [DEV] |
| Camera | fixed heading, telephoto | 360 degrees rotatable | fixed, telephoto [DEV] |

OT2 compared with OT1: higher sprite resolution and taller characters, a richer day/night split, more varied camera work
in battles, and a slightly cleaner image. Bloom and vignette are a little less heavy than in OT1, but still strong
[OBS + DEV].

## 12. Assessment of the Gemini report (USER-INPUT.md)

1. **Tonemapping: Linear clips HDR, use a filmic curve.** **Correct.** OT uses UE4's ACES filmic curve. Without a
   shoulder, bloom-driving HDR emissives (magic, lamps) clip flat. In Bevy, `TonyMcMapface`, `AgX` or `AcesFitted` all
   work. `AcesFitted` is the closest match to UE4's look. Check whether the art's base colours survive. If they don't,
   raise the exposure/key slightly rather than going back to linear.
2. **Warm sun, cool ambient.** **Partly correct.** Use it for open, bright areas (desert, snow, open plains) and for
   night, where shadows are cool blue. In OT's forests and towns, shadows stay **dark warm/olive**, not blue. Recommended
   rule: ambient = a mix of a sky colour (cool) and a ground-bounce colour (warm-dark), low intensity, with
   time-of-day keys. Do not make every shadow blue.
3. **Sun dominance and lower sun.** **Correct in direction.** OT's lit:shadow ratio is about 3:1 to 6:1, so ambient
   should be about 15 to 30% of the total lit value, not 60%. Shadows are long. A sun elevation of about 30 to 45
   degrees gives sprite shadows of 1 to 2 times the height. Keep a readability floor: an RTS needs units visible in
   shadow, and the sprite emissive floor provides it (section 4).
4. **Point lights through walls; enable shadows on the nearest 4 to 6.** **Partly correct.** The offset toward the
   camera is wrong for a lighting model and should go: lights belong at the flame (FX_ socket) position. But OT does
   **not** shadow every lamp. Only VFX lights cast notable shadows. On **WebGL2, Bevy 0.20 allows only one point-light
   shadow cube map** (`max_texture_cubes = 1` under the `webgl` feature, `crates/bevy_pbr/src/render/light.rs:1171-1174`),
   so "4 to 6 shadowed lights" is impossible in the browser. Recommendation: keep torch and lamp lights unshadowed, with
   a small range so they cannot reach through thick walls visibly. Optionally give one shadowed light to the biggest
   current VFX (a building fire or explosion) on native or WebGPU.
5. **SSAO and true DoF.** **Correct about the look, wrong about feasibility.** Bevy's SSAO and DoF do not run on WebGL2
   (`docs/bevy-0.20-notes.md` §1). AO: bake it into the voxel terrain vertex colours (corner AO) and into the GLB models
   (they can carry AO in their texture or vertex colour). Optionally use `ContactShadows` (Bevy 0.20 has it; its uniform
   has a WebGL padding field, so verify that it runs). DoF: the current fixed screen-Y bands are the weakest part of the
   look. They need to be replaced by a **depth-driven** blur, either Bevy `DepthOfField` (Bokeh) on native/WebGPU, or a
   custom CoC-from-depth gather pass on WebGL2 if the depth prepass texture can be sampled there (to verify).

## 13. Reference images (official Steam screenshots, 1920x1080)

1. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1971650/ss_063d6228ccd9256814aec0cd46ebb4c093b56fea.1920x1080.jpg
   **(ot2_1)** OT2 forest river, day. Warm key light through the canopy, deep olive shadows, waterfall mist card,
   heavily blurred foreground bushes, strong vignette. Low-poly stone terraces with pixel textures, 3D bridge.
2. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1971650/ss_dd347306294990fbb93e88a9fb6d694a7a2eec13.1920x1080.jpg
   **(ot2_3)** OT2 city street. A bright stage-like pool of light in the middle of a darker square, long tree shadows,
   diagonal sprite silhouette shadows, warm lamps, a huge out-of-focus foreground railing.
3. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1971650/ss_d94d1bdba59a0a021225949f13fa8036b85808a7.1920x1080.jpg
   **(ot2_4)** OT2 forest camp. Amber grade, red-tinted heavy vignette, firefly bokeh, strong background DoF, dappled
   light pool around the characters.
4. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1971650/ss_dee5d3b75c3e94f48b7bca073e0ed83ca98484d5.1920x1080.jpg
   **(ot2_6)** OT2 harbour at night. Cool moonlit sky and sea with specular glitter, warm lanterns on the dock, glowing
   birds and motes, 3D ship with pixel textures.
5. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1971650/ss_cd859f6ff08f678304dac0d8c36299b0a2f82a32.1920x1080.jpg
   **(ot2_5)** OT2 night battle. Cyan magic VFX lights the whole ground (the VFX point light) with extreme bloom and
   additive particles.
6. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/921570/ss_d9c13a8f046e48ae57a2f2d6d134850410fe4932.1920x1080.jpg
   **(ot1_1)** OT1 town, day. A textbook tilt-shift: sharp middle band, very blurred near wall and tree, light shafts at
   the top, near-black vignette corners, silhouette shadows of characters.
7. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/921570/ss_70a998dd85f5105cb454ffa4f7474a20ed112318.1920x1080.jpg
   **(ot1_10)** OT1 forest path. Sun glare and hexagonal lens-flare ghosts, haze, god rays, pine tree cards casting
   shadows, terraced cliffs, a strong near-field blur.
8. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/921570/ss_ce917ab0bc7a665ee24cc05fa42d7c3901196265.1920x1080.jpg
   **(ot1_2)** OT1 mining town at dusk. Braziers make warm point-light pools, heavy foreground bokeh blocks, a deep
   warm grade.
9. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/921570/ss_f2d62d746b4733802516c7f76120246ee3e29327.1920x1080.jpg
   **(ot1_3)** OT1 cave battle. Torches with point lights, blue volumetric fog, VFX sparks with bloom, sprite shadows
   from the effect lights, bokeh foreground rocks.
10. https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/921570/ss_5a64da850a5ede9313c43da9c732d5a65a3ec4e0.1920x1080.jpg
    **(ot1_9)** OT1 desert battle. High-key bright haze, **blue-cyan cast shadows** under sprites on sand (cool sky
    fill), heavy bloom.

Also useful: ot1_5 (`ss_ce052bd72c04bbfaac2bfbb3d90b44630f4280cf`, a lantern-lit market at night) and ot1_8
(`ss_fe9f05cf35e6b4d561c5be76a8b93726ab6be517`, a blue cave with fog). A local copy for comparisons is at
`C:/Users/User/AppData/Local/Temp/claude/16e3dd9b4f8bcb4c/2cf28c8e-a4db-43b9-b20f-bce43fe3b44e/scratchpad/refs/`.
It is temporary, so download again from the URLs above if it is gone.

## 14. Mapping to Bevy 0.20 (feasibility only; the design is up to the plan)

| HD-2D element | Native / WebGPU | WebGL2 (current web build) |
|---|---|---|
| Filmic tonemap | `Tonemapping::AcesFitted` / `TonyMcMapface` | same |
| Bloom | `Bloom` (works on WebGL2 with a texture fallback, `bevy_post_process/src/bloom/mod.rs:281-305`) | same |
| Vignette, chromatic aberration | `effect_stack::{Vignette, ChromaticAberration}` | expected to work (fullscreen pass), verify |
| Colour grading | `ColorGrading` on the camera (global, shadows/midtones/highlights) | same |
| Depth-based DoF with bokeh | `DepthOfField { mode: Bokeh }` | not available. Needs a custom depth-based gather pass (or the current screen-Y bands as a fallback). |
| SSAO | `ScreenSpaceAmbientOcclusion` | not available. Bake AO into terrain and models. |
| Contact shadows | `ContactShadows` + `contact_shadows_enabled` | verify |
| Volumetric fog / god rays | `VolumetricFog` + `VolumetricLight` | WebGPU only (see the example note). On WebGL2, use fog cards, shaft cards and `DistanceFog`. |
| Sun shadows | 1 directional light, cascades | 1 directional light, **1 cascade** |
| Point-light shadows | many (texture array) | **1 cube shadow map** |
| Point lights | clustered | ≤ 204 clustered |
| SSR | available | not available. Fake it in the water shader. |

## 15. Target look spec: checklist to verify against screenshots

Take day, dusk and night screenshots at default zoom over a town (buildings, units, braziers) and over a forest edge
with water. Use `--time T` for the time of day and `TS_NOFOG=1` only for A/B comparison. Each item must hold.

**Camera and DoF**
- [ ] C1: Perspective with a narrow FOV (≤ 35 degrees vertical). Building verticals lean by less than about 3 degrees at
      the screen edges.
- [ ] C2: The sharp band is the middle 30 to 45% of the screen height around the camera target. Pixel art in it is
      crisp: nearest filtering, no smear, no TAA ghosting.
- [ ] C3: Blur follows **depth, not screen Y**. A tall building near the top edge is blurred over its whole height. An
      object that is near the camera but mid-screen is blurred.
- [ ] C4: The near field (bottom of the screen) is blurrier than the far field. The largest blur radius at 1080p is about
      ≥ 12 px at the bottom edge and about ≥ 6 px at the top edge.
- [ ] C5: Bright out-of-focus points (flames, motes, sparkles) become round or hexagonal discs, not streaks.

**Light**
- [ ] L1: In the day, sunlit ground of a material is **≥ 3x** as bright (display luminance) as the same material in
      cast shadow. At night, lamp pools are ≥ 3x their dark surroundings.
- [ ] L2: The sun is warm (lit-ground hue toward amber). Shadows are tinted by fill, never neutral grey or pure black.
      Cool blue shadows appear in open areas and at night. Forests and towns allow dark olive or brown shadows.
- [ ] L3: Unit and tree sprite shadows are **silhouette-shaped**, follow the sun direction, are about 1 to 2 times the
      sprite height in the day, and touch the feet with no gap.
- [ ] L4: 3D buildings, rocks and props cast crisp shadows that also fall on sprites and ground.
- [ ] L5: Braziers, torches, campfires and windows produce a warm light pool (radius about 2 to 4 tiles) on the ground
      and nearby walls. No light leaks visibly through a building to the other side.
- [ ] L6: Sprites take on local light colour (warm near fire, blue at night) but stay readable: no unit falls below
      about 20% of its daylight brightness, through the emissive floor.
- [ ] L7: Big VFX (fire, explosion, heal) light the ground around them in their own colour.
- [ ] L8: Night is a distinct state: blue key and ambient, warm lamps dominant, emissive windows and motes.

**Post**
- [ ] P1: Filmic tonemap. Bright emissives roll off into a soft warm white, with no flat clipped areas.
- [ ] P2: Bloom halos are visible around every flame, lamp, sparkle and the bright sky. A faint wide haze exists over
      sunlit areas.
- [ ] P3: Vignette: corner luminance is about **15 to 35% of the centre** on a uniformly lit test scene, and corners keep
      the scene hue (multiplicative).
- [ ] P4: Grade: mid-tone saturation is restrained (the lit centre's mean HSV saturation is about 0.25 to 0.45). The
      day grade leans warm. The overall frame mean luminance is about 55 to 95 / 255 (low-key) in the day.
- [ ] P5: Distance haze grows toward the top or far part of the frame. Local mist exists at waterfalls and shores.
- [ ] P6: Optional: visible light shafts in the morning and evening. Subtle chromatic aberration only at the edges.

**Materials, water, VFX**
- [ ] M1: 3D models (buildings, props, rocks) use nearest-filtered pixel textures with a texel density close to the
      sprite pixel size. They are matte, with no plastic speculars.
- [ ] M2: There is visible AO darkening in terrain creases, at wall/ground contacts and under props.
- [ ] W1: Water is dark and mostly opaque with animated ripples, small bright sun or moon glints that bloom, and foam
      at the shores.
- [ ] V1: All flames, sparks, smoke and magic are 2D flipbooks or cards. Glow parts are additive and bloom. Flames on
      3D props sit at their FX_ socket.
- [ ] V2: Ambient motes (dust in day, fireflies and embers at night) drift in the air and turn into bokeh discs out of
      focus.
