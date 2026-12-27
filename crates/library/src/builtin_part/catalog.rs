//! Catalog of embedded cited parts for listings and the Library dock.
use super::data::load_builtin_part;
use crate::listing::{Category, Lifecycle, ListingSource, PartListing};
use serde::Deserialize;
use std::sync::OnceLock;

const CATALOG_TOML: &str = include_str!("../../data/parts/catalog.toml");

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogEntry {
    id: String,
    file: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogFile {
    manufacturer: String,
    source_id: String,
    verify_note: String,
    entry: Vec<CatalogEntry>,
}

/// One row shown in the Library dock for a cited part family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltinPartRow {
    /// Stable id matching the embedded part file name.
    pub id: String,
    /// Manufacturer part number.
    pub mpn: String,
    /// Manufacturer name from the part file.
    pub manufacturer: String,
    /// Short description for the Library dock row.
    pub summary: String,
    /// Package labels and catalog verify note for the expanded row.
    pub detail: String,
}

/// Embedded cited-part catalog.
pub struct BuiltinPartCatalog;

impl BuiltinPartCatalog {
    fn parsed() -> Result<&'static CatalogFile, String> {
        static CACHE: OnceLock<Result<CatalogFile, String>> = OnceLock::new();
        match CACHE.get_or_init(|| {
            let catalog: CatalogFile = toml::from_str(CATALOG_TOML)
                .map_err(|e| format!("parts catalog parse error: {e}"))?;
            for entry in &catalog.entry {
                let expected = format!("{}.toml", entry.id);
                if entry.file != expected {
                    return Err(format!(
                        "catalog entry {} lists file {} but expected {expected}",
                        entry.id, entry.file
                    ));
                }
            }
            Ok(catalog)
        }) {
            Ok(c) => Ok(c),
            Err(msg) => Err(msg.clone()),
        }
    }

    /// Rows for the Library dock (empty query lists all).
    pub fn rows(query: &str) -> Result<Vec<BuiltinPartRow>, String> {
        let catalog = Self::parsed()?;
        let q = query.trim().to_ascii_lowercase();
        let mut out = Vec::new();
        for entry in &catalog.entry {
            let doc = load_builtin_part(&entry.id)?;
            let packages: Vec<_> = doc.package.iter().map(|p| p.label.as_str()).collect();
            let detail = format!("{}; {}", packages.join(", "), catalog.verify_note);
            let row = BuiltinPartRow {
                id: entry.id.clone(),
                mpn: doc.part.mpn.clone(),
                manufacturer: doc.part.manufacturer.clone(),
                summary: doc.part.description.clone(),
                detail,
            };
            if q.is_empty()
                || row.id.to_ascii_lowercase().contains(&q)
                || row.mpn.to_ascii_lowercase().contains(&q)
                || row.manufacturer.to_ascii_lowercase().contains(&q)
                || row.summary.to_ascii_lowercase().contains(&q)
            {
                out.push(row);
            }
        }
        Ok(out)
    }

    /// Library listings for MCP and search.
    pub fn listings() -> Result<Vec<PartListing>, String> {
        let catalog = Self::parsed()?;
        catalog
            .entry
            .iter()
            .map(|e| listing_for(catalog, &e.id))
            .collect()
    }

    /// Public verify note from the catalog file.
    pub fn verify_note() -> Result<String, String> {
        Ok(Self::parsed()?.verify_note.clone())
    }
}

fn listing_for(catalog: &CatalogFile, id: &str) -> Result<PartListing, String> {
    let doc = load_builtin_part(id)?;
    let description = if doc.part.description.is_empty() {
        catalog.verify_note.clone()
    } else {
        format!("{}; {}", doc.part.description, catalog.verify_note)
    };
    let package_text = doc
        .package
        .iter()
        .map(|p| p.label.clone())
        .collect::<Vec<_>>()
        .join(", ");
    Ok(PartListing {
        source: ListingSource::Generated,
        source_id: catalog.source_id.clone(),
        source_ref: id.to_owned(),
        manufacturer: doc.part.manufacturer.clone(),
        mpn: doc.part.mpn.clone(),
        description,
        category: Category::IcMcu,
        source_category: "microcontroller".into(),
        package_key: String::new(),
        package_text,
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
        datasheet_url: Some(doc.datasheet.url.clone()),
        symbol: None,
        footprint: None,
        model3d: None,
        attribution: None,
    })
}
