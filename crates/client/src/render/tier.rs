// OWNER: HD-2D module BUILD — render tier and capability flags (docs/hd2d/PLAN.md §2.2, D-A/D-B).
//
// * `RenderTier::Full` = native (Vulkan/DX12/Metal) and the browser WebGPU build; `RenderTier::Compat` = the WebGL2
//   build. The default comes from the compile target / crate features (`Compat` iff wasm32 without `webgpu`, the
//   same rule Bevy uses to pick its backend in `bevy_render/src/settings.rs`).
// * Native can render the other looks with `--tier full|webgpu|compat` (`DevArgs::tier`): `webgpu` = Full without
//   the prepass effects (SSAO, contact shadows); `compat` = the WebGL2 values, rendered on the native backend.
// * Every module reads `Res<RenderCaps>` for look/cost decisions; nobody uses `cfg!` for that.
// * `RenderTierPlugin` is the first plugin of `render::RenderPlugin`; it inserts the resource during `build`, so
//   later plugins may read it in their own `build` (`app.world().resource::<RenderCaps>()`).
// * wasm: tells the page loader (`web/index.html`) when the first frames have rendered (`window.tsFirstFrame()`) and
//   when the renderer failed (`window.tsRenderError(text, may_fall_back)`, via Bevy's `RenderErrorHandler`), so a
//   failing WebGPU build can reload as the WebGL2 build before a match starts (PLAN §2.1, acceptance G17).

use crate::dev::DevArgs;
use bevy::prelude::*;

/// The two HD-2D render tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RenderTier {
    /// native and browser WebGPU
    Full,
    /// WebGL2
    Compat,
}

/// Capability flags of the running tier (resource, constant for the whole run).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderCaps {
    pub tier: RenderTier,
    /// SSAO + `ContactShadows` (need depth/normal prepass): native Full only
    pub prepass_effects: bool,
    /// `VolumetricFog` sun shafts: Full only (Bevy has no WebGL2 path)
    pub volumetric: bool,
    /// sun shadow cascades: Full 2, Compat 1
    pub cascades: usize,
    /// `DirectionalLightShadowMap` size: native Full 4096, WebGPU 2048, Compat 2048
    pub sun_map: u32,
    /// shadowed point lights: Full 2, Compat 0
    pub point_shadows: usize,
    /// pooled point lights: Full 48, Compat 24
    pub point_lights: usize,
    /// the DoF pass reads the real depth buffer (Compat: result of spike S1, `COMPAT_DEPTH_IN_POST`)
    pub depth_in_post: bool,
    /// DoF gather taps at half resolution: Full 48, Compat 24
    pub dof_taps: u32,
}

/// Spike S1 (PLAN §8): can a post pass sample the depth buffer on WebGL2? Set by module LIGHT from the spike result;
/// `false` makes the Compat DoF use the analytic ground-plane depth.
/// Result (LIGHT, Chrome WebGL2 on ANGLE/D3D11): binding the main depth view as an unfilterable `texture_2d<f32>`
/// makes the following frames' opaque pass draw nothing (black world, depth reads 0, no console error); the
/// analytic depth works. So: false (native `--tier compat` still renders the real-depth path correctly on Vulkan).
pub const COMPAT_DEPTH_IN_POST: bool = false;

impl RenderCaps {
    /// Native Full: every effect.
    pub const fn full_native() -> RenderCaps {
        RenderCaps {
            tier: RenderTier::Full,
            prepass_effects: true,
            volumetric: true,
            cascades: 2,
            sun_map: 4096,
            point_shadows: 2,
            point_lights: 48,
            depth_in_post: true,
            dof_taps: 48,
        }
    }

    /// Browser WebGPU: Full without prepass effects, 2048 sun map (a 2-layer 4096² depth array is 128 MB of VRAM).
    pub const fn full_webgpu() -> RenderCaps {
        RenderCaps {
            prepass_effects: false,
            sun_map: 2048,
            ..RenderCaps::full_native()
        }
    }

    /// WebGL2.
    pub const fn compat() -> RenderCaps {
        RenderCaps {
            tier: RenderTier::Compat,
            prepass_effects: false,
            volumetric: false,
            cascades: 1,
            sun_map: 2048,
            point_shadows: 0,
            point_lights: 24,
            depth_in_post: COMPAT_DEPTH_IN_POST,
            dof_taps: 24,
        }
    }

    /// Default of this build: `Compat` iff wasm32 without the `webgpu` feature.
    pub const fn for_build() -> RenderCaps {
        if cfg!(all(target_arch = "wasm32", not(feature = "webgpu"))) {
            RenderCaps::compat()
        } else if cfg!(target_arch = "wasm32") {
            RenderCaps::full_webgpu()
        } else {
            RenderCaps::full_native()
        }
    }

    /// Applies a `--tier` override (native only: the wasm builds cannot run another backend's tier). Unknown values
    /// keep the build default with a warning.
    pub fn for_arg(arg: Option<&str>) -> RenderCaps {
        let build = RenderCaps::for_build();
        let Some(a) = arg else { return build };
        if cfg!(target_arch = "wasm32") {
            return build;
        }
        match a.trim().to_ascii_lowercase().as_str() {
            "full" | "native" => RenderCaps::full_native(),
            "webgpu" | "gpu" => RenderCaps::full_webgpu(),
            "compat" | "webgl2" | "gl" => RenderCaps::compat(),
            other => {
                warn!("--tier: valore sconosciuto '{other}' (full, webgpu, compat)");
                build
            }
        }
    }

