//! Cited built-in parts must place through `part.place` with valid pin electrical types.

use pcbcraft_doc::Project;
use pcbcraft_engine::Session;
use pcbcraft_library::{builtin_part_ids, generate_builtin_part, load_builtin_part};
use serde_json::json;

#[test]
fn each_builtin_part_package_places_with_valid_pin_types() -> Result<(), String> {
    for id in builtin_part_ids() {
        let doc = load_builtin_part(id)?;
        for pkg in &doc.package {
            let generated = generate_builtin_part(&doc, &pkg.id)?;
            let symbol =
                serde_json::to_value(&generated.symbol).map_err(|e| format!("symbol json: {e}"))?;
            let footprint = serde_json::to_value(&generated.footprint)
                .map_err(|e| format!("footprint json: {e}"))?;
            let mut session = Session::default();
            let out = session
                .execute(
                    "part.place",
                    json!({
                        "target": "schematic",
                        "position": {"x": 25.0, "y": 25.0},
                        "symbol": symbol,
                        "footprint": footprint,
                        "value": generated.mpn,
                    }),
                    None,
                )
                .map_err(|e| e.to_string())?;
            let component_id = out["result"]["id"]
                .as_u64()
                .ok_or("part.place returned no component id")?;
            let component = session
                .project
                .component(component_id)
                .ok_or("placed component missing")?;
            for pin in &component.pins {
                if !Project::pin_electrical_type_valid(&pin.electrical_type) {
                    return Err(format!(
                        "{} package {} pin {} has invalid electrical type {}",
                        id, pkg.id, pin.number, pin.electrical_type
                    ));
                }
            }
        }
    }
    Ok(())
}
