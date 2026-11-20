# HD-2D research — client: swapping 2D sprites for the user's 3D GLB models

Status: design research only (2026-11-19). No source code was changed. All numbers below were measured from the files
in the repository: GLB JSON chunks and vertex buffers (bounding boxes, nodes, extras, materials, textures), sprite
PNG alpha (visible size), the client code, and a seed-7 map generation with `ts_sim::mapgen::generate(7, &MatchSetup::default())`.
`assets/Models/` was only read, never written.

Scope: which sim/render entity kinds become 3D meshes, which GLB each one uses and how it is placed (part A), what the
client code must change (part B), and the risks (part C). Lighting, shadows and post-processing in the Octopath
Traveler II style are covered by the lighting research. This document only lists the lighting constraints that the
meshes add.

---

## 0. Key conclusions

1. **Coverage.** Every kind on the user's 3D list has a GLB except **pumpkins**, which stay 2D. Puddle and pebbles have
   GLBs, but the user wants them flat, so they stay 2D. `Nature/tree1..4` must not be used. `Resources/tool1..4` match
   no sim entity, so they are unused. The sim has no bridges, and stairs/terrain are already voxel 3D, so the terrain is out of scope.
2. **Scale convention.** The kit authors at 0.1 m per unit and *3.2 texels per unit*, which gives 32 texels per metre.
   One sprite px is 1/64 world unit, so **a uniform scale of `s = 0.5` world units per metre** gives 1 texel = 1 sprite
   px and an inverted-hull outline about 1.1 sprite px wide. That matches the pixel art exactly. The "fit the sprite
   width" scales measured per kind cluster around 0.5 (median 0.51), but several kinds deviate by more than 20 %
   (table §3.1). Those are flagged. A per-kind override is needed, and keeping close to 0.5 also keeps the texel
   density and outline width consistent.
3. **Orientation.** The model author matched the sprites with an orthographic camera at **tilt 58° and yaw 0° / 15° /
   35°** (`_lib/tsw.py` `finalize`, `views=("front"|"q15"|"q34")`). The game camera has pitch 45°, yaw 0 and looks
   north. To reproduce the sprite composition, a model whose primary view is `q34` must be yawed
   **`Quat::from_rotation_y(-35°)`**, and a `q15` model by `-15°`. The front then faces +Z, towards the camera, turned
   to the lower-left. Because the camera is 13° higher than the preview camera, roofs and tops show more and
   facades less than in the sprites. Flat or long objects (cart, fallen log, sticks, boat, wreck) project 40–65 %
   taller than their sprite at the primary yaw.
4. **Footprints.** Ten building or point models are deeper than their sim footprint at the fit scale, by 0.4–1.0
   tiles: Castle, House, Tower, Monastery, Depot, Stable, Market, Siege, Mine, Outpost. Place every model
   **front-aligned**, with its front-most point on the footprint's south edge or the decor foot point, so that the
   overhang goes north (behind it, as with the sprites). Units that stand in the overhang will poke out of the roof
   (risk R3).
5. **Team colours.** The five colour GLBs of a building have **byte-identical geometry**. Only the embedded textures
   differ (verified for House, Camp, Castle). Downloading all of them costs 35 MB raw (≈ 9 MB gzip) for buildings
   alone. Total for the used set: 39.2 MB raw.
6. **Draw calls are the main performance risk on WebGL2.** A naive spawn (one entity per glTF primitive, one Bevy
   `StandardMaterial` per glTF material per file) yields 5–10 draws per building model and colour, and 1–6 per prop
   model, **plus the same again in the shadow pass**. That is about 200–300 draws at zoom 1 and 500–700 zoomed out,
   against about 25 today. Recommended target: a **custom `PropMaterial` (`ExtendedMaterial<StandardMaterial, _>`)
   with one texture array per team colour**. All textures are ≤ 64×64 and there are 171 unique Blue images, so each
   array fits in < 256 layers. Each GLB is merged into one mesh, with the layer and wrap size in `UV_1`. The result is
   one draw per (model, colour), and static scenery can be merged per chunk. The same material also does fog of war,
   dithered transparency, the construction clip and the ghost tint.
7. **Loading.** `bevy_gltf` is currently **not compiled in** (crates/client/Cargo.toml drops it on purpose). The
   GLBs are uniform and trivial: 797 primitives, all `u16` indices, tightly packed `f32` POSITION/NORMAL/TEXCOORD_0,
   triangle lists, no extensions, no animations or skins, and node transforms that are translations only. A **small
   custom GLB reader** with `serde_json` (already a dependency) is about 200 lines. It gives the raw access that the
   merge and texture-array bake need, and avoids adding `bevy_gltf` + `bevy_world_serialization` to the wasm.
8. **Fog of war** for meshes: sample `FogTexture` per fragment in `PropMaterial`, exactly like `shaders/terrain.wesl`,
   and **discard when unexplored**. With `AlphaMode::Mask`, a prepass fragment shader also removes the shadow. This
   avoids a per-entity material, which would break batching, and avoids leaking dark silhouettes (risk R5).
9. **Counts (seed 7, match start):** 358 3D props, 152 rocks, 226 water rocks, 222 small gold, 143 small stone,
   19 big deposits, 34 capture points, 100 chests and 5 castles, for **≈ 1,260 static mesh instances**. Add the
   stumps (up to 1,792 trees can become stumps) and every player building (often 100–300 late game, palisades
   included).

---

## 1. Facts about the model library (measured)

| fact | value / evidence |
|---|---|
| files used by the game | 85 GLBs (Blue / neutral) + 4 × 19 colour variants (Buildings 6, ExtraBuildings 7 coloured, Wall + 5 points neutral) |
| node layout | `body` (static mesh) + optional `part_<name>` (animated pivot, separate mesh) + optional `FX_<name>` (empty with extras). **Node transforms are translations only** (checked on every Blue GLB) |
| primitives | one per material; 351 primitives over 85 Blue files; buildings 5–10, props 1–6 (= `budget.md` "draws") |
| vertex data | POSITION / NORMAL / TEXCOORD_0 only (f32, stride 0), indices `u16`, mode 4, no tangents, no vertex colours, **no animations, no skins, no extensions** |
| materials | all `OPAQUE`, single-sided (backface culling required by the baked inverted-hull outline), roughness 1, metallic 0, base colour texture always present. `Palette` (flat colours + outline, 1–16 px wide strip) + `T_<name>` pixel-art tiles |
| emissive materials | `PaletteGlow` (all `gold_*` resources, emissive (1,1,1) × texture) and `T_mint_glow` (Monastery). In Bevy units an emissive of 1.0 is ~1 nit: invisible next to `SUN_UNIT = 998π` lux. They must be rescaled (see §4.11) |
| textures | 326 embedded images, **171 unique by content**, max 64×64. Sampler mag NEAREST, min NEAREST_MIPMAP_NEAREST, **but no mips are stored** (Bevy will not generate them) |
| UV wrapping | **219 of 351 primitives use UVs outside [0,1]** (tiling planks, stones, roof tiles), so a plain 2D atlas is impossible without per-fragment `fract` wrapping |
| colour variants | geometry byte-identical across the five colours (House, Camp, Castle compared). Only the textures differ (remapped with `_lib/palettes.json`: 21 "core" and 9 "extra" colour pairs) |
| sizes | all GLBs 39.9 MB. Used set (no trees, tools, puddle, pebbles) 39.2 MB, of which coloured buildings are 34.9 MB. gzip ≈ 26 % (Castle 766 KB → 197 KB) |
| triangles | 172 k for the 89 Blue models (`budget.md`). Buildings 3.0–10.3 k each, props 0.2–2.0 k. About half of each mesh is the outline hull |
| FX sockets | `FX_<name>` empties with extras `{"tsw_fx","sprite","frames","fps","height_m","note"}`. Sheets `Models/FX/{fire 8f 32×40, candle 6f 12×18, sparkle 6f 15×15, smoke 8f 20×36}.png`. These **are not in `docs/spec/assets.json`**, so they are not in the sprite atlas yet |
| animated parts | `part_sails` (Windmill, pivot (0, 2.5, 1.26), spins about local **Z**), `part_saw` (Sawmill, (0.09, 0.75, 0.75), about **Z**), `part_gear` (Siege, (2, 1.25, 0), about **X**, from `build.py` axle directions) |

### 1.1 FX sockets present (model-local metres, front = +Z)

| model | socket | type | local pos | height_m | game behaviour (README) |
|---|---|---|---|---|---|
| `Props/campfire/Campfire.glb` | FX_fire | fire | (0, 0.25, 0) | 0.9 | flipbook + flickering point light |
| `Props/shrine/Shrine.glb` | FX_candle | candle | (0, 0.99, 0.48) | 0.3 | flipbook + small warm light at night |
| `Props/chest_open/chest_open.glb` | FX_sparkle, FX_sparkle.001 | sparkle | (-0.22, 0.88, 0.14), (0.24, 0.82, -0.06) | 0.26 / 0.22 | random-interval glint |
| `ExtraBuildings/Camp/Camp_*.glb` | FX_fire | fire | (0.3, 0.06, 1.45) | 0.9 | flipbook + light |
| `ExtraBuildings/Smith/Smith_*.glb` | FX_fire, FX_smoke | fire, smoke | (0.46, 0.19, 0.99), (1.35, 4.58, -0.1) | 0.7 / 1.0 | forge fire + chimney smoke |
| `ExtraBuildings/Siege/Siege_*.glb` | FX_smoke | smoke | (-0.9, 3.18, 0) | 1.0 | chimney smoke |
| `ExtraBuildings/Mine/Mine.glb` | FX_candle, FX_glint_heap, FX_glint_vein | candle, sparkle ×2 | (1.56, 0.76, 0.96), (-1.08, 0.32, 1.54), (-1.05, 1.29, 0.75) | 0.26 / 0.3 / 0.3 | lantern + glints |
| `Resources/gold_stone1..6`, `gold_resource`, `gold_big` | FX_sparkle[.001/.002] | sparkle | 1–3 per model | 0.22–0.28 | replaces the 2D `*_Highlight` shine |

---

## 2. How the numbers were computed

* **Sprite visible size**: alpha ≥ 128 bounding box of frame 0 of the PNG the renderer draws today (`Extra/Props/*`,
  `Extra/Buildings/*`, `Buildings/Blue Buildings/*`, `Extra/Resources/*`, `Terrain/Resources/*`,
  `Terrain/Decorations/Rocks*`). Pickups use the 1.5× draw scale of `draw_misc` and the catapult rock 1.3×.
