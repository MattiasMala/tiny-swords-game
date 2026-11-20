// OWNER: C4 (control) / HD-2D module BUILD — native development CLI (not in the specs; tooling for implementers).
//
//   cargo run -p ts-client -- --solo --seed 7 --screenshot shot.png [--frames 120] [--cam X,Y] [--zoom Z] [--time T]
//
// * `--solo`          skip the menu: start a solo match as soon as loading ends
// * `--seed N`        forced match seed (solo room `Room::seed`)
// * `--screenshot P`  after `--frames N` frames (default 120) of the match (or of the menu without `--solo`) save the
//                     primary window to P (PNG) and exit; the capture also waits until no render pipeline is still
//                     compiling (10 frames in a row) and the model library is loaded (at most 3600 extra frames)
// * `--cam X,Y`       centre the camera on tile (X, Y) instead of the own castle
// * `--zoom Z`        camera zoom factor (1 = default distance, 2 = twice as close)
// * `--time T`        day time 0..1 (0 = dawn), read by `render::light` (overrides the sim day phase)
// * `--place KIND`    (C4 input testing) start placing building KIND (`house`, `wall`, `tower` …) once the match runs
// * `--select WHAT`   (C4 input testing) select `pawns` / `army` / `castle` once the match runs
//
// HD-2D (docs/hd2d/PLAN.md §6.1 B5):
// * `--tier T`        render tier override: `full` (native default), `webgpu` (Full without prepass effects, like the
//                     browser WebGPU build), `compat` (the WebGL2 values, rendered on Vulkan/DX12) — `render::tier`
// * `--gallery`       model gallery stage (`render::models`, use with `TS_NOFOG=1 --cam 136,181`)
// * `--stats`         print `HD2D-STATS {json}` lines (`render::stats`)
// * `--dof on|off`    depth of field (default on)
// * `--post on|off`   post chain (off = no bloom, DoF, grade; tonemapping only; default on)
// * `--size WxH`      window size in PHYSICAL pixels with scale factor 1 (screenshots identical on every machine);
//                     the window turns borderless at the top-left corner if the OS clamped it (work area)
// * `--noui`         hide the HUD (bevy_ui root nodes): `shot_stats` metrics then measure the 3D view only
//
// On wasm everything stays at its default (the browser has no argv). The HD-2D switches are therefore negative
// (`no_dof`, `no_post`): `DevArgs::default()` must keep every effect on (see the test below).

use crate::AppState;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{ExtractSchedule, MainWorld, RenderApp};
use bevy::camera::visibility::VisibleEntities;
use core::any::TypeId;

/// Parsed CLI options (resource).
#[derive(Resource, Clone, Debug, Default)]
pub struct DevArgs {
    pub solo: bool,
    pub seed: Option<u32>,
    pub screenshot: Option<String>,
    pub frames: u32,
    /// tile coordinates
    pub cam: Option<Vec2>,
    pub zoom: Option<f32>,
    pub time: Option<f32>,
    /// building key to start placing (input testing)
    pub place: Option<String>,
    /// `pawns` / `army` / `castle`: initial selection (input testing)
    pub select: Option<String>,
    /// render tier override (`full` / `webgpu` / `compat`), parsed by `render::tier::RenderCaps::for_arg`
    pub tier: Option<String>,
    /// model gallery stage (dev only)
    pub gallery: bool,
    /// print HD-2D render statistics
    pub stats: bool,
    /// `--dof off`: no depth of field
    pub no_dof: bool,
    /// `--post off`: no bloom / DoF / grade (tonemapping only)
    pub no_post: bool,
    /// `--size WxH`: window size in physical pixels, scale factor forced to 1
    pub size: Option<UVec2>,
    /// `--noui`: hide the HUD (screenshot metrics of the 3D view only)
    pub no_ui: bool,
}

impl DevArgs {
    /// Reads `std::env::args()` (native only).
    pub fn from_env() -> DevArgs {
        #[cfg(not(target_arch = "wasm32"))]
        {
            DevArgs::parse(std::env::args().skip(1))
        }
        #[cfg(target_arch = "wasm32")]
        {
            DevArgs {
                frames: 120,
                ..default()
            }
        }
    }

