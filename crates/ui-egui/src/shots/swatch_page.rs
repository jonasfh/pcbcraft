//! GPU screenshot of the colour swatch gallery page in both themes.
//!
//! # Rules
//! - Renders `ui_kit::gallery::swatches` through egui_kittest; no full-app shell.
//!
//! # Dependencies
//! - crates/ui-egui/src/ui_kit/gallery.rs
//! - crates/ui-egui/src/theme.rs

#[cfg(test)]
mod tests {
    use super::super::record_renderer_from_fresh_state;
    use crate::theme;
    use crate::ui_kit::gallery::{self, GalleryState, Page};
    use egui::{CentralPanel, Frame, Vec2};
    use egui_kittest::Harness;
    use image::RgbaImage;

    const SIZE: Vec2 = Vec2::new(920.0, 1400.0);

    fn render_swatch_page(dark: bool) -> Result<RgbaImage, String> {
        let renderer = record_renderer_from_fresh_state()?;
        let mut state = GalleryState::new(dark);
        state.page = Page::Swatches;
        let tokens = state.tokens;
        let mut harness = Harness::builder()
            .renderer(renderer)
            .with_size(SIZE)
            .with_pixels_per_point(1.0)
            .with_step_dt(1.0 / 60.0)
            .with_os(egui::os::OperatingSystem::Nix)
            .build_ui(|ui| {
                theme::apply(ui.ctx(), &tokens);
                crate::fonts::install(ui.ctx());
                CentralPanel::default()
                    .frame(Frame::new().fill(tokens.ground).inner_margin(24.0))
                    .show(ui, |ui| gallery::show(ui, &mut state));
            });
        for _ in 0..12 {
            harness.step();
        }
        harness.render().map_err(|e| e.to_string())
    }

    fn count_exact_rgb(image: &RgbaImage, color: egui::Color32) -> usize {
        image
            .pixels()
            .filter(|p| p[0] == color.r() && p[1] == color.g() && p[2] == color.b())
            .count()
    }

    /// The swatch gallery page produces a GPU image in both themes.
    #[test]
    fn swatch_page_renders_both_themes() -> Result<(), String> {
        let dark_img = render_swatch_page(true)?;
        let light_img = render_swatch_page(false)?;
        if dark_img.as_raw() == light_img.as_raw() {
            return Err("dark and light swatch renders should differ".into());
        }
        for (dark, image) in [(true, &dark_img), (false, &light_img)] {
            let t = theme::Tokens::for_dark(dark);
            let min_swatch = 800;
            let panel = count_exact_rgb(image, t.panel);
            let copper = count_exact_rgb(image, t.copper);
            let ground = count_exact_rgb(image, t.ground);
            if panel < min_swatch {
                return Err(format!(
                    "theme dark={dark}: expected many panel pixels, got {panel}"
                ));
            }
            if copper < min_swatch {
                return Err(format!(
                    "theme dark={dark}: expected many copper swatch pixels, got {copper}"
                ));
            }
            if ground < min_swatch {
                return Err(format!(
                    "theme dark={dark}: expected many ground pixels, got {ground}"
                ));
            }
        }
        Ok(())
    }
}