* **Model projection**: every vertex of `body` + `part_*`, yawed by the chosen yaw and projected with the game camera
  (pitch 45°, looking −Z, orthographic approximation of the narrow 30° FOV). Screen width = X extent. Screen height =
  extent of `y·cos45 − z·sin45`.
* **Fit scale** `s = (sprite visible width px / 64) / projected width (m)`, in world units per metre, so the model is
  as wide on screen as the sprite at any zoom. A sprite px is drawn exactly 1 screen-px-equivalent tall: the
  billboard lean of 13.5° and the `1/cos(31.5°)` stretch cancel (`sprites.rs compute_basis`). So "model height on
  screen" in px is directly comparable with the sprite visible height.
* **Front z**: `zmax(yaw) · s` = how far the model's front-most point lies south of its origin. Place the origin at
  `foot.z − front z` to front-align it.
* Flags: `s` more than 20 % away from the kit scale 0.5; screen height outside 80–120 % of the sprite; model depth
  more than 0.4 tile beyond the footprint.

## 3. (A) Mapping tables

### 3.1 Scale / yaw / footprint table (all measured)

`yaw` = the author's primary preview view (0 = `front`, −15 = `q15`, −35 = `q34`), applied as
`Quat::from_rotation_y(yaw.to_radians())`. The table uses the Blue file. Other colours are identical in geometry.