    /// Runs before the app (and its logger) exists: problems go to stderr (a `warn!` here would be lost).
    pub fn parse(args: impl IntoIterator<Item = String>) -> DevArgs {
        let mut d = DevArgs {
            frames: 120,
            ..default()
        };
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--solo" => d.solo = true,
                "--seed" => d.seed = it.next().and_then(|v| v.parse().ok()),
                "--screenshot" => d.screenshot = it.next(),
                "--frames" => d.frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(120),
                "--cam" => {
                    d.cam = it.next().and_then(|v| {
                        let (x, y) = v.split_once(',')?;
                        Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
                    })
                }
                "--zoom" => d.zoom = it.next().and_then(|v| v.parse().ok()),
                "--time" => d.time = it.next().and_then(|v| v.parse().ok()),
                "--place" => d.place = it.next(),
                "--select" => d.select = it.next(),
                "--tier" => d.tier = it.next().map(|v| v.trim().to_ascii_lowercase()),
                "--gallery" => d.gallery = true,
                "--stats" => d.stats = true,
                "--noui" => d.no_ui = true,
                "--dof" => {
                    if let Some(on) = on_off("--dof", it.next()) {
                        d.no_dof = !on;
                    }
                }
                "--post" => {
                    if let Some(on) = on_off("--post", it.next()) {
                        d.no_post = !on;
                    }
                }
                "--size" => {
                    d.size = it.next().and_then(|v| parse_size(&v));
                    if d.size.is_none() {
                        eprintln!("--size: atteso LARGHEZZAxALTEZZA (es. 1920x1080)");
                    }
                }
                other => eprintln!("argomento sconosciuto: {other}"),
            }
        }
        d
    }
}

/// `on` / `off` (also `1`/`0`, `true`/`false`); `None` (with a warning) for anything else.
fn on_off(flag: &str, v: Option<String>) -> Option<bool> {
    match v.as_deref().map(str::trim) {
        Some("on" | "1" | "true") => Some(true),
        Some("off" | "0" | "false") => Some(false),
        _ => {
            eprintln!("{flag}: atteso on oppure off");
            None
        }
    }
}

/// `WxH` (also `W,H`), both in 64..=8192.
fn parse_size(v: &str) -> Option<UVec2> {
    let (w, h) = v.trim().split_once(['x', 'X', ','])?;
    let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    let ok = |n: u32| (64..=8192).contains(&n);
    (ok(w) && ok(h)).then_some(UVec2::new(w, h))
}
pub struct DevPlugin;

impl Plugin for DevPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DevShot>()
            .init_resource::<PipelinesReady>()
            .add_systems(Update, screenshot_countdown);
        let size = app.world().get_resource::<DevArgs>().and_then(|d| d.size);
        if size.is_some() {
            app.add_systems(Update, enforce_size);
        }
        if app.world().get_resource::<DevArgs>().is_some_and(|d| d.no_ui) {
            app.add_systems(PostUpdate, hide_ui);
        }
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, mirror_pipelines);
        }
    }
}

/// Screenshot progress: `fired` from the frame the capture is requested (`render::stats` prints its line then).
#[derive(Resource, Default, Debug)]
pub struct DevShot {
    pub fired: bool,
}

/// Render pipelines still compiling, mirrored from the render world's `PipelineCache` every frame (the screenshot
/// waits for 0, so shaders compiled asynchronously are on screen).
#[derive(Resource, Default, Debug)]
pub struct PipelinesReady {
    pub waiting: usize,
    /// consecutive frames with nothing waiting
    pub streak: u32,
}

fn mirror_pipelines(mut main: ResMut<MainWorld>, cache: Res<PipelineCache>) {
    let waiting = cache.waiting_pipelines().count();
    if let Some(mut p) = main.get_resource_mut::<PipelinesReady>() {
        p.waiting = waiting;
        p.streak = if waiting == 0 { p.streak.saturating_add(1) } else { 0 };
    }
}

/// Frames with no pipeline waiting before the capture.
const READY_STREAK: u32 = 10;
/// Frames without a new mesh entering the main view before the capture (terrain chunks and sprite batches are built
/// over the first seconds of a match; their pipelines are only queued once they exist).
const SETTLE_FRAMES: u32 = 30;
/// Extra frames the capture may wait for pipelines / models after `--frames`, then it is taken anyway.
const MAX_EXTRA_FRAMES: u32 = 3600;

