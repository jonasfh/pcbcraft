//! Cited built-in parts (issue #994): RP2040 and later families from embedded TOML.
//!
//! # Rules
//! - Each row is one cited part; Place imports symbol and footprint through `part.place`.
//!
//! # Dependencies
//! - crates/library/src/builtin_part/
//! - crates/ui-egui/src/library_dock.rs
use crate::ui_kit::button::{self, Size};
use crate::{App, Tab, fonts, t};
use pcbcraft_library::{builtin_ids, generate_builtin_part, load_builtin};
use serde_json::json;

/// One cited part row in the dock list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CitedRow {
    pub(crate) id: String,
    pub(crate) manufacturer: String,
    pub(crate) mpn: String,
    pub(crate) summary: String,
    pub(crate) detail: String,
}

/// Which cited part form is open and which package is selected.
#[derive(Default)]
pub(crate) struct CitedState {
    open: Option<String>,
    package: String,
}

impl CitedState {
    #[cfg(test)]
    pub(crate) fn open_for_test(&self) -> Option<&str> {
        self.open.as_deref()
    }

    pub(crate) fn is_open(&self, id: &str) -> bool {
        self.open.as_deref() == Some(id)
    }

    fn start(&mut self, id: &str) {
        self.open = Some(id.to_owned());
        if let Ok(doc) = load_builtin(id) {
            self.package = doc
                .package
                .first()
                .map(|p| p.id.clone())
                .unwrap_or_default();
        } else {
            self.package.clear();
        }
    }
}

/// Rows for every embedded cited part that matches the search and kind filter.
pub(crate) fn cited_rows(query: &str, ic_allowed: bool) -> Vec<CitedRow> {
    if !ic_allowed {
        return Vec::new();
    }
    let q = query.trim().to_lowercase();
    builtin_ids()
        .iter()
        .filter_map(|id| {
            let doc = load_builtin(id).ok()?;
            let hay = format!(
                "{} {} {} {} {}",
                doc.part.mpn,
                doc.part.manufacturer,
                doc.part.id,
                doc.part.description,
                doc.part.keywords
            )
            .to_lowercase();
            if !q.is_empty() && !hay.contains(&q) {
                return None;
            }
            let detail = doc
                .package
                .iter()
                .map(|p| p.label.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(CitedRow {
                id: doc.part.id.clone(),
                manufacturer: doc.part.manufacturer.clone(),
                mpn: doc.part.mpn.clone(),
                summary: t!("library.dock.cited.summary", mpn = doc.part.mpn),
                detail,
            })
        })
        .collect()
}

impl App {
    pub(crate) fn dock_cited_wanted(&self, query: &str) -> Vec<CitedRow> {
        if self.dock.tag.is_some() {
            return Vec::new();
        }
        cited_rows(query, self.kind_allows("ic_mcu") || self.kind_allows("ic"))
    }

    pub(crate) fn dock_cited_toggle(&mut self, id: &str) {
        if self.dock.cited.is_open(id) {
            self.dock.cited.open = None;
        } else {
            self.dock.cited.start(id);
        }
    }

    pub(crate) fn dock_cited_panel(&mut self, ui: &mut egui::Ui, id: &str) {
        let muted = self.muted();
        let Ok(doc) = load_builtin(id) else {
            ui.label(fonts::caption(t!("library.dock.cited.unavailable")).color(muted));
            return;
        };
        ui.add_space(4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(fonts::caption(t!("library.dock.cited.package")).color(muted));
            ui.horizontal_wrapped(|ui| {
                for pkg in &doc.package {
                    let on = self.dock.cited.package == pkg.id;
                    let tip = t!("library.dock.cited.package.tip", name = pkg.label);
                    if ui
                        .add(
                            egui::Button::new(&pkg.label)
                                .selected(on)
                                .min_size(egui::Vec2::splat(crate::targets::MIN_TARGET)),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.dock.cited.package.clone_from(&pkg.id);
                    }
                }
            });
        });
        let package_id = self.dock.cited.package.clone();
        let made = generate_builtin_part(&doc, &package_id);
        match &made {
            Ok(part) => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(t!("library.dock.cited.makes", number = part.mpn))
                            .strong(),
                    )
                    .truncate(),
                );
                ui.label(
                    fonts::caption(t!(
                        "library.dock.cited.source",
                        edition = doc.datasheet.revision
                    ))
                    .color(muted),
                );
            }
            Err(said) => {
                ui.label(fonts::caption(said.clone()).color(crate::theme::tokens(ui.ctx()).red));
            }
        }
        let target = if self.tab == Tab::Pcb {
            "board"
        } else {
            "schematic"
        };
        let (label, tip) = if target == "board" {
            (
                t!("library.dock.cited.place_board"),
                t!("library.dock.cited.place_board.tip"),
            )
        } else {
            (
                t!("library.dock.cited.place"),
                t!("library.dock.cited.place.tip"),
            )
        };
        if button::primary_button(ui, None, &label, &tip, Size::Normal, made.is_ok()).clicked()
            && let Ok(part) = made
        {
            self.dock_cited_place(part, target);
        }
        ui.add_space(6.0);
    }

    fn dock_cited_place(&mut self, part: pcbcraft_library::GeneratedBuiltinPart, target: &str) {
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
                "notice": t!("library.dock.cited.notice", number = part.mpn),
                "value": part.mpn,
            }),
            sheet,
        );
        self.run("part.place", params);
        self.dock_after_place(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cited_row_lists_rp2040_when_the_search_matches() -> Result<(), String> {
        let rows = cited_rows("rp2040", true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].mpn, "RP2040");
        let by_keyword = cited_rows("mcu", true);
        assert_eq!(by_keyword.len(), 1);
        assert_eq!(by_keyword[0].mpn, "RP2040");
        let by_description = cited_rows("microcontroller", true);
        assert_eq!(by_description.len(), 1);
        assert_eq!(by_description[0].mpn, "RP2040");
        Ok(())
    }

    #[test]
    fn a_cited_card_opens_and_makes_a_part() -> Result<(), String> {
        let mut state = CitedState::default();
        state.start("rp2040");
        assert_eq!(state.open_for_test(), Some("rp2040"));
        let doc = load_builtin("rp2040")?;
        let part = generate_builtin_part(&doc, &state.package)?;
        assert_eq!(part.mpn, "RP2040");
        assert!(!part.symbol.pins.is_empty());
        Ok(())
    }
}
