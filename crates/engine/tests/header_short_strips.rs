//! Short pin header strips from the library generator can be placed.

use pcbcraft_engine::Session;
use pcbcraft_library::{HeaderConnectorKind, HeaderGeneratorInput, HeaderPinout, generate_header};
use serde_json::json;

#[test]
fn two_three_and_five_position_header_strips_can_be_placed() -> Result<(), String> {
    let mut session = Session::default();
    for positions in [2u32, 3, 5] {
        let part = generate_header(&HeaderGeneratorInput {
            kind: HeaderConnectorKind::PinHeader,
            pitch_mm: 2.54,
            rows: 1,
            positions_per_row: positions,
            pinout: HeaderPinout::Linear,
            voltage_rating: None,
            current_rating: None,
            pin_pad_map: None,
        })?;
        assert!(
            part.name.contains(&format!("1x{positions}")),
            "name should record row count: {}",
            part.name
        );
        session
            .execute(
                "part.place",
                json!({
                    "target": "schematic",
                    "position": {"x": 10.0 * positions as f64, "y": 20.0},
                    "symbol": part.symbol,
                    "footprint": part.footprint,
                }),
                None,
            )
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(
        session.project.components.len(),
        3,
        "each strip should land on the schematic"
    );
    Ok(())
}
