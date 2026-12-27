//! Cited built-in parts: datasheet-backed pinouts embedded as TOML.
//!
//! # Rules
//! - Every file carries a non-empty datasheet URL and edition string.
//! - Land patterns are generated; pin numbers must match the cited package table.
//!
//! # Dependencies
//! - crates/library/data/parts/rp2040.toml
//! - crates/library/src/footprint_generate.rs
//! - crates/library/src/pin_pad_map.rs
mod builtins;
mod generate;
mod parse;
mod schema;
mod validate;

pub use builtins::{cited_part_ids, load_cited_part};
pub use generate::{
    GeneratedCitedPart, cited_part_pin_pad_valid, generate_cited_part, pin_pad_map_for,
};
pub use parse::parse_and_validate_cited_part;
pub use schema::CitedPartDocument;
pub use validate::validate_cited_part;
