// OWNER: HD-2D module LIGHT — time-of-day keys of the HD-2D look (docs/hd2d/PLAN.md §3.3, research-octopath §4/§7).
//
// * `KEYS`: the starting table of PLAN §3.3 (dawn, morning, noon, afternoon, golden, dusk, night ×2, dawn again at
//   phase 1.0). Colours are sRGB hex. Fill / front / floor / split-tone colours are **normalised to Rec.709 luminance
//   1** and then scaled by their key factor, so the factor is the term's linear luminance (fill `×0.21` = 21 % of the
//   albedo); the light colour is normalised the same way and carries no intensity.
// * `look(phase)`: the interpolated look (linear values) — key light direction / colour / multiplier, hemispheric fills
//   (open / enclosed zone), front fill, sprite floor, haze, split tone, saturation, vignette, bloom, night.
// * Sun and moon: the sun follows the day keys (north half of the sky, east → west); it fades to 0 between phases
//   0.67 and 0.705, the moon rises 0.705 → 0.74, sets 0.95 → 0.965 and the sun rises again 0.965 → 1.0. The light's
//   direction switches between the two only while both weights are 0, so it never jumps visibly.
// * Key light multiplier: `S = (L_lit − Fill_up) / sin(elevation)` (flat sunlit ground = `L_lit`), capped at
//   `SUN_MAX` so walls facing a very low sun do not burn out; the caller converts it to Bevy illuminance.
// * Tests (PLAN §3.3): L1 lit:shadow ≥ 3 in display luminance for every day/golden key, fill 12–22 % of the lit
//   value; L6 sprites at night in shadow ≥ 20 % of their noon display brightness; continuity of colours and direction;
//   noon shadow length 1–2× the object height. "Display" = Bevy's `AcesFitted` (ported below) then sRGB encoding,
//   Rec.709 luma of the encoded values (what `shot_stats` measures on screenshots).

use bevy::prelude::*;

/// One key of the time-of-day table (sRGB hex colours, factors as in PLAN §3.3).
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub phase: f32,
    /// key light colour (sun, or moon on the night keys)
    pub light: u32,
    /// elevation, degrees
    pub elev: f32,
    /// azimuth, degrees from north, + = east
    pub az: f32,
    /// linear multiplier of sunlit flat ground (`Sun·sin(el) + Fill_up`)
    pub l_lit: f32,
    pub sky_open: (u32, f32),
    pub ground_open: (u32, f32),
    pub sky_closed: (u32, f32),
    pub ground_closed: (u32, f32),
    /// sprite emissive floor `k` and its tint
    pub floor_k: f32,
    pub floor_tint: u32,
    pub front: (u32, f32),
    /// distance haze (fog colour)
    pub haze: u32,
    /// split tone: shadow tint, highlight tint, (shadow strength, highlight strength)
    pub split_shadow: u32,
    pub split_high: u32,
    pub split: (f32, f32),
    /// `ColorGrading.global.post_saturation`
    pub saturation: f32,
    /// vignette corner factor (linear, pre-tonemap multiplier at the corners)
    pub vignette: f32,
    /// `Bloom.intensity`
    pub bloom: f32,
    /// 0 day .. 1 night
    pub night: f32,
}

const MORNING_SKY_O: (u32, f32) = (0x9DB4D6, 0.165);
const MORNING_GND_O: (u32, f32) = (0xA89870, 0.11);
const MORNING_SKY_C: (u32, f32) = (0x8C8A5E, 0.155);
const MORNING_GND_C: (u32, f32) = (0x6E5A3C, 0.092);
const MORNING_FRONT: (u32, f32) = (0xFFE8C8, 0.30);

const DAWN: Key = Key {
    phase: 0.0,
    light: 0xFFB98A,
    elev: 8.0,
    az: 75.0,
    l_lit: 1.00,
    sky_open: (0x8E8FB8, 0.20),
    ground_open: (0x9C8A7A, 0.12),
    sky_closed: (0x6E6458, 0.16),
    ground_closed: (0x5A4A3A, 0.10),
    floor_k: 0.24,
    floor_tint: 0xFFFFFF,
    front: (0xFFD8B8, 0.30),
    haze: 0xE8C8B8,
    split_shadow: 0x4E5A80,
    split_high: 0xFFD0A8,
    split: (0.20, 0.12),
    saturation: 0.78,
    vignette: 0.16,
    bloom: 0.14,
    night: 0.15,
};

