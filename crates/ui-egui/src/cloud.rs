//! CollabCraft open, save and share wired through craft-ui cloud pages.
//!
//! # Dependencies
//! - craft_ui::cloud (`CloudApp`, `CloudFiles`)
//! - craft_ui::share (`ShareDialog`)
//! - crates/mcp/src/project_host.rs (`replace_session_from_open`)
//!
//! # Do not
//! - Open sockets here; the desktop app supplies `CloudBackend` and `ShareBackend`.

use craft_cloud::EntryKind;
use craft_ui::cloud::{self, CloudApp, CloudFiles, CloudStyle, Destination, DocumentKind};
use craft_ui::share::{ShareBackend, ShareDialog, ShareLabels};
use egui::{Color32, Painter, Rect, Ui};
use pcbcraft_io::OpenKind;
use pcbcraft_mcp::replace_session_from_open;
use pcbcraft_text::t;

use crate::App;

/// How PCBCraft names designs in cloud file lists.
pub(crate) const DESIGN_KIND: DocumentKind = DocumentKind {
    extensions: &["pcbcraft", "json"],
    mimes: &["application/x-pcbcraft", "application/json"],
    noun: "design",
    default_extension: "pcbcraft",
};

/// Labels for the share dialog. English defaults are filled from the catalog where present.
pub(crate) fn share_labels() -> ShareLabels {
    let mut labels = ShareLabels::default();
    labels.title = t!("cloud.share.title");
    labels.share = t!("cloud.share.share");
    labels.shared_with = t!("cloud.share.shared_with");
    labels.recipients = t!("cloud.share.recipients");
    labels.recipient_hint = t!("cloud.share.recipient_hint");
    labels.save_first = t!("cloud.share.save_first");
    labels
}

impl App {
    /// Attach cloud and share backends. Until this runs, no cloud control is shown.
    pub fn connect_collab_backends(
        &mut self,
        cloud: impl craft_ui::cloud::CloudBackend + 'static,
        share: impl ShareBackend + 'static,
    ) {
        self.cloud_files.connect(cloud);
        self.share_dialog.connect(share);
    }

    /// Wire fake backends for headless stories.
    #[cfg(test)]
    pub(crate) fn connect_cloud_for_test(
        &mut self,
        cloud: impl craft_ui::cloud::CloudBackend + 'static,
        share: impl ShareBackend + 'static,
    ) {
        self.connect_collab_backends(cloud, share);
    }

    /// Cloud state snapshot for e2e assertions.
    #[cfg(test)]
    pub(crate) fn cloud_report(&self) -> serde_json::Value {
        cloud::report(self)
    }

    fn next_document_uid(&mut self) -> u64 {
        self.document_uid = self.document_uid.saturating_add(1).max(1);
        self.document_uid
    }

    /// Open the share dialog on the active cloud document when sharing works.
    pub(crate) fn open_share_dialog(&mut self) {
        if !self.share_dialog.available() {
            return;
        }
        let Some(uid) = self.active() else {
            self.message = t!("cloud.share.no_design");
            return;
        };
        let title = self.title(uid);
        let id = self
            .cloud_files
            .origins
            .get(&uid)
            .map(|o| o.entry.id.as_str())
            .unwrap_or("");
        self.share_dialog.open(id, &title);
    }

    /// Pump cloud events and run the share dialog once per frame.
    pub(crate) fn cloud_frame(&mut self, ctx: &egui::Context) {
        if !self.cloud_files.available() {
            return;
        }
        cloud::pump(self, ctx);
        self.share_dialog.show(ctx);
    }

    /// Start cloud account lookup when a service is wired.
    pub(crate) fn cloud_start(&mut self) {
        if self.cloud_files.available() {
            cloud::start(self);
        }
    }

    /// Draw cloud open on the start screen when configured.
    pub(crate) fn cloud_start_open_section(&mut self, ui: &mut Ui) {
        if !self.cloud_files.available() {
            return;
        }
        let style = self.style(ui);
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t!("cloud.open.heading"))
                .font(egui::FontId::new(15.0, style.bold.clone()))
                .color(style.text),
        );
        ui.add_space(6.0);
        cloud::open_page(self, ui);
    }

    /// Account badge and presence when cloud is configured.
    pub(crate) fn cloud_title_bar(&mut self, ui: &mut Ui) {
        if self.cloud_files.available() {
            cloud::who(self, ui);
        } else if self.presence_bar.shared() {
            crate::presence_bar::show_presence(ui, &mut self.presence_bar);
        }
    }
}

