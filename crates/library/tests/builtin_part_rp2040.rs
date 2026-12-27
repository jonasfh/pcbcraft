use pcbcraft_library::{
    builtin_part_pin_pad_valid, generate_builtin_part, load_builtin, parse_part_file,
};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.01
}

fn pad<'a>(
    def: &'a pcbcraft_library::FootprintDefinition,
    num: &str,
) -> Result<&'a pcbcraft_library::FootprintPad, String> {
    def.pads
        .iter()
        .find(|p| p.number == num)
        .ok_or_else(|| format!("missing pad {num}"))
}

#[test]
fn rp2040_qfn56_symbol_pins_match_its_footprint_pads() -> Result<(), String> {
    builtin_part_pin_pad_valid(&load_builtin("rp2040")?, "qfn56")
}

#[test]
fn a_builtin_part_file_without_a_datasheet_url_is_refused() -> Result<(), String> {
    let mut text = include_str!("../data/parts/rp2040.toml").to_owned();
    text = text.replace(
        "url = \"https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf\"",
        "url = \"\"",
    );
    let err = parse_part_file(&text)
        .err()
        .ok_or("expected the empty datasheet url to be refused")?;
    assert!(err.contains("datasheet url"), "unexpected error: {err}");
    Ok(())
}

#[test]
fn embedded_rp2040_loads_with_pins_and_package() -> Result<(), String> {
    let doc = load_builtin("rp2040")?;
    assert_eq!(doc.part.mpn, "RP2040");
    assert_eq!(doc.package.len(), 1);
    assert_eq!(doc.package[0].pin.len(), 57);
    assert_eq!(
        doc.package[0].land.basis,
        pcbcraft_library::LandBasis::Maker
    );
    Ok(())
}

/// Maker recommended land pattern from Figure 165 (KiCad QFN-56-1EP_7x7mm_P0.4mm_EP3.2x3.2mm).
#[test]
fn rp2040_qfn56_matches_the_maker_land_pattern() -> Result<(), String> {
    let part = generate_builtin_part(&load_builtin("rp2040")?, "qfn56")?;
    let fp = &part.footprint;
    assert_eq!(fp.pads.len(), 57);
    let p1 = pad(fp, "1")?;
    assert!(near(p1.position.x, -3.4375));
    assert!(near(p1.position.y, 2.6));
    assert!(near(p1.size.x, 0.875));
    assert!(near(p1.size.y, 0.2));
    let p14 = pad(fp, "14")?;
    assert!(near(p14.position.y, -2.6));
    let p15 = pad(fp, "15")?;
    assert!(near(p15.position.x, -2.6));
    assert!(near(p15.position.y, -3.4375));
    let ep = pad(fp, "EP")?;
    assert!(near(ep.size.x, 3.2));
    assert!(near(ep.size.y, 3.2));
    Ok(())
}

#[test]
fn rp2040_qfn56_pin_names_match_the_datasheet_order() -> Result<(), String> {
    let pkg = &load_builtin("rp2040")?.package[0];
    let expected = [
        ("1", "IOVDD"),
        ("2", "GPIO0"),
        ("20", "XIN"),
        ("26", "RUN"),
        ("46", "USB_DM"),
        ("56", "QSPI_CSn"),
        ("EP", "GND"),
    ];
    for (number, name) in expected {
        let pin = pkg
            .pin
            .iter()
            .find(|p| p.number == number)
            .ok_or_else(|| format!("missing pin {number}"))?;
        assert_eq!(pin.name, name, "pin {number}");
    }
    Ok(())
}
