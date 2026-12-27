//! Deserialize cited part TOML into a [`BuiltinPartDocument`].
use crate::PinKind;
use serde::Deserialize;

/// One schematic or footprint pin named in a package variant.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPinRecord {
    pub number: String,
    pub name: String,
    pub kind: PinKind,
    #[serde(default)]
    pub datasheet_page: u32,
}

/// One package variant with its own pin numbering.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPackageRecord {
    pub id: String,
    pub label: String,
    pub land_pattern_family: String,
    pub pitch_mm: f64,
    pub pin_count: u32,
    #[serde(default)]
    pub row_spacing_mm: f64,
    #[serde(default)]
    pub body_length_mm: f64,
    #[serde(default)]
    pub body_width_mm: f64,
    #[serde(default)]
    pub datasheet_page: u32,
    pub pin: Vec<BuiltinPinRecord>,
}

/// Datasheet citation required on every part file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinDatasheetRecord {
    pub url: String,
    #[serde(default)]
    pub edition: String,
    #[serde(default)]
    pub figure: String,
    #[serde(default)]
    pub page: u32,
}

/// Identity block for one embedded part.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinIdentityRecord {
    pub manufacturer: String,
    pub mpn: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub reference_prefix: String,
}

/// Parsed cited part file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinPartDocument {
    pub part: BuiltinIdentityRecord,
    pub datasheet: BuiltinDatasheetRecord,
    pub package: Vec<BuiltinPackageRecord>,
}

/// Parse TOML text into a document.
pub fn parse_builtin_part(text: &str) -> Result<BuiltinPartDocument, String> {
    toml::from_str(text).map_err(|e| format!("builtin part parse error: {e}"))
}
