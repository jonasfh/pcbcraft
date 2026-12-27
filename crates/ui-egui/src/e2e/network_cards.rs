//! Stories for resistor network and bridge generator cards in the Library dock (issue #983).
use super::super::*;
use super::support::*;
use pcbcraft_library::{NetworkRatings, generate_isolated_network, isolated_pinouts};

const PASSIVE_CHIP: &str =
    "Show only resistors, capacitors, inductors, diodes and similar parts. Click again to clear.";

fn dock() -> (egui::Context, App) {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    app.region().left_tab = "library".to_owned();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    settle(&ctx, &mut app);
    (ctx, app)
}

fn settle(ctx: &egui::Context, app: &mut App) {
    for _ in 0..6 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
}

#[test]
fn a_newcomer_makes_a_resistor_network_from_its_card_and_places_it_on_the_schematic()
-> Result<(), String> {
    let (ctx, mut app) = dock();
    let chip = format!("button:{}", super::audit::fold_label(PASSIVE_CHIP));
    tap_id(&ctx, &mut app, &chip)?;
    settle(&ctx, &mut app);
    tap_id(&ctx, &mut app, "button:Resistor network generator")?;
    settle(&ctx, &mut app);
    let ratings = NetworkRatings {
        resistance_ohms: 10_000.0,
        tolerance_pct: 5,
        power_w: 0.125,
    };
    let pinout = isolated_pinouts()[0];
    let made = generate_isolated_network(pinout, &ratings)?;
    assert!(
        paints_text(&ctx, &mut app, &format!("Makes {},", made.catalog_name))?,
        "the form shows the generic name it makes"
    );
    let before = app.project.components.len();
    tap_id(&ctx, &mut app, "button:Place on schematic")?;
    settle(&ctx, &mut app);
    assert_eq!(app.project.components.len(), before + 1, "{}", app.message);
    let placed = app.project.components.last().ok_or("a part was placed")?;
    assert!(
        placed.value.contains("isolated"),
        "value shows the network style: {}",
        placed.value
    );
    assert!(
        placed.library_footprint.is_some(),
        "the part carries a footprint for layout"
    );
    Ok(())
}

#[test]
fn a_newcomer_places_two_resistor_network_values_as_two_library_symbols() -> Result<(), String> {
    let (ctx, mut app) = dock();
    let chip = format!("button:{}", super::audit::fold_label(PASSIVE_CHIP));
    tap_id(&ctx, &mut app, &chip)?;
    settle(&ctx, &mut app);
    tap_id(&ctx, &mut app, "button:Resistor network generator")?;
    settle(&ctx, &mut app);
    let before_symbols = app.project.library.symbols.len();
    tap_id(&ctx, &mut app, "button:Place on schematic")?;
    settle(&ctx, &mut app);
    app.dock.network.resistor.resistance_ohms = 1_000.0;
    settle(&ctx, &mut app);
    tap_id(&ctx, &mut app, "button:Place on schematic")?;
    settle(&ctx, &mut app);
    let names: Vec<String> = app
        .project
        .library
        .symbols
        .iter()
        .map(|s| s.name.clone())
        .collect();
    assert_eq!(
        app.project.library.symbols.len(),
        before_symbols + 2,
        "each rating should add its own symbol: {:?}",
        names
    );
    assert_ne!(
        names[names.len() - 2],
        names[names.len() - 1],
        "the two symbols must differ: {:?}",
        names
    );
    Ok(())
}
