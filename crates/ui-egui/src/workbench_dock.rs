//! Central workbench documents shown as closable dock tabs (`egui_dock`).
//!
//! # Rules
//! - `Doc` mirrors `Tab`; stable `id()` strings match `shell.tab.*` anchors.
//! - `App` holds `DockState<Doc>` and lends it to `DockArea` through `std::mem::replace`.
//!
//! # Dependencies
//! - crates/ui-egui/src/lib.rs (`App`, `Tab`, `document_page`)
//! - crates/ui-egui/src/theme.rs

use super::{App, Tab};
use egui::{Id, Ui, WidgetText};
use egui_dock::widgets::tab_viewer::OnCloseResponse;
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
    Checks,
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
        Doc::Checks => "shell.tab.checks",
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
            Tab::Checks => Doc::Checks,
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
            Doc::Checks => Tab::Checks,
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
        Doc::Checks => t!("menu.view.checks"),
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
        response.clone().on_hover_text(doc_tip(*tab));
        crate::tour::anchor::anchor_response(&response.ctx, stable_doc_id(*tab), response);
    }

    fn on_close(&mut self, tab: &mut Self::Tab) -> OnCloseResponse {
        let tab = Tab::from(*tab);
        self.app.close_document_tab(tab, false);
        OnCloseResponse::Close
    }
}

impl App {
    /// Records a closed document tab and optionally removes it from the dock state.
    pub(crate) fn close_document_tab(&mut self, tab: Tab, remove_from_dock_state: bool) {
        if !self.closed_tabs.contains(&tab) {
            self.closed_tabs.push(tab);
        }
        if !remove_from_dock_state {
            return;
        }
        let doc = Doc::from(tab);
        if let Some(path) = self.documents.find_tab(&doc) {
            self.documents.remove_tab(path);
        }
        self.absorb_active_document_tab();
    }

    /// Paints the central dock and syncs `tab` with the focused document.
    pub(crate) fn show_document_dock(&mut self, ui: &mut Ui) {
        self.absorb_active_document_tab();
        let tab_before_paint = self.tab;
        let mut dock = std::mem::replace(&mut self.documents, initial_dock_state(self.tab));
        let style = self.document_dock_style(ui.ctx());
        let mut viewer = Viewer { app: self };
        DockArea::new(&mut dock)
            .id(egui::Id::new("workbench-document-dock"))
            .style(style)
            .show_add_buttons(false)
            .show_add_popup(false)
            .show_inside(ui, &mut viewer);
        self.documents = dock;
        if self.tab != tab_before_paint {
            focus_document(&mut self.documents, self.tab);
            return;
        }
        self.absorb_active_document_tab();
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
        style.separator.width = crate::theme::BORDER;
        style.separator.color_idle = tokens.line;
        style
    }

    /// Sets `tab` from the focused dock leaf, including remembered 3D for Layout.
    pub(crate) fn absorb_active_document_tab(&mut self) {
        let Some((_, active)) = self.documents.find_active_focused() else {
            return;
        };
        let doc = *active;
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
        if self.tab != tab {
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
            (Doc::Checks, "shell.tab.checks"),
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
