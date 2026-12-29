//! Pin and pad checks for built-in USB connectors and serial bridge parts.
use pcbcraft_library::{
    FindingSeverity, GeneratedBuiltinPart, auto_fill, catalog_listings, check_footprint,
    generate_builtin_part, load_builtin, parse_part_file, validate_pin_pad_map,
};

fn make(id: &str, package: &str) -> Result<GeneratedBuiltinPart, String> {
    generate_builtin_part(&load_builtin(id)?, package)
}

fn assert_pin_pad_map(id: &str, package: &str) -> Result<(), String> {
    let part = make(id, package)?;
    let map = auto_fill(&part.symbol, &part.footprint);
    let findings = validate_pin_pad_map(&part.symbol, &part.footprint, &map);
    assert!(
        findings.is_empty(),
        "{id} {package} pin pad map: {findings:?}"
    );
    Ok(())
}

#[test]
fn the_catalog_lists_usb_connectors_and_serial_bridges() -> Result<(), String> {
    let list = catalog_listings()?;
    for (id, cat) in [
        ("usb4105-gf-a", "connector"),
        ("usb3140", "connector"),
        ("usb1046-gf-a", "connector"),
        ("cp2102n", "ic_logic"),
        ("ft232rl", "ic_logic"),
        ("ch340g", "ic_logic"),
    ] {
        let row = list
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("catalog missing {id}"))?;
        assert_eq!(row.dock_category, cat, "{id} category");
    }
    Ok(())
}

#[test]
fn usb_type_c_receptacle_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("usb4105-gf-a", "smt_top")
}

#[test]
fn micro_usb_receptacle_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("usb3140", "smt_vertical")
}

#[test]
fn usb_type_a_receptacle_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("usb1046-gf-a", "smt_horizontal")
}

#[test]
fn cp2102n_qfn24_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("cp2102n", "gqfn24")
}

#[test]
fn cp2102n_qfn24_land_pads_do_not_overlap() -> Result<(), String> {
    let part = make("cp2102n", "gqfn24")?;
    let overlap = check_footprint(&part.footprint)
        .into_iter()
        .any(|f| f.code == "lib_pad_overlap" && f.severity == FindingSeverity::Error);
    assert!(!overlap, "cp2102n gqfn24 pads must not share copper");
    Ok(())
}

#[test]
fn ft232rl_ssop28_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("ft232rl", "ssop28")
}

#[test]
fn ch340g_sop16_pins_match_its_footprint_pads() -> Result<(), String> {
    assert_pin_pad_map("ch340g", "sop16")
}

#[test]
fn a_part_file_without_a_datasheet_revision_is_refused() -> Result<(), String> {
    let text = include_str!("../data/parts/usb4105-gf-a.toml")
        .replace("revision = \"USB4105-B4\"", "revision = \"\"");
    let Err(said) = parse_part_file(&text) else {
        return Err("empty datasheet revision must be refused".into());
    };
    assert!(
        said.contains("datasheet revision"),
        "message names revision"
    );
    Ok(())
}
