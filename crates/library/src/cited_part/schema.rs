//! Typed cited part records (schema version 1).
use crate::PinKind;
use serde::{Deserialize, Serialize};

/// Schema version number for cited part TOML files.
pub const CITED_PART_SCHEMA: u32 = 1;
/// Maximum byte length for id and slug fields.
pub const MAX_ID_BYTES: usize = 64;
/// Maximum byte length for human-readable names.
pub const MAX_NAME_BYTES: usize = 128;
/// Maximum byte length for long text such as URLs.
pub const MAX_TEXT_BYTES: usize = 4096;
/// Maximum number of package variants per part.
pub const MAX_PACKAGES: usize = 16;
/// Maximum number of pin rows per part.
pub const MAX_PINS: usize = 512;

/// Datasheet provenance required on every cited part file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasheetSource {
    pub url: String,
    pub edition: String,
    pub fetched: String,
}

/// Chip identity for listing and placement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedIdentity {
    pub id: String,
    pub manufacturer: String,
    pub mpn: String,
}

/// One package variant with land pattern dimensions in millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPackage {
    pub id: String,
    pub name: String,
    pub land_pattern_family: String,
    pub pitch_mm: f64,
    pub body_length_mm: f64,
    pub body_width_mm: f64,
    pub pin_count: u32,
    #[serde(default)]
    pub thermal_size_mm: f64,
    #[serde(default)]
    pub datasheet_page: u32,
}

/// One pin on a package variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPin {
    pub number: String,
    pub name: String,
    pub kind: PinKind,
    #[serde(default)]
    pub datasheet_page: u32,
}

/// Optional ratings stored as cited text; empty means not transcribed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedLimits {
    #[serde(default)]
    pub supply_voltage: String,
    #[serde(default)]
    pub typical_current: String,
    #[serde(default)]
    pub peak_current: String,
    #[serde(default)]
    pub logic_levels: String,
}

/// Full cited part document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPartDocument {
    pub schema: u32,
    pub datasheet: DatasheetSource,
    pub part: CitedIdentity,
    pub package: Vec<CitedPackage>,
    pub pin: Vec<CitedPin>,
    #[serde(default)]
    pub limits: CitedLimits,
}