const NIGHT: Key = Key {
    phase: 0.73,
    light: 0xA6BEF8,
    elev: 35.0,
    az: -30.0,
    l_lit: 0.35,
    sky_open: (0x283658, 0.07),
    ground_open: (0x222838, 0.04),
    sky_closed: (0x262C3C, 0.06),
    ground_closed: (0x1C1E28, 0.04),
    floor_k: 0.22,
    floor_tint: 0xA4B0D8,
    front: (0xA4B0D8, 0.10),
    haze: 0x141C38,
    split_shadow: 0x1A2240,
    split_high: 0xFFD7A0,
    split: (0.25, 0.10),
    saturation: 0.66,
    vignette: 0.11,
    bloom: 0.26,
    night: 1.0,
};

/// PLAN §3.3 table (starting values; tuned against the §9 screenshots).
pub const KEYS: [Key; 9] = [
    DAWN,
    // morning
    Key {
        phase: 0.07,
        light: 0xFFE2B0,
        elev: 22.0,
        az: 55.0,
        l_lit: 1.15,
        sky_open: MORNING_SKY_O,
        ground_open: MORNING_GND_O,
        sky_closed: MORNING_SKY_C,
        ground_closed: MORNING_GND_C,
        floor_k: 0.20,
        floor_tint: 0xFFFFFF,
        front: MORNING_FRONT,
        haze: 0xD9D2B8,
        split_shadow: 0x5A6478,
        split_high: 0xFFE6C0,
        split: (0.15, 0.14),
        saturation: 0.76,
        vignette: 0.15,
        bloom: 0.10,
        night: 0.0,
    },
    // noon
    Key {
        phase: 0.28,
        light: 0xFFE8BE,
        elev: 40.0,
        az: -10.0,
        l_lit: 1.15,
        sky_open: MORNING_SKY_O,
        ground_open: MORNING_GND_O,
        sky_closed: MORNING_SKY_C,
        ground_closed: MORNING_GND_C,
        floor_k: 0.20,
        floor_tint: 0xFFFFFF,
        front: MORNING_FRONT,
        haze: 0xDCD6BE,
        split_shadow: 0x5A6478,
        split_high: 0xFFE6C0,
        split: (0.15, 0.14),
        saturation: 0.75,
        vignette: 0.15,
        bloom: 0.10,
        night: 0.0,
    },
    // afternoon
    Key {
        phase: 0.50,
        light: 0xFFD9A0,
        elev: 24.0,
        az: -45.0,
        l_lit: 1.10,
        sky_open: (0xA0AECC, 0.156),
        ground_open: (0xA88E68, 0.11),
        sky_closed: (0x8A7E52, 0.156),
        ground_closed: (0x6A5436, 0.092),
        floor_k: 0.20,
        floor_tint: 0xFFFFFF,
        front: (0xFFE0B8, 0.30),
        haze: 0xE0CFAE,
        split_shadow: 0x58607A,
        split_high: 0xFFDDB0,
        split: (0.16, 0.12),
        saturation: 0.77,
        vignette: 0.15,
        bloom: 0.11,
        night: 0.0,
    },
    // golden hour
    Key {
        phase: 0.60,
        light: 0xFFB060,
        elev: 12.0,
        az: -62.0,
        l_lit: 1.10,
        sky_open: (0xB49AA0, 0.155),
        ground_open: (0xA07858, 0.11),
        sky_closed: (0x7A5E3E, 0.15),
        ground_closed: (0x5E4430, 0.09),
        floor_k: 0.22,
        floor_tint: 0xFFFFFF,
        front: (0xFFC890, 0.32),
        haze: 0xE8B888,
        split_shadow: 0x4E4A6A,
        split_high: 0xFFC890,
        split: (0.20, 0.18),
        saturation: 0.80,
        vignette: 0.15,
        bloom: 0.12,
        night: 0.1,
    },
    // dusk
    Key {
        phase: 0.67,
        light: 0xFF9850,
        elev: 4.0,
        az: -72.0,
        l_lit: 0.70,
        sky_open: (0x6E6A9A, 0.20),
        ground_open: (0x5E4E5E, 0.12),
        sky_closed: (0x4E4048, 0.16),
        ground_closed: (0x3E3038, 0.10),
        floor_k: 0.26,
        floor_tint: 0xFFFFFF,
        front: (0xFFB080, 0.25),
        haze: 0x8A6E8A,
        split_shadow: 0x3A3A66,
        split_high: 0xFFB080,
        split: (0.25, 0.15),
        saturation: 0.76,
        vignette: 0.13,
        bloom: 0.18,
        night: 0.55,
    },
    NIGHT,
    Key { phase: 0.95, ..NIGHT },
    Key { phase: 1.0, ..DAWN },
];

