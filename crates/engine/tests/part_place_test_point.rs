//! `part.place` excludes generated test points from BOM and placement output.

use pcbcraft_engine::Session;
use pcbcraft_library::{TestPointPinout, TestPointStyle, generate_test_point};
use serde_json::{Value, json};

#[test]
fn a_generated_test_point_placed_on_the_schematic_skips_bom_and_placement_lists()
-> Result<(), String> {
    let part = generate_test_point(TestPointStyle::RoundSmd, 1.0, TestPointPinout::Pin1)?;
    let symbol: Value = serde_json::to_value(part.symbol).map_err(|e| e.to_string())?;
    let footprint: Value = serde_json::to_value(part.footprint).map_err(|e| e.to_string())?;
    let mut session = Session::default();
    let out = session
        .execute(
            "part.place",
            json!({
                "target": "schematic",
                "position": {"x": 10.0, "y": 10.0},
                "symbol": symbol,
                "footprint": footprint,
            }),
            None,
        )
        .map_err(|e| e.to_string())?;
    let id = out["result"]["id"]
        .as_u64()
        .ok_or("placement returns an id")?;
    let placed = session.project.component(id).ok_or("part missing")?;
    assert_eq!(placed.kind, "test_point");
    assert!(
        !placed.include_in_bom,
        "a bare test pad is not a line item to buy"
    );
    assert!(
        !placed.include_in_placement,
        "a bare test pad is not a placement pick"
    );
    Ok(())
}
