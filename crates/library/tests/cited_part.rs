use pcbcraft_library::{cited_part_pin_pad_valid, load_cited_part, parse_and_validate_cited_part};

#[test]
fn rp2040_qfn56_symbol_pins_match_its_footprint_pads() -> Result<(), String> {
    cited_part_pin_pad_valid(&load_cited_part("rp2040")?, "qfn56")
}

#[test]
fn a_cited_part_file_without_a_datasheet_url_is_refused() -> Result<(), String> {
    let mut text = include_str!("../data/parts/rp2040.toml").to_owned();
    text = text.replace(
        "url = \"https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf\"",
        "url = \"\"",
    );
    let err = parse_and_validate_cited_part(&text)
        .err()
        .ok_or("empty url must be refused")?;
    assert!(err.contains("datasheet.url"), "got {err}");
    Ok(())
}

#[test]
fn embedded_rp2040_loads_with_pins_and_package() -> Result<(), String> {
    let doc = load_cited_part("rp2040")?;
    assert_eq!(doc.part.mpn, "RP2040");
    assert_eq!(doc.package.len(), 1);
    assert!(doc.pin.iter().any(|p| p.number == "EP" && p.name == "GND"));
    Ok(())
}
