//! Pin tables and pad layouts of the built-in AVR parts, typed from the cited datasheet figures.
use pcbcraft_library::{
    FootprintPad, GeneratedBuiltinPart, LandPatternDensity, LandPatternParams,
    auto_fill, generate_builtin_part, generate_footprint, load_builtin_part,
    parse_builtin_part, validate_builtin_part, validate_pin_pad_map,
};

fn make(id: &str, package: &str) -> Result<GeneratedBuiltinPart, String> {
    generate_builtin_part(&load_builtin_part(id)?, package)
}

/// `names` lists pin 1 first.
fn assert_pinout(id: &str, package: &str, names: &[&str]) -> Result<(), String> {
    let part = make(id, package)?;
    let got: Vec<String> = part
        .symbol
        .pins
        .iter()
        .map(|p| format!("{}={}", p.number, p.name))
        .collect();
    let want: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, name)| format!("{}={name}", i + 1))
        .collect();
    assert_eq!(got, want, "{id} {package}");
    let map = auto_fill(&part.symbol, &part.footprint);
    let findings = validate_pin_pad_map(&part.symbol, &part.footprint, &map);
    assert!(findings.is_empty(), "{id} {package}: {findings:?}");
    Ok(())
}

fn pad(part: &GeneratedBuiltinPart, number: &str) -> Result<FootprintPad, String> {
    part.footprint
        .pads
        .iter()
        .find(|p| p.number == number)
        .cloned()
        .ok_or_else(|| format!("no pad {number}"))
}

fn assert_at(part: &GeneratedBuiltinPart, number: &str, x: f64, y: f64) -> Result<(), String> {
    let got = pad(part, number)?.position;
    assert!(
        (got.x - x).abs() < 0.01 && (got.y - y).abs() < 0.01,
        "{} pad {number} at {got:?}, wanted {x}, {y}",
        part.footprint.name
    );
    Ok(())
}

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

// 2586Q-AVR-08/2013, figure 1-1, page 2.
const ATTINY85: [&str; 8] = [
    "PB5", "PB3", "PB4", "GND", "PB0", "PB1", "PB2", "VCC",
];

// DS40002061B, figure 1-1, 28 SPDIP, page 12.
const ATMEGA328P_DIP: [&str; 28] = [
    "PC6", "PD0", "PD1", "PD2", "PD3", "PD4", "VCC", "GND", "PB6", "PB7", "PD5", "PD6", "PD7",
    "PB0", "PB1", "PB2", "PB3", "PB4", "PB5", "AVCC", "AREF", "GND", "PC0", "PC1", "PC2", "PC3",
    "PC4", "PC5",
];

// DS40002061B, figure 1-1, 32 TQFP, page 12.
const ATMEGA328P_TQFP: [&str; 32] = [
    "PD3", "PD4", "GND", "VCC", "GND", "VCC", "PB6", "PB7", "PD5", "PD6", "PD7", "PB0", "PB1",
    "PB2", "PB3", "PB4", "PB5", "AVCC", "ADC6", "AREF", "GND", "ADC7", "PC0", "PC1", "PC2", "PC3",
    "PC4", "PC5", "PC6", "PD0", "PD1", "PD2",
];

#[test]
fn attiny85_pins_match_footprint_pads_in_each_package() -> Result<(), String> {
    check_all_packages("attiny85")
}

#[test]
fn atmega328p_pins_match_footprint_pads_in_each_package() -> Result<(), String> {
    check_all_packages("atmega328p")
}

#[test]
fn attiny85_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("attiny85", "dip8", &ATTINY85)?;
    assert_pinout("attiny85", "soic8", &ATTINY85)
}

#[test]
fn atmega328p_pins_carry_the_datasheet_names_per_package() -> Result<(), String> {
    assert_pinout("atmega328p", "dip28", &ATMEGA328P_DIP)?;
    assert_pinout("atmega328p", "tqfp32", &ATMEGA328P_TQFP)
}

#[test]
fn tqfp32_pads_match_the_shared_qfp_generator() -> Result<(), String> {
    let part = make("atmega328p", "tqfp32")?;
    let params = LandPatternParams {
        name: "tqfp32".into(),
        pitch: 0.8,
        pin_count: 32,
        body_length: 7.0,
        body_width: 7.0,
        row_spacing: 8.5,
        ..LandPatternParams::default()
    };
    let bare = generate_footprint("qfp", LandPatternDensity::Nominal, &params)?;
    assert_eq!(part.footprint.pads.len(), bare.pads.len());
    for pad in &part.footprint.pads {
        let other = bare
            .pads
            .iter()
            .find(|p| p.number == pad.number)
            .ok_or_else(|| format!("generator missing pad {}", pad.number))?;
        assert_eq!(pad.position, other.position, "pad {}", pad.number);
    }
    Ok(())
}

#[test]
fn attiny85_soic8_matches_the_d0008a_land_pattern() -> Result<(), String> {
    let part = make("attiny85", "soic8")?;
    assert_at(&part, "1", -2.7, -1.905)?;
    assert_at(&part, "8", -2.7, 1.905)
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
    match validate_builtin_part(&doc) {
        Err(err) if err.contains("datasheet") => Ok(()),
        other => Err(format!("expected a datasheet error, got {other:?}")),
    }
}