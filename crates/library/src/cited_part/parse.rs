//! Parse cited part files from TOML.
use super::schema::{CITED_PART_SCHEMA, CitedPartDocument};
use super::validate::validate_cited_part;

/// Parse and validate cited part TOML.
pub fn parse_and_validate_cited_part(text: &str) -> Result<CitedPartDocument, String> {
    let mut doc: CitedPartDocument =
        toml::from_str(text).map_err(|e| format!("cited part TOML: {e}"))?;
    if doc.schema == 0 {
        doc.schema = CITED_PART_SCHEMA;
    }
    validate_cited_part(&doc)?;
    Ok(doc)
}
