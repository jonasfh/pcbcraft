//! Headless GPU renders of the real desktop shell for the shot catalog.
//!
//! # Rules
//! - Renders call `App::show` through egui_kittest with no window and no display server.
//! - Each render settles when two consecutive frames match byte for byte (120 frame cap).
//! - The wgpu adapter name and driver string are stored after every render.
//!
//! # Dependencies
//! - crates/ui-egui/src/lib.rs (`App::show`)
//! - crates/ui-egui/src/e2e_session.rs (`private_config`, `session_with`)
//!
//! # Do not
//! - Read the user's real settings folder or library paths; callers use `shot_app`.
//! - Pull this module into default builds; gate it with the `shots` feature.

use super::App;
use egui::Vec2;
use egui_kittest::Harness;
use image::RgbaImage;
use std::sync::Mutex;

const FRAME_DT: f32 = 1.0 / 60.0;
const SETTLE_CAP: usize = 120;
const FONT_WARMUP_ID: &str = "design-fonts-installed";

/// Software GPU identity recorded with the most recent `render_shot` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RendererId {
    /// Adapter name from `wgpu::AdapterInfo`.
    pub adapter: String,
    /// Driver string from `wgpu::AdapterInfo`.
    pub driver: String,
}

static LAST_RENDERER_ID: Mutex<Option<RendererId>> = Mutex::new(None);

/// The renderer id stored by the latest `render_shot`, if any.
pub fn last_renderer_id() -> Option<RendererId> {
    LAST_RENDERER_ID.lock().ok().and_then(|guard| guard.clone())
}

fn store_renderer(id: RendererId) {
    if let Ok(mut guard) = LAST_RENDERER_ID.lock() {
        *guard = Some(id);
    }
}

fn record_renderer_from_fresh_state() -> Result<egui_kittest::wgpu::WgpuTestRenderer, String> {
    let setup = egui_kittest::wgpu::default_wgpu_setup();
    let state =
        egui_kittest::wgpu::create_render_state(setup, egui_wgpu::RendererOptions::PREDICTABLE);
    let info = state.adapter.get_info();
    store_renderer(RendererId {
        adapter: info.name,
        driver: info.driver,
    });
    Ok(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(
        state,
    ))
}

/// Build the app with an isolated settings folder and stable defaults for shot scripts.
pub fn shot_app() -> Result<(App, std::path::PathBuf), String> {
    let (config, folder) = crate::e2e_session::private_config("shot")?;
    let shared = crate::e2e_session::session_with(&config);
    let mut app =
        App::create_with_recovery(shared, crate::Preferences::default(), None, None, None);
    app.recent_designs.clear();
    app.preferences.offer_tours = false;
    app.refresh();
    Ok((app, folder))
}

