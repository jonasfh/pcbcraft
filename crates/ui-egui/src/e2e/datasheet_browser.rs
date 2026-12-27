//! Browser datasheet reader: drop, link-out and page storage cache.

use super::super::browser::{
    clear_test_page_store, load_by_digest, load_by_url, store_pdf, use_test_page_store,
    yield_storage_for_recovery,
};
use super::super::*;
use super::support::{frame, waits_for_text};
use super::workbench::centre_of;
use pcbcraft_datasheet::{
    browser_cache::{CACHE_CAP_BYTES, PAGE_STORAGE_SHARED_BUDGET_CHARS},
    fixture_pdf, gate,
};
use pcbcraft_mcp::MemHost;
use std::collections::BTreeMap;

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
fn design_recovery_uses_the_same_yield_hook_as_autosave() -> Result<(), String> {
    use_test_page_store(BTreeMap::new());
    let url = "https://example.com/part.pdf";
    store_pdf(fixture_pdf::one_page_text(), Some(url))?;
    load_by_url(url)?.ok_or("the cache should hold the PDF before recovery yield")?;
    yield_storage_for_recovery(PAGE_STORAGE_SHARED_BUDGET_CHARS)?;
    assert!(
        load_by_url(url)?.is_none(),
        "recovery yield must free datasheet cache when the design no longer fits"
    );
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
