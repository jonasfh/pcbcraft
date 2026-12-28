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
    /// File format version, 1.
    pub schema: u32,
    /// Where the tables came from.
    pub datasheet: DatasheetProvenance,
    /// Identity of the part.
    pub part: PartMeta,
    /// Cited electrical limits.
    #[serde(default)]
    pub limits: PartLimitsToml,
    /// One entry per package variant.
    pub package: Vec<PackageVariant>,
}

/// Datasheet citation on the part.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasheetProvenance {
    /// Maker datasheet address.
    pub url: String,
    /// Document number and revision on the cover.
    pub revision: String,
    /// ISO date the tables were read.
    pub retrieved: String,
}

/// Identity row for the part family.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartMeta {
    /// Stable id within the file or catalog.
    pub id: String,
    /// Maker of the part.
    pub manufacturer: String,
    /// Maker part number.
    pub mpn: String,
    /// One line about the part.
    #[serde(default)]
    pub description: String,
    /// Extra search words.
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
    /// Lowest supply voltage, empty when not cited.
    #[serde(default)]
    pub vdd_min: String,
    /// Highest supply voltage, empty when not cited.
    #[serde(default)]
    pub vdd_max: String,
    /// Lowest high input voltage, empty when not cited.
    #[serde(default)]
    pub vih_min: String,
    /// Highest low input voltage, empty when not cited.
    #[serde(default)]
    pub vil_max: String,
}

/// One package choice with its own pin list.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageVariant {
    /// Stable id within the file or catalog.
    pub id: String,
    /// Package name shown to the person.
    pub label: String,
    /// Number of pins, a tab counted.
    pub pin_count: u32,
    /// Body size along x, the direction a pin row runs.
    pub body_length_mm: f64,
    /// Body size along y.
    pub body_width_mm: f64,
    /// Datasheet figure or table and page the pin list was read from.
    pub pinout: String,
    /// Datasheet package drawing and page the dimensions were read from.
    pub drawing: String,
    /// Pad arrangement and sizes.
    pub land: LandPattern,
    /// Pins of this package only.
    pub pin: Vec<PackagePin>,
}

/// Pad arrangement in footprint coordinates (y down, counterclockwise from pin 1 at top left).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandStyle {
    /// Through-hole, two rows along the left and right sides.
    Dip,
    /// Surface mount, two rows along the left and right sides.
    Dual,
    /// Surface mount, four sides, pin 1 at the top of the left side.
    Quad,
    /// Through-hole, one row, numbered left to right.
    Single,
    /// Three leads below and the tab (pad 4) above.
    Sot223,
    /// Three leads below, two above; pin 4 sits above pin 3.
    Sot25,
}

/// Where the pad sizes come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandBasis {
    /// The maker's recommended land pattern.
    Maker,
    /// Computed from the maker's lead dimensions; the datasheet gives no land pattern.
    Derived,
}

/// Pad sizes and spacing in millimetres.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandPattern {
    /// Pad arrangement.
    pub style: LandStyle,
    /// Distance between neighbouring pads.
    pub pitch_mm: f64,
    /// Centre to centre distance of opposite pad rows; zero for one row.
    #[serde(default)]
    pub span_mm: f64,
    /// Pad size along the pin row (the pad diameter for through-hole).
    pub pad_width_mm: f64,
    /// Pad size away from the body; surface mount only.
    #[serde(default)]
    pub pad_length_mm: f64,
    /// Hole diameter for through-hole pads.
    #[serde(default)]
    pub drill_mm: f64,
    /// Tab pad size along the row.
    #[serde(default)]
    pub tab_width_mm: f64,
    /// Tab pad size away from the body.
    #[serde(default)]
    pub tab_length_mm: f64,
    /// Where the pad sizes come from.
    pub basis: LandBasis,
    /// Central exposed pad width and height for quad packages; zero when none.
    #[serde(default)]
    pub thermal_size_mm: f64,
}

/// One pin on a package variant.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackagePin {
    /// Pin and pad number.
    pub number: String,
    /// Pin name as the datasheet prints it.
    pub name: String,
    /// Electrical type for rule checks.
    pub kind: PinKind,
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
        if pkg.pinout.trim().is_empty() || pkg.drawing.trim().is_empty() {
            return Err(bad(format!(
                "package {} needs its pinout and drawing citations",
                pkg.id
            )));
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