| kind | GLB | yaw | sprite w x h px | proj W x H (m) | **scale s** | model h on screen vs sprite | model XZ footprint @s (tiles) | front z (zmax·s) | uniform s=0.5 width px | flags |
|---|---|---|---|---|---|---|---|---|---|---|
| Castle | `Buildings/Castle/Castle_Blue.glb` | 0 | 312 x 208 | 9.48 x 5.18 | **0.514** | 170 px (82%) | 4.88 x 2.46 (cells 5x2) | 1.40 | 303 | deeper than footprint by 0.5 |
| House (v1/v2/v3) | `Buildings/House/House_Blue.glb` | -35 | 112 x 149 | 4.52 x 5.39 | **0.387** | 134 px (90%) | 1.75 x 1.82 (cells 2x1) | 0.91 | 145 | s -23% vs kit 0.5; deeper than footprint by 0.8 |
| Tower | `Buildings/Tower/Tower_Blue.glb` | 0 | 120 x 176 | 3.70 x 4.72 | **0.507** | 153 px (87%) | 1.87 x 1.89 (cells 2x1) | 0.94 | 118 | deeper than footprint by 0.9 |
| Barracks | `Buildings/Barracks/Barracks_Blue.glb` | 0 | 184 x 176 | 5.70 x 5.39 | **0.504** | 174 px (99%) | 2.88 x 2.15 (cells 3x2) | 1.09 | 182 |  |
| Archery | `Buildings/Archery/Archery_Blue.glb` | 0 | 183 x 171 | 5.32 x 4.29 | **0.537** | 148 px (86%) | 2.86 x 1.85 (cells 3x2) | 0.94 | 170 |  |
| Monastery | `Buildings/Monastery/Monastery_Blue.glb` | 0 | 160 x 256 | 3.56 x 6.34 | **0.702** | 285 px (111%) | 2.50 x 2.64 (cells 3x2) | 1.40 | 114 | s 40% vs kit 0.5; deeper than footprint by 0.6 |
| Camp | `ExtraBuildings/Camp/Camp_Blue.glb` | -15 | 188 x 177 | 5.63 x 4.71 | **0.522** | 157 px (89%) | 2.94 x 2.26 (cells 3x2) | 1.22 | 180 |  |
| Depot | `ExtraBuildings/Depot/Depot_Blue.glb` | -15 | 124 x 106 | 3.75 x 3.07 | **0.517** | 102 px (96%) | 1.94 x 1.51 (cells 2x1) | 0.75 | 120 | deeper than footprint by 0.5 |
| Farm | `ExtraBuildings/Farm/Farm_Blue.glb` | -15 | 190 x 155 | 5.53 x 4.95 | **0.537** | 170 px (110%) | 2.97 x 2.20 (cells 3x2) | 1.11 | 177 |  |
| Stable | `ExtraBuildings/Stable/Stable_Blue.glb` | -15 | 188 x 162 | 4.84 x 4.66 | **0.607** | 181 px (112%) | 2.94 x 2.51 (cells 3x2) | 1.27 | 155 | s 21% vs kit 0.5; deeper than footprint by 0.5 |
| Smith | `ExtraBuildings/Smith/Smith_Blue.glb` | -15 | 184 x 172 | 5.62 x 4.88 | **0.512** | 160 px (93%) | 2.88 x 2.10 (cells 3x2) | 1.07 | 180 |  |
| Market | `ExtraBuildings/Market/Market_Blue.glb` | -15 | 190 x 195 | 5.94 x 5.08 | **0.500** | 162 px (83%) | 2.97 x 2.97 (cells 3x2) | 1.48 | 190 | deeper than footprint by 1.0 |
| Siege | `ExtraBuildings/Siege/Siege_Blue.glb` | -15 | 190 x 180 | 4.64 x 4.33 | **0.640** | 177 px (99%) | 2.97 x 2.77 (cells 3x2) | 1.54 | 148 | s 28% vs kit 0.5; deeper than footprint by 0.8 |
| Wall (front) | `ExtraBuildings/Wall/Wall.glb` | 0 | 64 x 66 | 2.23 x 2.02 | **0.448** | 58 px (88%) | 1.00 x 0.26 (cells 1x1) | 0.15 | 71 |  |
| Point Outpost | `ExtraBuildings/Outpost/Outpost.glb` | -35 | 156 x 218 | 3.46 x 3.92 | **0.704** | 177 px (81%) | 2.44 x 2.44 (cells 2x2) | 1.22 | 111 | s 41% vs kit 0.5; deeper than footprint by 0.4 |
| Point Mine | `ExtraBuildings/Mine/Mine.glb` | -35 | 156 x 138 | 4.56 x 4.25 | **0.535** | 145 px (105%) | 2.44 x 2.68 (cells 2x2) | 1.53 | 146 | deeper than footprint by 0.7 |
| Point Quarry | `ExtraBuildings/Quarry/Quarry.glb` | -35 | 156 x 149 | 4.30 x 3.45 | **0.567** | 125 px (84%) | 2.44 x 1.89 (cells 2x2) | 0.94 | 138 |  |
| Point Sawmill | `ExtraBuildings/Sawmill/Sawmill.glb` | -35 | 156 x 150 | 3.94 x 3.46 | **0.619** | 137 px (91%) | 2.44 x 2.26 (cells 2x2) | 1.18 | 126 | s 24% vs kit 0.5 |
| Point Ranch | `ExtraBuildings/Ranch/Ranch.glb` | -35 | 156 x 133 | 4.10 x 4.08 | **0.595** | 155 px (117%) | 2.44 x 2.18 (cells 2x2) | 1.43 | 131 |  |
| Gold stage 1 | `Resources/gold_stone1/GoldStone1.glb` | 0 | 27 x 25 | 1.08 x 0.72 | **0.391** | 18 px (72%) | 0.42 x 0.26 (cells 1x1) | 0.13 | 35 | s -22% vs kit 0.5; shorter 28% |
| Gold stage 2 | `Resources/gold_stone2/GoldStone2.glb` | 0 | 28 x 28 | 1.03 x 0.87 | **0.425** | 24 px (84%) | 0.44 x 0.37 (cells 1x1) | 0.19 | 33 |  |
| Gold stage 3 | `Resources/gold_stone3/GoldStone3.glb` | 0 | 47 x 48 | 1.76 x 1.25 | **0.417** | 33 px (70%) | 0.73 x 0.51 (cells 1x1) | 0.30 | 56 | shorter 30% |
| Gold stage 4 | `Resources/gold_stone4/GoldStone4.glb` | 0 | 52 x 52 | 2.00 x 1.29 | **0.406** | 34 px (65%) | 0.81 x 0.53 (cells 1x1) | 0.31 | 64 | shorter 36% |
| Gold stage 5 | `Resources/gold_stone5/GoldStone5.glb` | 0 | 69 x 71 | 2.04 x 1.53 | **0.528** | 52 px (73%) | 1.08 x 0.80 (cells 1x1) | 0.39 | 65 | shorter 27% |
| Gold stage 6 | `Resources/gold_stone6/GoldStone6.glb` | 0 | 72 x 73 | 2.70 x 1.56 | **0.417** | 42 px (57%) | 1.13 x 0.72 (cells 1x1) | 0.37 | 86 | shorter 43% |
| Gold big | `Resources/gold_big/GoldBig.glb` | 0 | 134 x 108 | 3.49 x 2.34 | **0.600** | 90 px (83%) | 2.09 x 1.00 (cells 2x2) | 0.61 | 112 |  |
| Stone small k0 (<=80) | `Resources/stone1/Stone1.glb` | 0 | 44 x 34 | 1.44 x 0.84 | **0.477** | 26 px (75%) | 0.69 x 0.42 (cells 1x1) | 0.21 | 46 | shorter 25% |
| Stone small k1 (<=190) | `Resources/stone2/Stone2.glb` | 0 | 71 x 52 | 2.09 x 1.17 | **0.531** | 40 px (76%) | 1.11 x 0.64 (cells 1x1) | 0.33 | 67 | shorter 24% |
| Stone small k2 (>190) | `Resources/stone3/Stone3.glb` | 0 | 84 x 86 | 2.11 x 1.57 | **0.622** | 63 px (73%) | 1.31 x 0.72 (cells 1x1) | 0.42 | 68 | s 24% vs kit 0.5; shorter 27% |
| Stone big | `Resources/stone_big/StoneBig.glb` | 0 | 133 x 108 | 3.38 x 2.31 | **0.615** | 91 px (84%) | 2.08 x 0.96 (cells 2x2) | 0.59 | 108 | s 23% vs kit 0.5 |
| Stump v0 (pine) | `Nature/stump1/Stump1.glb` | 0 | 41 x 34 | 1.85 x 1.73 | **0.346** | 38 px (113%) | 0.64 x 0.61 | 0.31 | 59 | s -31% vs kit 0.5 |
| Stump v1 (pine) | `Nature/stump2/Stump2.glb` | 0 | 34 x 30 | 1.44 x 1.49 | **0.369** | 35 px (117%) | 0.53 x 0.52 | 0.27 | 46 | s -26% vs kit 0.5 |
| Stump v2 (birch) | `Nature/stump3/Stump3.glb` | 0 | 19 x 31 | 0.87 x 1.29 | **0.341** | 28 px (91%) | 0.30 x 0.31 | 0.15 | 28 | s -32% vs kit 0.5 |
| Stump v3 (birch) | `Nature/stump4/Stump4.glb` | 0 | 18 x 23 | 1.03 x 1.09 | **0.273** | 19 px (83%) | 0.28 x 0.25 | 0.12 | 33 | s -45% vs kit 0.5 |
| Rock v0 | `Nature/rock1/Rock1.glb` | 0 | 29 x 24 | 0.97 x 0.68 | **0.467** | 20 px (85%) | 0.45 x 0.30 | 0.15 | 31 |  |
| Rock v1 | `Nature/rock2/Rock2.glb` | 0 | 46 x 33 | 1.44 x 0.89 | **0.499** | 28 px (86%) | 0.72 x 0.44 | 0.19 | 46 |  |
| Rock v2 | `Nature/rock3/Rock3.glb` | 0 | 35 x 24 | 1.21 x 0.73 | **0.452** | 21 px (88%) | 0.55 x 0.33 | 0.17 | 39 |  |
| Rock v3 | `Nature/rock4/Rock4.glb` | 0 | 54 x 39 | 1.65 x 1.10 | **0.511** | 36 px (92%) | 0.84 x 0.53 | 0.28 | 53 |  |
| WaterRock v0 | `Nature/water_rock1/WaterRock1.glb` | 0 | 29 x 23 | 0.97 x 0.68 | **0.467** | 20 px (88%) | 0.45 x 0.30 | 0.15 | 31 |  |
| WaterRock v1 | `Nature/water_rock2/WaterRock2.glb` | 0 | 50 x 33 | 1.44 x 0.89 | **0.543** | 31 px (94%) | 0.78 x 0.48 | 0.21 | 46 |  |
| WaterRock v2 | `Nature/water_rock3/WaterRock3.glb` | 0 | 36 x 25 | 1.21 x 0.73 | **0.465** | 22 px (87%) | 0.56 x 0.34 | 0.18 | 39 |  |
| WaterRock v3 | `Nature/water_rock4/WaterRock4.glb` | 0 | 51 x 38 | 1.65 x 1.10 | **0.483** | 34 px (89%) | 0.80 x 0.50 | 0.26 | 53 |  |
| Pickup gold (x1.5) | `Resources/gold_resource/GoldResource.glb` | 0 | 36 x 39 | 0.87 x 0.67 | **0.647** | 28 px (71%) | 0.56 x 0.45 | 0.24 | 28 | s 29% vs kit 0.5; shorter 29% |
| Pickup wood (x1.5) | `Resources/wood_resource/WoodResource.glb` | 0 | 71 x 42 | 1.36 x 1.08 | **0.816** | 56 px (134%) | 1.11 x 1.01 | 0.53 | 44 | s 63% vs kit 0.5; taller 34% |
| Pickup meat (x1.5) | `Resources/meat_resource/MeatResource.glb` | 0 | 71 x 54 | 1.42 x 1.09 | **0.781** | 55 px (101%) | 1.11 x 0.88 | 0.48 | 45 | s 56% vs kit 0.5 |
| Pickup stone (x1.5) | `Resources/stone_resource/StoneResource.glb` | 0 | 39 x 33 | 0.83 x 0.66 | **0.734** | 31 px (94%) | 0.61 x 0.51 | 0.26 | 27 | s 47% vs kit 0.5 |
| Catapult rock (x1.3) | `Resources/stone_resource/StoneResource.glb` | 0 | 34 x 29 | 0.83 x 0.66 | **0.640** | 27 px (93%) | 0.53 x 0.45 | 0.22 | 27 | s 28% vs kit 0.5 |
| Prop barrel | `Props/barrel/barrel.glb` | 0 | 34 x 40 | 1.15 x 1.33 | **0.462** | 39 px (98%) | 0.53 x 0.52 | 0.26 | 37 |  |
| Prop crate | `Props/crate/crate.glb` | -35 | 39 x 40 | 1.73 x 1.93 | **0.352** | 44 px (109%) | 0.61 x 0.61 | 0.30 | 55 | s -30% vs kit 0.5 |
| Prop logs | `Props/logs/logs.glb` | -35 | 50 x 40 | 1.72 x 1.62 | **0.454** | 47 px (118%) | 0.78 x 0.75 | 0.38 | 55 |  |
| Prop hay | `Props/hay/hay.glb` | -35 | 51 x 44 | 1.54 x 1.30 | **0.517** | 43 px (98%) | 0.80 x 0.64 | 0.32 | 49 |  |
| Prop well | `Props/well/Well.glb` | -35 | 60 x 76 | 2.45 x 3.00 | **0.383** | 73 px (97%) | 0.94 x 0.99 | 0.50 | 78 | s -23% vs kit 0.5 |
| Prop signpost | `Props/signpost/signpost.glb` | 0 | 45 x 58 | 1.49 x 1.43 | **0.472** | 43 px (74%) | 0.70 x 0.21 | 0.13 | 48 | shorter 26% |
| Prop campfire | `Props/campfire/Campfire.glb` | 0 | 49 x 44 | 1.48 x 1.19 | **0.517** | 39 px (90%) | 0.77 x 0.78 | 0.39 | 47 |  |
| Prop cart | `Props/cart/cart.glb` | -35 | 69 x 46 | 2.02 x 2.22 | **0.534** | 76 px (165%) | 1.08 x 1.22 | 0.72 | 65 | taller 65% |
| Prop tent | `Props/tent/Tent.glb` | 0 | 80 x 84 | 2.69 x 2.49 | **0.465** | 74 px (88%) | 1.25 x 1.00 | 0.51 | 86 |  |
| Prop statue | `Props/statue/Statue.glb` | 0 | 51 x 84 | 1.47 x 2.18 | **0.542** | 76 px (90%) | 0.80 x 0.65 | 0.33 | 47 |  |
| Prop column | `Props/column/Column.glb` | 0 | 62 x 60 | 2.02 x 2.14 | **0.480** | 66 px (109%) | 0.97 x 0.79 | 0.43 | 65 |  |
| Prop bones | `Props/bones/Bones.glb` | 0 | 51 x 34 | 1.63 x 0.91 | **0.489** | 28 px (84%) | 0.80 x 0.42 | 0.24 | 52 |  |
| Prop fence | `Props/fence/fence.glb` | 0 | 65 x 40 | 1.98 x 1.14 | **0.513** | 37 px (94%) | 1.02 x 0.26 | 0.11 | 63 |  |
| Prop scarecrow | `Props/scarecrow/scarecrow.glb` | 0 | 58 x 68 | 1.96 x 1.72 | **0.462** | 51 px (75%) | 0.91 x 0.43 | 0.22 | 63 | shorter 25% |
| Prop chest | `Props/chest/chest.glb` | 0 | 45 x 38 | 1.45 x 1.19 | **0.485** | 37 px (97%) | 0.70 x 0.47 | 0.24 | 46 |  |
| Prop chest_open | `Props/chest_open/chest_open.glb` | 0 | 41 x 44 | 1.25 x 1.87 | **0.512** | 61 px (139%) | 0.64 x 0.92 | 0.31 | 40 | taller 39% |
| Prop grave | `Props/grave/Grave.glb` | 0 | 55 x 50 | 1.44 x 1.36 | **0.597** | 52 px (104%) | 0.86 x 0.54 | 0.29 | 46 |  |
| Prop boat | `Props/boat/boat.glb` | -35 | 59 x 44 | 1.36 x 1.41 | **0.678** | 61 px (139%) | 0.92 x 1.14 | 0.58 | 44 | s 36% vs kit 0.5; taller 39% |
| Prop ruin_arch | `Props/ruin_arch/RuinArch.glb` | 0 | 102 x 96 | 3.30 x 2.41 | **0.483** | 74 px (78%) | 1.59 x 0.47 | 0.24 | 106 | shorter 22% |
| Prop ruin_wall | `Props/ruin_wall/RuinWall.glb` | 0 | 95 x 60 | 3.58 x 1.69 | **0.415** | 45 px (75%) | 1.48 x 0.34 | 0.16 | 115 | shorter 25% |
| Prop menhir | `Props/menhir/Menhir.glb` | 0 | 63 x 84 | 1.87 x 2.31 | **0.526** | 78 px (93%) | 0.98 x 0.86 | 0.43 | 60 |  |
| Prop stone_circle | `Props/stone_circle/StoneCircle.glb` | 0 | 73 x 56 | 2.79 x 2.14 | **0.409** | 56 px (100%) | 1.14 x 0.89 | 0.43 | 89 |  |
| Prop boulder | `Props/boulder/Boulder.glb` | 0 | 58 x 56 | 1.83 x 1.48 | **0.495** | 47 px (84%) | 0.91 x 0.75 | 0.36 | 59 |  |
| Prop shrine | `Props/shrine/Shrine.glb` | 0 | 64 x 80 | 2.18 x 2.66 | **0.459** | 78 px (98%) | 1.00 x 0.80 | 0.40 | 70 |  |
| Prop obelisk | `Props/obelisk/Obelisk.glb` | 0 | 54 x 92 | 1.63 x 2.28 | **0.518** | 76 px (82%) | 0.84 x 0.63 | 0.32 | 52 |  |
| Prop windmill | `Props/windmill/Windmill.glb` | 0 | 99 x 124 | 2.82 x 3.18 | **0.549** | 112 px (90%) | 1.55 x 1.33 | 0.76 | 90 |  |
| Prop shipwreck | `Props/shipwreck/shipwreck.glb` | -35 | 72 x 64 | 1.54 x 2.03 | **0.731** | 95 px (148%) | 1.13 x 1.65 | 0.85 | 49 | s 46% vs kit 0.5; taller 48% |
| Prop dock | `Props/dock/dock.glb` | -35 | 64 x 48 | 2.23 x 2.14 | **0.448** | 61 px (128%) | 1.00 x 0.99 | 0.49 | 71 | taller 28% |
| Prop wagon_wreck | `Props/wagon_wreck/wagon_wreck.glb` | -35 | 70 x 50 | 1.98 x 1.78 | **0.552** | 63 px (126%) | 1.09 x 1.10 | 0.64 | 63 | taller 26% |
| Prop beehive | `Props/beehive/beehive.glb` | 0 | 38 x 46 | 1.04 x 1.17 | **0.571** | 43 px (93%) | 0.59 x 0.57 | 0.29 | 33 |  |
| Prop fallen_log | `Props/fallen_log/fallen_log.glb` | -35 | 51 x 36 | 1.46 x 1.55 | **0.546** | 54 px (150%) | 0.80 x 0.88 | 0.47 | 47 | taller 50% |
| Prop stump | `Props/stump/stump.glb` | 0 | 49 x 34 | 1.54 x 1.36 | **0.497** | 43 px (127%) | 0.77 x 0.74 | 0.39 | 49 | taller 27% |
| Prop sticks | `Props/sticks/sticks.glb` | -35 | 41 x 24 | 1.12 x 0.94 | **0.572** | 34 px (143%) | 0.64 x 0.71 | 0.34 | 36 | taller 43% |
| Prop pebbles | `Props/pebbles/Pebbles.glb` | 0 | 44 x 26 | 1.43 x 0.70 | **0.481** | 22 px (83%) | 0.69 x 0.40 | 0.21 | 46 |  |
| Prop puddle | `Props/puddle/Puddle.glb` | 0 | 53 x 30 | 1.81 x 0.70 | **0.458** | 20 px (68%) | 0.83 x 0.40 | 0.20 | 58 | shorter 32% |

