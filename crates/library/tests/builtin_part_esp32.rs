//! Pin tables and pad layouts of the built-in Espressif parts, typed from the datasheets.
mod esp32_pin_consts;

use esp32_pin_consts::{
    ESP32_C3_QFN32, ESP32_QFN48_5MM, ESP32_QFN48_6MM, ESP32_S3_MINI_1_MODULE, ESP32_S3_QFN56,
    ESP32_S3_WROOM_1_MODULE,
};
use pcbcraft_geom::Point;
use pcbcraft_library::{
    GeneratedBuiltinPart, Graphic, auto_fill, check_footprint, generate_builtin_part, load_builtin,
    parse_part_file, validate_pin_pad_map,
};

fn make(id: &str, package: &str) -> Result<GeneratedBuiltinPart, String> {
    generate_builtin_part(&load_builtin(id)?, package)
}

fn assert_pinout(id: &str, package: &str, names: &str) -> Result<(), String> {
    let part = make(id, package)?;
    let got: Vec<String> = part
        .symbol
        .pins
        .iter()
        .map(|p| format!("{}={}", p.number, p.name))
        .collect();
    let want: Vec<String> = names
        .split_whitespace()
        .enumerate()
        .map(|(i, name)| format!("{}={name}", i + 1))
        .collect();
    assert_eq!(got, want, "{id} {package}");
    let map = auto_fill(&part.symbol, &part.footprint);
    let findings = validate_pin_pad_map(&part.symbol, &part.footprint, &map);
    assert!(findings.is_empty(), "{id} {package}: {findings:?}");
    Ok(())
}

#[test]
fn esp32_c3_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("esp32-c3", "qfn32", ESP32_C3_QFN32)
}

#[test]
fn esp32_s3_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("esp32-s3", "qfn56", ESP32_S3_QFN56)
}

#[test]
fn esp32_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("esp32", "qfn48_5mm", ESP32_QFN48_5MM)?;
    assert_pinout("esp32", "qfn48_6mm", ESP32_QFN48_6MM)
}

#[test]
fn esp32_s3_wroom_1_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("esp32-s3-wroom-1", "module", ESP32_S3_WROOM_1_MODULE)
}

#[test]
fn esp32_s3_mini_1_pins_carry_the_datasheet_names() -> Result<(), String> {
    assert_pinout("esp32-s3-mini-1", "module", ESP32_S3_MINI_1_MODULE)
}

fn antenna_keepout_matches(
    footprint: &pcbcraft_library::FootprintDefinition,
    start: Point,
    end: Point,
) -> Result<(), String> {
    let matches = footprint.graphics.iter().any(|graphic| {
        matches!(
            graphic,
            Graphic::Rectangle {
                start: got_start,
                end: got_end,
                layer,
                ..
            } if layer == "pcbcraft.courtyard"
                && *got_start == start
                && *got_end == end
        )
    });
    if matches {
        Ok(())
    } else {
        Err("module footprint is missing the cited antenna keep-out rectangle".into())
    }
}

#[test]
fn esp32_s3_wroom_1_footprint_marks_the_antenna_keepout() -> Result<(), String> {
    let part = make("esp32-s3-wroom-1", "module")?;
    antenna_keepout_matches(
        &part.footprint,
        Point::new(-9.0, -18.75),
        Point::new(9.0, -12.75),
    )
}

#[test]
fn esp32_s3_mini_1_footprint_marks_the_antenna_keepout() -> Result<(), String> {
    let part = make("esp32-s3-mini-1", "module")?;
    antenna_keepout_matches(
        &part.footprint,
        Point::new(-7.7, -16.74),
        Point::new(7.7, -10.25),
    )
}

#[test]
fn esp32_builtin_packages_do_not_short_adjacent_pads() -> Result<(), String> {
    let packages = [
        ("esp32-c3", "qfn32"),
        ("esp32-s3", "qfn56"),
        ("esp32", "qfn48_5mm"),
        ("esp32", "qfn48_6mm"),
        ("esp32-s3-wroom-1", "module"),
        ("esp32-s3-mini-1", "module"),
    ];
    for (id, package) in packages {
        let part = make(id, package)?;
        let overlaps = check_footprint(&part.footprint)
            .into_iter()
            .filter(|finding| finding.code == "lib_pad_overlap")
            .collect::<Vec<_>>();
        assert!(
            overlaps.is_empty(),
            "{id} {package} has overlapping pads: {overlaps:?}"
        );
    }
    Ok(())
}

#[test]
fn an_esp32_part_file_without_a_datasheet_url_is_refused() -> Result<(), String> {
    let text = include_str!("../data/parts/esp32-c3.toml").replace(
        "url = \"https://www.espressif.com/sites/default/files/documentation/esp32-c3_datasheet_en.pdf\"",
        "url = \"\"",
    );
    let Err(said) = parse_part_file(&text) else {
        return Err("empty datasheet url must be refused".into());
    };
    assert!(said.contains("datasheet url"), "message names url");
    Ok(())
}
