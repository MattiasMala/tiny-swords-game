//! HD-2D rendering. OWNER: foundation (module list only); each submodule has its own owner header.
//!
//! * C1: `terrain` (voxel-ish terrain chunks), `water`, `camera` (RTS camera rig), `sky`
//! * C2: `sprites` (billboard units/buildings/scenery), `light` (day/night), `fx`
//! * shared: `consts` (world scale, heights, px → world helpers)
//! * HD-2D upgrade (docs/hd2d/PLAN.md §6): `tier` (BUILD), `hd2d` + `post` (LIGHT), `models` (MODELS)

use bevy::prelude::*;

pub mod camera;
pub mod consts;
pub mod fx;
pub mod fx_ambient;
pub mod hd2d;
pub mod light;
pub mod light_keys;
pub mod models;
pub mod post;
pub mod post_dof;
pub mod post_grade;
pub mod sky;
pub mod anim;
pub mod sprite_material;
pub mod sprites;
pub mod sprites_overlay;
pub mod sprites_world;
pub mod stats;
pub mod terrain;
pub mod tier;
pub mod water;

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        // first: every other render plugin may read `RenderCaps` in its `build`
        app.add_plugins(tier::RenderTierPlugin);
        app.add_plugins((
            hd2d::Hd2dPlugin,
            camera::CameraPlugin,
            terrain::TerrainPlugin,
            water::WaterPlugin,
            sky::SkyPlugin,
            sprites::SpritesPlugin,
            light::LightPlugin,
            post::PostPlugin,
            fx::FxPlugin,
            models::ModelsPlugin,
            stats::StatsPlugin,
        ));
    }
}
