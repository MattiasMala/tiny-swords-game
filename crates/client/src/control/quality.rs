//! F2 lights / F3 render resolution and the slow-frame watchdog (05 §14.1-§14.2, 07 §7). OWNER: C4.
//!
//! The renderers read [`GraphicsQuality`]: `lights` = HD-2D quality level (docs/hd2d/PLAN.md §5), applied on top of
//! the tier's [`RenderCaps`]. [`level_caps`] is the reference table of what each level switches; the render modules
//! apply it through `LightState.level` (LIGHT, FX) and `PostFlags` (POST) and must stay in step with it:
//!
//! * **2** (complete): everything the tier has (DoF at the tier's taps, bloom, grade, vignette, chromatic
//!   aberration, light shafts (the grade pass's screen-space shafts; `VolumetricFog` only on Full with
//!   `post::VOLUMETRIC_SHAFTS`, off by default), SSAO + contact shadows where the tier has the prepass, shadowed
//!   point lights, ambient motes).
//! * **1** (light): still HD-2D, only cheaper. DoF at 12 taps, bloom (mips ≤ 256), grade, vignette, tonemap stay;
//!   no `VolumetricFog` (the cheap screen-space shafts of the grade pass stand in for it on every tier), SSAO,
//!   contact shadows, point-light shadows, chromatic aberration or sparkle motes; sun map 1024, 12 point lights.
//! * **0** (off): unlit materials as before HD-2D, no shadows, no DoF, no bloom, no point lights; tonemap + grade
//!   (with its vignette) only.
//!
//! `res_scale()` = render-resolution factor (1, 0.75, 0.5).
//! Watchdog (real, unclamped frame time): slow frame = dt > 0.03 s, accumulator `+dt` when slow, `-2·dt` otherwise,
//! frames with dt > 0.25 s ignored; at 3 s the lights drop one level (auto mode only); resolution drops only once the
//! auto lights reached 0 (or the lights were set by hand).

use crate::AppState;
use crate::render::post::VOLUMETRIC_SHAFTS;
use crate::render::tier::RenderCaps;
use crate::ui::UiState;
use bevy::prelude::*;

/// Render-resolution steps (`Quality.steps`).
pub const RES_STEPS: [f32; 3] = [1.0, 0.75, 0.5];
/// Slow-frame threshold (s).
pub const SLOW_DT: f32 = 0.03;
/// Accumulated slowness (s) that triggers a step down.
pub const SLOW_LIMIT: f32 = 3.0;
/// Frames longer than this are ignored (tab switches, loading hitches).
pub const IGNORE_DT: f32 = 0.25;
/// F2 toast of level 1 (HD-2D: DoF, bloom and shafts stay, the costly extras go). Reworded from the old
/// "senza sfocatura, bagliore e raggi", which PLAN §5 made untrue.
const LIGHT_TOAST: &str = "Luci leggere: meno ombre ed effetti";

/// DoF gather taps at level 1 (PLAN §5).
pub const LIGHT_DOF_TAPS: u32 = 12;
/// Bloom `max_mip_dimension` cap at level 1.
pub const LIGHT_BLOOM_MIP: u32 = 256;
/// Sun shadow map size at level 1.
pub const LIGHT_SUN_MAP: u32 = 1024;
/// Pooled point lights at level 1.
pub const LIGHT_POINT_LIGHTS: usize = 12;

/// What a quality level turns on, on a given tier (PLAN §5). Every renderer module reads its part of this instead of
/// interpreting `GraphicsQuality::lights` itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelCaps {
    /// level 0..=2 this was resolved for
    pub level: u8,
    /// HD-2D lighting (sun, fill, lit materials); `false` = unlit look
    pub lit: bool,
    /// sun shadows (cascades / map size below are meaningful only when `true`)
    pub shadows: bool,
    pub cascades: usize,
    pub sun_map: u32,
    /// pooled point lights (0 = none) and how many of them may cast shadows
    pub point_lights: usize,
    pub point_shadows: usize,
    /// tilt-shift DoF and its gather taps
    pub dof: bool,
    pub dof_taps: u32,
    /// bloom and the cap of its `max_mip_dimension` (`None` = the module's own value)
    pub bloom: bool,
    pub bloom_max_mip: Option<u32>,
    /// split-tone grade + vignette pass (always on: tonemap + grade are the floor of every level)
    pub grade: bool,
    pub vignette: bool,
    pub chromatic_aberration: bool,
    /// sun shafts: `VolumetricFog` (Full tier and `post::VOLUMETRIC_SHAFTS` only) ...
    pub volumetric: bool,
    /// ... or the screen-space shafts of the grade pass (tiers without volumetrics)
    pub screen_shafts: bool,
    /// SSAO + contact shadows (prepass effects)
    pub prepass_effects: bool,
    /// ambient motes / fireflies
    pub motes: bool,
}

