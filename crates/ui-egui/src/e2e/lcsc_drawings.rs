//! Stories for LCSC catalogue drawings: search link in the library list and
//! product page plus part-service links in the distributor placing dialog.
use super::super::*;
use super::support::*;
use pcbcraft_library::credentials::{KeyStore, MemoryKeyStore, keys};
use pcbcraft_library::http_client::{HttpClient, HttpError, HttpRequest, HttpResponse};
use pcbcraft_library::lcsc::KEYWORD_SEARCH_URL;
use std::collections::BTreeMap;
use std::sync::Arc;

struct RecordedLcsc;

/// Contract: crates/platform/src/http.rs
impl HttpClient for RecordedLcsc {
    fn call(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        if request.url != KEYWORD_SEARCH_URL {
            return Err(HttpError::Failed(format!("not recorded: {}", request.url)));
        }
        Ok(HttpResponse {
            status: 200,
            headers: BTreeMap::new(),
            body: include_bytes!("../../../library/tests/fixtures/sources/lcsc_search.json")
                .to_vec(),
        })
    }
}

fn lcsc_keys() -> Result<Arc<MemoryKeyStore>, String> {
    let store = Arc::new(MemoryKeyStore::default());
    store
        .set(keys::LCSC_API_KEY, "fake-lcsc-key")
        .map_err(|e| e.to_string())?;
    store
        .set(keys::LCSC_API_SECRET, "fake-lcsc-secret")
        .map_err(|e| e.to_string())?;
    Ok(store)
}

fn app_with_lcsc() -> Result<(egui::Context, App), String> {
    let store = lcsc_keys()?;
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None)
        .with_distributors(Arc::new(RecordedLcsc), store);
    app.refresh();
    app.region().left_tab = "library".to_owned();
    let ctx = egui::Context::default();
    Ok((ctx, app))
}

fn row(ctx: &egui::Context, app: &mut App, label: &str) -> Result<egui::Pos2, String> {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .ok_or_else(|| format!("no row called {label} is on screen"))
}

#[test]
fn a_newcomer_sees_lcsc_part_service_links_on_the_library_tab() -> Result<(), String> {
    let (ctx, mut app) = app_with_lcsc()?;
    app.part_search = "0402".into();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        paints_text(
            &ctx,
            &mut app,
            "For a drawing from a part service, download it there",
        )?,
        "part services are explained on the library tab: {}",
        app.message
    );
    assert!(
        paints_text(&ctx, &mut app, "LCSC")?,
        "the LCSC search link is offered: {}",
        app.distributors_state()
    );
    Ok(())
}

#[test]
fn a_newcomer_opens_the_distributor_dialog_for_an_lcsc_part() -> Result<(), String> {
    let (ctx, mut app) = app_with_lcsc()?;
    app.tool_call("sample_design", json!({}));
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.change_tab(Tab::Schematic);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);

    app.part_search = "0402WGF5101TCE".into();
    waits_until(&ctx, &mut app, |app| app.distributors_settled());
    assert!(
        waits_for_text(&ctx, &mut app, "0402WGF5101TCE")?,
        "the LCSC answer lists the part: {}",
        app.distributors_state()
    );
    let card = row(&ctx, &mut app, "0402WGF5101TCE")?;
    tap_at(&ctx, &mut app, card)?;
    assert!(
        waits_for_text(&ctx, &mut app, "Place 0402WGF5101TCE")?,
        "clicking the LCSC row opens placing: {}",
        app.message
    );
    assert!(
        paints_text_tall(&ctx, &mut app, "LCSC product page")?,
        "the catalogue product link is shown"
    );
    assert!(
        paints_text_tall(&ctx, &mut app, "LCSC")?,
        "the LCSC search link is shown"
    );
    Ok(())
}