impl CloudApp for App {
    fn cloud(&self) -> &CloudFiles {
        &self.cloud_files
    }

    fn cloud_mut(&mut self) -> &mut CloudFiles {
        &mut self.cloud_files
    }

    fn kind(&self) -> DocumentKind {
        DESIGN_KIND
    }

    fn active(&self) -> Option<u64> {
        if self.document_uid == 0 {
            None
        } else {
            Some(self.document_uid)
        }
    }

    fn title(&self, _uid: u64) -> String {
        pcbcraft_engine::design_document::display_title(&self.project.name, &self.path)
    }

    fn open_bytes(&mut self, name: &str, bytes: Vec<u8>) -> Result<Option<u64>, String> {
        let kind = pcbcraft_io::open_document(&bytes, name)?;
        match kind {
            OpenKind::Project(project) => {
                replace_session_from_open(&self.session, OpenKind::Project(project))?;
                self.refresh();
                self.path.clear();
                self.home_open = false;
                self.needs_fit = true;
                let uid = self.next_document_uid();
                Ok(Some(uid))
            }
            _ => Err(t!("cloud.open.not_a_design", name = name)),
        }
    }

    fn encode(&mut self, uid: u64, _into: Destination<'_>) -> Result<Vec<u8>, String> {
        let _uid = uid;
        if self.edit.rename.is_some() {
            return Err(t!("cloud.save.finish_typing"));
        }
        self.cloud_encode_revision = Some(self.revision);
        let in_room = self.presence_bar.shared();
        pcbcraft_io::save_bytes_for_cloud(&self.project, in_room)
            .map_err(|e| format!("{} ({})", t!("cloud.save.invalid"), e))
    }

    fn close(&mut self, uid: u64) {
        let _uid = uid;
        self.cloud_encode_revision = None;
    }

    fn mark_saved(&mut self, uid: u64) {
        let _uid = uid;
        if let Some(rev) = self.cloud_encode_revision.take() {
            self.saved_revision = Some(rev);
        }
    }

    fn drop_pending(&mut self, uid: u64) {
        let _uid = uid;
        self.cloud_encode_revision = None;
    }

    fn sharing(&mut self) -> &mut ShareDialog {
        &mut self.share_dialog
    }

    fn presence(&mut self) -> &mut craft_ui::presence::PresenceBar {
        &mut self.presence_bar
    }

    fn paint_icon(
        &self,
        painter: &Painter,
        rect: Rect,
        kind: EntryKind,
        colour: Color32,
    ) {
        let stroke = egui::Stroke::new(1.2, colour);
        match kind {
            EntryKind::Folder => {
                painter.rect_stroke(rect.shrink(2.0), 3.0, stroke, egui::StrokeKind::Inside);
            }
            EntryKind::File => {
                painter.rect_stroke(rect.shrink(3.0), 2.0, stroke, egui::StrokeKind::Inside);
            }
        }
    }

    fn open_url(&self, url: &str) {
        if let Some(ctx) = &self.repaint {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    fn say(&mut self, text: String) {
        self.message = text;
    }

    fn toast(&mut self, text: String) {
        if self.message.is_empty() {
            self.message = text;
        }
    }

    fn go_to_save_as(&mut self) {
        self.open_dialog(crate::file_dialogs::Mode::SaveAs, None, None, vec![]);
    }

    fn app_name(&self) -> &str {
        "PCBCraft"
    }

    fn tr(&self, text: &str) -> String {
        text.to_owned()
    }

    fn service(&self) -> String {
        self.cloud_service_host.clone()
    }

    fn save_note(&self) -> Option<String> {
        Some(t!("cloud.save.note"))
    }

    fn style(&self, ui: &Ui) -> CloudStyle {
        let palette = self.colours();
        CloudStyle {
            surface: palette.surface,
            border: palette.muted,
            text: palette.ink,
            dim: palette.muted,
            hover: palette.surface,
            soft: palette.surface,
            family: egui::FontFamily::Proportional,
            bold: egui::FontFamily::Proportional,
        }
    }
}