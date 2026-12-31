//! ESP32-S3-MINI-1 body offset, exposed pad and antenna keep-out vs Figure 11-1 page 45.

#[path = "esp32_pin_consts/mini.rs"]
mod mini;

use mini::{
    MINI_ANTENNA_ZONE_MM, MINI_BODY_BOTTOM_Y_MM, MINI_BODY_LENGTH_MM, MINI_BODY_OFFSET_Y_MM,
    MINI_BODY_TOP_Y_MM, MINI_BODY_WIDTH_MM, MINI_EXPOSED_LENGTH_MM, MINI_EXPOSED_WIDTH_MM,
    MINI_KEEPOUT_X_MAX_MM, MINI_KEEPOUT_X_MIN_MM, MINI_KEEPOUT_Y_MAX_MM, MINI_KEEPOUT_Y_MIN_MM,
    MINI_LAND_DRAWING,
};
use pcbcraft_geom::Point;
use pcbcraft_library::{Graphic, generate_builtin_part, parse_part_file};

const FIXTURE: &str = include_str!("../data/parts/esp32-s3-mini-1.toml");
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

fn antenna_keepout(
    footprint: &pcbcraft_library::FootprintDefinition,
) -> Result<(Point, Point), String> {
    let want_start = Point::new(MINI_KEEPOUT_X_MIN_MM, MINI_KEEPOUT_Y_MIN_MM);
    let want_end = Point::new(MINI_KEEPOUT_X_MAX_MM, MINI_KEEPOUT_Y_MAX_MM);
    for graphic in &footprint.graphics {
        if let Graphic::Rectangle {
            start, end, layer, ..
        } = graphic
            && layer == "pcbcraft.courtyard"
            && *start == want_start
            && *end == want_end
        {
            return Ok((*start, *end));
        }
    }
    Err("footprint is missing the antenna keep-out rectangle".into())
}

#[test]
fn mini_1_part_file_geometry_matches_the_land_pattern_figure() -> Result<(), String> {
    let file = parse_part_file(FIXTURE)?;
    let pkg = file
        .package
        .iter()
        .find(|pkg| pkg.id == "module")
        .ok_or("missing module package")?;
    assert_eq!(pkg.drawing, MINI_LAND_DRAWING);
    assert_eq!(pkg.body_length_mm, MINI_BODY_LENGTH_MM);
    assert_eq!(pkg.body_width_mm, MINI_BODY_WIDTH_MM);
    assert_eq!(pkg.body_offset_y_mm, MINI_BODY_OFFSET_Y_MM);
    let ko = pkg
        .antenna_keepout
        .as_ref()
        .ok_or("part file must cite antenna keep-out")?;
    assert_eq!(ko.drawing, MINI_LAND_DRAWING);
    assert!(
        (MINI_KEEPOUT_Y_MAX_MM - MINI_KEEPOUT_Y_MIN_MM - MINI_ANTENNA_ZONE_MM).abs() < 1e-6,
        "antenna zone depth should match the figure"
    );
    Ok(())
}

#[test]
fn mini_1_exposed_pad_sits_at_the_land_pattern_origin() -> Result<(), String> {
    let file = parse_part_file(FIXTURE)?;
    let part = generate_builtin_part(&file, "module")?;
    pad_center_matches(&part.footprint, "41", Point::new(0.0, 0.0))?;
    let pad = part
        .footprint
        .pads
        .iter()
        .find(|pad| pad.number == "41")
        .ok_or("missing exposed pad")?;
    let close = |a: f64, b: f64| (a - b).abs() <= PAD_EPS;
    if !close(pad.size.x, MINI_EXPOSED_WIDTH_MM) || !close(pad.size.y, MINI_EXPOSED_LENGTH_MM) {
        return Err(format!(
            "exposed pad size was ({}, {}), want ({}, {}) per {MINI_LAND_DRAWING}",
            pad.size.x, pad.size.y, MINI_EXPOSED_WIDTH_MM, MINI_EXPOSED_LENGTH_MM
        ));
    }
    Ok(())
}

#[test]
fn mini_1_antenna_keepout_matches_the_land_pattern_figure() -> Result<(), String> {
    let file = parse_part_file(FIXTURE)?;
    let pkg = file
        .package
        .iter()
        .find(|pkg| pkg.id == "module")
        .ok_or("missing module package")?;
    let ko = pkg
        .antenna_keepout
        .as_ref()
        .ok_or("part file must cite antenna keep-out")?;
    assert_eq!(ko.drawing, MINI_LAND_DRAWING);
    assert_eq!(ko.x_min_mm, MINI_KEEPOUT_X_MIN_MM);
    assert_eq!(ko.x_max_mm, MINI_KEEPOUT_X_MAX_MM);
    assert_eq!(ko.y_min_mm, MINI_KEEPOUT_Y_MIN_MM);
    assert_eq!(ko.y_max_mm, MINI_KEEPOUT_Y_MAX_MM);

    let part = generate_builtin_part(&file, "module")?;
    let (start, end) = antenna_keepout(&part.footprint)?;
    let want_start = Point::new(MINI_KEEPOUT_X_MIN_MM, MINI_KEEPOUT_Y_MIN_MM);
    let want_end = Point::new(MINI_KEEPOUT_X_MAX_MM, MINI_KEEPOUT_Y_MAX_MM);
    if start != want_start || end != want_end {
        return Err(format!(
            "keep-out runs from {start:?} to {end:?}, want {want_start:?} to {want_end:?}"
        ));
    }
    Ok(())
}

#[test]
fn mini_1_body_outline_lines_up_with_the_keepout_and_offset() -> Result<(), String> {
    const EPS: f64 = 1e-6;
    let file = parse_part_file(FIXTURE)?;
    let part = generate_builtin_part(&file, "module")?;
    let fab: Vec<_> = part
        .footprint
        .graphics
        .iter()
        .filter_map(|g| match g {
            Graphic::Rectangle {
                start, end, layer, ..
            } if layer == "F.Fab" => Some((*start, *end)),
            _ => None,
        })
        .collect();
    let [(body_min, body_max)] = fab.as_slice() else {
        return Err(format!("expected one fab rectangle, got {fab:?}"));
    };
    let top = MINI_BODY_TOP_Y_MM;
    let bottom = MINI_BODY_BOTTOM_Y_MM;
    if (body_min.y - top).abs() > EPS || (body_max.y - bottom).abs() > EPS {
        return Err(format!(
            "body runs from {} to {}, want {top} to {bottom} on {MINI_LAND_DRAWING}",
            body_min.y, body_max.y
        ));
    }
    let (ko_min, ko_max) = antenna_keepout(&part.footprint)?;
    if (ko_min.y - top).abs() > EPS {
        return Err("keep-out top should meet the shifted body outline".into());
    }
    if (ko_max.y - MINI_KEEPOUT_Y_MAX_MM).abs() > EPS {
        return Err("keep-out bottom should match the land-pattern figure".into());
    }
    Ok(())
}
