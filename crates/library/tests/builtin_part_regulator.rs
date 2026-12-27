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
            if pin.electrical_type == "passive" {
                return Err(format!(
                    "{id} package {} pin {} stayed passive; regulator pins need power types",
                    pkg.id, pin.number
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn lm7805_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm7805")
}

#[test]
fn lm1117_33_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm1117-33")
}

#[test]
fn lm317_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("lm317")
}

#[test]
fn ap2112k_33_symbol_pins_match_footprint_pads_on_every_package() -> Result<(), String> {
    every_package_maps("ap2112k-33")
}

#[test]
fn a_regulator_part_file_without_a_datasheet_url_is_refused() -> Result<(), String> {
    let mut text = include_str!("../data/parts/lm7805.toml").to_owned();
    text = text.replace(
        "url = \"https://www.ti.com/lit/ds/symlink/lm7805.pdf\"",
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
fn embedded_regulator_parts_follow_pic_families_in_the_catalog() -> Result<(), String> {
    let ids: Vec<_> = builtin_ids().iter().copied().collect();
    for part in ["lm7805", "lm1117-33", "lm317", "ap2112k-33"] {
        assert!(ids.contains(&part), "catalog lists {part}");
    }
    for id in ["lm7805", "lm1117-33", "lm317", "ap2112k-33"] {
        let file = load_builtin(id)?;
        assert_eq!(
            file.part.dock_category, "ic_regulator",
            "{id} dock category"
        );
    }
    Ok(())
}