Reading the flags:

* **Monastery (0.70), Outpost (0.70), Siege (0.64), Stable (0.61)**: the models are *narrower* relative to their
  sprites. At the kit scale 0.5 the Monastery would cover only 1.78 of its 3 footprint columns and the Outpost
  1.73 of 2. Use the fit scale (outline about 1.5 px, texels 1.4 px). The alternative is to ask the user whether
  these models should be widened in Blender. We must not edit them ourselves.
* **House (0.39 at yaw −35°)**: the model is a long gable house (3.04 × 4.19 m, long axis = depth). Yawed −35° it is
  4.52 m wide on screen. At yaw 90° (long side facing the camera) it is 4.19 wide and 3.04 deep, which suits the
  2 × 1 footprint better (s = 0.43, depth 1.30 tiles). This is a design choice (§6, D2). The sprite has three
  variants (`House1..3`) and the library has one model, so vary by yaw (e.g. −35°, −20°, +90°) rather than by
  mirroring. Negative scale flips the triangle winding, which breaks the backface-culled outline.
* **Stumps (0.27–0.37)**: `Nature/stump1..4` are much bigger than the 2D stumps. At 0.5 they would be 28–59 px wide
  against 18–41 px. Use about 0.35 to match the sprites, or 0.5 for chunkier stumps (D4).
* **Gold stages 1–6**: about 20 % bigger than the sprites (s ≈ 0.41) and 30–43 % lower on screen, because they are
  mounds. Keep the fit scale. Stage readability comes from the size progression, which is preserved.
* **Crate / well at yaw −35°**: the projected width grows by 30–45 %. At yaw 0 the crate fits with s = 0.46 and the
  well with 0.56. The yaw is a per-kind tuning value (D3).
* **Elongated low props** (cart, fallen_log, sticks, boat, shipwreck, wagon_wreck, dock, hay): at the primary yaw
  their depth projects upward and they look 26–65 % taller than the sprite. At yaw ±90° they become low and wide
  (fallen_log 1.54 × 0.84 m on screen, s = 0.52, 77 % of the sprite height). Pick per kind with screenshots.
* **Pickups**: the sprite is drawn at 1.5×, so the "kit" equivalent is 0.75. Measured 0.65–0.82: consistent.

### 3.2 Buildings (14 kinds × 5 colours)

GLB path = `Buildings/<K>/<K>_<C>.glb` for Castle/House/Tower/Barracks/Archery/Monastery and
`ExtraBuildings/<K>/<K>_<C>.glb` for Camp/Depot/Farm/Stable/Smith/Market/Siege. `<C>` = `KingdomColor::key()`
(`Blue|Black|Purple|Red|Yellow`, same spelling as the files). The palisade is neutral: `ExtraBuildings/Wall/Wall.glb`.

| `BuildingKind` | footprint | yaw | s (fit) | tris / draws | FX sockets | parts | notes |
|---|---|---|---|---|---|---|---|
| Castle | 5×2 | 0 | 0.514 | 10272 / 8 | — | — | front z 1.40 (model front is 2.73 m, back 2.05 m), depth 2.46 vs 2 |
| House (3 variants) | 2×1 | −35 (or 90) | 0.387 (0.43 @90) | 7344 / 7 | — | — | one model for `House1..3`; see D2 |
| Tower | 2×1 | 0 | 0.507 | 2992 / 8 | — | — | depth 1.89 vs 1. Muzzle height `def.ay·0.62` (sim) is unchanged |
| Barracks | 3×2 | 0 | 0.504 | 6000 / 9 | — | — | good fit |
| Archery | 3×2 | 0 | 0.537 | 7324 / 10 | — | — | good fit |
| Monastery | 3×2 | 0 | 0.702 | 7804 / 8 | — | — | narrow and tall; emissive `T_mint_glow` |
| Camp | 3×2 | −15 | 0.522 | 6600 / 9 | FX_fire | — | fire + light |
| Depot | 2×1 | −15 | 0.517 | 5292 / 7 | — | — | depth 1.51 vs 1 |
| Farm | 3×2 | −15 | 0.537 | 6328 / 9 | — | — | sheep stay 2D |
| Stable | 3×2 | −15 | 0.607 | 6712 / 9 | — | — | |
| Smith | 3×2 | −15 | 0.512 | 7756 / 9 | FX_fire, FX_smoke | — | |
| Market | 3×2 | −15 | 0.500 | 7328 / 7 | — | — | depth 2.97 vs 2 (largest overhang) |
| Siege | 3×2 | −15 | 0.640 | 7852 / 10 | FX_smoke | part_gear (X axis) | |
| Wall (palisade) | 1×1 | 0 / 90 | 0.448 | 2032 / 5 | — | — | neutral, one file; auto-tiling in §3.3 |

States:

* **Construction** (`!done`, `progress / def.work`): the sim has no stage sprites. Today the renderer draws the full
  sprite at alpha 0.3 plus the lit rows `[fh·(1−prog), fh]` (`sprites_world.rs draw_buildings`). 3D: one model with a
  **horizontal clip plane at `y = base + prog·H`** (`H` = model height · s). Fragments above it are discarded, with the
  same discard in the prepass shader so the shadow follows. The unbuilt remainder is shown as a **screen-door
  dithered ghost** (about 30 % coverage, `AlphaMode::Mask` + Bayer threshold). That gives correct depth with no
  sorting, and works on WebGL2. Palisades under construction use dither coverage `0.35 + 0.65·prog` (today it is
  alpha). Sites are few, so a per-site material clone, or a `MeshTag` value (§4.3), is acceptable.
* **Destroyed**: there is no destroyed state in the sim. `destroy_building` marks the building dead, emits `Boom2` FX
  ×(w+1) and the building leaves the snapshot. 3D: despawn the model when it leaves `mirror.view.buildings`. The
  explosion stays 2D. Optional client-only polish (not in the library): sink and fade over 0.5 s, or a rubble decal.
  There is no GLB for rubble or ruins per building; `ruin_*` props exist but do not fit footprints.
* **Remembered enemy buildings** (`mirror.view.ghosts`): same model. The fog shader gives the explored shade (0.42)
  automatically, because the cell is explored but not visible.
* **Moved building** (`Ghost::moving`): hide its model while the ghost shows.
* **Damage fire** (`hp/max_hp < 0.7`, Fire_01..03, 2–4 flames): stays 2D. It needs 3D anchors (§4.8).

### 3.3 Palisade auto-tiling → one GLB

`Wall.glb` is a straight 5-stake segment 2.23 × 2.49 × 0.59 m (front = +Z). At s = 0.448 it is exactly 1 tile long,
so segments tile seamlessly. Keep the sim's `WallShape` rule (`building.rs wall_shape`: neighbours = palisades of
*any* faction):

| shape (`left/right/up/down`) | 2D today (`draw_wall`) | 3D |
|---|---|---|
| `front` (left or right, or isolated) | whole `Wall.png` | instance yaw 0°, centred on the cell (x = cx + 0.5, z = cy + 0.5) |
| vertical (`up` or `down`, no left/right) | column of 5 stakes | instance yaw 90°, centred on the cell (runs north–south) |
| corner (`front && up`) | fence + 4 stakes behind | both instances. The middle stakes coincide (identical geometry, no visible z-fight). Optional refinement: shift the vertical one north by 0.25 and scale it 0.5 along its length when `!down` |

The shape depends on neighbours, so when a palisade is added or removed, re-evaluate the 4 neighbours (cheap,
event-driven on the building set). Team colour: none (neutral). Construction: dither (above). The front z of a
yaw-0 segment is 0.13 tile, so it sits on the cell centre line like the 2D anchor (38, 68) at the cell's south part.
Keep it centred, because units path around blocked cells anyway.

### 3.4 Capture points (`PointKind`, neutral models, 2×2 cells from `GenPoint.cell`)

| `PointKind` | GLB | yaw | s (fit) | tris / draws | FX | parts |
|---|---|---|---|---|---|---|
| Mine | `ExtraBuildings/Mine/Mine.glb` | −35 | 0.535 | 3616 / 8 | FX_candle, FX_glint_heap, FX_glint_vein | — |
| Quarry | `ExtraBuildings/Quarry/Quarry.glb` | −35 | 0.567 | 3520 / 5 | — | — |
| Sawmill | `ExtraBuildings/Sawmill/Sawmill.glb` | −35 | 0.619 | 3680 / 8 (7 materials) | — | part_saw (Z axis) |
| Ranch | `ExtraBuildings/Ranch/Ranch.glb` | −35 | 0.595 | 3592 / 9 | — | — |
| Outpost | `ExtraBuildings/Outpost/Outpost.glb` | −35 | 0.704 | 6648 / 8 | — | — |

Anchor: the current foot is `((cx+1)·64, (cy+2)·64 − 4)`. Front-align the model to `z = cy + 2` and centre it on
`x = cx + 1`. **Owner marker**: the models have no team-coloured part, so keep the 2D pennant billboard
(`sheets.pennant[color]`, scale 0.5). Anchor it at the model's projected top (`top_px`, §4.9) instead of `def.ay + 34`.
The capture bar and brackets stay 2D overlays. Light: owned points push a `LightSrc` at `0.3·ay`. Keep that, using the
model height.

### 3.5 Resource nodes (`NodeKind`, `NodeId` order = trees, golds, stones, bigs)

