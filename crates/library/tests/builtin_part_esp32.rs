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

const PAD_EPS: f64 = 0.02;

fn pad_center(
    footprint: &pcbcraft_library::FootprintDefinition,
    number: &str,
) -> Result<Point, String> {
    footprint
        .pads
        .iter()
        .find(|pad| pad.number == number)
        .map(|pad| pad.position)
        .ok_or_else(|| format!("footprint is missing pad {number}"))
}

fn pad_center_matches(
    footprint: &pcbcraft_library::FootprintDefinition,
    number: &str,
    want: Point,
) -> Result<(), String> {
    let got = pad_center(footprint, number)?;
    let close = |a: f64, b: f64| (a - b).abs() <= PAD_EPS;
    if close(got.x, want.x) && close(got.y, want.y) {
        Ok(())
    } else {
        Err(format!(
            "pad {number} centre was ({}, {}), want ({}, {})",
            got.x, got.y, want.x, want.y
        ))
    }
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
        Point::new(-9.0, -15.75),
        Point::new(9.0, -9.8),
    )
}

#[test]
fn esp32_s3_mini_1_footprint_marks_the_antenna_keepout() -> Result<(), String> {
    let part = make("esp32-s3-mini-1", "module")?;
    antenna_keepout_matches(
        &part.footprint,
        Point::new(-7.7, -12.8),
        Point::new(7.7, -7.7),
    )
}

#[test]
fn esp32_s3_wroom_1_module_pads_match_the_land_pattern_figure() -> Result<(), String> {
    let part = make("esp32-s3-wroom-1", "module")?;
    pad_center_matches(&part.footprint, "1", Point::new(-8.75, -8.26))?;
    pad_center_matches(&part.footprint, "14", Point::new(-8.75, 8.25))?;
    pad_center_matches(&part.footprint, "15", Point::new(-6.985, 9.5))?;
    pad_center_matches(&part.footprint, "26", Point::new(6.985, 9.5))?;
    pad_center_matches(&part.footprint, "27", Point::new(8.75, 8.25))?;
    pad_center_matches(&part.footprint, "40", Point::new(8.75, -8.26))?;
    Ok(())
}

#[test]
fn esp32_s3_mini_1_module_pads_match_the_land_pattern_figure() -> Result<(), String> {
    let part = make("esp32-s3-mini-1", "module")?;
    pad_center_matches(&part.footprint, "1", Point::new(-7.0, -5.95))?;
    pad_center_matches(&part.footprint, "15", Point::new(-7.0, 5.95))?;
    pad_center_matches(&part.footprint, "16", Point::new(-5.95, 7.0))?;
    pad_center_matches(&part.footprint, "30", Point::new(5.95, 7.0))?;
    pad_center_matches(&part.footprint, "31", Point::new(7.0, 5.95))?;
    pad_center_matches(&part.footprint, "45", Point::new(7.0, -5.95))?;
    pad_center_matches(&part.footprint, "46", Point::new(5.95, -7.0))?;
    pad_center_matches(&part.footprint, "60", Point::new(-5.95, -7.0))?;
    Ok(())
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
