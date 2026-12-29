//! Pin and pad checks for built-in USB connectors and serial bridge parts.
use pcbcraft_geom::Point;
use pcbcraft_library::{
    FindingSeverity, FootprintPad, GeneratedBuiltinPart, auto_fill, catalog_listings,
    check_footprint, generate_builtin_part, load_builtin, parse_part_file, validate_pin_pad_map,
};

fn make(id: &str, package: &str) -> Result<GeneratedBuiltinPart, String> {
    generate_builtin_part(&load_builtin(id)?, package)
}

fn pad_named<'a>(part: &'a GeneratedBuiltinPart, number: &str) -> Result<&'a FootprintPad, String> {
    part.footprint
        .pads
        .iter()
        .find(|p| p.number == number)
        .ok_or_else(|| format!("pad {number} is missing"))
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
fn usb_type_c_a1_sits_on_the_tail_side_with_positive_x() -> Result<(), String> {
    let part = make("usb4105-gf-a", "smt_top")?;
    let a1 = pad_named(&part, "1")?;
    if a1.position.x <= 0.0 {
        return Err("A1 must be at positive x when the mouth faces negative y".into());
    }
    if a1.position.y >= 0.0 {
        return Err("signal contacts must sit on the solder-tail side (negative y)".into());
    }
    Ok(())
}

#[test]
fn usb_type_c_shell_stakes_keep_the_cited_oval_size_and_slot_drill() -> Result<(), String> {
    let part = make("usb4105-gf-a", "smt_top")?;
    let stake = pad_named(&part, "13")?;
    if stake.size != Point::new(1.0, 2.1) {
        return Err(format!("stake 13 copper size {:?}", stake.size));
    }
    if stake.shape != "oval" {
        return Err("stake 13 must be oval".into());
    }
    let drill = stake.drill.as_ref().ok_or("stake 13 needs a drill")?;
    if drill.size != Point::new(0.6, 1.7) {
        return Err(format!("stake 13 drill {:?}", drill.size));
    }
    Ok(())
}

#[test]
fn usb_type_c_has_two_locating_holes_from_the_maker_drawing() -> Result<(), String> {
    let part = make("usb4105-gf-a", "smt_top")?;
    let holes: Vec<_> = part
        .footprint
        .pads
        .iter()
        .filter(|p| p.pad_type == "unplated" && p.number.is_empty())
        .collect();
    if holes.len() != 2 {
        return Err(format!("expected two locating holes, got {}", holes.len()));
    }
    for hole in holes {
        if hole.size != Point::new(0.65, 0.65) {
            return Err(format!("locating hole size {:?}", hole.size));
        }
    }
    Ok(())
}

#[test]
fn micro_usb_shell_stakes_keep_the_cited_oval_height() -> Result<(), String> {
    let part = make("usb3140", "smt_vertical")?;
    let stake = pad_named(&part, "6")?;
    if stake.size != Point::new(1.4, 1.95) {
        return Err(format!("stake 6 copper size {:?}", stake.size));
    }
    if stake.shape != "oval" {
        return Err("stake 6 must be oval".into());
    }
    Ok(())
}

#[test]
fn usb_type_a_shell_stakes_keep_the_cited_oval_height() -> Result<(), String> {
    let part = make("usb1046-gf-a", "smt_horizontal")?;
    let stake = pad_named(&part, "5")?;
    if stake.size != Point::new(1.2, 2.9) {
        return Err(format!("stake 5 copper size {:?}", stake.size));
    }
    if stake.shape != "oval" {
        return Err("stake 5 must be oval".into());
    }
    Ok(())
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