| node | condition (unchanged from `draw_node`) | GLB | yaw | s | FX |
|---|---|---|---|---|---|
| Gold small | `stage = clamp(ceil(amount/40),1,6)` | `Resources/gold_stone{stage}/GoldStone{stage}.glb` | 0 | 0.39–0.53 (table) | 1–3 FX_sparkle each |
| Gold big (2×2) | `big` | `Resources/gold_big/GoldBig.glb` | 0 | 0.600 | 3 FX_sparkle |
| Stone small | `amount > 190 → 3`, `> 80 → 2`, else `1` | `Resources/stone{k}/Stone{k}.glb` | 0 | 0.48 / 0.53 / 0.62 | — |
| Stone big (2×2) | `big` | `Resources/stone_big/StoneBig.glb` | 0 | 0.615 | — |
| Depleted gold/stone (`amount ≤ 0`) | today alpha 0.45 | same model | | | dither 45 % (or hide) |
| Tree | `amount > 0` | **stays 2D** (tree sprites) | | | |
| **Tree stump** (felled: `amount == 0`, regrows) | variant `v = tree.variant % 4` | `Nature/stump{v+1}/Stump{v+1}.glb` (1,2 = pine bark; 3,4 = birch, which match tree sprites 3,4) | 0 | 0.27–0.37 (fit) or 0.5 | — |

* The gold **shine** (`gold_shine(i,t)`: a 0.6 s glint every 3.6–7.6 s on the 10 Hz grid) drives the FX_sparkle
  sockets: when `gold_shine` returns `Some(frame)`, draw `Models/FX/sparkle.png` frame `frame` at each socket (one
  socket chosen by hash, or all). The `*_Highlight` sprites are retired for 3D nodes.
* Gold light candidates (`LightSrc` r 120, power 0.4) stay.
* The stage changes only when `node_amounts` changes. Swap the mesh handle on change and do not respawn.
* Node anchors: small gold foot `y + 18`, entity `y` = cell centre. Stone foot `y + 26`. Big foot
  `((cx+1)·64, (cy+2)·64 − 6)`. Front-align to those foot points.

### 3.6 Pickups and chests (`mirror.view.pickups`, `EventProps`)

| entity | today | 3D | s |
|---|---|---|---|
| map chest (`pk.chest`, 100 per map, never expires) | prop `chest` at `y + 8` | `Props/chest/chest.glb` yaw 0 | 0.485 |
| opened chest (`GameEvent::Prop{ChestOpen}` + 1 generated decor) | prop `chest_open` | `Props/chest_open/chest_open.glb` yaw 0 + 2 FX_sparkle | 0.512 |
| loot gold / wood / meat / stone (bobbing, blinking when `fading`) | 2D at 1.5× | `Resources/{gold,wood,meat,stone}_resource/*.glb`, yaw 0, bob = `Transform.y` | 0.65 / 0.82 / 0.78 / 0.73 |
| catapult projectile rock | `Stone_Resource` ×1.3, rotating | **stays 2D** (projectiles are VFX per the user) | — |

The blink (`fading`, skip every other 1/6 s) maps to `Visibility` toggling. The bob
`lift = hop + |sin(3t)|·4 px` maps to `y += lift/64`.

### 3.7 Decor (`map.decor`, `DecorKind`) — every kind, counts on seed 7

| `DecorKind` / `PropKind` | seed-7 count (solid) | 3D? | GLB | yaw | s (fit) | tris / draws | FX / parts | notes |
|---|---|---|---|---|---|---|---|---|
| Rock (v 0..3) | 152 | 3D | `Nature/rock{v+1}/Rock{v+1}.glb` | 0 | 0.47 / 0.50 / 0.45 / 0.51 | 160–640 / 1 | — | today static, not obstacles |
| WaterRock (v 0..3) | 226 | 3D | `Nature/water_rock{v+1}/WaterRock{v+1}.glb` | 0 | 0.47 / 0.54 / 0.46 / 0.48 | 160–640 / 1 | — | base sinks to y −0.155 (meant to sit in the water). The animated **ripple** of the 16-frame sprite is lost, so add a 2D ripple (§4.13) |
| Bush | 331 | 2D | | | | | | vegetation |
| Tree (islet scenery) | 5 | 2D | | | | | | vegetation (`Nature/tree*` forbidden) |
| Duck | 21 | 2D | | | | | | animal |
| Cloud | 32 | 2D | | | | | | shadow-only quads |
| barrel | 18 (18) | 3D | `Props/barrel/barrel.glb` | 0 | 0.462 | 808 / 4 | | |
| crate | 27 (27) | 3D | `Props/crate/crate.glb` | −35 (0 alt.) | 0.352 (0.462) | 1536 / 4 | | |
| logs | 12 (12) | 3D | `Props/logs/logs.glb` | −35 | 0.454 | 240 / 3 | | |
| hay | 18 (18) | 3D | `Props/hay/hay.glb` | −35 | 0.517 | 200 / 4 | | |
| well | 4 (4) | 3D | `Props/well/Well.glb` | −35 (0 alt.) | 0.383 (0.56) | 1976 / 5 | | |
| signpost | 6 (6) | 3D | `Props/signpost/signpost.glb` | 0 | 0.472 | 248 / 4 | | |
| campfire | 36 (36) | 3D | `Props/campfire/Campfire.glb` | 0 | 0.517 | 800 / 4 | FX_fire | static light today (r 290, power 1.25) moves to the socket |
| cart | 16 (16) | 3D | `Props/cart/cart.glb` | −35 | 0.534 | 1788 / 6 | | 65 % taller than the sprite at −35° |
| tent | 36 (36) | 3D | `Props/tent/Tent.glb` | 0 | 0.465 | 1620 / 4 | | |
| statue | 8 (8) | 3D | `Props/statue/Statue.glb` | 0 | 0.542 | 1564 / 5 | | |
| column | 4 (4) | 3D | `Props/column/Column.glb` | 0 | 0.480 | 1044 / 3 | | |
| bones | 10 | 3D | `Props/bones/Bones.glb` | 0 | 0.489 | 1348 / 2 | | in `FLAT_PROPS` today (no shadow); 3D casts a small one |
| fence (decor) | 6 (6) | 3D | `Props/fence/fence.glb` | 0 | 0.513 | 496 / 4 | | not the palisade |
| scarecrow | 4 (4) | 3D | `Props/scarecrow/scarecrow.glb` | 0 | 0.462 | 1236 / 6 | | not on the user's list but non-vegetation |
| chest (decor) | 0 | 3D | `Props/chest/chest.glb` | 0 | 0.485 | 460 / 3 | | chests are pickups (§3.6) |
| chest_open | 1 | 3D | `Props/chest_open/chest_open.glb` | 0 | 0.512 | 1844 / 4 | FX_sparkle ×2 | |
| grave | 8 (8) | 3D | `Props/grave/Grave.glb` | 0 | 0.597 | 680 / 3 | | |
| boat | 10 | 3D | `Props/boat/boat.glb` | −35 (90 alt.) | 0.678 | 360 / 4 | | water cell, foot at `WATER_Y` |
| ruin_arch | 3 (3) | 3D | `Props/ruin_arch/RuinArch.glb` | 0 | 0.483 | 1712 / 4 | | wide solid prop |
| ruin_wall | 4 (4) | 3D | `Props/ruin_wall/RuinWall.glb` | 0 | 0.415 | 1504 / 4 | | |
| menhir | 10 (10) | 3D | `Props/menhir/Menhir.glb` | 0 | 0.526 | 1176 / 3 | | |
| stone_circle | 1 (1) | 3D | `Props/stone_circle/StoneCircle.glb` | 0 | 0.409 | 1984 / 3 | | preview tilt 38° (flat) |
| boulder | 12 (12) | 3D | `Props/boulder/Boulder.glb` | 0 | 0.495 | 960 / 4 | | |
| shrine | 2 (2) | 3D | `Props/shrine/Shrine.glb` | 0 | 0.459 | 1948 / 6 | FX_candle | static light today (r 150, power 0.7) moves to the socket |
| obelisk | 9 (9) | 3D | `Props/obelisk/Obelisk.glb` | −35 | 0.518 | 1300 / 4 | | |
| windmill | 4 (4) | 3D | `Props/windmill/Windmill.glb` | 0 | 0.549 | 1876 / 6 | part_sails (Z) | spin the sails |
| shipwreck | 3 | 3D | `Props/shipwreck/shipwreck.glb` | −35 (90 alt.) | 0.731 | 1040 / 5 | | water |
| dock | 5 | 3D | `Props/dock/dock.glb` | −35 | 0.448 | 1504 / 6 | | water |
| wagon_wreck | 4 (4) | 3D | `Props/wagon_wreck/wagon_wreck.glb` | −35 | 0.552 | 1716 / 6 | | |
| beehive | 8 (8) | 3D | `Props/beehive/beehive.glb` | 0 | 0.571 | 1500 / 4 | | |
| fallen_log | 14 | 3D | `Props/fallen_log/fallen_log.glb` | −35 (90 alt.) | 0.546 (0.517) | 852 / 5 | | |
| stump (decor) | 22 | 3D | `Props/stump/stump.glb` | 0 | 0.497 | 920 / 4 | | not the tree-node stumps |
| sticks | 33 | 3D | `Props/sticks/sticks.glb` | −35 | 0.572 | 336 / 3 | | |
| **pumpkins** | 20 | **2D — no GLB** | | | | | | user's 3D list, but the library has no model |
| **pebbles** | 59 | **2D** (GLB exists, user wants flat) | `Props/pebbles` unused | | | | | |
| **puddle** | 14 | **2D** (GLB exists, user wants flat) | `Props/puddle` unused | | | | | |
| deadtree | 10 (10) | 2D | | | | | | vegetation ("albero secco") |
| mushrooms, flowers, flowers_red/blue/white, grass, tall_grass, clover, ferns, reeds, lilypads | 15, 44, 37/35/39, 66, 56, 63, 26, 33, 39 | 2D | | | | | | vegetation / ground decals |

Totals on seed 7: **358 3D props** (31 kinds), 152 rocks, 226 water rocks. The 2D decor that stays: 331 bushes,
5 islet trees, 453 vegetation props, 73 flat props (pebbles + puddle), 20 pumpkins, 10 dead trees.

Placement: the decor `(x, y)` is the sprite's bottom-centre foot. Model origin = `(x/64, ground_y, y/64 − front_z)`,
where `front_z = zmax(yaw)·s` from the appendix table. Solid wide props already block their cells in the sim
(`Decor.solid`). The 3D footprints at the fit scale stay within about 1.6 tiles (ruin_arch 1.59 × 0.47).

### 3.8 What stays 2D, and gaps

