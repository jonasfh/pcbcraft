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
    /// Public datasheet URL.
    pub url: String,
    /// Document title or edition string.
    pub edition: String,
    /// ISO date `YYYY-MM-DD` when pin facts were captured.
    pub fetched: String,
}

/// Chip identity for listing and placement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedIdentity {
    /// Stable id used in the library and placement metadata.
    pub id: String,
    /// Manufacturer name as cited on the datasheet.
    pub manufacturer: String,
    /// Manufacturer part number.
    pub mpn: String,
}

/// One package variant with land pattern dimensions in millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPackage {
    /// Variant id referenced by generators and UI.
    pub id: String,
    /// Human-readable package label.
    pub name: String,
    /// Land pattern family passed to footprint generation.
    pub land_pattern_family: String,
    /// Lead pitch in millimetres.
    pub pitch_mm: f64,
    /// Package body length in millimetres.
    pub body_length_mm: f64,
    /// Package body width in millimetres.
    pub body_width_mm: f64,
    /// Number of signal pins on the variant.
    pub pin_count: u32,
    /// Exposed pad size in millimetres; zero when none.
    #[serde(default)]
    pub thermal_size_mm: f64,
    /// Optional datasheet page for the package drawing.
    #[serde(default)]
    pub datasheet_page: u32,
}

/// One pin on a package variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPin {
    /// Package pin number or `EP` for exposed pad.
    pub number: String,
    /// Pin name placed on the generated symbol.
    pub name: String,
    /// Electrical kind for rules and verification.
    pub kind: PinKind,
    /// Optional datasheet page for this pin.
    #[serde(default)]
    pub datasheet_page: u32,
}

/// Optional ratings stored as cited text; empty means not transcribed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedLimits {
    /// Cited supply voltage text; empty when not transcribed.
    #[serde(default)]
    pub supply_voltage: String,
    /// Cited typical current text; empty when not transcribed.
    #[serde(default)]
    pub typical_current: String,
    /// Cited peak current text; empty when not transcribed.
    #[serde(default)]
    pub peak_current: String,
    /// Cited logic level text; empty when not transcribed.
    #[serde(default)]
    pub logic_levels: String,
}

/// Full cited part document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitedPartDocument {
    /// Schema version; must match [`CITED_PART_SCHEMA`].
    pub schema: u32,
    /// Datasheet provenance for the embedded part.
    pub datasheet: DatasheetSource,
    /// Chip identity for listing and placement.
    pub part: CitedIdentity,
    /// Package variants with land pattern dimensions.
    pub package: Vec<CitedPackage>,
    /// Pin names and kinds for the cited package.
    pub pin: Vec<CitedPin>,
    /// Optional cited ratings; fields may be empty.
    #[serde(default)]
    pub limits: CitedLimits,
}
