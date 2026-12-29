//! Central workbench documents shown as closable dock tabs (`egui_dock`).
//!
//! # Rules
//! - `Doc` mirrors `Tab`; stable `id()` strings match `shell.tab.*` anchors.
//! - `App` holds `DockState<Doc>` and lends it to `DockArea` through `std::mem::replace`.
//! - The tab row is a full-width `tab-nav` top panel via `ui_kit::tab_bar`; the centre paints tab bodies only.
//!
//! # Dependencies
//! - crates/ui-egui/src/lib.rs (`App`, `Tab`, `document_page`)
//! - crates/ui-egui/src/theme.rs

use super::{App, Tab};
use crate::ui_kit::tab_bar::{self, TabItem, TabSize};
use egui::{Id, Ui, WidgetText};
use egui_dock::{DockArea, DockState, Style, TabViewer};
use pcbcraft_text::t;
use serde::{Deserialize, Serialize};

/// A workbench document open in the central dock; mirrors `Tab` for serde layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Doc {
    Files,
    Schematic,
    Pcb,
    Board3d,
    Analyze,
    Rules,
    Settings,
    PlotFiles,
    Library,
}

/// Stable egui id suffix for each document; never rename across releases.
pub(crate) fn stable_doc_id(doc: Doc) -> &'static str {
    match doc {
        Doc::Files => "shell.tab.files",
        Doc::Schematic => "shell.tab.schematic",
        Doc::Pcb | Doc::Board3d => "shell.tab.layout",
        Doc::Analyze => "shell.tab.analyze",
        Doc::Rules => "shell.tab.rules",
        Doc::Settings => "shell.tab.settings",
        Doc::PlotFiles => "shell.tab.manufacture",
        Doc::Library => "shell.tab.library",
    }
}

impl From<Tab> for Doc {
    fn from(tab: Tab) -> Self {
        match tab {
            Tab::Files => Doc::Files,
            Tab::Schematic => Doc::Schematic,
            Tab::Pcb | Tab::Board3d => Doc::Pcb,
            Tab::Analyze => Doc::Analyze,
            Tab::Rules => Doc::Rules,
            Tab::Settings => Doc::Settings,
            Tab::PlotFiles => Doc::PlotFiles,
            Tab::Library => Doc::Library,
        }
    }
}

impl From<Doc> for Tab {
    fn from(doc: Doc) -> Self {
        match doc {
            Doc::Files => Tab::Files,
            Doc::Schematic => Tab::Schematic,
            Doc::Pcb => Tab::Pcb,
            Doc::Board3d => Tab::Board3d,
            Doc::Analyze => Tab::Analyze,
            Doc::Rules => Tab::Rules,
            Doc::Settings => Tab::Settings,
            Doc::PlotFiles => Tab::PlotFiles,
            Doc::Library => Tab::Library,
        }
    }
}

fn doc_title(doc: Doc) -> String {
    match doc {
        Doc::Files => t!("docks.workbench_tabs.files"),
        Doc::Schematic => t!("docks.workbench_tabs.schematic"),
        Doc::Pcb | Doc::Board3d => t!("docks.workbench_tabs.layout"),
        Doc::Analyze => t!("docks.workbench_tabs.analyze"),
        Doc::Rules => t!("menu.view.rules"),
        Doc::Settings => t!("menu.view.board_settings"),
        Doc::PlotFiles => t!("docks.workbench_tabs.manufacture"),
        Doc::Library => t!("docks.workbench_tabs.library"),
    }
}

fn doc_tip(doc: Doc) -> String {
    let label = doc_title(doc);
    t!(
        "docks.workbench_tabs.switch_to_the_label_view2",
        label = label
    )
}

fn doc_is_active(doc: Doc, app_tab: Tab) -> bool {
    match (doc, app_tab) {
        (Doc::Pcb, Tab::Pcb | Tab::Board3d) => true,
        _ => Tab::from(doc) == app_tab,
    }
}

/// Builds the initial dock with the six main nav tabs and focuses `tab`.
pub(crate) fn initial_dock_state(tab: Tab) -> DockState<Doc> {
    let mut dock = DockState::new(vec![
        Doc::Files,
        Doc::Schematic,
        Doc::Pcb,
        Doc::Analyze,
        Doc::PlotFiles,
        Doc::Library,
    ]);
    focus_document(&mut dock, tab);
    dock
}

pub(crate) fn focus_document(dock: &mut DockState<Doc>, tab: Tab) {
    let doc = Doc::from(tab);
    if let Some(path) = dock.find_tab(&doc) {
        let _ = dock.set_active_tab(path);
        return;
    }
    dock.push_to_focused_leaf(doc);
    if let Some(path) = dock.find_tab(&doc) {
        let _ = dock.set_active_tab(path);
    }
}

struct Viewer<'a> {
    app: &'a mut App,
    paint_page: bool,
}

