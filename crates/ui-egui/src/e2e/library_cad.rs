//! Library tab companion CAD actions on the 3D model page.
use super::super::*;
use super::support::*;
use crate::library_workspace::Page;
use serde_json::json;

const RESISTOR_CARD: &str = "button:Resistor, Built in \u{b7} MIT OR Apache-#.#";

#[test]
fn a_newcomer_sees_companion_cad_actions_on_the_model_page() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    app.change_tab(Tab::Library);
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    tap_id(&ctx, &mut app, RESISTOR_CARD)?;
    let card = app
        .libws
        .parts
        .first()
        .ok_or("a pick opens one part tab")?
        .card
        .clone();
    let def = app
        .dock_card_footprint(&card)
        .ok_or("the resistor card carries a footprint")?;
    let definition = serde_json::to_value(&def).map_err(|e| e.to_string())?;
    assert!(
        app.tool_call(
            "library.footprint.upsert",
            json!({"definition": definition})
        ),
        "the footprint is saved in the project library"
    );
    app.refresh();
    app.libws.page = Page::Model;
    for _ in 0..5 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(
        paints_text(&ctx, &mut app, "Replace with part")?,
        "the Library model page offers Replace with part"
    );
    let dir = std::env::temp_dir().join(format!("pcbcraft-e2e-cad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let directory = dir.to_str().ok_or("temp dir")?;
    app.run(
        "library.footprint.export_companion_cad",
        json!({
            "name": def.name,
            "directory": directory,
            "base_name": "R_pkg",
        }),
    );
    app.refresh();
    app.libws.model_rev += 1;
    for _ in 0..5 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(
        paints_text(&ctx, &mut app, "Open in the CAD app")?,
        "after export the page offers Open in the CAD app"
    );
    tap_named_holding(&ctx, &mut app, "Reimport", egui::Modifiers::NONE)?;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
