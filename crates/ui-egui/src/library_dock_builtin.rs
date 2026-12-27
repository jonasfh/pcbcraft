//! Cited AVR microcontroller parts in the Library dock (issue #993).
//!
//! # Rules
//! - Package choices come from the embedded part file; pin names follow the cited datasheet.
//! - Place uses `part.place` like the connector series path.
//!
//! # Dependencies
//! - crates/library/src/builtin_part/
//! - crates/ui-egui/src/library_dock.rs
//!
//! # Do not
//! - Offer a package the part file does not list.
use crate::ui_kit::button::{self, Size};
use crate::{App, Tab, fonts, t};
use pcbcraft_library::{
    BuiltinPartCatalog, generate_builtin_part, load_builtin_part,
};
use serde_json::json;

/// What the person chose for the open cited part.
#[derive(Default)]
pub(crate) struct BuiltinPartState {
    open: Option<String>,
    package_id: String,
}

impl BuiltinPartState {
    #[cfg(test)]
    pub(crate) fn open_for_test(&self) -> Option<&str> {
        self.open.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn package_for_test(&self) -> &str {
        &self.package_id
    }

    pub(crate) fn is_open(&self, id: &str) -> bool {
        self.open.as_deref() == Some(id)
    }

    fn start(&mut self, id: &str) {
        let Ok(doc) = load_builtin_part(id) else {
            return;
        };
        self.open = Some(id.to_owned());
        self.package_id = doc
            .package
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
    }

    fn set_package(&mut self, id: &str, package_id: &str) {
        if self.open.as_deref() == Some(id) {
            self.package_id = package_id.to_owned();
        }
    }
}

impl App {
    /// Cited microcontroller rows matching the search.
    pub(crate) fn dock_builtin_parts_wanted(&self, query: &str) -> Vec<pcbcraft_library::BuiltinPartRow> {
        if self.dock.tag.is_some() {
            return Vec::new();
        }
        if !self.kind_allows("microcontroller") && !self.kind_allows("mcu") {
            return Vec::new();
        }
        BuiltinPartCatalog::rows(query).unwrap_or_default()
    }

    pub(crate) fn dock_builtin_part_toggle(&mut self, id: &str) {
        if self.dock.builtin.is_open(id) {
            self.dock.builtin.open = None;
        } else {
            self.dock.builtin.start(id);
        }
    }

    pub(crate) fn dock_builtin_part_panel(&mut self, ui: &mut egui::Ui, id: &str) {
        let muted = self.muted();
        let Ok(doc) = load_builtin_part(id) else {
            ui.label(fonts::caption(t!("library.dock.builtin.load_error")).color(muted));
            return;
        };
        ui.add_space(4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(fonts::caption(t!("library.dock.builtin.package")).color(muted));
                for pkg in &doc.package {
                    let on = self.dock.builtin.package_id == pkg.id;
                    let tip = t!(
                        "library.dock.builtin.package.tip",
                        label = pkg.label,
                        pins = pkg.pin_count
                    );
                    if ui
                        .add(
                            egui::Button::new(&pkg.label)
                                .selected(on)
                                .min_size(egui::Vec2::splat(crate::targets::MIN_TARGET)),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.dock.builtin.set_package(id, &pkg.id);
                    }
                }
            });
        });
        let made = generate_builtin_part(&doc, &self.dock.builtin.package_id);
        match &made {
            Ok(part) => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(t!(
                            "library.dock.builtin.makes",
                            mpn = part.mpn,
                            package = part.package_label
                        ))
                        .strong(),
                    )
                    .truncate(),
                );
            }
            Err(said) => {
                ui.label(fonts::caption(said.clone()).color(crate::theme::tokens(ui.ctx()).red));
            }
        }
        let ready = made.is_ok();
        let target = if self.tab == Tab::Pcb {
            "board"
        } else {
            "schematic"
        };
        let (label, tip) = if target == "board" {
            (
                t!("library.dock.builtin.place_board"),
                t!("library.dock.builtin.place_board.tip"),
            )
        } else {
            (
                t!("library.dock.builtin.place"),
                t!("library.dock.builtin.place.tip"),
            )
        };
        if button::primary_button(ui, None, &label, &tip, Size::Normal, ready).clicked()
            && let Ok(part) = made
        {
            self.dock_builtin_part_place(id, part, target);
        }
        ui.add_space(6.0);
    }

    fn dock_builtin_part_place(
        &mut self,
        id: &str,
        part: pcbcraft_library::GeneratedBuiltinPart,
        target: &str,
    ) {
        let note = BuiltinPartCatalog::verify_note().unwrap_or_default();
        let at = crate::canvas::snap(if target == "board" {
            self.pcb.center
        } else {
            self.schematic.center
        });
        let sheet = self.dock_sheet(target);
        let params = crate::library_dock::with_sheet(
            json!({
                "target": target,
                "position": at,
                "symbol": part.symbol,
                "footprint": part.footprint,
                "notice": t!("library.dock.builtin.notice", mpn = part.mpn, note = note),
                "value": part.mpn,
            }),
            sheet,
        );
        self.run("part.place", params);
        self.dock_after_place(target);
        let _ = id;
    }
}