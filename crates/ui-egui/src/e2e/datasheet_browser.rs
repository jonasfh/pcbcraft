//! Browser datasheet reader: drop, link-out and page storage cache.

use super::super::browser::{
    clear_test_page_store, load_by_digest, load_by_url, store_pdf, use_test_page_store,
};
use super::super::*;
use super::support::{frame, waits_for_text};
use super::workbench::centre_of;
use eframe::Storage as _;
use pcbcraft_datasheet::{
    browser_cache::CACHE_CAP_BYTES,
    fixture_pdf, gate,
};
use pcbcraft_mcp::MemHost;
use pcbcraft_text::t;
use std::collections::BTreeMap;

#[derive(Default)]
struct MemoryStorage(BTreeMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

fn output_paints_page_texture(output: &egui::FullOutput) -> bool {
    output.shapes.iter().any(|shape| match &shape.shape {
        egui::Shape::Rect(rect) => !matches!(rect.fill_texture_id(), egui::TextureId::Managed(0)),
        egui::Shape::Mesh(mesh) => !matches!(mesh.texture_id, egui::TextureId::Managed(0)),
        _ => false,
    })
}

fn waits_for_page_texture(ctx: &egui::Context, app: &mut App) -> Result<bool, String> {
    for _ in 0..120 {
        let out = frame(ctx, app, vec![], egui::Modifiers::NONE);
        if output_paints_page_texture(&out) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn click_label(ctx: &egui::Context, app: &mut App, label: &str) -> Result<(), String> {
    let out = frame(ctx, app, vec![], egui::Modifiers::NONE);
    let at = centre_of(&out, label, f32::MAX).ok_or_else(|| format!("{label} should be visible"))?;
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
    }
    Ok(())
}

fn browser_app() -> (egui::Context, App) {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None)
        .with_project_host(Box::new(MemHost::default()));
    app.browser = true;
    app.datasheet.browser = true;
    app.refresh();
    (egui::Context::default(), app)
}

#[test]
fn a_newcomer_drops_a_pdf_and_sees_page_one() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let bytes = std::fs::read(crate::datasheet_reader::fixture_pdf_path())
        .map_err(|e| format!("read fixture pdf: {e}"))?;
    app.webfs_open_bytes("dropped.pdf", &bytes, &ctx);
    assert!(
        app.datasheet_pane.has_document(),
        "a dropped PDF should open in the reader pane"
    );
    assert!(
        waits_for_text(&ctx, &mut app, "of 1")?,
        "the reader window should show page one of one"
    );
    assert!(
        waits_for_page_texture(&ctx, &mut app)?,
        "the reader pane should paint a page texture"
    );
    let digest = gate::sha256_hex(&bytes);
    assert!(
        load_by_digest(&digest)?.is_none(),
        "a drop without a blocked link should not use page storage"
    );
    clear_test_page_store();
    Ok(())
}

#[test]
fn a_blocked_fetch_shows_a_message_with_the_link() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/maker.pdf";
    app.open_datasheet(&ctx, url.to_owned());
    assert!(
        app.datasheet.open,
        "the reader should open to explain the blocked fetch"
    );
    assert_eq!(
        app.datasheet.link_out_url(),
        Some(url),
        "the reader should offer the blocked datasheet link"
    );
    assert!(
        waits_for_text(&ctx, &mut app, "cannot be read here")?,
        "the library reader should paint the link-out message"
    );
    let out = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let at = centre_of(&out, url, f32::MAX).ok_or("link-out URL should be visible")?;
    let mut opened_new_tab = false;
    for pressed in [true, false] {
        let out = frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        opened_new_tab |= out
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::OpenUrl(u) if u.new_tab));
    }
    assert!(opened_new_tab, "the link-out URL should open in a new tab");
    clear_test_page_store();
    Ok(())
}

#[test]
fn a_pdf_dropped_after_leaving_the_reader_is_not_attached() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/maker.pdf";
    let bytes = std::fs::read(crate::datasheet_reader::fixture_pdf_path())
        .map_err(|e| format!("read fixture pdf: {e}"))?;
    app.open_datasheet(&ctx, url.to_owned());
    app.change_tab(Tab::Schematic);
    app.webfs_open_bytes("maker.pdf", &bytes, &ctx);
    assert!(
        load_by_url(url)?.is_none(),
        "a PDF dropped after leaving the library reader should not attach to the old link"
    );
    clear_test_page_store();
    Ok(())
}