* **2D (unchanged)**: all units and animals (Pawn, Scout, Warrior, Lancer, Archer, Knight, Monk, Ram, Catapult,
  sheep, duck), trees (live), bushes, every vegetation prop, dead tree, pumpkins, pebbles, puddle, clouds, all FX
  (`FX_INFO`: dust, explosions, fires, splash; heal; arrows; catapult rocks; floating "+N"), damage fires on buildings,
  socket FX (fire, candle, sparkle, smoke) on top of 3D props, all overlays (rings, bars, brackets, pennants,
  ribbons, labels, footprint fills), and UI thumbnails / portraits (build menu and selection panel keep the PNGs).
* **Wanted in 3D but no GLB**: pumpkins. Bridges: the sim has none. Per-building rubble: none.
* **GLB present but not used**: `Nature/tree1..4` (forbidden), `Props/puddle`, `Props/pebbles` (user wants flat),
  `Resources/tool1..4` (no sim entity: pawn tools are part of the unit sheets).
* **Stairs, cliffs, terrain blocks**: already 3D voxels (C1 terrain). Out of scope here.

---

## 4. (B) What the client code must change

### 4.1 Where the affected sprites are emitted today (all in C2-owned files)

| kind | emitting code (crates/client/src/render/) | layer | what changes |
|---|---|---|---|
| gold / stone small + big, stumps | `sprites_world.rs` `draw_static` → `Item::Node` (≈ l.636) → `draw_node` (l.769: stumps in the `NodeKind::Tree` depleted branch, `NodeKind::Gold` l.810, `NodeKind::Stone` l.834) | Static | trees keep the sprite path. Gold, stone and stumps move to meshes. Pick hits and gold lights stay in this loop, but are computed from the model (§4.5) |
| rocks, water rocks, props | `draw_decor` (l.874: `Rock` l.895, `WaterRock` l.905, `Prop(k)` l.927 → `draw_prop` l.933) | Static | skip kinds in a new `MODEL_PROPS` set; bushes, vegetation and flat props unchanged |
| capture points + pennant | `draw_static` → `Item::Point` (l.690) | Static | body to mesh; pennant stays a sprite, anchored at `top_px` |
| static lights of campfire / shrine | `Scenery::build` (l.396–400) | — | position from the FX socket world position |
| buildings, construction, fire, lights, pick box | `draw_buildings` (l.1073; fire l.1157; pick l.1221) | Dynamic | body to mesh entity; fire stays 2D with new anchors; pick from model bounds |
| palisades | `draw_wall` (l.1244) | Dynamic | replaced by Wall.glb instances (§3.3) |
| pickups (chests, loot) | `draw_misc` "pickups" (l.1401) | Dynamic | meshes; hit boxes stay |
| event props (`chest_open`) | `draw_misc` (l.1501) via `EventProps` | Dynamic | mesh, spawned once per event (they are permanent) |
| placement ghost | `sprites_overlay.rs` `draw_overlays` "placement ghost" (l.486) | Dynamic | footprint fill stays; sprite → ghost model(s) (§4.10) |
| building overlays (bars, ribbon, brackets, sheltered label) | `sprites_overlay.rs` (l.295) | Dynamic | anchor heights from `top_px` instead of `def.ay` |
| point lights | `light.rs place_point_lights` (l.515) | — | the `basis.toward·0.4` offset (l.547) now pushes lights *into* the front faces of meshes; see §4.11 |

`Sheets` keeps resolving the building, prop and point PNGs. They are still needed for the UI thumbnails and as a
fallback while models load. The atlas is untouched.

### 4.2 New module layout (proposal)

* `render/models.rs`: `ModelLibrary` resource. It loads and bakes the GLBs, holds `ModelId → ModelInfo`
  `{ mesh(es), part meshes + pivots + axes, fx sockets, local AABB, per-yaw projected size, front_z, top_px,
  fire anchors }`, and the per-kind table of §3 (path, yaw, scale override). Loading progress joins the existing
  loading screen ("Caricamento sprite …" counts images; add the models to the total).
* `render/models_world.rs`: entity sync. Static scenery is spawned once per `Mirror::generation` (decor, rocks,
  water rocks, point bodies), node entities swap their mesh on stage or amount change, stumps spawn and despawn on
  `amount == 0` transitions, buildings follow `mirror.view.buildings` (spawn on a new id, despawn on removal, a
  material or tag change on `done` / progress / fog), pickups follow `mirror.view.pickups`, event props follow
  `EventProps`, plus the ghost entity pool. Everything is despawned `OnExit(AppState::InGame)` (today `hide_all` only
  hides the sprite batches).
* `render/shaders/prop.wesl`: `PropMaterial` fragment + prepass fragment (§4.3).
* `sprites_world.rs` / `sprites_overlay.rs`: remove the migrated kinds and read anchor and hit data from `ModelLibrary`.

### 4.3 Loading, merging and the material

**Cargo / loader.** `bevy_gltf` is excluded from the client build on purpose (Cargo.toml comment: "re-add `bevy_gltf`
(+ `gltf_animation`) if 3D models are ever loaded"). There are two options:

* (a) **Re-add `bevy_gltf`**, without `gltf_animation` (the GLBs have no clips; parts are animated by Transform).
  In 0.20 it pulls in `bevy_world_serialization` (`bevy_internal` `bevy_gltf = ["dep:bevy_gltf",
  "bevy_world_serialization", "bevy_pbr?/bevy_gltf"]`) and enables `bevy_mesh/morph` + `bevy_mikktspace`. API
  verified in `C:/Users/User/.bevy-ref/bevy-0.20.1`: `Gltf { meshes, named_nodes, materials, … }`,
  `GltfNode { name, mesh, transform, extras: Option<GltfExtras{ value: String }> }`, `GltfMesh { primitives:
  Vec<GltfPrimitive{ mesh: Handle<Mesh>, material: Option<Handle<GltfMaterial>> }> }`. The `StandardMaterial` of
  material *i* is the labelled asset `"Material{i}/std"` (`bevy_pbr/src/gltf.rs`). The scene path is
  `WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(path)))`; `SceneRoot` is gone.
* (b) **Recommended: a custom reader** (`render/models_glb.rs`). Parse the 12-byte header, the JSON chunk
  (`serde_json`) and the BIN chunk. Read the POSITION/NORMAL/TEXCOORD_0 f32 arrays, the `u16` indices, the node
  translations and names, `extras`, and decode the embedded PNG images with the `png` path Bevy already ships
  (`Image::from_buffer`, feature `png` is on). Every file has exactly this shape (verified on all 797 primitives),
  so the reader stays about 200 lines with no new crates. It avoids the gltf crate, the scene machinery and their
  wasm size. Fetch the bytes with `AssetServer` as raw bytes (a tiny `AssetLoader` returning `Vec<u8>`), which works
  natively and on the web (`GET /assets/Models/...`, served by ts-server from the repo's `assets/`).

**Bake (recommended, either option).** For each model and colour:

1. Merge all primitives of `body` into one `Mesh`. Keep `part_*` as separate meshes with their pivot.
2. Add `ATTRIBUTE_UV_1 = (layer, packed tile size)` per vertex. `layer` = index of the primitive's texture in a
   **`texture_2d_array` per team colour**, 64×64 layers, and every texture is placed at the layer origin. WebGL2
   guarantees 256 layers and avoids `6·k` counts (see `terrain_atlas::gl_safe_layers`). Merge the ≤ 16-px palettes
   into one or two "palette layers" by rows. Expected: about 130 layers for the Blue set (171 unique images, 43 of
   them palettes).
3. In the shader, `uv_t = fract(uv) · tile_size / 64`, sampled with `textureSampleGrad(…, dpdx(uv)·k, dpdy(uv)·k)`
   so the wrap seam does not select a wrong mip. Build the mips on the CPU like `terrain_atlas::rgba_mips`. The
   GLBs carry none, and minifying 1-texel pixel art at zoom 0.4 shimmers.

Result: **one draw per (model, colour) in the main pass, and one in the shadow pass**. Bevy's automatic
instancing batches all entities with the same mesh and material. On WebGL2 the batch size is
`max_uniform_buffer_binding_size / size_of(MeshUniform)` (`BatchedUniformBuffer::batch_size`), about 100 per draw
at the 16 KB minimum.

**`PropMaterial = ExtendedMaterial<StandardMaterial, PropExt>`** (WESL, embedded like `terrain.wesl`):

* the base is a `StandardMaterial` with `perceptual_roughness 1`, `metallic 0`, `reflectance 0` (as the sprite
  batches use; the glTF default reflectance 0.5 would add speculars), `cull_mode Back` (the outline needs it),
  `fog_enabled` true, `unlit` = `!SpriteBatches.lit` (quality level 0), and `alpha_mode: AlphaMode::Mask(0.5)`.
  `Mask` sets `MAY_DISCARD`, so the **shadow / prepass runs the fragment shader** (`prepass/mod.rs`:
  `fragment_required = … || (MAY_DISCARD && PrepassFragmentShader is some)`). The extension must provide
  `prepass_fragment_shader` so the construction clip and the fog discard also cut the shadow.
* extension uniforms (pad to 16 bytes for WebGL2): `map_size` (+ fog on/off, like `TerrainExt`), `fog_color`; the
  textures: the colour's texture array + sampler and the `FogTexture` image + sampler (bindings 100+, like terrain).
* fragment: `fog_s` sampled at `world_position.xz / map_size`. If `fog_s > 0.97`, discard (unexplored, §4.6). Then the
  terrain's `fog_of_war()` mix. The per-instance state comes from **`MeshTag`** (`bevy::mesh::MeshTag`, read in WESL
  with `mesh_functions::get_tag(instance_index)`; verified in 0.20 `mesh_functions.wesl:155` and the
  `automatic_instancing` example). It does not break instancing. Proposed bits: 2 bits mode (normal / dither ghost /
  ghost-valid / ghost-invalid), 8 bits clip progress, 8 bits dither coverage, 4 bits highlight. The clip needs the
  instance origin height: either pass it in a further 12 bits (quantised world y), or use a per-site material clone
  with a uniform. There are few sites, so both are acceptable. **To verify during implementation**: that
  `instance_index` reaches the fragment stage in this extended material (forward and prepass `VertexOutput`), or
  forward the tag from a custom vertex shader.

**Team colour.** One texture array per colour, built from that colour's GLB textures, and five `PropMaterial`s
(neutral models live in every array, or in a sixth). There are two ways to fill them:

* download all five colour GLBs (35 MB raw for buildings, about 9 MB compressed if ts-server compresses
  `/assets`; *verify that it does for static assets, not only for the wasm*); or
* load only the Blue file and **recolour its textures on the CPU** with `_lib/palettes.json` (Blue → colour, 21
  "core" / 9 "extra" pairs, applied per pixel the same way `Kit.c` built the variants). That saves about 28 MB of
  download. The geometry is identical, so only the images are needed. Verify that the recoloured images match the
  shipped ones byte for byte; this is a unit test. Copy the JSON into the client (embedded); never edit `assets/Models`.

A third option, a build step that writes compact derived assets (merged meshes + texture arrays) into a *new*
folder outside `assets/Models/`, gives the smallest download and the fastest load. It adds a tool to maintain.

### 4.4 Static scenery: instances or chunk meshes

* **Phase 1 (simple)**: one entity per model instance (after the merge in §4.3: about 1,260 entities at the start
  of seed 7, plus part entities for 4 windmills and 6 sawmills). Rocks and props never move, so their `Transform`
  never changes. Bevy's retained render world re-extracts only changed entities, and frustum culling uses the mesh
  `Aabb`. Expected CPU cost on wasm (single thread): visibility checks over about 1.3–3 k entities, under 1 ms.
* **Phase 2 (if draws or CPU are too high)**: merge static scenery per 16×16 chunk (the `Scenery` chunking already
  exists, `CHUNK = 16`) into one mesh per (chunk, material). That is about 216 chunk entities for the whole map
  and only the visible chunks drawn (about 6–12 at zoom 1). Fog must then be fully shader-side (§4.6), and
  animated parts stay separate.

### 4.5 Picking (`SpriteHits` from 3D bounds)

Today: `push_hit` builds a billboard rect from JS hit boxes (half width, `[bottom, top]` px above the foot).
`control/ctx.rs pick_at` → `pick_hits` uses the rects, priorities `prio::*` and `foot.y` (front-most). The
fallback is `control/pick.rs pick`, which uses footprint/billboard rects.

3D proposal (keeps the `SpriteHit` contract and the priority rules intact):

* `screen_rect` = the screen-space bounding rect of the 8 corners of the **model's world-space OBB** (local AABB ×
  scale, yaw, translation), projected with `Basis::project`. `depth` = view distance of the OBB centre. `anchor` =
  the projection of `foot + 26 px up`, as now. `foot` = the sim foot, as now. This gives an exact silhouette box per
  model and works for every zoom.
