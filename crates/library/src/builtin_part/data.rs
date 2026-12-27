//! Embedded cited part TOML shipped with the library crate.
use super::parse::{BuiltinPartDocument, parse_builtin_part};
use super::validate::validate_builtin_part;

struct BuiltinPartEntry {
    id: &'static str,
    toml: &'static str,
}

macro_rules! entry {
    ($id:literal, $file:literal) => {
        BuiltinPartEntry {
            id: $id,
            toml: include_str!(concat!("../../data/parts/", $file)),
        }
    };
}

const ENTRIES: &[BuiltinPartEntry] = &[
    entry!("attiny85", "attiny85.toml"),
    entry!("atmega328p", "atmega328p.toml"),
];

/// Stable ids for embedded cited parts in catalog order.
pub fn builtin_part_ids() -> &'static [&'static str] {
    &["attiny85", "atmega328p"]
}

/// Load and validate one embedded cited part by id.
pub fn load_builtin_part(id: &str) -> Result<BuiltinPartDocument, String> {
    let entry = ENTRIES
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("unknown builtin part {id}"))?;
    let doc = parse_builtin_part(entry.toml)?;
    validate_builtin_part(&doc)?;
    Ok(doc)
}
