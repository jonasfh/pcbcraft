//! The Net classes page of the Analyze tab: the classes, the gaps between them and board areas.
//!
//! Context: issues #1421 and #1089. The table lists `Project::net_classes`; Properties edits the
//! picked one with the same editor as the Project settings tab, so both run the same commands and
//! share one undo history. Below the table are the class to class gaps and the board areas and
//! keepouts.
//!
//! Local rules: a value a class does not set is shown as not set, never as a default of our own.
//!
//! # Dependencies
//! - crates/doc/src/lib.rs (`NetClass`)
//! - crates/ui-egui/src/project_settings/classes.rs (`add_net_class`, `settings_one_class`)
//! - crates/ui-egui/src/rules_fab.rs (`class_pair_section`)
//! - crates/ui-egui/src/analyze/rules.rs (`board_areas_section`)
//! - crates/ui-egui/src/ui_kit/rows.rs (`table_head`, `table_row`)
//! - crates/ui-egui/src/ui_kit/card.rs (`card_flush`)
//!
//! # Do not
//! - Write a second class editor; change the shared one.
use super::*;
use crate::ui_kit::{
    card::card_flush,
    empty_state::empty_state,
    form_row::FormWidth,
    rows::{table_head, table_row},
};

/// Column weights of the table.
const WEIGHTS: [f32; 6] = [2.4, 1.4, 1.4, 1.4, 2.2, 1.0];

/// A millimetre value for a cell, or the not-set words.
fn mm(value: Option<f64>) -> String {
    match value {
        Some(v) => t!("analyze.value.mm", value = format!("{v:.2}")),
        None => t!("analyze.not_set"),
    }
}

impl App {
    /// The table of classes with New class, then the class gaps and the board areas.
    pub(super) fn analyze_classes_center(&mut self, ui: &mut egui::Ui) {
        let tokens = theme::tokens(ui.ctx());
        let classes = self.project.net_classes.clone();
        self.analyze.class = self.analyze.class.min(classes.len().saturating_sub(1));
        let caption = t!("analyze.classes.caption");
        let mut add = false;
        card_flush(
            ui,
            &t!("analyze.entry.net_classes"),
            Some(&caption),
            |_| {},
            |ui| {
                if classes.is_empty() {
                    ui.add_space(16.0);
                    add |= empty_state(
                        ui,
                        crate::ui_kit::icons::LAYERS,
                        &t!("analyze.classes.empty"),
                        &t!("analyze.classes.empty.message"),
                        &t!("settings.project.classes.new"),
                        &t!("settings.project.classes.new.tip"),
                    )
                    .clicked();
                    ui.add_space(16.0);
                    return;
                }
                let heads = [
                    t!("analyze.classes.col_class"),
                    t!("analyze.classes.col_width"),
                    t!("analyze.classes.col_clearance"),
                    t!("analyze.classes.col_via"),
                    t!("analyze.classes.col_impedance"),
                    t!("analyze.classes.col_nets"),
                ];
                let names: Vec<&str> = heads.iter().map(String::as_str).collect();
                table_head(ui, &WEIGHTS, &names);
                for (index, class) in classes.iter().enumerate() {
                    let tip = t!("analyze.classes.row.tip");
                    let response = table_row(
                        ui,
                        index == self.analyze.class,
                        &class.name,
                        &tip,
                        &WEIGHTS,
                        |ui, column| {
                            let text = match column {
                                0 => fonts::strong(&class.name),
                                1 => fonts::mono(mm(Some(class.width))),
                                2 => fonts::mono(mm(Some(class.clearance))),
                                3 => fonts::mono(mm(class.via_drill)),
                                4 => fonts::mono(match class.impedance_target {
                                    Some(z) => t!("analyze.value.ohm", value = format!("{z:.0}")),
                                    None => t!("analyze.not_set"),
                                }),
                                _ => fonts::mono(class.nets.len().to_string()),
                            };
                            ui.add(egui::Label::new(text.color(tokens.text)).selectable(false));
                        },
                    );
                    if response.clicked() {
                        self.analyze.class = index;
                    }
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    add |= secondary_button(
                        ui,
                        Some(crate::ui_kit::icons::PLUS),
                        &t!("settings.project.classes.new"),
                        &t!("settings.project.classes.new.tip"),
                        Size::Normal,
                        classes.len() < 64,
                    )
                    .clicked();
                });
                ui.add_space(12.0);
            },
        );
        if add {
            self.add_net_class();
            self.analyze.class = self.project.net_classes.len().saturating_sub(1);
        }
        ui.add_space(12.0);
        self.class_pair_section(ui);
        self.board_areas_section(ui);
    }

    /// Properties of the picked class: the editor for its numbers, signal integrity and nets.
    pub(super) fn analyze_classes_properties(&mut self, ui: &mut egui::Ui) {
        let tokens = theme::tokens(ui.ctx());
        let Some(class) = self.project.net_classes.get(self.analyze.class).cloned() else {
            ui.label(
                fonts::text(fonts::Role::Body, t!("analyze.classes.props_empty"))
                    .color(tokens.muted),
            );
            return;
        };
        self.profile_mark(ui, class.profile.as_deref());
        self.settings_one_class(ui, &class, FormWidth::Aside);
    }
}