fn set_main_tab_bars_hidden(dock: &mut DockState<Doc>, hidden: bool) {
    for node in dock.main_surface_mut().iter_mut() {
        node.set_tab_bar_hidden(hidden);
    }
}

/// Main workbench documents in tab order, one leaf per surface today.
fn main_nav_docs(dock: &DockState<Doc>) -> Vec<Doc> {
    let mut out = Vec::new();
    for node in dock.main_surface().iter() {
        if let Some(tabs) = node.tabs() {
            out.extend(tabs.iter().copied());
        }
    }
    out
}

impl TabViewer for Viewer<'_> {
    type Tab = Doc;

    fn id(&mut self, tab: &mut Self::Tab) -> Id {
        Id::new(stable_doc_id(*tab))
    }

    fn title(&mut self, tab: &mut Self::Tab) -> WidgetText {
        doc_title(*tab).into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Self::Tab) {
        if !self.paint_page {
            return;
        }
        let mut current = Tab::from(*tab);
        if *tab == Doc::Pcb
            && self
                .app
                .preferences
                .layouts
                .get("layout")
                .is_some_and(|l| l.view_3d)
        {
            current = Tab::Board3d;
        }
        self.app.document_page(ui, current);
    }

    fn on_tab_button(&mut self, tab: &mut Self::Tab, response: &egui::Response) {
        let name = doc_title(*tab);
        let selected = doc_is_active(*tab, self.app.tab);
        let enabled = response.enabled();
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                enabled,
                selected,
                name.clone(),
            )
        });
        response.ctx.accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Tab);
            node.set_label(name.as_str());
            if selected {
                node.set_selected(true);
            }
        });
        response.clone().on_hover_text(doc_tip(*tab));
        crate::tour::anchor::anchor_response(&response.ctx, stable_doc_id(*tab), response);
    }
}

impl App {
    /// View menu entries that bring back a main document the user closed.
    pub(crate) fn reopen_document_buttons(&mut self, ui: &mut Ui) {
        for tab in [
            Tab::Files,
            Tab::Schematic,
            Tab::Pcb,
            Tab::PlotFiles,
            Tab::Library,
        ] {
            let doc = Doc::from(tab);
            if self.documents.find_tab(&doc).is_some() {
                continue;
            }
            if ui
                .button(doc_title(doc))
                .on_hover_text(t!("docks.workbench_tabs.open_this_view_again.tip"))
                .clicked()
            {
                self.change_tab(tab);
                ui.close();
            }
        }
    }

    /// Full-width document tab row above the tool bar, per `docs/page-layouts.md`.
    pub(crate) fn show_document_tab_nav(&mut self, ui: &mut Ui) {
        self.absorb_active_document_tab();
        let tab_before_paint = self.tab;
        let docs = main_nav_docs(&self.documents);
        let labels: Vec<String> = docs.iter().map(|d| doc_title(*d)).collect();
        let tips: Vec<String> = docs.iter().map(|d| doc_tip(*d)).collect();
        let items: Vec<TabItem<'_>> = labels
            .iter()
            .zip(&tips)
            .map(|(label, tip)| TabItem::new(label, tip))
            .collect();
        let anchors: Vec<&str> = docs.iter().map(|d| stable_doc_id(*d)).collect();
        let mut current = docs
            .iter()
            .position(|d| doc_is_active(*d, self.tab))
            .unwrap_or(0);
        let was = current;
        let mut close_ix = None;
        let mut close_menu = |i: usize| -> Vec<crate::ui_kit::menu::Entry<usize>> {
            vec![
                crate::ui_kit::menu::Item::new(
                    i,
                    t!("docks.workbench_tabs.close"),
                    t!("docks.workbench_tabs.close.tip"),
                )
                .into(),
            ]
        };
        let tokens = crate::theme::tokens(ui.ctx());
        egui::Panel::top("tab-nav")
            .exact_size(crate::theme::BAR_HEIGHT)
            .frame(
                egui::Frame::NONE
                    .fill(tokens.ground)
                    .inner_margin(egui::Margin::symmetric(8, 0)),
            )
            .show(ui, |ui| {
                tab_bar::tab_bar(
                    ui,
                    "workbench-document-tabs",
                    &mut current,
                    &items,
                    TabSize::Nav,
                    tab_bar::TabBarExtras {
                        tour_anchors: Some(&anchors),
                        context_pick: &mut close_ix,
                        context_menu: Some(&mut close_menu),
                    },
                );
            });
        if let Some(i) = close_ix
            && let Some(doc) = docs.get(i)
            && let Some(path) = self.documents.find_tab(doc)
        {
            self.documents.remove_tab(path);
            self.absorb_active_document_tab();
        } else if current != was
            && let Some(doc) = docs.get(current)
        {
            let mut tab = Tab::from(*doc);
            if *doc == Doc::Pcb {
                let remembered_3d = self
                    .preferences
                    .layouts
                    .get("layout")
                    .is_some_and(|l| l.view_3d);
                tab = if self.tab == Tab::Board3d || remembered_3d {
                    Tab::Board3d
                } else {
                    Tab::Pcb
                };
            }
            if self.tab != tab {
                self.change_tab(tab);
            }
        }
        if self.tab != tab_before_paint {
            focus_document(&mut self.documents, self.tab);
            return;
        }
        self.absorb_active_document_tab();
    }

