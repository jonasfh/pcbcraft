//! Build symbol, footprint and pin map from a cited part document.
//!
//! # Rules
//! - Footprints come from `generate_footprint` using cited dimensions.
//! - Symbol pins match footprint pad numbers; names and kinds come from the file.
//!
//! # Dependencies
//! - crates/library/src/footprint_generate.rs
//! - crates/library/src/online_import.rs
//! - crates/library/src/pin_pad_map.rs
use super::schema::{CitedPackage, CitedPartDocument, CitedPin};
use crate::footprint_generate::{LandPatternDensity, LandPatternParams, generate_footprint};
use crate::online_import::generic_symbol_for;
use crate::pin_pad_map::{PadRole, PinPadMap, auto_fill};
use crate::{FootprintDefinition, SymbolDefinition};

/// Generated symbol, footprint and suggested part number for one package choice.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedCitedPart {
    /// Manufacturer part number used when placing the part.
    pub part_number: String,
    /// Land pattern generated from cited dimensions.
    pub footprint: FootprintDefinition,
    /// Symbol with pin names and kinds from the cited file.
    pub symbol: SymbolDefinition,
}

fn find_package<'a>(
    doc: &'a CitedPartDocument,
    package_id: &str,
) -> Result<&'a CitedPackage, String> {
    doc.package
        .iter()
        .find(|p| p.id == package_id)
        .ok_or_else(|| format!("unknown package {package_id}"))
}

fn apply_pin_fields(symbol: &mut SymbolDefinition, pins: &[CitedPin]) {
    for sp in &mut symbol.pins {
        let Some(cp) = pins.iter().find(|p| p.number == sp.number) else {
            continue;
        };
        sp.name.clone_from(&cp.name);
        sp.electrical_type = cp.kind.as_str().to_owned();
    }
}

/// Build the pin pad map for validation, marking exposed pads as thermal.
pub fn pin_pad_map_for(symbol: &SymbolDefinition, footprint: &FootprintDefinition) -> PinPadMap {
    let mut map = auto_fill(symbol, footprint);
    let labels = crate::pin_pad_map::footprint_pad_labels(footprint);
    for (pad, label) in footprint.pads.iter().zip(labels.iter()) {
        if pad.number == "EP" {
            map.set_pad_role(label, PadRole::Thermal);
        }
    }
    map
}

/// Generate footprint and symbol for one package variant.
pub fn generate_cited_part(
    doc: &CitedPartDocument,
    package_id: &str,
) -> Result<GeneratedCitedPart, String> {
    let pkg = find_package(doc, package_id)?;
    let footprint_name = format!("{}-{}", doc.part.mpn, pkg.id);
    let params = LandPatternParams {
        name: footprint_name.clone(),
        description: format!(
            "{} {}, cited land pattern from {}",
            doc.part.manufacturer, doc.part.mpn, doc.datasheet.edition
        ),
        keywords: doc.part.id.clone(),
        pitch: pkg.pitch_mm,
        pin_count: pkg.pin_count,
        body_length: pkg.body_length_mm,
        body_width: pkg.body_width_mm,
        row_spacing: 0.0,
        lead_width: 0.0,
        lead_diameter: 0.0,
        grid_rows: 0,
        grid_cols: 0,
        thermal_size: pkg.thermal_size_mm,
    };
    let footprint = generate_footprint(
        &pkg.land_pattern_family,
        LandPatternDensity::Nominal,
        &params,
    )?;
    let mut symbol = generic_symbol_for(&footprint).map_err(|e| e.to_string())?;
    apply_pin_fields(&mut symbol, &doc.pin);
    symbol.name.clone_from(&footprint_name);
    symbol.value.clone_from(&doc.part.mpn);
    symbol.reference = "U".into();
    symbol.footprint.clone_from(&footprint.name);
    symbol.description = format!("{} {}", doc.part.manufacturer, doc.part.mpn);
    Ok(GeneratedCitedPart {
        part_number: doc.part.mpn.clone(),
        footprint,
        symbol,
    })
}

/// Returns true when every cited pin has a matching footprint pad and the map validates.
pub fn cited_part_pin_pad_valid(doc: &CitedPartDocument, package_id: &str) -> Result<(), String> {
    let generated = generate_cited_part(doc, package_id)?;
    let pad_numbers: std::collections::BTreeSet<_> = generated
        .footprint
        .pads
        .iter()
        .map(|p| p.number.as_str())
        .collect();
    for pin in &doc.pin {
        if !pad_numbers.contains(pin.number.as_str()) {
            return Err(format!(
                "pin {} has no pad on package {package_id}",
                pin.number
            ));
        }
    }
    let map = pin_pad_map_for(&generated.symbol, &generated.footprint);
    let findings =
        crate::pin_pad_map::validate_pin_pad_map(&generated.symbol, &generated.footprint, &map);
    if findings.is_empty() {
        Ok(())
    } else {
        Err(findings
            .into_iter()
            .map(|f| f.message)
            .collect::<Vec<_>>()
            .join("; "))
    }
}