/// Render `app` at `size` in points and `pixels_per_point` until the frame is stable.
///
/// # Rules
/// - Steps with a fixed dt of 1/60 s; fails after 120 frames without a matching pair.
/// - Keeps texture deltas through the harness (unlike headless story `frame`).
pub fn render_shot(app: &mut App, size: Vec2, pixels_per_point: f32) -> Result<RgbaImage, String> {
    let renderer = record_renderer_from_fresh_state()?;
    let mut harness = Harness::builder()
        .renderer(renderer)
        .with_size(size)
        .with_pixels_per_point(pixels_per_point)
        .with_step_dt(FRAME_DT)
        .with_max_steps(SETTLE_CAP as u64)
        .with_os(egui::os::OperatingSystem::Nix)
        .build_ui(|ui| app.show(ui));

    let fonts_ready = harness.ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::new(FONT_WARMUP_ID))
            .unwrap_or(false)
    });
    if !fonts_ready {
        harness.step();
    }

    let mut previous: Option<RgbaImage> = None;
    for _ in 0..SETTLE_CAP {
        harness.step();
        let image = harness.render()?;
        if previous
            .as_ref()
            .is_some_and(|prev| prev.as_raw() == image.as_raw())
        {
            return Ok(image);
        }
        previous = Some(image);
    }
    Err(format!(
        "render did not settle within {SETTLE_CAP} frames at {} by {}",
        size.x, size.y
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOT_SIZE: Vec2 = Vec2::new(1440.0, 940.0);

    #[test]
    fn a_render_is_byte_identical_twice() -> Result<(), String> {
        let (mut app, _folder) = shot_app()?;
        let first = render_shot(&mut app, SHOT_SIZE, 1.0)?;
        let second = render_shot(&mut app, SHOT_SIZE, 1.0)?;
        if first.as_raw() != second.as_raw() {
            return Err("two renders of the same state differ".into());
        }
        Ok(())
    }

    #[test]
    fn a_2x_render_has_twice_the_pixels() -> Result<(), String> {
        let (mut app, _folder) = shot_app()?;
        let one_x = render_shot(&mut app, SHOT_SIZE, 1.0)?;
        let two_x = render_shot(&mut app, SHOT_SIZE, 2.0)?;
        let expected_w = (SHOT_SIZE.x * 2.0).round() as u32;
        let expected_h = (SHOT_SIZE.y * 2.0).round() as u32;
        if one_x.dimensions() != (1440, 940) {
            return Err(format!(
                "1x render is {} by {}, expected 1440 by 940",
                one_x.width(),
                one_x.height()
            ));
        }
        if two_x.dimensions() != (expected_w, expected_h) {
            return Err(format!(
                "2x render is {} by {}, expected {expected_w} by {expected_h}",
                two_x.width(),
                two_x.height()
            ));
        }
        Ok(())
    }

    #[test]
    fn a_render_never_reads_user_state() -> Result<(), String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static PROBE: AtomicU64 = AtomicU64::new(0);
        let probe_home = std::env::temp_dir().join(format!(
            "pcbcraft-shot-probe-{}-{}",
            std::process::id(),
            PROBE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&probe_home).map_err(|e| e.to_string())?;
        let config_parent = probe_home.join("config");
        let config_root = config_parent.join("pcbcraft");
        std::fs::create_dir_all(&config_root).map_err(|e| e.to_string())?;
        let probe_file = config_root.join("probe.txt");
        std::fs::write(&probe_file, b"untouched").map_err(|e| e.to_string())?;
        let before = std::fs::metadata(&probe_file).map_err(|e| e.to_string())?;

        let prior_home = std::env::var("HOME").ok();
        let prior_xdg = std::env::var("XDG_CONFIG_HOME").ok();
        std::env::set_var("HOME", &probe_home);
        std::env::set_var("XDG_CONFIG_HOME", &config_parent);
        let run = (|| {
            let (mut app, temp_config) = shot_app()?;
            if app
                .user_config()
                .folder()
                .is_some_and(|p| p.starts_with(&config_parent))
            {
                return Err("shot app must not use the probed user config folder".into());
            }
            let _image = render_shot(&mut app, SHOT_SIZE, 1.0)?;
            let _ = temp_config;
            Ok::<(), String>(())
        })();
        if let Some(home) = prior_home {
            std::env::set_var("HOME", home);
        } else {
            std::env::remove_var("HOME");
        }
        if let Some(xdg) = prior_xdg {
            std::env::set_var("XDG_CONFIG_HOME", xdg);
        } else {
            std::env::remove_var("XDG_CONFIG_HOME");
        }

        let after = std::fs::metadata(&probe_file).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&probe_home);
        let before_mtime = before.modified().map_err(|e| e.to_string())?;
        let after_mtime = after.modified().map_err(|e| e.to_string())?;
        if before_mtime != after_mtime || before.len() != after.len() {
            return Err("render read or wrote the real user configuration folder".into());
        }
        run
    }

    #[test]
    fn a_render_records_the_renderer_id() -> Result<(), String> {
        let (mut app, _folder) = shot_app()?;
        let _image = render_shot(&mut app, SHOT_SIZE, 1.0)?;
        let id = last_renderer_id().ok_or("renderer id was not recorded")?;
        if id.adapter.is_empty() {
            return Err("adapter name is empty".into());
        }
        if id.driver.is_empty() {
            return Err("driver string is empty".into());
        }
        Ok(())
    }
}
