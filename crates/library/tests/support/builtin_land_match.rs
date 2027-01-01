//! Shared land-pattern checks for built-in part integration tests.
use pcbcraft_library::{GeneratedBuiltinPart, LandPattern, LandStyle, PackageVariant};

pub const TOL: f64 = 0.001;

pub fn assert_at(part: &GeneratedBuiltinPart, number: &str, x: f64, y: f64) -> Result<(), String> {
    let pad = part
        .footprint
        .pads
        .iter()
        .find(|p| p.number == number)
        .ok_or_else(|| format!("no pad {number}"))?;
    let got = pad.position;
    assert!(
        (got.x - x).abs() < TOL && (got.y - y).abs() < TOL,
        "{} pad {number} at {got:?}, wanted {x}, {y}",
        part.footprint.name
    );
    Ok(())
}

pub fn assert_size(
    part: &GeneratedBuiltinPart,
    number: &str,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let pad = part
        .footprint
        .pads
        .iter()
        .find(|p| p.number == number)
        .ok_or_else(|| format!("no pad {number}"))?;
    let got = pad.size;
    assert!(
        (got.x - x).abs() < TOL && (got.y - y).abs() < TOL,
        "{} pad {number} size {got:?}, wanted {x}, {y}",
        part.footprint.name
    );
    Ok(())
}

/// Through-hole DIP row spacing from Microchip C04-018B, used on TI P package drawings.
pub fn assert_dip_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 2.54).abs() < TOL, "DIP pitch");
    assert!((land.span_mm - 7.62).abs() < TOL, "DIP row span");
    assert!((land.pad_width_mm - 1.6).abs() < TOL, "DIP pad width");
    assert!((land.drill_mm - 0.8).abs() < TOL, "DIP drill");
    Ok(())
}

/// Gull-wing SOIC land from TI D0008A and Microchip C04-2057A at 1.27 mm pitch.
pub fn assert_soic_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 1.27).abs() < TOL, "SOIC pitch");
    assert!((land.span_mm - 5.4).abs() < TOL, "SOIC row span");
    assert!((land.pad_width_mm - 0.6).abs() < TOL, "SOIC pad width");
    assert!((land.pad_length_mm - 1.55).abs() < TOL, "SOIC pad length");
    Ok(())
}

/// Wide-body SOIC land from Microchip C04-2051A and C04-2052A at 1.27 mm pitch.
pub fn assert_soic_wide_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 1.27).abs() < TOL, "wide SOIC pitch");
    assert!((land.span_mm - 9.33).abs() < TOL, "wide SOIC row span");
    assert!((land.pad_width_mm - 0.6).abs() < TOL, "wide SOIC pad width");
    assert!(
        (land.pad_length_mm - 1.67).abs() < TOL,
        "wide SOIC pad length"
    );
    Ok(())
}

/// TO-220 through-hole land from TI NDE0003B and KCS0003B board layouts.
pub fn assert_to220_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 2.54).abs() < TOL, "TO-220 pitch");
    assert!((land.pad_width_mm - 1.7).abs() < TOL, "TO-220 pad width");
    assert!((land.drill_mm - 1.2).abs() < TOL, "TO-220 drill");
    Ok(())
}

/// SOT-223 land from TI DCY0004A board layout 4214843/C.
pub fn assert_sot223_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 2.3).abs() < TOL, "SOT-223 pitch");
    assert!((land.span_mm - 5.8).abs() < TOL, "SOT-223 row span");
    assert!((land.pad_width_mm - 0.95).abs() < TOL, "SOT-223 pad width");
    assert!(
        (land.pad_length_mm - 2.15).abs() < TOL,
        "SOT-223 pad length"
    );
    assert!((land.tab_width_mm - 3.25).abs() < TOL, "SOT-223 tab width");
    assert!(
        (land.tab_length_mm - 2.15).abs() < TOL,
        "SOT-223 tab length"
    );
    Ok(())
}

/// SOT-25 land from the AP2112 suggested pad layout, page 14.
pub fn assert_sot25_land_params(land: &LandPattern) -> Result<(), String> {
    assert!((land.pitch_mm - 0.95).abs() < TOL, "SOT-25 pitch");
    assert!((land.span_mm - 2.4).abs() < TOL, "SOT-25 row span");
    assert!((land.pad_width_mm - 0.55).abs() < TOL, "SOT-25 pad width");
    assert!((land.pad_length_mm - 0.8).abs() < TOL, "SOT-25 pad length");
    Ok(())
}

