//! Build symbol and footprint for one cited package variant.
use super::parse::{BuiltinPackageRecord, BuiltinPartDocument};
use crate::footprint_generate::{LandPatternDensity, LandPatternParams, generate_footprint};
use crate::pin_kind::pin_electrical_type_for_kind;
use crate::pin_pad_map::{auto_fill, validate_pin_pad_map};
use crate::{Graphic, SymbolDefinition, SymbolPin, UnitGraphic};
use pcbcraft_geom::Point;

/// Footprint, symbol and names for one placed builtin part.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBuiltinPart {
    /// Manufacturer part number from the cited file.
    pub mpn: String,
    /// Label of the package variant that was generated.
    pub package_label: String,
    /// Footprint for the chosen package.
    pub footprint: crate::FootprintDefinition,
    /// Symbol with pins mapped to the footprint.
    pub symbol: SymbolDefinition,
    /// Datasheet URL from the part file.
    pub datasheet_url: String,
    /// Datasheet edition string from the part file.
    pub datasheet_edition: String,
}

/// Generate one package variant of a cited part.
pub fn generate_builtin_part(
    doc: &BuiltinPartDocument,
    package_id: &str,
) -> Result<GeneratedBuiltinPart, String> {
    let pkg = doc
        .package
        .iter()
        .find(|p| p.id == package_id)
        .ok_or_else(|| format!("unknown package {package_id}"))?;
    let footprint_name = footprint_name_for(&doc.part.mpn, pkg);
    let params = land_pattern_params(&footprint_name, pkg)?;
    let footprint = generate_footprint(
        &pkg.land_pattern_family,
        LandPatternDensity::Nominal,
        &params,
    )?;
    let symbol = symbol_for(
        &doc.part.mpn,
        &footprint_name,
        &doc.part.reference_prefix,
        pkg,
    )?;
    let map = auto_fill(&symbol, &footprint);
    let findings = validate_pin_pad_map(&symbol, &footprint, &map);
    if !findings.is_empty() {
        return Err(format!(
            "pin to pad check failed for {} {}: {:?}",
            doc.part.mpn, pkg.label, findings
        ));
    }
    symbol
        .validate()
        .map_err(|e| format!("symbol validate: {e}"))?;
    Ok(GeneratedBuiltinPart {
        mpn: doc.part.mpn.clone(),
        package_label: pkg.label.clone(),
        footprint,
        symbol,
        datasheet_url: doc.datasheet.url.clone(),
        datasheet_edition: doc.datasheet.edition.clone(),
    })
}

fn footprint_name_for(mpn: &str, pkg: &BuiltinPackageRecord) -> String {
    let slug = pkg.id.replace('_', "-");
    format!("{mpn}_{slug}")
}

fn land_pattern_params(
    name: &str,
    pkg: &BuiltinPackageRecord,
) -> Result<LandPatternParams, String> {
    Ok(LandPatternParams {
        name: name.to_owned(),
        description: String::new(),
        keywords: String::new(),
        pitch: pkg.pitch_mm,
        pin_count: pkg.pin_count,
        body_length: pkg.body_length_mm,
        body_width: pkg.body_width_mm,
        row_spacing: pkg.row_spacing_mm,
        lead_width: 0.0,
        lead_diameter: 0.0,
        grid_rows: 0,
        grid_cols: 0,
        thermal_size: 0.0,
    })
}

fn symbol_for(
    mpn: &str,
    footprint_name: &str,
    reference_prefix: &str,
    pkg: &BuiltinPackageRecord,
) -> Result<SymbolDefinition, String> {
    const GRID: f64 = 2.54;
    const HALF_WIDTH: f64 = 12.7;
    let count = pkg.pin.len();
    let left = count.div_ceil(2);
    let right = count - left;
    let rows = left.max(1);
    let mut pins = Vec::with_capacity(count);
    for (i, record) in pkg.pin.iter().take(left).enumerate() {
        pins.push(symbol_pin(
            record,
            -(HALF_WIDTH + GRID),
            i as f64 * GRID,
            0.0,
        ));
    }
    for (i, record) in pkg.pin.iter().skip(left).take(right).enumerate() {
        pins.push(symbol_pin(
            record,
            HALF_WIDTH + GRID,
            i as f64 * GRID,
            180.0,
        ));
    }
    let prefix = if reference_prefix.trim().is_empty() {
        "U"
    } else {
        reference_prefix.trim()
    };
    let graphics = vec![UnitGraphic {
        unit: 1,
        body_style: 1,
        primitive: Graphic::Rectangle {
            start: Point::new(-HALF_WIDTH, -GRID),
            end: Point::new(HALF_WIDTH, rows as f64 * GRID),
            width: 0.254,
            fill: "background".into(),
            layer: String::new(),
        },
    }];
    Ok(SymbolDefinition {
        name: mpn.to_owned(),
        reference: prefix.to_owned(),
        value: mpn.to_owned(),
        description: String::new(),
        keywords: String::new(),
        footprint: footprint_name.to_owned(),
        set: String::new(),
        pins,
        graphics,
        extends: None,
        raw_source: String::new(),
        unsupported: Vec::new(),
        retained: Vec::new(),
    })
}

fn symbol_pin(record: &super::parse::BuiltinPinRecord, x: f64, y: f64, angle: f64) -> SymbolPin {
    SymbolPin {
        number: record.number.clone(),
        name: record.name.clone(),
        position: Point::new(x, y),
        angle,
        length: 2.54,
        electrical_type: pin_electrical_type_for_kind(record.kind).to_owned(),
        unit: 1,
        body_style: 1,
        graphical_style: "line".into(),
        visible: true,
    }
}