    /// Paints the focused document page in the centre column (no tab row).
    pub(crate) fn show_document_dock(&mut self, ui: &mut Ui) {
        self.absorb_active_document_tab();
        let tab_before_paint = self.tab;
        set_main_tab_bars_hidden(&mut self.documents, true);
        self.paint_document_dock(ui, true);
        set_main_tab_bars_hidden(&mut self.documents, false);
        if self.tab != tab_before_paint {
            focus_document(&mut self.documents, self.tab);
            return;
        }
        self.absorb_active_document_tab();
    }

    fn paint_document_dock(&mut self, ui: &mut Ui, paint_page: bool) {
        let mut dock = std::mem::replace(&mut self.documents, initial_dock_state(self.tab));
        let style = self.document_dock_style(ui.ctx());
        let mut viewer = Viewer {
            app: self,
            paint_page,
        };
        DockArea::new(&mut dock)
            .id(egui::Id::new("workbench-document-dock"))
            .style(style)
            .hidable_tab_bars(paint_page)
            .show_add_buttons(false)
            .show_add_popup(false)
            .show_inside(ui, &mut viewer);
        self.documents = dock;
    }

    fn document_dock_style(&self, ctx: &egui::Context) -> Style {
        let tokens = crate::theme::tokens(ctx);
        let egui_style = ctx.style_of(ctx.theme());
        let mut style = Style::from_egui(egui_style.as_ref());
        style.tab_bar.bg_fill = tokens.ground;
        style.tab_bar.height = crate::theme::BAR_HEIGHT;
        style.tab_bar.inner_margin = egui::Margin::symmetric(8, 0);
        style.tab.active.bg_fill = tokens.ground;
        style.tab.active.text_color = self.accent();
        style.tab.inactive.bg_fill = tokens.ground;
        style.tab.inactive.text_color = self.muted();
        style.tab.tab_body.inner_margin = egui::Margin::ZERO;
        style.tab.tab_body.hidden_tab_bar_drag_height = Some(0.0);
        style.separator.width = crate::theme::BORDER;
        style.separator.color_idle = tokens.line;
        style
    }

    /// Sets `tab` from the focused dock leaf, including remembered 3D for Layout.
    pub(crate) fn absorb_active_document_tab(&mut self) {
        let tab_for = |doc: Doc| -> Tab {
            let mut tab = Tab::from(doc);
            if doc == Doc::Pcb {
                let remembered = self
                    .preferences
                    .layouts
                    .get("layout")
                    .is_some_and(|l| l.view_3d);
                tab = if self.tab == Tab::Board3d || remembered {
                    Tab::Board3d
                } else {
                    Tab::Pcb
                };
            }
            tab
        };
        let Some((_, active)) = self.documents.find_active_focused() else {
            let current = Doc::from(self.tab);
            if self.documents.find_tab(&current).is_none()
                && let Some(&doc) = main_nav_docs(&self.documents).first()
            {
                let tab = tab_for(doc);
                if self.tab != tab {
                    self.change_tab(tab);
                }
            }
            return;
        };
        let tab = tab_for(*active);
        let current_open = self.documents.find_tab(&Doc::from(self.tab)).is_some();
        if !current_open || self.tab != tab {
            self.change_tab(tab);
        }
    }

    /// Opens or focuses `tab` in the dock without repeating side effects when already focused.
    pub(crate) fn open_document_tab(&mut self, tab: Tab) {
        let doc = Doc::from(tab);
        if self
            .documents
            .find_active_focused()
            .is_some_and(|(_, active)| *active == doc)
        {
            return;
        }
        focus_document(&mut self.documents, tab);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Id;

    #[test]
    fn doc_ids_are_stable() {
        let expected = [
            (Doc::Files, "shell.tab.files"),
            (Doc::Schematic, "shell.tab.schematic"),
            (Doc::Pcb, "shell.tab.layout"),
            (Doc::Board3d, "shell.tab.layout"),
            (Doc::Analyze, "shell.tab.analyze"),
            (Doc::Rules, "shell.tab.rules"),
            (Doc::Settings, "shell.tab.settings"),
            (Doc::PlotFiles, "shell.tab.manufacture"),
            (Doc::Library, "shell.tab.library"),
        ];
        for (doc, want) in expected {
            assert_eq!(stable_doc_id(doc), want);
            assert_eq!(Id::new(want), Id::new(stable_doc_id(doc)));
        }
    }
}
