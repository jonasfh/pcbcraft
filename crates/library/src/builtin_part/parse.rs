//! Deserialize cited part TOML into a [`BuiltinPartDocument`].
use crate::PinKind;
use serde::Deserialize;

/// One schematic or footprint pin named in a package variant.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPinRecord {
    /// Pin or pad number as printed on the package.
    pub number: String,
    /// Schematic pin name from the datasheet.
    pub name: String,
    /// Electrical type for symbol generation.
    pub kind: PinKind,
    /// Datasheet page citing this pin; zero when omitted in TOML.
    #[serde(default)]
    pub datasheet_page: u32,
}

/// One package variant with its own pin numbering.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPackageRecord {
    /// Stable id for package selection in the UI.
    pub id: String,
    /// Human-readable package name.
    pub label: String,
    /// Land-pattern family key passed to footprint generation.
    pub land_pattern_family: String,
    /// Pin pitch in millimetres.
    pub pitch_mm: f64,
    /// Number of pins; must match `pin` length after load.
    pub pin_count: u32,
    /// Row spacing in millimetres; zero when omitted in TOML.
    #[serde(default)]
    pub row_spacing_mm: f64,
    /// Body length in millimetres; zero when omitted in TOML.
    #[serde(default)]
    pub body_length_mm: f64,
    /// Body width in millimetres; zero when omitted in TOML.
    #[serde(default)]
    pub body_width_mm: f64,
    /// Datasheet page for package dimensions; zero when omitted in TOML.
    #[serde(default)]
    pub datasheet_page: u32,
    /// Pins for this package variant.
    pub pin: Vec<BuiltinPinRecord>,
}

/// Datasheet citation required on every part file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinDatasheetRecord {
    /// Public datasheet URL required on every part file.
    pub url: String,
    /// Document edition or revision string; empty when omitted in TOML.
    #[serde(default)]
    pub edition: String,
    /// Figure reference on the cited page; empty when omitted in TOML.
    #[serde(default)]
    pub figure: String,
    /// Primary citation page; zero when omitted in TOML.
    #[serde(default)]
    pub page: u32,
}

/// Identity block for one embedded part.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinIdentityRecord {
    /// Manufacturer name.
    pub manufacturer: String,
    /// Manufacturer part number.
    pub mpn: String,
    /// Optional short description; empty when omitted in TOML.
    #[serde(default)]
    pub description: String,
    /// Schematic reference prefix; defaults to `U` when empty.
    #[serde(default)]
    pub reference_prefix: String,
}

/// Parsed cited part file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPartDocument {
    /// Identity block from the part file.
    pub part: BuiltinIdentityRecord,
    /// Datasheet citation block.
    pub datasheet: BuiltinDatasheetRecord,
    /// Package variants listed in file order.
    pub package: Vec<BuiltinPackageRecord>,
}

/// Parse TOML text into a document.
pub fn parse_builtin_part(text: &str) -> Result<BuiltinPartDocument, String> {
    toml::from_str(text).map_err(|e| format!("builtin part parse error: {e}"))
}
