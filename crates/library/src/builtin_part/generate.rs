//! Build symbol and footprint for a cited built-in part package.
//!
//! # Rules
//! - Pads come from the package's own land pattern in the part file.
//! - Symbol pins follow part file order on a 2.54 mm grid.
//!
//! # Dependencies
//! - crates/library/src/builtin_part/parse.rs
//! - crates/library/src/builtin_part/land.rs
use crate::builtin_part::land::footprint_for_package;
use crate::builtin_part::parse::{PackagePin, PackageVariant, PartFile};
use crate::{FootprintDefinition, Graphic, SymbolDefinition, SymbolPin, UnitGraphic};
use pcbcraft_geom::Point;

/// Generated symbol, footprint and catalog fields for one package choice.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBuiltinPart {
    /// Maker part number.
    pub mpn: String,
    /// Land pattern for the chosen package.
    pub footprint: FootprintDefinition,
    /// Schematic symbol with the file pin names.
    pub symbol: SymbolDefinition,
    /// Which package was built.
    pub package_id: String,
    /// Datasheet the tables were read from.
    pub datasheet_url: String,
}

/// Build one package variant from a validated part file.
pub fn generate_builtin_part(
    file: &PartFile,
    package_id: &str,
) -> Result<GeneratedBuiltinPart, String> {
    let pkg = file
        .package
        .iter()
        .find(|p| p.id == package_id)
        .ok_or_else(|| format!("unknown package {package_id}"))?;
    let footprint_name = format!("{}_{}", file.part.mpn, pkg.id);
    let footprint = footprint_for_package(&footprint_name, pkg)?;
    let symbol = symbol_for_package(file, pkg, &footprint)?;
    Ok(GeneratedBuiltinPart {
        mpn: file.part.mpn.clone(),
        footprint,
        symbol,
        package_id: package_id.to_owned(),
        datasheet_url: file.datasheet.url.clone(),
    })
}

fn symbol_for_package(
    file: &PartFile,
    pkg: &PackageVariant,
    footprint: &FootprintDefinition,
) -> Result<SymbolDefinition, String> {
    const GRID: f64 = 2.54;
    const HALF_WIDTH: f64 = 12.7;
    let left = pkg.pin.len().div_ceil(2);
    let rows = left.max(1);
    let mut pins = Vec::with_capacity(pkg.pin.len());
    for (i, row) in pkg.pin.iter().enumerate() {
        let (x, angle, slot) = if i < left {
            (-(HALF_WIDTH + GRID), 0.0, i)
        } else {
            (HALF_WIDTH + GRID, 180.0, i - left)
        };
        pins.push(symbol_pin(row, x, slot as f64 * GRID, angle));
    }
    let description = if file.part.description.is_empty() {
        format!("{} {}", file.part.manufacturer, file.part.mpn)
    } else {
        file.part.description.clone()
    };
    let base_keywords = if file.part.keywords.is_empty() {
        file.part.mpn.clone()
    } else {
        format!("{} {}", file.part.keywords, file.part.mpn)
    };
    let kind_word = super::dock_kind_keyword(&file.part.dock_category);
    let keywords = if base_keywords
        .split_whitespace()
        .any(|w| w.eq_ignore_ascii_case(kind_word))
    {
        base_keywords
    } else {
        format!("{base_keywords} {kind_word}")
    };
    let symbol = SymbolDefinition {
        name: footprint.name.clone(),
        reference: "U".into(),
        value: file.part.mpn.clone(),
        description,
        keywords,
        footprint: footprint.name.clone(),
        set: String::new(),
        pins,
        graphics: vec![UnitGraphic {
            unit: 1,
            body_style: 1,
            primitive: Graphic::Rectangle {
                start: Point::new(-HALF_WIDTH, -GRID),
                end: Point::new(HALF_WIDTH, rows as f64 * GRID),
                width: 0.254,
                fill: "background".into(),
                layer: String::new(),
            },
        }],
        extends: None,
        raw_source: String::new(),
        unsupported: Vec::new(),
        retained: Vec::new(),
    };
    symbol.validate().map_err(|e| e.to_string())?;
    Ok(symbol)
}

fn symbol_pin(row: &PackagePin, x: f64, y: f64, angle: f64) -> SymbolPin {
    SymbolPin {
        number: row.number.clone(),
        name: row.name.clone(),
        position: Point::new(x, y),
        angle,
        length: 2.54,
        electrical_type: row.kind.as_str().into(),
        unit: 1,
        body_style: 1,
        graphical_style: "line".into(),
        visible: true,
    }
}
