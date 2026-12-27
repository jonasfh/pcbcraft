use pcbcraft_library::{
    generate_builtin_part, load_builtin_part, parse_builtin_part, validate_builtin_part,
};

fn check_all_packages(id: &str) -> Result<(), String> {
    let doc = load_builtin_part(id)?;
    for pkg in &doc.package {
        let part = generate_builtin_part(&doc, &pkg.id)?;
        part.footprint
            .validate()
            .map_err(|e| format!("{id} {} footprint: {e}", pkg.label))?;
        part.symbol
            .validate()
            .map_err(|e| format!("{id} {} symbol: {e}", pkg.label))?;
    }
    Ok(())
}

#[test]
fn attiny85_pins_match_footprint_pads_in_each_package() -> Result<(), String> {
    check_all_packages("attiny85")
}

#[test]
fn atmega328p_pins_match_footprint_pads_in_each_package() -> Result<(), String> {
    check_all_packages("atmega328p")
}

#[test]
fn a_part_file_with_no_datasheet_url_is_refused() -> Result<(), String> {
    let text = r#"
[part]
manufacturer = "Example"
mpn = "EXAMPLE"

[datasheet]
url = ""
edition = "test"

[[package]]
id = "dip8"
label = "DIP-8"
land_pattern_family = "dip"
pitch_mm = 2.54
pin_count = 8
row_spacing_mm = 7.62
body_length_mm = 9.0
body_width_mm = 6.0

[[package.pin]]
number = "1"
name = "A"
kind = "passive"
"#;
    let doc = parse_builtin_part(text)?;
    let err = validate_builtin_part(&doc).expect_err("empty datasheet url must fail");
    assert!(
        err.contains("datasheet"),
        "expected a datasheet error, got {err}"
    );
    Ok(())
}