* Optional precision on click: ray–OBB intersection (`Camera::viewport_to_world` ray, slab test in model space)
  before accepting a hit whose rect contains the cursor. That stops the large empty corners of a yawed House or
  Market rect from stealing clicks from units or trees behind them. No triangle raycast is needed (no
  `mesh_picking` feature).
* Keep the JS box for **units, sheep and trees** (2D). For buildings, keep the union of the OBB rect and the
  footprint rect (`pick.rs footprint_rect`) so the footprint stays clickable while the model is still rising.
* `pick.rs pick` (fallback when no hits were published) should use the same OBB rects for 3D kinds via
  `ModelLibrary`. Otherwise the fallback and the main path disagree.

### 4.6 Fog of war for meshes

Today: static sprites are skipped when `!fog.knows(x,y)` and tinted with `tint_step` (binary, 5 Hz). Dynamic sprites
are tinted with `fog.tint` (smooth `shade_px`). Buildings are drawn if they are own, remembered (`ghosts`) or known.

Options for meshes:

| option | how | verdict |
|---|---|---|
| per-entity material colour | clone the material per entity with a `base_color` tint | **no**: every clone is a separate draw and bind group, which kills instancing |
| per-instance tint via `MeshTag` | tag = shade byte, shader multiplies | works, but needs per-frame tag writes, which mark the entities changed and force re-extraction |
| **shader-side fog (recommended)** | `PropMaterial` samples `FogTexture` at `world_position.xz` like `terrain.wesl` | no per-entity state, smooth per-pixel fog that matches the terrain exactly, survives chunk merging |

Plus **hiding**. A fully unexplored model must not render, and must cast no shadow either: a dark silhouette over
explored terrain behind it, or a shadow leaking onto explored ground, would reveal it. Use the shader discard at
`fog_s > 0.97` (it also cuts the shadow thanks to the prepass shader), and for dynamic entities also
`Visibility::Hidden` with the existing rules (`own || remembered || fog.knows(fp.x, fp.y − 20)` for buildings,
`knows` for pickups and nodes). That keeps the semantics identical to the sprites, including enemy buildings that the
mirror lists but that must not appear before discovery.

### 4.7 Construction rising

See §3.2: a clip plane at `base + prog·H` (discard above, in both the forward and prepass shaders) plus a dithered
"blueprint" of the remainder. Notes:

* Through the clipped top the camera sees the inside of the model. Back faces are culled, so the interior looks
  hollow. Accept it (a short-lived state), or let the site material also render back faces in a dark colour.
  `cull_mode None` on the site clone only; the inverted hull then becomes visible as a dark shell, which reads as a
  cut edge.
* Alternative without shader work: sink the model into the ground by `(1 − prog)·H`. On a plateau near its south
  cliff, the buried part would show through the cliff face. Not recommended.
* The big construction bar (`big_bar` at `fp.y − 60`) stays an overlay.

### 4.8 Damage fires on 3D buildings

Today: 2–4 `Fire_0x` sprites at `x = fp.x + (h1 − 0.5)·w·64·0.7`, lifted `24 + h2·ay·0.45` px *on the billboard plane
of the foot* and pulled 0.15 toward the camera. With a 3D model, the foot line is the front edge. Points lifted on
the leaning plane enter the model wherever its front face is not vertical (roofs), and the flames would be
half-hidden.

Proposal: at bake time, precompute per model about 16 **fire anchors** = mesh vertices on upward- or
camera-facing surfaces (normal·(0, 0.7, 0.7) > 0.3), deterministically spread over the X range. At draw time
pick `n` of them by the existing `fire_hash(seed, i)`. Draw the flame billboard with its anchor on the surface point
(`fold: false`) and a small `pull` (0.1–0.2), so it sits on the roof or wall and is depth-tested correctly against
the building. The fire light `LightSrc` goes to the anchor centroid. The same anchors serve smoke.

### 4.9 Selection rings, HP bars, brackets, labels

The overlays place 2D rectangles on the billboard plane of the foot, at heights derived from the sprite anchor
(`top = fp.y − def.ay`; bars at `top + 18`; the Castle ribbon at `top + 4`; capture bars at `top + 22`; the pennant at
`def.ay + 34`). Model heights on screen differ from the sprites by −18 % to +17 % for buildings (table §3.1).
Replace `def.ay` by `ModelInfo.top_px(kind, yaw, s)` = projected screen height of the model in sprite px (computed
at bake, exact for the orthographic approximation). Keep the 2D layout otherwise. Footprint brackets
(`brackets(x0 − 10, y0 − 14, w + 20, h + 28)`) are footprint-based and stay. The node brackets for big and small
deposits stay. Selection ellipses are units only, so unchanged.

### 4.10 Placement ghost (`Ghost` resource)

Today: footprint fill (green `rgba(120,255,140,0.28)` / red `rgba(255,70,60,0.38)`, `ground_rect`) + the building
sprite at alpha 0.65, pulled 3 world units toward the camera (`GHOST_PULL`) so it draws over what it overlaps.
3D:

* a small pool of ghost entities (the `chain` can hold many palisade cells) using the **ghost mode of
  `PropMaterial`**: 65 % dither coverage, colour multiplied towards green or red by `valid`, `NotShadowCaster`,
  unlit-ish (an emissive tint so it stays readable at night), and `depth_bias` (exists on `StandardMaterial`) to win
  ties. Overlapping geometry is still depth-tested. That is acceptable and even informative, because it shows the
  collision. If "always on top" is wanted, a separate camera layer is the only clean way; do not do that.
* Model, colour, yaw and scale are the same as the placed building (own colour, `ghost.variant` for houses). Wall
  ghosts use the §3.3 shape against existing walls plus the other chain cells.
* Moving a building: hide the real model of `ghost.moving`.

### 4.11 Shadows and lighting constraints

* The meshes cast and receive shadows normally (layer 0 is seen by the sun, `light.rs spawn_sun` `RenderLayers 0+1`).
  For the migrated kinds, **remove the "upright shadow copy"**: `Painter::frame` emits a vertical proxy into
  `Flavor::Shadow` for every `Flavor::Lit` quad. Not drawing those sprites removes their proxies automatically.
  `FLAT_PROPS` no longer applies to 3D kinds; bones, boat, dock, shipwreck and sticks will cast real (small) shadows.
* The billboards that remain receive the meshes' shadows (they are shadow receivers) and keep casting through
  their proxies.
* Single cascade, far bound `rig.distance()·2.6` (68 units at zoom 1) on a default 2048 map: about 0.033 units
  (2 sprite px) per shadow texel. Thin parts (fence posts, signposts, stakes) will alias. `shadow_normal_bias 1.2` /
  `depth_bias 0.03` were tuned for upright quads, and low-poly props may peter-pan (float) with them. Retune with the
  lighting work.
* The inverted-hull outline doubles the triangles and casts a shadow 0.035 m wider than the body. Optional
  optimisation: split the hull triangles (they use the `OUT` palette texel `(22,28,46)`) into a mesh that is
  `NotShadowCaster`, which halves shadow-pass triangles.
* **Point lights**: `place_point_lights` offsets each light `basis.toward·0.4` (toward the camera) so the light
  reaches the front of the billboards. With meshes this places campfire and forge lights in front of or inside
  geometry. Use socket positions + a small up offset, and drop the toward-camera push for lights owned by 3D models.
  The Gemini note about point lights passing through walls applies; shadowed point lights are a lighting-research
  decision. There are 36 campfires and 2 shrines on seed 7 against `MAX_POINT_LIGHTS = 24`.
* **Emissive**: `PaletteGlow` / `T_mint_glow` have emissive (1,1,1) in glTF terms. Under this project's units
  (ambient `998·a`, sun `998π·s`), multiply them by about 1000 or they are invisible. Gold glow would then also feed
  the bloom.
* The models are shaded with real normals. Sprites have up-normals and are lit like the ground, so a 3D wall in its
  own shade is darker than a billboard next to it. This is the intended HD-2D contrast, but the ambient/sun balance
  of the lighting research must be judged on scenes mixing both.

### 4.12 Team colours

Buildings: `color_of(mirror, b.faction)` selects the colour material (or the texture array). Today `Sheets::building`
resolves `[color][kind][variant]`; the model path is `[color][kind]` + yaw by variant. Capture points, palisades,
props and resources are neutral. The owner of a capture point is shown by the 2D pennant (§3.4). HP bar fills keep
`css_linear`.

