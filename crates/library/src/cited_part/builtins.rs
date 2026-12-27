//! Embedded cited part tables shipped with the app.
use super::parse::parse_and_validate_cited_part;
use super::schema::CitedPartDocument;

struct BuiltinCitedPart {
    id: &'static str,
    toml: &'static str,
}

macro_rules! cited {
    ($id:expr, $file:expr) => {
        BuiltinCitedPart {
            id: $id,
            toml: include_str!(concat!("../../data/parts/", $file)),
        }
    };
}

const BUILT_INS: &[BuiltinCitedPart] = &[cited!("rp2040", "rp2040.toml")];

/// Ids of embedded cited parts.
pub fn cited_part_ids() -> &'static [&'static str] {
    const IDS: [&str; 1] = ["rp2040"];
    &IDS
}

/// Load one embedded cited part by id.
pub fn load_cited_part(id: &str) -> Result<CitedPartDocument, String> {
    let entry = BUILT_INS
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| format!("unknown cited part {id}"))?;
    parse_and_validate_cited_part(entry.toml)
}
