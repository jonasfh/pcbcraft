//! Cited embedded parts: parse TOML, validate datasheet provenance, generate symbol and footprint.
//!
//! Contract: `crates/library/data/parts/catalog.toml` and the part files it lists.
//!
//! # Implementations
//! - crates/library/src/builtin_part/data.rs
//! - crates/library/src/builtin_part/parse.rs
//! - crates/library/src/builtin_part/validate.rs
//! - crates/library/src/builtin_part/generate.rs
//! - crates/library/src/builtin_part/catalog.rs
//!
//! # Do not
//! - Guess pin names or package dimensions without a datasheet citation on the part file.
mod catalog;
mod data;
mod generate;
mod parse;
mod validate;

pub use catalog::{BuiltinPartCatalog, BuiltinPartRow};
pub use data::{builtin_part_ids, load_builtin_part};
pub use generate::{GeneratedBuiltinPart, generate_builtin_part};
pub use parse::{BuiltinPartDocument, parse_builtin_part};
pub use validate::validate_builtin_part;