#[test]
fn a_newcomer_attaches_a_dropped_pdf_to_a_blocked_datasheet_link() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/maker.pdf";
    let bytes = std::fs::read(crate::datasheet_reader::fixture_pdf_path())
        .map_err(|e| format!("read fixture pdf: {e}"))?;
    app.open_datasheet(&ctx, url.to_owned());
    assert_eq!(
        app.datasheet.link_out_url(),
        Some(url),
        "the blocked link should be showing before the drop"
    );
    app.webfs_open_bytes("maker.pdf", &bytes, &ctx);
    let cached =
        load_by_url(url)?.ok_or("the dropped PDF should be cached under the blocked link")?;
    assert_eq!(cached, bytes);
    assert_eq!(
        app.datasheet.link_out_url(),
        None,
        "after attach the library reader should load from cache instead of link-out"
    );
    assert!(
        !app.datasheet_pane.has_document(),
        "attach should load only the library reader, not the floating pane"
    );
    assert!(
        app.datasheet.has_document(),
        "the library reader should show the cached PDF without reopening the link"
    );
    assert!(
        waits_for_text(&ctx, &mut app, "of 1")?,
        "after the drop the cached link should render page one in the library reader"
    );
    assert!(
        waits_for_page_texture(&ctx, &mut app)?,
        "the library reader should paint a page texture after attach"
    );
    clear_test_page_store();
    Ok(())
}

#[test]
fn a_newcomer_can_clear_a_wrong_datasheet_attachment() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/maker.pdf";
    let bytes = std::fs::read(crate::datasheet_reader::fixture_pdf_path())
        .map_err(|e| format!("read fixture pdf: {e}"))?;
    let other = fixture_pdf::padded_one_page_labeled(4096, "other");
    app.open_datasheet(&ctx, url.to_owned());
    app.webfs_open_bytes("maker.pdf", &bytes, &ctx);
    assert!(
        load_by_url(url)?.is_some(),
        "the first drop should cache under the maker link"
    );
    click_label(&ctx, &mut app, &t!("library.datasheet_reader.forget_cache"))?;
    assert_eq!(
        app.datasheet.link_out_url(),
        Some(url),
        "clearing the saved copy should bring link-out back"
    );
    assert!(
        load_by_url(url)?.is_none(),
        "the saved copy should be gone from page storage"
    );
    app.webfs_open_bytes("other.pdf", &other, &ctx);
    let cached = load_by_url(url)?
        .ok_or("a second drop after clear should cache the new file")?;
    assert_eq!(cached, other);
    clear_test_page_store();
    Ok(())
}

#[test]
fn an_oversize_attach_still_opens_in_the_library_reader() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/maker.pdf";
    let border = (CACHE_CAP_BYTES * 3).div_ceil(4) as usize + 4096;
    let bytes = fixture_pdf::padded_one_page(border);
    app.open_datasheet(&ctx, url.to_owned());
    app.webfs_open_bytes("big.pdf", &bytes, &ctx);
    assert!(
        load_by_url(url)?.is_none(),
        "an oversize attach should not be written to page storage"
    );
    assert!(
        app.datasheet.has_document(),
        "the library reader should still open an oversize dropped PDF"
    );
    assert!(
        waits_for_text(&ctx, &mut app, "of 1")?,
        "the oversize attach should render page one in the library reader"
    );
    clear_test_page_store();
    Ok(())
}

#[test]
fn browser_save_yields_datasheet_cache_before_writing_recovery() -> Result<(), String> {
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/part.pdf";
    store_pdf(
        fixture_pdf::padded_one_page(900 * 1024),
        Some(url),
    )?;
    load_by_url(url)?.ok_or("the cache should hold the PDF before save")?;
    let (ctx, mut app) = browser_app();
    {
        let mut session = app
            .session
            .lock()
            .map_err(|_| "the session lock should open".to_string())?;
        session
            .project
            .library
            .notices
            .push("x".repeat(1_800_000));
    }
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);
    assert!(
        load_by_url(url)?.is_none(),
        "browser save should yield datasheet cache before writing recovery"
    );
    assert!(
        storage.get_string("recovery").is_some(),
        "recovery JSON should still be written after yield"
    );
    let _ = ctx;
    clear_test_page_store();
    Ok(())
}

#[test]
fn a_cached_datasheet_loads_from_browser_storage() -> Result<(), String> {
    let (ctx, mut app) = browser_app();
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/cached.pdf";
    let bytes = std::fs::read(crate::datasheet_reader::fixture_pdf_path())
        .map_err(|e| format!("read fixture pdf: {e}"))?;
    store_pdf(bytes, Some(url))?;
    app.open_datasheet(&ctx, url.to_owned());
    assert!(
        waits_for_text(&ctx, &mut app, "of 1")?,
        "a cached web datasheet should render page one in the library reader"
    );
    clear_test_page_store();
    Ok(())
}
