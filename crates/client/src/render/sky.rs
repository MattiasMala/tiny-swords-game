// OWNER: C1 (terrain) — sky / atmosphere: distance haze for depth (docs/ARCHITECTURE.md "nebbia di distanza"),
// HD-2D version (docs/hd2d/PLAN.md §3.7 "Distance haze", §6.5 T3, checklist P5): Bevy `DistanceFog` on the game
// camera with the key's haze colour from `Hd2dLight` (LIGHT's time-of-day keys), a warm in-scattering toward the key
// light by day, a linear falloff that follows the camera distance (same depth cue at every zoom: the far, upper part
// of the view fades into haze), stronger at night.
//
// Until LIGHT drives `Hd2dLight` (it writes it every frame in `Hd2dSystems::Fill`), the haze falls back to the
// legacy ambient keys (`light::day_values`), so the night never gets a daylight haze in between.

use crate::render::camera::{CameraRig, RtsCamera};
use crate::render::hd2d::{Hd2dLight, Hd2dSystems};
use crate::render::light::{DayTime, day_values};
use bevy::prelude::*;

/// Linear falloff from `FOG_START` to `FOG_END` × the camera distance (PLAN §3.7).
const FOG_START: f32 = 1.05;
const FOG_END: f32 = 3.2;
/// Maximum haze opacity by day / at night.
const FOG_ALPHA_DAY: f32 = 0.45;
const FOG_ALPHA_NIGHT: f32 = 0.6;
/// Strength of the in-scattering toward the key light (× (1 − night)).
const INSCATTER: f32 = 0.25;
const INSCATTER_EXPONENT: f32 = 24.0;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_fog.after(Hd2dSystems::Fill));
    }
}

/// Haze parameters of one frame: (colour, opacity, in-scatter colour, in-scatter strength).
fn haze(light: &Hd2dLight, legacy_phase: Option<f32>) -> (Color, f32, Color, f32) {
    match legacy_phase {
        None => {
            let night = light.night.clamp(0.0, 1.0);
            let c = light.light_color;
            let m = c.red.max(c.green).max(c.blue);
            let hue = if m > 1e-6 && m.is_finite() {
                LinearRgba::rgb(c.red / m, c.green / m, c.blue / m)
            } else {
                LinearRgba::WHITE
            };
            (
                light.haze,
                FOG_ALPHA_DAY + (FOG_ALPHA_NIGHT - FOG_ALPHA_DAY) * night,
                Color::LinearRgba(hue),
                INSCATTER * (1.0 - night),
            )
        }
        Some(phase) => {
            // legacy: pale sea-sky tinted by the ambient key, deep blue at night
            let phase = if phase.is_finite() { phase.rem_euclid(1.0) } else { 0.3 };
            let (amb, _, night, _, _) = day_values(phase);
            let day_c = Vec3::new(0.80, 0.90, 0.92) * Vec3::from_array(amb) / 255.0;
            let c = day_c.lerp(Vec3::new(0.10, 0.12, 0.24), night * 0.85);
            (
                Color::srgb(c.x, c.y, c.z),
                FOG_ALPHA_DAY + (FOG_ALPHA_NIGHT - FOG_ALPHA_DAY) * night,
                Color::srgb(1.0, 0.92, 0.78),
                INSCATTER * (1.0 - night),
            )
        }
    }
}

/// Distance haze on the game camera (not on the overlay camera, which never carries `RtsCamera`).
fn update_fog(
    mut commands: Commands,
    rig: Res<CameraRig>,
    light: Res<Hd2dLight>,
    day: Res<DayTime>,
    mut driven: Local<bool>,
    mut cams: Query<(Entity, Option<&mut DistanceFog>), With<RtsCamera>>,
) {
    // LIGHT writes the resource every frame once it drives the keys (a change after the first frame)
    if light.is_changed() && !light.is_added() {
        *driven = true;
    }
    let (color, alpha, sun_color, sun_k) = haze(&light, (!*driven).then_some(day.0));
    let d = rig.distance();
    let fog = DistanceFog {
        color: color.with_alpha(alpha),
        directional_light_color: sun_color.with_alpha(sun_k),
        directional_light_exponent: INSCATTER_EXPONENT,
        falloff: FogFalloff::Linear {
            start: d * FOG_START,
            end: d * FOG_END,
        },
    };
    for (e, f) in &mut cams {
        match f {
            Some(mut f) => {
                if !same_fog(&f, &fog) {
                    *f = fog.clone();
                }
            }
            None => {
                commands.entity(e).insert(fog.clone());
            }
        }
    }
}

/// Avoids re-extracting an unchanged fog every frame.
fn same_fog(a: &DistanceFog, b: &DistanceFog) -> bool {
    let close = |x: Color, y: Color| {
        let (x, y) = (x.to_linear(), y.to_linear());
        (x.red - y.red).abs() < 1e-4
            && (x.green - y.green).abs() < 1e-4
            && (x.blue - y.blue).abs() < 1e-4
            && (x.alpha - y.alpha).abs() < 1e-4
    };
    let falloff = match (&a.falloff, &b.falloff) {
        (FogFalloff::Linear { start: s0, end: e0 }, FogFalloff::Linear { start: s1, end: e1 }) => {
            (s0 - s1).abs() < 1e-3 && (e0 - e1).abs() < 1e-3
        }
        _ => false,
    };
    falloff
        && close(a.color, b.color)
        && close(a.directional_light_color, b.directional_light_color)
        && a.directional_light_exponent == b.directional_light_exponent
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use bevy::color::Luminance;

    fn light(night: f32) -> Hd2dLight {
        Hd2dLight {
            uniform: crate::render::hd2d::Hd2dLightUniform::initial(),
            ground_map: Handle::default(),
            ground_map_texels_per_tile: 1,
            sun_dir: Vec3::Y,
            light_color: LinearRgba::rgb(2000.0, 1500.0, 1000.0),
            haze: Color::srgb_u8(0x14, 0x1C, 0x38),
            night,
            lit: true,
        }
    }

    #[test]
    fn haze_follows_the_keys() {
        let (c, a, s, k) = haze(&light(1.0), None);
        assert_eq!(c, Color::srgb_u8(0x14, 0x1C, 0x38));
        assert!((a - FOG_ALPHA_NIGHT).abs() < 1e-6);
        assert_eq!(k, 0.0);
        // in-scatter colour is the key light's hue, normalised
        let s = s.to_linear();
        assert!((s.red - 1.0).abs() < 1e-6 && (s.blue - 0.5).abs() < 1e-6);
        let (_, a, _, k) = haze(&light(0.0), None);
        assert!((a - FOG_ALPHA_DAY).abs() < 1e-6);
        assert!((k - INSCATTER).abs() < 1e-6);
    }

    #[test]
    fn legacy_haze_is_dark_at_night() {
        let (day, ..) = haze(&light(0.0), Some(0.3));
        let (night, ..) = haze(&light(0.0), Some(0.8));
        assert!(night.to_linear().luminance() < day.to_linear().luminance() * 0.3);
        // non-finite / out-of-range phases do not panic
        let _ = haze(&light(0.0), Some(7.25));
    }

    #[test]
    fn black_key_light_does_not_divide_by_zero() {
        let mut l = light(0.5);
        l.light_color = LinearRgba::BLACK;
        let (_, _, s, _) = haze(&l, None);
        assert_eq!(s.to_linear(), LinearRgba::WHITE);
    }
}