/// Resolves quality level `lights` (clamped to 0..=2) on the tier `caps`.
pub fn level_caps(lights: u8, caps: &RenderCaps) -> LevelCaps {
    let level = lights.min(2);
    match level {
        2 => LevelCaps {
            level,
            lit: true,
            shadows: true,
            cascades: caps.cascades,
            sun_map: caps.sun_map,
            point_lights: caps.point_lights,
            point_shadows: caps.point_shadows,
            dof: true,
            dof_taps: caps.dof_taps,
            bloom: true,
            bloom_max_mip: None,
            grade: true,
            vignette: true,
            chromatic_aberration: true,
            volumetric: caps.volumetric && VOLUMETRIC_SHAFTS,
            screen_shafts: !(caps.volumetric && VOLUMETRIC_SHAFTS),
            prepass_effects: caps.prepass_effects,
            motes: true,
        },
        1 => LevelCaps {
            level,
            lit: true,
            shadows: true,
            cascades: caps.cascades,
            sun_map: caps.sun_map.min(LIGHT_SUN_MAP),
            point_lights: caps.point_lights.min(LIGHT_POINT_LIGHTS),
            point_shadows: 0,
            dof: true,
            dof_taps: caps.dof_taps.min(LIGHT_DOF_TAPS),
            bloom: true,
            bloom_max_mip: Some(LIGHT_BLOOM_MIP),
            grade: true,
            vignette: true,
            chromatic_aberration: false,
            volumetric: false,
            screen_shafts: true,
            prepass_effects: false,
            motes: false,
        },
        _ => LevelCaps {
            level,
            lit: false,
            shadows: false,
            cascades: 0,
            sun_map: 0,
            point_lights: 0,
            point_shadows: 0,
            dof: false,
            dof_taps: 0,
            bloom: false,
            bloom_max_mip: None,
            grade: true,
            vignette: true,
            chromatic_aberration: false,
            volumetric: false,
            screen_shafts: false,
            prepass_effects: false,
            motes: false,
        },
    }
}

#[derive(Resource, Debug, Clone)]
pub struct GraphicsQuality {
    /// 2 full, 1 light, 0 off (`Light.level`)
    pub lights: u8,
    /// lights still under automatic control (`Light.auto`)
    pub lights_auto: bool,
    /// index into `RES_STEPS` (`Quality.i`)
    pub res_index: usize,
    /// resolution under automatic control (`Quality.auto`)
    pub res_auto: bool,
    slow_lights: f32,
    slow_res: f32,
}

impl Default for GraphicsQuality {
    fn default() -> Self {
        GraphicsQuality {
            lights: 2,
            lights_auto: true,
            res_index: 0,
            res_auto: true,
            slow_lights: 0.0,
            slow_res: 0.0,
        }
    }
}

impl GraphicsQuality {
    /// Render-resolution factor.
    pub fn res_scale(&self) -> f32 {
        RES_STEPS[self.res_index.min(RES_STEPS.len() - 1)]
    }

    /// F2: 2 → 1 → 0 → 2, manual from now on; returns the toast.
    pub fn cycle_lights(&mut self) -> &'static str {
        self.lights = (self.lights + 2) % 3;
        self.lights_auto = false;
        ["Luci spente", LIGHT_TOAST, "Luci complete"][self.lights as usize]
    }

    /// The effects of the current level on this tier.
    pub fn caps(&self, caps: &RenderCaps) -> LevelCaps {
        level_caps(self.lights, caps)
    }

    /// F3: next resolution step, manual from now on; returns the toast.
    pub fn cycle_resolution(&mut self) -> &'static str {
        self.res_auto = false;
        self.res_index = (self.res_index + 1) % RES_STEPS.len();
        self.slow_res = 0.0;
        ["Risoluzione piena", "Risoluzione al 75%", "Risoluzione al 50%"][self.res_index]
    }

    /// One frame of the watchdog; returns a toast when something was lowered.
    pub fn watch(&mut self, dt: f32) -> Option<&'static str> {
        if dt > IGNORE_DT {
            return None;
        }
        let acc = |slow: f32| {
            if dt > SLOW_DT {
                slow + dt
            } else {
                (slow - 2.0 * dt).max(0.0)
            }
        };
        let mut out = None;
        // `Light.watch`
        if self.lights_auto && self.lights > 0 {
            self.slow_lights = acc(self.slow_lights);
            if self.slow_lights >= SLOW_LIMIT {
                self.lights -= 1;
                self.slow_lights = 0.0;
                out = Some(if self.lights > 0 {
                    "Il gioco rallentava: luci alleggerite (F2 per cambiarle)"
                } else {
                    "Il gioco rallentava: luci spente (F2 per riaccenderle)"
                });
            }
        }
        // `Quality.watch`
        let lights_busy = self.lights_auto && self.lights > 0;
        if self.res_auto && self.res_index < RES_STEPS.len() - 1 && !lights_busy {
            self.slow_res = acc(self.slow_res);
            if self.slow_res >= SLOW_LIMIT {
                self.res_index += 1;
                self.slow_res = 0.0;
                out = Some("Il gioco rallentava: risoluzione ridotta (F3 per cambiarla)");
            }
        }
        out
    }
}