/// Index of the dusk key (last key of the sun path).
const DUSK: usize = 5;
/// Sun fade-out / moon rise / moon set / sun rise phases.
pub const SUN_OFF: f32 = 0.705;
pub const MOON_FULL: f32 = 0.74;
pub const MOON_SET: f32 = 0.95;
pub const MOON_OFF: f32 = 0.965;
/// Cap of the key light multiplier (a wall facing a very low sun gets at most `SUN_MAX × albedo`).
pub const SUN_MAX: f32 = 4.0;

/// The interpolated look of a day phase (linear values).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub phase: f32,
    pub night: f32,
    /// unit vector toward the key light (sun or moon)
    pub to_light: Vec3,
    pub elev_deg: f32,
    pub az_deg: f32,
    /// key light colour, luminance 1
    pub light_rgb: Vec3,
    /// key light multiplier for a surface facing it (`N·L = 1`), crossfade included
    pub light_mult: f32,
    /// the key light is the moon
    pub moon: bool,
    /// crossfade weight of the key light (0..1)
    pub light_weight: f32,
    pub l_lit: f32,
    pub sky_open: Vec3,
    pub ground_open: Vec3,
    pub sky_closed: Vec3,
    pub ground_closed: Vec3,
    pub front: Vec3,
    /// sprite emissive floor: tint × k
    pub sprite_floor: Vec3,
    /// distance haze colour (linear)
    pub haze: Vec3,
    /// split tone tints (luminance 1) and strengths
    pub split_shadow: Vec3,
    pub split_high: Vec3,
    pub split_strength: Vec2,
    pub saturation: f32,
    pub vignette: f32,
    pub bloom: f32,
}

impl Look {
    /// Fill on an up-facing surface in an open (`zone` 1) or enclosed (0) place.
    pub fn fill_up(&self, zone: f32) -> Vec3 {
        self.sky_closed.lerp(self.sky_open, zone.clamp(0.0, 1.0))
    }

    /// Key light contribution on flat ground in sun (rgb).
    pub fn sun_on_ground(&self) -> Vec3 {
        self.light_rgb * self.light_mult * self.to_light.y.max(0.0)
    }

    /// Shadow length / object height on flat ground (`cot(elevation)`).
    pub fn shadow_length(&self) -> f32 {
        let e = self.elev_deg.to_radians();
        e.cos() / e.sin().max(1e-3)
    }
}

