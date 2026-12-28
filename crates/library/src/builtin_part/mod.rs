//! Cited built-in parts: parse embedded TOML and generate symbol and footprint.
//!
//! # Rules
//! - Data lives under `crates/library/data/parts/` and loads in the browser build.
//! - Each package variant keeps its own pin list.
//!
//! # Dependencies
//! - crates/library/data/parts/SCHEMA.md
mod builtins;
mod generate;
mod land;
mod parse;

pub use builtins::{builtin_ids, load_builtin};
pub use generate::{GeneratedBuiltinPart, generate_builtin_part};
pub use parse::{
    LandBasis, LandPattern, LandStyle, PackagePin, PackageVariant, PartFile, parse_part_file,
    validate_part_file,
};

use crate::listing::{Category, Lifecycle, ListingSource, PartListing};

/// Summary row for library search and the dock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltinPartListing {
    /// Stable id within the file or catalog.
    pub id: String,
    /// Maker of the part.
    pub manufacturer: String,
    /// Maker part number.
    pub mpn: String,
    /// One line about the part.
    pub description: String,
    /// Library dock kind chip the row sits under.
    pub dock_category: String,
    /// Extra search words.
    pub keywords: String,
    /// Datasheet the tables were read from.
    pub datasheet_url: String,
    /// Package choices in file order.
    pub package_labels: Vec<String>,
}

/// Every embedded part the catalog exposes.
pub fn catalog_listings() -> Result<Vec<BuiltinPartListing>, String> {
    let mut rows = Vec::new();
    for id in builtin_ids() {
        rows.push(listing_for(id)?);
    }
    Ok(rows)
}

/// One part summary for `id`.
pub fn listing_for(id: &str) -> Result<BuiltinPartListing, String> {
    let file = load_builtin(id)?;
    let package_labels = file.package.iter().map(|p| p.label.clone()).collect();
    Ok(BuiltinPartListing {
        id: file.part.id,
        manufacturer: file.part.manufacturer,
        mpn: file.part.mpn,
        description: file.part.description,
        dock_category: file.part.dock_category,
        keywords: file.part.keywords,
        datasheet_url: file.datasheet.url,
        package_labels,
    })
}

/// Library listings for `library.list` and search.
pub fn library_listings() -> Result<Vec<PartListing>, String> {
    Ok(catalog_listings()?.into_iter().map(part_listing).collect())
}

/// Word placed on symbol keywords so project cards match Library kind filters.
pub(crate) fn dock_kind_keyword(dock_category: &str) -> &'static str {
    match dock_category {
        "ic_regulator" => "regulator",
        _ => "microcontroller",
    }
}

fn part_listing(row: BuiltinPartListing) -> PartListing {
    let (category, source_category) = match row.dock_category.as_str() {
        "ic_regulator" => (Category::IcRegulator, "regulator"),
        _ => (Category::IcMcu, "microcontroller"),
    };
    PartListing {
        source: ListingSource::Generated,
        source_id: "builtin-part".into(),
        source_ref: row.id,
        manufacturer: row.manufacturer,
        mpn: row.mpn,
        description: row.description,
        category,
        source_category: source_category.into(),
        package_key: String::new(),
        package_text: row.package_labels.join(", "),
        value: None,
        value_unit: None,
        tolerance_pct: None,
        rated_voltage_v: None,
        temp_min_c: None,
        temp_max_c: None,
        power_w: None,
        stock: None,
        stock_at: None,
        price_breaks: vec![],
        min_order_qty: None,
        order_multiple: None,
        packaging: None,
        lifecycle: Lifecycle::Active,
        lifecycle_raw: String::new(),
        rohs: None,
        reach: None,
        halogen_free: None,
        moisture_level: None,
        datasheet_url: Some(row.datasheet_url),
        symbol: None,
        footprint: None,
        model3d: None,
        attribution: None,
    }
}
