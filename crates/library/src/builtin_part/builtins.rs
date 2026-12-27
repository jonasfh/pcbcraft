//! Embedded cited part tables shipped with the app.
//!
//! # Rules
//! - One TOML file per part family under `crates/library/data/parts/`.
use crate::builtin_part::parse::{PartFile, parse_part_file};

macro_rules! part {
    ($id:literal, $file:literal) => {
        BuiltinPart {
            id: $id,
            toml: include_str!(concat!("../../data/parts/", $file)),
        }
    };
}

/// One embedded part file.
#[derive(Clone, Copy)]
pub struct BuiltinPart {
    /// Stable id within the file or catalog.
    pub id: &'static str,
    /// The embedded part file text.
    pub toml: &'static str,
}

/// Embedded part files in catalog order.
pub const BUILT_INS: &[BuiltinPart] = &[
    part!("pic12f675", "pic12f675.toml"),
    part!("pic16f628a", "pic16f628a.toml"),
    part!("pic18f2550", "pic18f2550.toml"),
    part!("lm7805", "lm7805.toml"),
    part!("lm1117-33", "lm1117-33.toml"),
    part!("lm317", "lm317.toml"),
    part!("ap2112k-33", "ap2112k-33.toml"),
    part!("attiny85", "attiny85.toml"),
    part!("atmega328p", "atmega328p.toml"),
];

/// Ids of embedded cited parts, in catalog order.
pub fn builtin_ids() -> &'static [&'static str] {
    &[
        "pic12f675",
        "pic16f628a",
        "pic18f2550",
        "lm7805",
        "lm1117-33",
        "lm317",
        "ap2112k-33",
        "attiny85",
        "atmega328p",
    ]
}

/// Load and validate one embedded part file.
pub fn load_builtin(id: &str) -> Result<PartFile, String> {
    let entry = BUILT_INS
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("unknown built-in part {id}"))?;
    parse_part_file(entry.toml)
}
