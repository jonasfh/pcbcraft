//! Properties scroll width so wide rows do not grow the right dock.
//!
//! # Dependencies
//! - crates/ui-egui/src/lib.rs (`inspector_body`)

/// Keep scroll content at the panel width so wrapped tool rows do not widen the dock.
pub(crate) fn constrain_aside_scroll_width(ui: &mut egui::Ui) {
    ui.set_width(ui.available_width());
}