### 4.13 FX sockets, animated parts, water-rock ripples

* At bake time, store each `FX_*` socket (local pos, kind, frames, fps, height_m). Socket world =
  `origin + R_y(yaw)·(pos·s)`. Each frame, draw the flipbook through the existing `Painter` into
  `Layer::Dynamic` (or `Static`, keyed by the 10 Hz tick, for scenery): **unlit** (`Flavor::Overlay` blend, or
  `Glow`) for fire and candle, lit for smoke. Use `fold: false`. Sprite scale = `height_m·s·64 / frame_h`, e.g.
  campfire fire 0.9·0.517·64/40 = 0.74. Frame = `floor(t·fps + phase)`. Sparkles fire only on the gold shine
  windows (§3.5) or at random 3–7 s intervals (chest_open, Mine). Add the four `Models/FX/*.png` sheets to the
  sprite atlas: they are not in `docs/spec/assets.json`, so add rows or a supplementary list in `assets.rs`.
  Alternatively reuse `Particle FX/Fire_0x.png` for fire.
* Draw socket FX only when the host is visible (`fog.sees`), and push the `LightSrc` (campfire r 290 power 1.25,
  shrine r 150 power 0.7, forge as a burning building) at the socket.
* Parts: `part_sails` (Windmill, Z axis), `part_saw` (Sawmill, Z), `part_gear` (Siege, X). They are child entities
  at the pivot. `Transform::rotation = Quat::from_axis_angle(axis, ω·t)` driven by `WorldClock.t`, so they freeze
  when the sim pauses. Only about 10–20 entities change per frame.
* Water rocks: the 2D sheet's 16-frame ripple (10 fps, per-rock phase) has no 3D counterpart. Options: (1) a flat
  animated ripple ring quad at `WATER_Y + 0.004`, from a generated ring texture like `gen:ring`, phase per rock;
  (2) foam around rocks in `water.wesl`, using a rock-distance texture; README and ARCHITECTURE already expect
  "foam around rocks on the water plane". (1) is local to C2 and cheap.

### 4.14 Per-frame cost and entity counts

| item | seed 7 at start | grows during the match |
|---|---|---|
| 3D props (31 kinds) | 358 | +`chest_open` per opened chest (≤ 100) |
| rocks / water rocks | 152 / 226 | — |
| gold small / stone small / big | 222 / 143 / 19 | stage swaps only |
| tree stumps | 0 | up to 1,792 (trees regrow; typically tens to a few hundred) |
| capture points | 34 (+ 6 saw + 4 sail part entities) | — |
| chests (pickups) / loot | 100 / 0 | loot from razes (3 × 15 per building), short-lived |
| buildings | 5 castles | typically 100–300 incl. palisades late game |
| **mesh instances** | **≈ 1,280** | **≈ 1,600–2,500** |

Draw-call estimate on WebGL2:

| approach | zoom 1 view (≈ 25 × 18 tiles) | zoom 0.4 view |
|---|---|---|
| naive glTF (one entity per primitive, one material per glTF material per colour file) | ≈ 120–150 main + same shadow ≈ **250–300** | ≈ 350 + 350 ≈ **700** |
| merged mesh + per-colour texture array (§4.3) | ≈ 25–40 main + same shadow ≈ **50–80** | ≈ 60–90 + same ≈ **120–180** |
| + static chunk merge (§4.4 phase 2) | ≈ 10–15 + buildings | ≈ 30 + buildings |

Today: ≈ 2 layers × pages × 6 flavours, about 25 non-empty sprite batches.

Triangles: a busy base at zoom 1 (≈ 20 buildings × 7 k + 60 props × 1 k + 80 rocks × 0.4 k) ≈ 230 k main + 230 k
shadow. At zoom 0.4 about 6× the area, so ≈ 1–1.5 M per pass. There is no LOD in the library, so this is the GPU risk
on integrated GPUs (R2). The CPU per frame is small (persistent entities). The sprite static layer also gets cheaper,
because rocks and props leave its rebuilds (they are re-emitted on every 8/10 Hz key change today).

---

## 5. (C) Risks

| # | risk | impact | mitigation |
|---|---|---|---|
| R1 | **Draw calls on WebGL2** with the naive path (§4.14), doubled by the shadow pass | frame time on laptops and phones | merged mesh + texture array + `PropMaterial`. Measure with `--screenshot` captures and a draw counter before/after |
| R2 | **Triangle load** (buildings 3–10 k, half of it outline hull) at zoom-out, ×2 for shadows; no LODs | GPU-bound on integrated GPUs | hull not casting shadows; shadow far bound tied to zoom (exists); optionally a lower shadow resolution at quality 1; ask the user for LOD variants (do not author them ourselves) |
| R3 | **Models deeper than footprints** (Castle +0.46, House +0.82 at −35°, Tower +0.89, Monastery +0.64, Depot +0.51, Stable +0.51, Market +0.97, Siege +0.77, Mine +0.68, Outpost +0.44 tiles) | units in the overhang cells poke out of roofs. In 2D the sprite simply covered them | front-align (overhang only north); House yaw 90 (D2); optional Z-squash ≤ 15 %; or accept (Octopath-like occlusion) |
| R4 | **Scale inconsistency** with the kit scale (22 of 82 entries deviate > 20 %) | outline width varies 0.6–1.6 px and texel density varies, which breaks the pixel-art uniformity | prefer s ≈ 0.5 where gameplay allows; per-kind override table; mips + `textureSampleGrad` against shimmer |
| R5 | **Fog leaks**: dark silhouettes or shadows of unexplored models over explored ground | information leak, visual noise | shader discard at `fog_s > 0.97` in forward **and** prepass; `Visibility` for dynamic entities |
| R6 | **Composition mismatch**: the models match the sprites at tilt 58° and yaw 0/15/35. The game is at pitch 45°, yaw 0 | elongated props look 26–65 % taller; roofs dominate | per-kind yaw tuning (±90° for logs, boats, wrecks); screenshot review with the user |
| R7 | **Download size** of the five colour variants (35 MB raw) | first load time on the web | Blue + palette recolour (verified by test), or a derived-asset build step; check ts-server compression of `/assets` |
| R8 | **Mixed rendering coherence**: billboards (up normals, alpha-mask edges, MSAA) next to faceted meshes (real normals, hull outline) | looks like two games pasted together if the light balance is wrong | judge the lighting research on mixed scenes; sprite outline and hull outline both ≈ 1 px at s = 0.5 |
| R9 | **Emissive units** (glTF 1.0 vs project lux scale) | gold glow and the monastery mint invisible or blown out | rescale at bake; test against bloom |
| R10 | **Shadow quality** (1 cascade, about 2 px per texel, biases tuned for quads) | acne or peter-panning on small props, jagged thin posts | retune biases for meshes; maybe a PCF filter option; part of the lighting work |
| R11 | **Socket FX depth**: campfire flames at the ring centre, forge fire inside the smithy | flames hidden by the front logs or the wall, or poking through the roof | check each socket at pitch 45. Extras give positions only, so a per-socket `pull` override may be needed |
| R12 | **Picking regressions**: OBB rects of yawed models are large | buildings steal clicks from units or trees behind | keep the priority classes; ray–OBB refinement on click |
| R13 | **wasm size** if `bevy_gltf` is re-added (+ `bevy_world_serialization`, gltf crate, mikktspace, morph) | larger download (the build notes already fight for MB) | custom GLB reader (§4.3 b) |
| R14 | **`MeshTag` / instance index availability in the extended fragment and prepass shaders on WebGL2** | if not available, per-instance states need per-entity materials | few entities need states (sites, ghosts), so clones are an acceptable fallback; verify early with a spike |
| R15 | **Construction clip interior** (hollow cut, inverted hull) | odd look during building | dark back-face material on sites, or accept |
| R16 | **Asset pipeline coupling**: the models are regenerated by the user's Blender scripts and `assets/Models` is read-only for us | file names or sockets change under us | resolve sockets by name prefix (`FX_`, `part_`) and kind from extras, never by index; fail soft (fallback to the sprite) when a file is missing |
| R17 | **Point-light budget**: 36 campfires + buildings + fires vs 24 pooled lights | flickering selection of lights while panning | unchanged policy (nearest × power); maybe a lower power for decor fires |

---

## 6. Decisions for the user / lead

| id | question | options (recommendation first) |
|---|---|---|
| D1 | Global scale policy | per-kind fit scale clamped to [0.4, 0.7] · uniform 0.5 everywhere (footprints mismatch) |
| D2 | House orientation and variants | yaw −35° like the `House2` sprite, variants by yaw · yaw 90° (fits 2×1) |
| D3 | Yaw of elongated props | per kind from screenshots (±90° for fallen_log, boat, shipwreck, cart?) · always the author's primary view |
| D4 | Tree stump size | match the 2D (s ≈ 0.35) · kit 0.5 (chunkier) |
| D5 | Team-colour delivery | Blue + CPU recolour · all 5 GLBs · derived build |
| D6 | Loader | custom GLB reader · `bevy_gltf` |
| D7 | Overhang handling | front-align + accept · Z-squash ≤ 15 % · ask the user for slimmer models |
| D8 | Water-rock ripple | 2D ring decal · water-shader foam |
| D9 | Ask the user for missing assets? | pumpkins GLB (they asked for 3D), wider Monastery and Outpost, LODs, rubble |

---

## Appendix A — how to reproduce the measurements

The numbers come from four throw-away Node scripts run in the session scratchpad (not committed):

* GLB summary: parse the JSON chunk, walk the scene nodes, transform each POSITION accessor's min/max by the node
  translation → bbox, triangle count (index count / 3), primitives, materials, `FX_*` extras, `part_*` pivots.
* UV / texture audit: read TEXCOORD_0 from the BIN chunk (min/max, wrap detection) and the PNG IHDR of every
  embedded image (sizes, MD5 for uniqueness).
* Projection: every vertex, yaw `R_y(θ)`, screen up = `(0, cos45, −sin45)`. Width = X extent, height = extent of
  `y·0.707 − z·0.707`.
* Sprite visible box: decode the PNG (RGBA / palette + tRNS), alpha ≥ 128 bounding box of frame 0.
* Counts: a scratch crate depending on `crates/sim` calling `ts_sim::mapgen::generate(seed, &MatchSetup::default())`
  and grouping `map.decor` by kind. Seed 7: map 288×192, decor 1,681, trees 1,792, golds 222, stones 143, bigs 19
  (10 gold / 9 stone), points 34 (Mine 6, Outpost 11, Quarry 6, Ranch 5, Sawmill 6), chests 100, stair cells 172.
