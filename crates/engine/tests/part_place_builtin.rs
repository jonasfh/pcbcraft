//! Every built-in part, in every package, places on a schematic with accepted pin types.

use pcbcraft_engine::Session;
use pcbcraft_library::{PinKind, builtin_ids, generate_builtin_part, load_builtin};
use serde_json::json;

/// What the schematic should call each pin kind.
fn expected_type(kind: PinKind) -> &'static str {
    match kind {
        PinKind::PowerIn => "power_in",
        PinKind::PowerOut => "power_out",
        PinKind::Input => "input",
        PinKind::Output => "output",
        PinKind::Bidirectional => "bidirectional",
        PinKind::OpenDrain | PinKind::OpenCollector => "open_collector",
        PinKind::TriState => "tri_state",
        PinKind::NoConnect => "no_connect",
        PinKind::Passive | PinKind::Analog | PinKind::Mechanical | PinKind::Thermal => "passive",
    }
}

#[test]
fn every_built_in_part_places_in_every_package_with_its_pin_types() -> Result<(), String> {
    for id in builtin_ids() {
        let file = load_builtin(id)?;
        for package in &file.package {
            let at = format!("{id} {}", package.id);
            let part = generate_builtin_part(&file, &package.id)?;
            let mut session = Session::default();
            let out = session
                .execute(
                    "part.place",
                    json!({
                        "target": "schematic",
                        "position": {"x": 20.0, "y": 20.0},
                        "symbol": part.symbol,
                        "footprint": part.footprint,
                    }),
                    None,
                )
                .map_err(|e| format!("{at}: {e}"))?;
            let placed = out["result"]["id"]
                .as_u64()
                .and_then(|n| session.project.component(n))
                .ok_or_else(|| format!("{at}: the part is not on the schematic"))?;
            let got: Vec<(&str, &str)> = placed
                .pins
                .iter()
                .map(|p| (p.number.as_str(), p.electrical_type.as_str()))
                .collect();
            let want: Vec<(&str, &str)> = package
                .pin
                .iter()
                .map(|p| (p.number.as_str(), expected_type(p.kind)))
                .collect();
            assert_eq!(got, want, "{at}: the placed pins carry the wrong types");
            assert!(
                placed.library_footprint.is_some(),
                "{at}: the placed part has no footprint"
            );
        }
    }
    Ok(())
}