/// sRGB hex → linear rgb.
pub fn hex_linear(hex: u32) -> Vec3 {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// Rec.709 luminance of a linear colour.
#[inline]
pub fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// sRGB hex → linear colour with luminance 1.
pub fn hex_unit(hex: u32) -> Vec3 {
    let c = hex_linear(hex);
    c / luminance(c).max(1e-4)
}

/// Direction toward a light at elevation / azimuth (degrees, azimuth from north (−Z), + = east (+X)).
pub fn light_dir(elev_deg: f32, az_deg: f32) -> Vec3 {
    let (e, a) = (elev_deg.to_radians(), az_deg.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
}

#[inline]
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Linear values of one key.
#[derive(Clone, Copy)]
struct KeyLin {
    light: Vec3,
    elev: f32,
    az: f32,
    l_lit: f32,
    sky_open: Vec3,
    ground_open: Vec3,
    sky_closed: Vec3,
    ground_closed: Vec3,
    floor: Vec3,
    front: Vec3,
    haze: Vec3,
    split_shadow: Vec3,
    split_high: Vec3,
    split: Vec2,
    saturation: f32,
    vignette: f32,
    bloom: f32,
    night: f32,
}

impl KeyLin {
    fn of(k: &Key) -> KeyLin {
        let f = |(hex, s): (u32, f32)| hex_unit(hex) * s;
        KeyLin {
            light: hex_unit(k.light),
            elev: k.elev,
            az: k.az,
            l_lit: k.l_lit,
            sky_open: f(k.sky_open),
            ground_open: f(k.ground_open),
            sky_closed: f(k.sky_closed),
            ground_closed: f(k.ground_closed),
            floor: hex_unit(k.floor_tint) * k.floor_k,
            front: f(k.front),
            haze: hex_linear(k.haze),
            split_shadow: hex_unit(k.split_shadow),
            split_high: hex_unit(k.split_high),
            split: Vec2::new(k.split.0, k.split.1),
            saturation: k.saturation,
            vignette: k.vignette,
            bloom: k.bloom,
            night: k.night,
        }
    }

    fn lerp(&self, o: &KeyLin, t: f32) -> KeyLin {
        let l = |a: f32, b: f32| a + (b - a) * t;
        KeyLin {
            light: self.light.lerp(o.light, t),
            elev: l(self.elev, o.elev),
            az: l(self.az, o.az),
            l_lit: l(self.l_lit, o.l_lit),
            sky_open: self.sky_open.lerp(o.sky_open, t),
            ground_open: self.ground_open.lerp(o.ground_open, t),
            sky_closed: self.sky_closed.lerp(o.sky_closed, t),
            ground_closed: self.ground_closed.lerp(o.ground_closed, t),
            floor: self.floor.lerp(o.floor, t),
            front: self.front.lerp(o.front, t),
            haze: self.haze.lerp(o.haze, t),
            split_shadow: self.split_shadow.lerp(o.split_shadow, t),
            split_high: self.split_high.lerp(o.split_high, t),
            split: self.split.lerp(o.split, t),
            saturation: l(self.saturation, o.saturation),
            vignette: l(self.vignette, o.vignette),
            bloom: l(self.bloom, o.bloom),
            night: l(self.night, o.night),
        }
    }
}

/// Keys `(i, i+1)` and the blend factor around `p` (0 ≤ p ≤ 1).
fn bracket(keys: &[Key], p: f32) -> (usize, usize, f32) {
    let mut i = 1;
    while i < keys.len() - 1 && keys[i].phase < p {
        i += 1;
    }
    let (p0, p1) = (keys[i - 1].phase, keys[i].phase);
    let t = if p1 > p0 { ((p - p0) / (p1 - p0)).clamp(0.0, 1.0) } else { 0.0 };
    (i - 1, i, t)
}

/// Sun track (elevation, azimuth, colour) of the day keys; outside the day it holds the dusk (evening) or dawn
/// (before sunrise) position — the sun's weight is 0 there anyway.
fn sun_track(p: f32) -> (f32, f32, Vec3) {
    let dusk = &KEYS[DUSK];
    if p <= dusk.phase {
        let (a, b, t) = bracket(&KEYS[..=DUSK], p);
        let (ka, kb) = (&KEYS[a], &KEYS[b]);
        let c = hex_unit(ka.light).lerp(hex_unit(kb.light), t);
        (ka.elev + (kb.elev - ka.elev) * t, ka.az + (kb.az - ka.az) * t, c)
    } else if p < 0.5 * (SUN_OFF + MOON_OFF) {
        (dusk.elev, dusk.az, hex_unit(dusk.light))
    } else {
        (DAWN.elev, DAWN.az, hex_unit(DAWN.light))
    }
}

/// Weights of the sun and the moon at phase `p`.
pub fn light_weights(p: f32) -> (f32, f32) {
    let sun = if p < 0.5 * (SUN_OFF + MOON_OFF) {
        1.0 - smooth(KEYS[DUSK].phase, SUN_OFF, p)
    } else {
        smooth(MOON_OFF, 1.0, p)
    };
    let moon = smooth(SUN_OFF, MOON_FULL, p) * (1.0 - smooth(MOON_SET, MOON_OFF, p));
    (sun, moon)
}

/// The interpolated look of a day phase (wraps: phase 1.0 ≡ 0.0).
pub fn look(phase: f32) -> Look {
    let p = if phase.is_finite() { phase.rem_euclid(1.0) } else { 0.1 };
    let (a, b, t) = bracket(&KEYS, p);
    let k = KeyLin::of(&KEYS[a]).lerp(&KeyLin::of(&KEYS[b]), t);
    let (sun_w, moon_w) = light_weights(p);
    let (moon, weight, elev, az, rgb) = if sun_w > 0.0 {
        let (e, a, c) = sun_track(p);
        (false, sun_w, e, a, c)
    } else {
        (true, moon_w, NIGHT.elev, NIGHT.az, hex_unit(NIGHT.light))
    };
    let to_light = light_dir(elev, az);
    let fill_up = luminance(k.sky_open);
    let full = ((k.l_lit - fill_up) / to_light.y.max(0.02)).clamp(0.0, SUN_MAX);
    Look {
        phase: p,
        night: k.night,
        to_light,
        elev_deg: elev,
        az_deg: az,
        light_rgb: rgb,
        light_mult: full * weight,
        moon,
        light_weight: weight,
        l_lit: k.l_lit,
        sky_open: k.sky_open,
        ground_open: k.ground_open,
        sky_closed: k.sky_closed,
        ground_closed: k.ground_closed,
        front: k.front,
        sprite_floor: k.floor,
        haze: k.haze,
        split_shadow: k.split_shadow,
        split_high: k.split_high,
        split_strength: k.split,
        saturation: k.saturation,
        vignette: k.vignette,
        bloom: k.bloom,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Display model (Bevy `AcesFitted` + sRGB), used by the tests and by the tuning notes.

/// Port of Bevy's `ACESFitted` (`bevy_core_pipeline/src/tonemapping.wesl`, Stephen Hill's fit).
pub fn aces_fitted(c: Vec3) -> Vec3 {
    // `color *= mat3x3(cols)` in WGSL = row vector × matrix: out_i = dot(c, col_i)
    let rrt = [
        Vec3::new(0.59719, 0.35458, 0.04823),
        Vec3::new(0.07600, 0.90834, 0.01566),
        Vec3::new(0.02840, 0.13383, 0.83777),
    ];
    let odt = [
        Vec3::new(1.60475, -0.53108, -0.07367),
        Vec3::new(-0.10208, 1.10813, -0.00605),
        Vec3::new(-0.00327, -0.07276, 1.07602),
    ];
    let v = Vec3::new(c.dot(rrt[0]), c.dot(rrt[1]), c.dot(rrt[2]));
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    let f = a / b;
    Vec3::new(f.dot(odt[0]), f.dot(odt[1]), f.dot(odt[2])).clamp(Vec3::ZERO, Vec3::ONE)
}

/// Linear → sRGB transfer.
pub fn srgb_encode(x: f32) -> f32 {
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Display brightness (0..1) of a pre-tonemap linear colour: ACES, sRGB encode, Rec.709 luma of the encoded values.
pub fn display_luma(c: Vec3) -> f32 {
    let t = aces_fitted(c);
    let e = Vec3::new(srgb_encode(t.x), srgb_encode(t.y), srgb_encode(t.z));
    e.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grass-like albedo of the L1 test.
    const GRASS: f32 = 0.35;

    #[test]
    fn keys_are_ordered() {
        for w in KEYS.windows(2) {
            assert!(w[0].phase < w[1].phase);
        }
        assert_eq!(KEYS[0].phase, 0.0);
        assert_eq!(KEYS[KEYS.len() - 1].phase, 1.0);
        assert_eq!(KEYS[DUSK].phase, 0.67);
    }

    #[test]
    fn aces_port() {
        assert!(aces_fitted(Vec3::ZERO).max_element() < 1e-3);
        assert!(aces_fitted(Vec3::splat(100.0)).min_element() > 0.99);
        let mut prev = 0.0;
        for i in 1..200 {
            let v = display_luma(Vec3::splat(i as f32 * 0.02));
            assert!(v > prev, "monotonic at {i}");
            prev = v;
        }
    }

    #[test]
    fn sun_stays_in_the_north_half() {
        for i in 0..1000 {
            let l = look(i as f32 / 1000.0);
            if l.light_weight > 0.0 {
                assert!(l.to_light.z <= 1e-4, "phase {}: light from the south {:?}", l.phase, l.to_light);
                assert!(l.to_light.y > 0.0);
            }
        }
    }

    /// L1 (PLAN §3.3, research-octopath §15): sunlit vs cast-shadow ground ≥ 3× in display luminance for every
    /// day / golden key, and the fill is 12–22 % of the lit value (linear). The energy-conserving bloom (no threshold)
    /// mixes `bloom` of the blurred neighbourhood into every pixel; it is modelled as a neighbourhood half in sun, half
    /// in shadow (measured on V01: without this term the screenshot ratio came out ~20 % below the test's).
    #[test]
    fn l1_lit_to_shadow_ratio() {
        for p in [0.07, 0.28, 0.50, 0.60] {
            let l = look(p);
            for zone in [1.0, 0.0] {
                let shadow = l.fill_up(zone);
                let lit = shadow + l.sun_on_ground();
                let veil = (shadow + lit) * 0.5;
                let (shadow_v, lit_v) = (shadow.lerp(veil, l.bloom), lit.lerp(veil, l.bloom));
                let ratio = display_luma(lit_v * GRASS) / display_luma(shadow_v * GRASS);
                assert!(ratio >= 3.0, "phase {p} zone {zone}: display ratio {ratio:.2}");
                if zone == 1.0 {
                    let f = luminance(shadow) / luminance(lit);
                    assert!((0.12..=0.22).contains(&f), "phase {p}: fill {:.1} % of lit", f * 100.0);
                }
            }
        }
    }

    /// L6: a sprite at night in shadow keeps ≥ 20 % of its noon display brightness (emissive floor).
    #[test]
    fn l6_sprite_floor() {
        let noon = look(0.28);
        let night = look(0.82);
        assert!(night.moon && night.night > 0.99);
        for albedo in [0.25, 0.35, 0.6] {
            let day = (noon.fill_up(1.0) + noon.sun_on_ground() + noon.sprite_floor) * albedo;
            for zone in [1.0, 0.0] {
                let dark = (night.fill_up(zone) + night.sprite_floor) * albedo;
                let r = display_luma(dark) / display_luma(day);
                assert!(r >= 0.20, "albedo {albedo} zone {zone}: night shadow / noon = {r:.3}");
            }
        }
    }

    /// No colour channel jumps more than 0.03 (linear) per 0.001 of phase, the light direction never jumps more
    /// than 3° while the light is above 2 %, across the whole cycle including the wrap 1.0 → 0.0.
    #[test]
    fn continuity() {
        let chans = |l: &Look| -> Vec<f32> {
            let mut v = Vec::new();
            for c in [
                l.sky_open,
                l.ground_open,
                l.sky_closed,
                l.ground_closed,
                l.front,
                l.sprite_floor,
                l.haze,
                Vec3::ONE.lerp(l.split_shadow, l.split_strength.x),
                Vec3::ONE.lerp(l.split_high, l.split_strength.y),
            ] {
                v.extend_from_slice(&c.to_array());
            }
            v.extend_from_slice(&[l.saturation, l.vignette, l.bloom, l.night]);
            v
        };
        let mut prev = look(0.0);
        for i in 1..=1000 {
            let l = look(i as f32 / 1000.0);
            for (j, (a, b)) in chans(&prev).iter().zip(chans(&l).iter()).enumerate() {
                assert!((a - b).abs() <= 0.03, "phase {}: channel {j} jumps {a} → {b}", l.phase);
            }
            if prev.light_weight > 0.02 && l.light_weight > 0.02 {
                assert_eq!(prev.moon, l.moon, "light swapped while visible at {}", l.phase);
                let ang = prev.to_light.angle_between(l.to_light).to_degrees();
                assert!(ang <= 3.0, "phase {}: direction jumps {ang:.2}°", l.phase);
                // the light's hue only changes while it is visible if it changes smoothly
                let dc = (prev.light_rgb - l.light_rgb).abs().max_element();
                assert!(dc <= 0.03, "phase {}: light colour jumps {dc}", l.phase);
            }
            // effective key light on flat ground: a fade, never a pop (0.001 phase ≈ 0.5 s of game time)
            let dl = (prev.sun_on_ground() - l.sun_on_ground()).abs().max_element();
            assert!(dl <= 0.2, "phase {}: key light jumps {dl}", l.phase);
            prev = l;
        }
        // wrap
        let (a, b) = (look(0.9995), look(0.0));
        assert!(a.to_light.angle_between(b.to_light).to_degrees() < 3.0);
    }

    /// L3: at noon a standing object's shadow is 1–2× its height (`cot 40° = 1.19`).
    #[test]
    fn noon_shadow_length() {
        let l = look(0.28);
        assert!((l.shadow_length() - 1.19).abs() < 0.01, "{}", l.shadow_length());
        for p in [0.07, 0.28, 0.5] {
            let s = look(p).shadow_length();
            assert!((1.0..=2.5).contains(&s), "phase {p}: {s}");
        }
    }

    #[test]
    fn sun_moon_crossfade() {
        let (s, m) = light_weights(0.5);
        assert_eq!((s, m), (1.0, 0.0));
        let (s, m) = light_weights(SUN_OFF);
        assert!(s < 1e-6 && m < 1e-6);
        let (s, m) = light_weights(0.85);
        assert_eq!((s, m), (0.0, 1.0));
        let (s, m) = light_weights(MOON_OFF);
        assert!(s < 1e-6 && m < 1e-6);
        assert!(look(0.85).moon && !look(0.3).moon);
        // the moon keeps casting shadows: non-zero multiplier at night
        assert!(look(0.85).light_mult > 0.2);
    }
}
