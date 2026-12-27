//! Deserialize and validate cited built-in part TOML.
//!
//! # Rules
//! - `schema` must be 1.
//! - Datasheet `url` and `revision` are required.
//! - Each package must list every pin on that variant.
//!
//! # Dependencies
//! - crates/library/src/pin_kind.rs (`PinKind`)
use crate::pin_kind::PinKind;
use serde::Deserialize;

/// Top-level cited part file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartFile {
    /// File format version; must be 1.
    pub schema: u32,
    /// Datasheet citation required on every cited part.
    pub datasheet: DatasheetProvenance,
    /// Identity and catalog fields for the family.
    pub part: PartMeta,
    /// Optional electrical limits when cited in the datasheet.
    #[serde(default)]
    pub limits: PartLimitsToml,
    /// Package variants, each with its own pin list.
    pub package: Vec<PackageVariant>,
}

/// Datasheet citation on the part.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasheetProvenance {
    /// Public datasheet URL for the part family.
    pub url: String,
    /// Datasheet revision or document id string.
    pub revision: String,
    /// ISO date when the file was retrieved for citation.
    pub retrieved: String,
}

/// Identity row for the part family.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartMeta {
    /// Stable id shared with the catalog and filenames.
    pub id: String,
    /// Manufacturer name shown in the library.
    pub manufacturer: String,
    /// Manufacturer part number for the family.
    pub mpn: String,
    /// Short description for search.
    #[serde(default)]
    pub description: String,
    /// Extra search keywords from the cited file.
    #[serde(default)]
    pub keywords: String,
    /// Library dock kind filter (`ic_mcu`, `ic_regulator`, and similar).
    #[serde(default = "default_dock_category")]
    pub dock_category: String,
}

fn default_dock_category() -> String {
    "ic_mcu".into()
}

/// Optional cited electrical limits (strings stay empty when unknown).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartLimitsToml {
    /// Minimum supply voltage when cited.
    #[serde(default)]
    pub vdd_min: String,
    /// Maximum supply voltage when cited.
    #[serde(default)]
    pub vdd_max: String,
    /// Minimum input high level when cited.
    #[serde(default)]
    pub vih_min: String,
    /// Maximum input low level when cited.
    #[serde(default)]
    pub vil_max: String,
}

/// One package choice with its own pin list.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageVariant {
    /// Stable id for this variant within the part file.
    pub id: String,
    /// Label shown when picking a package.
    pub label: String,
    /// IPC land pattern family name passed to `generate_footprint`.
    pub land_pattern_family: String,
    /// Pad pitch in millimetres.
    pub pitch_mm: f64,
    /// Number of pins on this package.
    pub pin_count: u32,
    /// Row spacing for dual-row packages, in millimetres.
    #[serde(default)]
    pub row_spacing_mm: f64,
    /// Nominal body length for the land pattern calculator.
    #[serde(default)]
    pub body_length_mm: f64,
    /// Nominal body width for the land pattern calculator.
    #[serde(default)]
    pub body_width_mm: f64,
    /// Nominal lead width for the land pattern calculator.
    #[serde(default)]
    pub lead_width_mm: f64,
    /// Nominal lead diameter for round leads, in millimetres.
    #[serde(default)]
    pub lead_diameter_mm: f64,
    /// Pin names and kinds for this variant only.
    pub pin: Vec<PackagePin>,
}

/// One pin on a package variant.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackagePin {
    /// Pad number matching the generated footprint.
    pub number: String,
    /// Pin name placed on the symbol.
    pub name: String,
    /// Electrical kind used when filling symbol pin types.
    pub kind: PinKind,
    /// Optional datasheet page reference for the pin.
    #[serde(default)]
    pub datasheet_page: String,
}

fn bad(message: impl Into<String>) -> String {
    message.into()
}

/// Parse TOML and run structural validation.
pub fn parse_part_file(text: &str) -> Result<PartFile, String> {
    let file: PartFile = toml::from_str(text).map_err(|e| bad(format!("part file TOML: {e}")))?;
    validate_part_file(&file)?;
    Ok(file)
}

/// Refuse invalid or incomplete cited part files.
pub fn validate_part_file(file: &PartFile) -> Result<(), String> {
    if file.schema != 1 {
        return Err(bad("part file schema must be 1"));
    }
    if file.datasheet.url.trim().is_empty() {
        return Err(bad("part file needs a datasheet url"));
    }
    if file.datasheet.revision.trim().is_empty() {
        return Err(bad("part file needs a datasheet revision"));
    }
    if file.part.id.is_empty() || file.part.mpn.is_empty() || file.part.manufacturer.is_empty() {
        return Err(bad("part needs id, manufacturer and mpn"));
    }
    if file.package.is_empty() {
        return Err(bad("part needs at least one package"));
    }
    for pkg in &file.package {
        if pkg.id.is_empty() || pkg.label.is_empty() {
            return Err(bad("package needs id and label"));
        }
        if pkg.pin.len() != pkg.pin_count as usize {
            return Err(bad(format!(
                "package {} lists {} pins but pin_count is {}",
                pkg.id,
                pkg.pin.len(),
                pkg.pin_count
            )));
        }
        let mut numbers = std::collections::BTreeSet::new();
        for p in &pkg.pin {
            if p.number.trim().is_empty() {
                return Err(bad(format!("package {} has a pin with no number", pkg.id)));
            }
            if !numbers.insert(p.number.clone()) {
                return Err(bad(format!(
                    "package {} repeats pin number {}",
                    pkg.id, p.number
                )));
            }
        }
    }
    Ok(())
}