/// `--size WxH`: Windows clamps a decorated window to the desktop work area (a 1920×1080 client area does not fit a
/// 1920×1080 screen with title bar and taskbar), so the window becomes borderless at the top-left corner and the
/// physical size is re-applied until the OS reports it.
fn enforce_size(dev: Res<DevArgs>, mut windows: Query<&mut Window>, mut tries: Local<u32>) {
    let Some(size) = dev.size else { return };
    if *tries > 120 {
        return;
    }
    let Some(mut w) = windows.iter_mut().next() else { return };
    if w.physical_width() == size.x && w.physical_height() == size.y {
        return;
    }
    *tries += 1;
    if *tries == 121 {
        warn!(
            "--size {}x{}: la finestra resta {}x{}",
            size.x,
            size.y,
            w.physical_width(),
            w.physical_height()
        );
        return;
    }
    w.decorations = false;
    w.position = WindowPosition::At(IVec2::ZERO);
    w.resolution.set_physical_resolution(size.x, size.y);
}

/// `--noui`: every root UI node hidden (children inherit it).
fn hide_ui(mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>) {
    for mut v in &mut roots {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// Counts frames of the target state, waits for compiled pipelines (and loaded models), then captures the window
/// once and exits after the PNG is written.
fn screenshot_countdown(
    mut commands: Commands,
    dev: Res<DevArgs>,
    state: Res<State<AppState>>,
    pipelines: Res<PipelinesReady>,
    models: Option<Res<crate::render::models::ModelLibrary>>,
    cams: Query<(&Camera, &VisibleEntities), With<Camera3d>>,
    mut shot: ResMut<DevShot>,
    mut frames: Local<u32>,
    mut settle: Local<(usize, u32)>,
) {
    let Some(path) = dev.screenshot.clone() else {
        return;
    };
    if shot.fired {
        return;
    }
    let target = if dev.solo {
        AppState::InGame
    } else {
        AppState::Menu
    };
    if *state.get() != target {
        return;
    }
    *frames += 1;
    // most meshes the main 3D view has shown so far; the scene has settled once that stops growing
    let visible = cams
        .iter()
        .filter(|(c, _)| c.is_active)
        .min_by_key(|(c, _)| c.order)
        .map_or(0, |(_, v)| v.len(TypeId::of::<Mesh3d>()));
    if visible > settle.0 {
        *settle = (visible, 0);
    } else {
        settle.1 = settle.1.saturating_add(1);
    }
    if *frames < dev.frames.max(1) {
        return;
    }
    let models_ready = models.is_none_or(|m| m.ready());
    let settled = settle.0 > 0 && settle.1 >= SETTLE_FRAMES;
    let ready = pipelines.streak >= READY_STREAK && models_ready && settled;
    if !ready {
        if *frames < dev.frames.max(1) + MAX_EXTRA_FRAMES {
            return;
        }
        warn!(
            "screenshot: attesa scaduta (pipeline in compilazione {}, modelli pronti {models_ready}, scena stabile {settled})",
            pipelines.waiting
        );
    }
    shot.fired = true;
    info!("screenshot -> {path} (frame {}, {} mesh visibili)", *frames, settle.0);
    let mut save = save_to_disk(path);
    commands.spawn(Screenshot::primary_window()).observe(
        move |ev: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            save(ev);
            exit.write(AppExit::Success);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> DevArgs {
        DevArgs::parse(s.split_whitespace().map(str::to_string))
    }

    /// The wasm build always runs with `DevArgs::default()` (plus `frames`): every HD-2D effect must stay on there.
    #[test]
    fn default_keeps_effects_on() {
        let d = DevArgs::default();
        assert!(!d.no_dof && !d.no_post && !d.gallery && !d.stats);
        assert!(d.tier.is_none() && d.size.is_none());
        let p = args("");
        assert!(!p.no_dof && !p.no_post && p.tier.is_none() && p.size.is_none());
        assert_eq!(p.frames, 120);
    }

    #[test]
    fn hd2d_flags() {
        let d = args("--solo --tier Compat --gallery --stats --dof off --post off --size 1920x1080 --frames 150");
        assert!(d.solo && d.gallery && d.stats && d.no_dof && d.no_post);
        assert_eq!(d.tier.as_deref(), Some("compat"));
        assert_eq!(d.size, Some(UVec2::new(1920, 1080)));
        assert_eq!(d.frames, 150);
        let d = args("--dof on --post on --size 12x5");
        assert!(!d.no_dof && !d.no_post);
        assert_eq!(d.size, None);
        let d = args("--dof maybe --size 800,600");
        assert!(!d.no_dof);
        assert_eq!(d.size, Some(UVec2::new(800, 600)));
    }
}
