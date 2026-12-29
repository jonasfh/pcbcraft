//! Generated test points stay out of BOM and placement output; bought ones stay in.

use pcbcraft_engine::Session;
use pcbcraft_library::{FootprintBoxBody, TestPointPinout, TestPointStyle, generate_test_point};
use serde_json::{Value, json};

fn place(body: Option<FootprintBoxBody>) -> Result<(Session, u64), String> {
    let mut part = generate_test_point(TestPointStyle::RoundSmd, 1.0, TestPointPinout::Pin1)?;
    part.footprint.box_body = body;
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
    Ok((session, id))
}

#[test]
fn a_generated_test_point_is_left_out_of_bom_and_placement() -> Result<(), String> {
    let (session, id) = place(None)?;
    let placed = session.project.component(id).ok_or("part missing")?;
    assert_eq!(placed.kind, "test_point");
    assert!(
        !placed.in_bom(),
        "a bare test pad is not a line item to buy"
    );
    assert!(
        !placed.in_placement(),
        "a bare test pad is not a placement pick"
    );
    Ok(())
}

#[test]
fn a_test_point_with_a_declared_body_stays_in_bom_and_placement() -> Result<(), String> {
    let (session, id) = place(Some(FootprintBoxBody {
        width: 1.0,
        depth: 1.0,
        height: 2.0,
    }))?;
    let placed = session.project.component(id).ok_or("part missing")?;
    assert_eq!(placed.kind, "test_point");
    assert!(placed.in_bom(), "a test point with a body is bought");
    assert!(placed.in_placement(), "a test point with a body is placed");
    Ok(())
}