/// Watchdog system: runs during a match only (the menu has no demo battle to measure).
pub fn watch(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    dev: Res<crate::dev::DevArgs>,
    mut q: ResMut<GraphicsQuality>,
    mut ui: ResMut<UiState>,
) {
    // dev screenshots render their first frames slowly while pipelines compile: never degrade (or toast) there
    if *state.get() != AppState::InGame || dev.screenshot.is_some() {
        return;
    }
    if let Some(t) = q.watch(time.delta_secs()) {
        ui.toast(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_and_watchdog() {
        let mut q = GraphicsQuality::default();
        assert_eq!(q.cycle_lights(), "Luci leggere: meno ombre ed effetti");
        assert_eq!(q.cycle_lights(), "Luci spente");
        assert_eq!(q.cycle_lights(), "Luci complete");
        assert!(!q.lights_auto);
        let mut q = GraphicsQuality::default();
        let mut msgs = Vec::new();
        for _ in 0..400 {
            if let Some(m) = q.watch(0.05) {
                msgs.push(m);
            }
        }
        // 3 s of slow frames per step: lights 2 → 1 → 0, then the resolution
        assert_eq!(q.lights, 0);
        assert!(q.res_index >= 1);
        assert_eq!(msgs[0], "Il gioco rallentava: luci alleggerite (F2 per cambiarle)");
        assert_eq!(msgs[1], "Il gioco rallentava: luci spente (F2 per riaccenderle)");
        // ignored hitches
        let mut q = GraphicsQuality::default();
        for _ in 0..100 {
            q.watch(0.5);
        }
        assert_eq!(q.lights, 2);
    }

    #[test]
    fn level_semantics() {
        for caps in [RenderCaps::full_native(), RenderCaps::full_webgpu(), RenderCaps::compat()] {
            // 2: exactly the tier
            let l = level_caps(2, &caps);
            assert!(l.lit && l.shadows && l.dof && l.bloom && l.grade && l.vignette && l.motes);
            assert_eq!((l.cascades, l.sun_map, l.dof_taps), (caps.cascades, caps.sun_map, caps.dof_taps));
            assert_eq!((l.point_lights, l.point_shadows), (caps.point_lights, caps.point_shadows));
            assert_eq!(l.prepass_effects, caps.prepass_effects);
            assert_eq!(l.volumetric, caps.volumetric && VOLUMETRIC_SHAFTS);
            assert!(l.volumetric != l.screen_shafts, "exactly one kind of shafts");
            // 1: still HD-2D (DoF, bloom, grade), only cheaper
            let l = level_caps(1, &caps);
            assert!(l.lit && l.shadows && l.dof && l.bloom && l.grade && l.vignette);
            assert_eq!(l.dof_taps, 12);
            assert_eq!(l.sun_map, 1024);
            assert_eq!(l.point_lights, 12);
            assert_eq!(l.bloom_max_mip, Some(256));
            assert!(!l.volumetric && l.screen_shafts && !l.prepass_effects && !l.chromatic_aberration);
            assert_eq!(l.point_shadows, 0);
            assert!(!l.motes);
            // 0: unlit, tonemap + grade only
            let l = level_caps(0, &caps);
            assert!(!l.lit && !l.shadows && !l.dof && !l.bloom && l.grade);
            assert_eq!((l.point_lights, l.point_shadows), (0, 0));
            // out of range clamps to 2
            assert_eq!(level_caps(7, &caps), level_caps(2, &caps));
        }
        // the table matches what POST actually switches (default dev args = the web / normal game)
        let dev = crate::dev::DevArgs::default();
        for caps in [RenderCaps::full_native(), RenderCaps::full_webgpu(), RenderCaps::compat()] {
            for level in 0..=2u8 {
                let l = level_caps(level, &caps);
                let f = crate::render::post::PostFlags::compute(&caps, &dev, level);
                assert_eq!((l.bloom, l.dof, l.grade), (f.bloom, f.dof, f.grade), "level {level}");
                assert_eq!(l.prepass_effects, f.prepass, "level {level}");
                if std::env::var("TS_VOLUMETRIC").is_err() {
                    assert_eq!(l.volumetric, f.volumetric, "level {level}");
                }
            }
        }
        let q = GraphicsQuality::default();
        assert_eq!(q.caps(&RenderCaps::compat()).level, 2);
    }
}