    #[inline]
    pub fn is_full(&self) -> bool {
        self.tier == RenderTier::Full
    }

    #[inline]
    pub fn is_compat(&self) -> bool {
        self.tier == RenderTier::Compat
    }
}

impl Default for RenderCaps {
    fn default() -> Self {
        RenderCaps::for_build()
    }
}

/// Inserts `RenderCaps` (from `DevArgs::tier` when present) and logs the tier at startup.
pub struct RenderTierPlugin;

impl Plugin for RenderTierPlugin {
    fn build(&self, app: &mut App) {
        let arg = app
            .world()
            .get_resource::<DevArgs>()
            .and_then(|d| d.tier.clone());
        let caps = RenderCaps::for_arg(arg.as_deref());
        app.insert_resource(caps)
            .add_systems(Startup, log_tier);
        #[cfg(target_arch = "wasm32")]
        {
            // after Bevy's RenderPlugin (DefaultPlugins), so this replaces its default (quit on any error)
            app.insert_resource(bevy::render::error_handler::RenderErrorHandler(web::render_error))
                .add_systems(Last, web::signal_first_frame);
        }
    }
}

/// Page-loader hooks (wasm only; the functions are defined by `web/index.html`, missing ones are ignored).
#[cfg(target_arch = "wasm32")]
mod web {
    use crate::AppState;
    use bevy::prelude::*;
    use bevy::render::error_handler::{RenderError, RenderErrorPolicy};
    use core::sync::atomic::{AtomicBool, Ordering};
    use wasm_bindgen::{JsCast, JsValue};

    /// Main-world updates before `tsFirstFrame`: with no pipelined rendering on wasm, update N runs after frame N-1
    /// was rendered, so 3 means "two frames on screen".
    const FIRST_FRAME_UPDATES: u32 = 3;

    /// Calls `window[name](a, b)` when it is a function.
    fn call_hook(name: &str, a: JsValue, b: JsValue) {
        let Some(win) = web_sys::window() else { return };
        let Ok(f) = js_sys::Reflect::get(win.as_ref(), &JsValue::from_str(name)) else {
            return;
        };
        if let Ok(f) = f.dyn_into::<js_sys::Function>() {
            let _ = f.call2(win.as_ref(), &a, &b);
        }
    }

    pub(super) fn signal_first_frame(mut n: Local<u32>) {
        if *n >= FIRST_FRAME_UPDATES {
            return;
        }
        *n += 1;
        if *n == FIRST_FRAME_UPDATES {
            call_hook("tsFirstFrame", JsValue::UNDEFINED, JsValue::UNDEFINED);
        }
    }

    /// `RenderErrorHandler`: stop rendering and tell the page once. Outside a match the page may reload with the
    /// WebGL2 build (WebGPU build only); during a match it shows its Italian error message.
    pub(super) fn render_error(
        error: &RenderError,
        main: &mut World,
        _render: &mut World,
    ) -> RenderErrorPolicy {
        static REPORTED: AtomicBool = AtomicBool::new(false);
        if !REPORTED.swap(true, Ordering::Relaxed) {
            let in_match = main
                .get_resource::<State<AppState>>()
                .is_some_and(|s| *s.get() == AppState::InGame);
            error!("render: {:?} error, rendering stopped: {}", error.ty, error.description);
            call_hook(
                "tsRenderError",
                JsValue::from_str(&format!("{:?}: {}", error.ty, error.description)),
                JsValue::from_bool(!in_match),
            );
        }
        RenderErrorPolicy::StopRendering
    }
}

fn log_tier(caps: Res<RenderCaps>) {
    info!(
        "render: tier {:?} (prepass {}, volumetric {}, cascades {}, sun map {}, point lights {}/{} shadowed, DoF {} taps, depth in post {})",
        caps.tier,
        caps.prepass_effects,
        caps.volumetric,
        caps.cascades,
        caps.sun_map,
        caps.point_lights,
        caps.point_shadows,
        caps.dof_taps,
        caps.depth_in_post
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers() {
        // tests run native: Full with every effect
        let b = RenderCaps::for_build();
        assert_eq!(b, RenderCaps::full_native());
        assert!(b.prepass_effects && b.volumetric && b.is_full());
        let c = RenderCaps::for_arg(Some("compat"));
        assert!(c.is_compat() && !c.prepass_effects && !c.volumetric);
        assert_eq!((c.cascades, c.sun_map, c.point_lights, c.point_shadows, c.dof_taps), (1, 2048, 24, 0, 24));
        let w = RenderCaps::for_arg(Some("WebGPU"));
        assert!(w.is_full() && !w.prepass_effects && w.volumetric);
        assert_eq!((w.cascades, w.sun_map, w.point_lights, w.point_shadows), (2, 2048, 48, 2));
        assert_eq!(RenderCaps::for_arg(Some("bogus")), b);
        assert_eq!(RenderCaps::for_arg(None), b);
    }
}
