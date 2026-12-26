//! Banner when the browser build reopens a design from page storage.
//!
//! Context: issue #86. Page storage holds a `recovery` copy on every save. After a
//! reload the web entry point installs that copy before the first frame. This banner
//! tells the person what happened and offers Discard to start fresh.
//!
//! # Rules
//! - Shown only when `App::browser` is true and storage held a `recovery` entry at start.
//! - Discard runs `new_design`, hides the banner, and removes `recovery` on the next save.
//!
//! # Dependencies
//! - crates/ui-egui/src/lib.rs (`store_recovery`, `App::save`)
//! - apps/pcbcraft-web/src/main.rs (`opening_session`)
//!
//! # Do not
//! - Reuse the desktop recovery window; that needs a folder on disk.
use super::*;

/// True when page storage still holds a recovery blob within the size limit.
pub(crate) fn storage_has_recovery(storage: &dyn eframe::Storage) -> bool {
    storage
        .get_string("recovery")
        .is_some_and(|text| !text.is_empty() && text.len() <= crate::pcbcraft_io_limit())
}

impl App {
    /// Top strip: last session came back from this browser; Discard starts fresh.
    pub(crate) fn browser_recovery_banner(&mut self, ui: &mut egui::Ui) {
        if !self.browser_recovery_banner {
            return;
        }
        egui::Panel::top("browser-recovery")
            .frame(
                egui::Frame::NONE
                    .fill(ui.visuals().warn_fg_color.gamma_multiply(0.12))
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(t!("web.recovery.banner")).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(t!("web.recovery.discard"))
                            .on_hover_text(t!("web.recovery.discard.tip"))
                            .clicked()
                        {
                            self.discard_browser_recovery();
                        }
                    });
                });
            });
    }

    /// Blank design, hide the banner, and drop the stored copy on the next save.
    fn discard_browser_recovery(&mut self) {
        self.tool_call("new_design", json!({}));
        self.select(None);
        self.path = files_home::DEFAULT_PROJECT_PATH.into();
        self.saved_revision = None;
        self.browser_recovery_banner = false;
        self.browser_recovery_forget = true;
        self.message = t!("web.recovery.discarded");
    }
}