fn assert_dip8_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -3.81, -3.81)?;
    assert_at(part, "4", -3.81, 3.81)?;
    assert_at(part, "5", 3.81, 3.81)?;
    assert_at(part, "8", 3.81, -3.81)?;
    assert_size(part, "1", 1.6, 1.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_dip18_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -3.81, -10.16)?;
    assert_at(part, "9", -3.81, 10.16)?;
    assert_at(part, "10", 3.81, 10.16)?;
    assert_at(part, "18", 3.81, -10.16)?;
    assert_size(part, "1", 1.6, 1.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_dip28_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -3.81, -16.51)?;
    assert_at(part, "14", -3.81, 16.51)?;
    assert_at(part, "15", 3.81, 16.51)?;
    assert_at(part, "28", 3.81, -16.51)?;
    assert_size(part, "1", 1.6, 1.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_soic8_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -2.7, -1.905)?;
    assert_at(part, "4", -2.7, 1.905)?;
    assert_at(part, "5", 2.7, 1.905)?;
    assert_at(part, "8", 2.7, -1.905)?;
    assert_size(part, "1", 1.55, 0.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_soic18_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -4.665, -10.16)?;
    assert_at(part, "9", -4.665, 10.16)?;
    assert_at(part, "10", 4.665, 10.16)?;
    assert_at(part, "18", 4.665, -10.16)?;
    assert_size(part, "1", 1.67, 0.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_soic28_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -4.665, -16.51)?;
    assert_at(part, "14", -4.665, 16.51)?;
    assert_at(part, "15", 4.665, 16.51)?;
    assert_at(part, "28", 4.665, -16.51)?;
    assert_size(part, "1", 1.67, 0.6)?;
    let _ = drawing;
    Ok(())
}

fn assert_to220_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -2.54, 0.0)?;
    assert_at(part, "2", 0.0, 0.0)?;
    assert_at(part, "3", 2.54, 0.0)?;
    assert_size(part, "1", 1.7, 1.7)?;
    let _ = drawing;
    Ok(())
}

fn assert_sot223_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -2.9, -2.3)?;
    assert_at(part, "2", -2.9, 0.0)?;
    assert_at(part, "3", -2.9, 2.3)?;
    assert_at(part, "4", 2.9, 0.0)?;
    assert_size(part, "1", 2.15, 0.95)?;
    assert_size(part, "4", 2.15, 3.25)?;
    let _ = drawing;
    Ok(())
}

fn assert_sot25_footprint(part: &GeneratedBuiltinPart, drawing: &str) -> Result<(), String> {
    assert_at(part, "1", -1.2, -0.95)?;
    assert_at(part, "2", -1.2, 0.0)?;
    assert_at(part, "3", -1.2, 0.95)?;
    assert_at(part, "4", 1.2, 0.95)?;
    assert_at(part, "5", 1.2, -0.95)?;
    assert_size(part, "1", 0.8, 0.55)?;
    let _ = drawing;
    Ok(())
}

/// Check land table values and generated pad geometry against the cited package drawing.
pub fn assert_land_matches_drawing(
    part_id: &str,
    pkg: &PackageVariant,
    part: &GeneratedBuiltinPart,
) -> Result<(), String> {
    let drawing = pkg.drawing.trim();
    if drawing.is_empty() {
        return Err(format!("{part_id} {} must cite a package drawing", pkg.id));
    }
    match pkg.land.style {
        LandStyle::Dip => assert_dip_land_params(&pkg.land)?,
        LandStyle::Dual if pkg.pin_count <= 8 => assert_soic_land_params(&pkg.land)?,
        LandStyle::Dual => assert_soic_wide_land_params(&pkg.land)?,
        LandStyle::Single => assert_to220_land_params(&pkg.land)?,
        LandStyle::Sot223 => assert_sot223_land_params(&pkg.land)?,
        LandStyle::Sot25 => assert_sot25_land_params(&pkg.land)?,
        other => {
            return Err(format!(
                "{part_id} {} uses unexpected land style {:?}",
                pkg.id, other
            ));
        }
    }
    match pkg.id.as_str() {
        "dip8" => assert_dip8_footprint(part, drawing),
        "dip18" => assert_dip18_footprint(part, drawing),
        "dip28" => assert_dip28_footprint(part, drawing),
        "soic8" => assert_soic8_footprint(part, drawing),
        "soic18" => assert_soic18_footprint(part, drawing),
        "soic28" => assert_soic28_footprint(part, drawing),
        "to220" => assert_to220_footprint(part, drawing),
        "sot223" => assert_sot223_footprint(part, drawing),
        "sot235" => assert_sot25_footprint(part, drawing),
        id => Err(format!("{part_id} has unchecked package {id}")),
    }
}
