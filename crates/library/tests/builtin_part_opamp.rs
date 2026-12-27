use pcbcraft_library::{
    auto_fill, builtin_ids, generate_builtin_part, load_builtin, parse_part_file,
    validate_pin_pad_map,
};

fn every_package_maps(id: &str) -> Result<(), String> {
    let file = load_builtin(id)?;
    for pkg in &file.package {
        let made = generate_builtin_part(&file, &pkg.id)?;
        let map = auto_fill(&made.symbol, &made.footprint);
        let findings = validate_pin_pad_map(&made.symbol, &made.footprint, &map);
        if !findings.is_empty() {
            return Err(format!(
                "{id} package {}: pin pad findings: {:?}",
                pkg.id, findings
            ));
        }
        for pin in &made.symbol.pins {
            if pin.electrical_type.is_empty() {
                return Err(format!(
                    "{id} package {} pin {} has no electrical type",
                    pkg.id, pin.number
                ));
            }
        }
    }
    Ok(())
}

const OPAMP_PARTS: &[&str] = &[
    "lm741", "tl071", "lm358", "tl072", "lm324", "tl074", "lm393", "lm311",
];

#[test]
fn lm741_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm741")
}

#[test]
fn tl071_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("tl071")
}

#[test]
fn lm358_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm358")
}

#[test]
fn tl072_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("tl072")
}

#[test]
fn lm324_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm324")
}

#[test]
fn tl074_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("tl074")
}

#[test]
fn lm393_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm393")
}

#[test]
fn lm311_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm311")
}

#[test]
fn an_opamp_part_file_without_a_datasheet_url_is_refused() -> Result<(), String> {
    let mut text = include_str!("../data/parts/lm358.toml").to_owned();
    text = text.replace(
        "url = \"https://www.ti.com/lit/ds/symlink/lm358.pdf\"",
        "url = \"\"",
    );
    let parsed = parse_part_file(&text);
    assert!(
        parsed.is_err(),
        "empty datasheet url must be refused, got {:?}",
        parsed.ok()
    );
    assert!(
        parsed.unwrap_err().contains("datasheet url"),
        "message names url"
    );
    Ok(())
}

#[test]
fn embedded_opamp_parts_use_the_analog_dock_category() -> Result<(), String> {
    let ids: Vec<_> = builtin_ids().iter().copied().collect();
    for part in OPAMP_PARTS {
        assert!(ids.contains(part), "catalog lists {part}");
    }
    for id in OPAMP_PARTS {
        let file = load_builtin(id)?;
        assert_eq!(
            file.part.dock_category, "ic_analog",
            "{id} dock category"
        );
    }
    Ok(())
}