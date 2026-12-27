//! Browser datasheet reader: drop, link-out and page storage cache.

use super::super::browser::{clear_test_page_store, store_pdf, use_test_page_store};
use super::super::*;
use super::support::waits_for_text;
use std::collections::BTreeMap;

fn browser_app() -> (egui::Context, App) {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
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
        waits_for_text(&ctx, &mut app, "Datasheet text")?,
        "the reader window should show the first page"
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
    assert!(
        app.datasheet.error_text().contains(url),
        "the message should carry the datasheet link, got: {}",
        app.datasheet.error_text()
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
