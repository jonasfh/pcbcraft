//! Deterministic validation for cited part documents.
use super::schema::{
    CITED_PART_SCHEMA, CitedIdentity, CitedPackage, CitedPartDocument, CitedPin, DatasheetSource,
    MAX_ID_BYTES, MAX_NAME_BYTES, MAX_PACKAGES, MAX_PINS, MAX_TEXT_BYTES,
};
use std::collections::BTreeSet;

fn err(message: impl Into<String>) -> String {
    message.into()
}

fn bounded_id(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_ID_BYTES || value.contains('\0') {
        return Err(err(format!("{label} must be 1 to {MAX_ID_BYTES} bytes")));
    }
    Ok(())
}

fn bounded_name(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_NAME_BYTES || value.contains('\0') {
        return Err(err(format!("{label} must be 1 to {MAX_NAME_BYTES} bytes")));
    }
    Ok(())
}

fn bounded_text(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_TEXT_BYTES || value.contains('\0') {
        return Err(err(format!("{label} must be 1 to {MAX_TEXT_BYTES} bytes")));
    }
    Ok(())
}

fn validate_datasheet(ds: &DatasheetSource) -> Result<(), String> {
    bounded_text("datasheet.url", &ds.url)?;
    bounded_text("datasheet.edition", &ds.edition)?;
    bounded_text("datasheet.fetched", &ds.fetched)?;
    if ds.fetched.len() != 10 || !ds.fetched.as_bytes().get(4).is_some_and(|b| *b == b'-') {
        return Err(err("datasheet.fetched must be an ISO date YYYY-MM-DD"));
    }
    Ok(())
}

fn validate_identity(part: &CitedIdentity) -> Result<(), String> {
    bounded_id("part.id", &part.id)?;
    bounded_name("part.manufacturer", &part.manufacturer)?;
    bounded_name("part.mpn", &part.mpn)?;
    Ok(())
}

fn validate_package(pkg: &CitedPackage) -> Result<(), String> {
    bounded_id("package.id", &pkg.id)?;
    bounded_name("package.name", &pkg.name)?;
    bounded_id("package.land_pattern_family", &pkg.land_pattern_family)?;
    if !pkg.pitch_mm.is_finite() || pkg.pitch_mm <= 0.0 {
        return Err(err("package.pitch_mm must be finite and positive"));
    }
    if !pkg.body_length_mm.is_finite() || pkg.body_length_mm <= 0.0 {
        return Err(err("package.body_length_mm must be finite and positive"));
    }
    if !pkg.body_width_mm.is_finite() || pkg.body_width_mm <= 0.0 {
        return Err(err("package.body_width_mm must be finite and positive"));
    }
    if pkg.pin_count < 2 || pkg.pin_count > 256 {
        return Err(err("package.pin_count must be 2 to 256"));
    }
    if pkg.thermal_size_mm < 0.0 || !pkg.thermal_size_mm.is_finite() {
        return Err(err("package.thermal_size_mm must be zero or positive"));
    }
    Ok(())
}

fn validate_pin(pin: &CitedPin) -> Result<(), String> {
    if pin.number.is_empty() || pin.number.len() > 16 {
        return Err(err("pin.number must be 1 to 16 bytes"));
    }
    bounded_name("pin.name", &pin.name)?;
    Ok(())
}

/// Validate a parsed cited part document.
pub fn validate_cited_part(doc: &CitedPartDocument) -> Result<(), String> {
    if doc.schema != CITED_PART_SCHEMA {
        return Err(err(format!(
            "schema must be {CITED_PART_SCHEMA}, not {}",
            doc.schema
        )));
    }
    validate_datasheet(&doc.datasheet)?;
    validate_identity(&doc.part)?;
    if doc.package.is_empty() || doc.package.len() > MAX_PACKAGES {
        return Err(err("package must hold 1 to 16 variants"));
    }
    let mut package_ids = BTreeSet::new();
    for pkg in &doc.package {
        if !package_ids.insert(pkg.id.as_str()) {
            return Err(err(format!("duplicate package id {}", pkg.id)));
        }
        validate_package(pkg)?;
    }
    if doc.pin.is_empty() || doc.pin.len() > MAX_PINS {
        return Err(err(format!("pin must hold 1 to {MAX_PINS} rows")));
    }
    let mut pin_numbers = BTreeSet::new();
    for pin in &doc.pin {
        if !pin_numbers.insert(pin.number.as_str()) {
            return Err(err(format!("duplicate pin number {}", pin.number)));
        }
        validate_pin(pin)?;
    }
    Ok(())
}
