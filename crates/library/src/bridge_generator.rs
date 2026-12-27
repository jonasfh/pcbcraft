//! Generic bridge rectifiers from ratings, package and named pinout.
//!
//! # Rules
//! - No manufacturer part number; keywords mark the part as generic.
//! - Ratings are stored as entered; nothing is guessed.
//! - Symbol pin numbers match footprint pads; pin names show +, - and AC terminals.
//!
//! # Dependencies
//! - crates/library/src/bridge_pinout.rs
//! - crates/library/src/footprint_generate.rs
//! - crates/library/src/online_import.rs (`generic_symbol_for`)
//!
//! # Do not
//! - Add packages beyond DIP-4 and SOIC-4 without a matching land pattern family.

use crate::bridge_pinout::{BridgePackage, BridgePinout, apply_terminal_names};
use crate::footprint_generate::{LandPatternDensity, LandPatternParams, generate_footprint};
use crate::online_import::generic_symbol_for;
use crate::{FootprintDefinition, SymbolDefinition};
use std::collections::BTreeMap;

/// Electrical ratings entered on the form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgeRatings {
    /// Peak reverse voltage in volts.
    pub vrrm_v: f64,
    /// Average forward current in amperes.
    pub if_a: f64,
}

/// A generated generic bridge rectifier.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBridge {
    /// Project-library name and generic catalog label.
    pub catalog_name: String,
    /// Land pattern for DIP-4 or SOIC-4.
    pub footprint: FootprintDefinition,
    /// Symbol whose pins match the footprint pads.
    pub symbol: SymbolDefinition,
    /// DIP or SOIC package family.
    pub package: BridgePackage,
    /// Named terminal-to-pad mapping used for this part.
    pub pinout: BridgePinout,
    /// Ratings copied from the form without guessing.
    pub ratings: BridgeRatings,
    /// Closed parameter keys for the part record.
    pub parameters: BTreeMap<String, String>,
}

fn validate_ratings(r: &BridgeRatings) -> Result<(), String> {
    if !r.vrrm_v.is_finite() || r.vrrm_v <= 0.0 || r.vrrm_v > 10_000.0 {
        return Err("reverse voltage must be a positive number up to 10000 V".into());
    }
    if !r.if_a.is_finite() || r.if_a <= 0.0 || r.if_a > 100.0 {
        return Err("forward current must be a positive number up to 100 A".into());
    }
    Ok(())
}

fn footprint_params(package: BridgePackage, name: &str) -> LandPatternParams {
    match package {
        BridgePackage::Dip4 => LandPatternParams {
            name: name.into(),
            description: "generic DIP-4 bridge rectifier".into(),
            keywords: "generic bridge rectifier dip".into(),
            pitch: 2.54,
            pin_count: 4,
            body_width: 7.62,
            ..LandPatternParams::default()
        },
        BridgePackage::Soic4 => LandPatternParams {
            name: name.into(),
            description: "generic SOIC-4 bridge rectifier".into(),
            keywords: "generic bridge rectifier soic".into(),
            pitch: 1.27,
            pin_count: 4,
            body_length: 4.0,
            body_width: 3.5,
            ..LandPatternParams::default()
        },
    }
}

fn land_family(package: BridgePackage) -> &'static str {
    match package {
        BridgePackage::Dip4 => "dip",
        BridgePackage::Soic4 => "soic",
    }
}

fn catalog_name(package: BridgePackage, pinout: BridgePinout) -> String {
    format!(
        "GEN-BRIDGE-{}-{}",
        package.token().replace('-', ""),
        pinout.id
    )
}

fn parameters_map(ratings: &BridgeRatings) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    m.insert("Vrrm".into(), format!("{}", ratings.vrrm_v));
    m.insert("If".into(), format!("{}", ratings.if_a));
    m
}

fn trim_num(v: f64) -> String {
    let text = format!("{v:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Value text for the schematic.
pub fn bridge_value_text(ratings: &BridgeRatings) -> String {
    format!(
        "{} V {} A bridge",
        trim_num(ratings.vrrm_v),
        trim_num(ratings.if_a)
    )
}

/// Build footprint, symbol and metadata for one configuration.
///
/// # Rules
/// - Pinout must use pads 1 to 4 exactly once.
/// - Returns a plain sentence when ratings or the map are out of range.
pub fn generate_bridge(
    package: BridgePackage,
    pinout: BridgePinout,
    ratings: &BridgeRatings,
) -> Result<GeneratedBridge, String> {
    validate_ratings(ratings)?;
    if !pinout.is_valid() {
        return Err("each terminal must use a different pad among 1 to 4".into());
    }
    let name = catalog_name(package, pinout);
    let params = footprint_params(package, &name);
    let family = land_family(package);
    let footprint = generate_footprint(family, LandPatternDensity::Nominal, &params)?;
    let mut symbol = generic_symbol_for(&footprint).map_err(|e| e.to_string())?;
    symbol.name.clone_from(&name);
    symbol.value = bridge_value_text(ratings);
    symbol.reference = "BR".into();
    symbol.footprint.clone_from(&footprint.name);
    symbol.description = format!(
        "generic {} bridge rectifier, pinout {}",
        package.token(),
        pinout.label
    );
    symbol.keywords = format!(
        "generic bridge rectifier {}",
        package.token().to_ascii_lowercase()
    );
    apply_terminal_names(&mut symbol, pinout);
    symbol.validate().map_err(|e| e.to_string())?;
    let parameters = parameters_map(ratings);
    Ok(GeneratedBridge {
        catalog_name: name,
        footprint,
        symbol,
        package,
        pinout,
        ratings: *ratings,
        parameters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge_pinout::{bridge_pinouts, validate_bridge_geometry};

    #[test]
    fn a_bad_voltage_is_refused() -> Result<(), String> {
        let pinout = bridge_pinouts()[0];
        let ratings = BridgeRatings {
            vrrm_v: 0.0,
            if_a: 1.0,
        };
        match generate_bridge(BridgePackage::Dip4, pinout, &ratings) {
            Err(err) if err.contains("reverse voltage") => Ok(()),
            Err(err) => Err(format!("unexpected error: {err}")),
            Ok(_) => Err("expected zero volts to be refused".into()),
        }
    }

    #[test]
    fn dip_and_soic_pinouts_validate() -> Result<(), String> {
        let ratings = BridgeRatings {
            vrrm_v: 400.0,
            if_a: 2.0,
        };
        for &pinout in bridge_pinouts() {
            for package in [BridgePackage::Dip4, BridgePackage::Soic4] {
                let part = generate_bridge(package, pinout, &ratings)?;
                validate_bridge_geometry(&part.symbol, &part.footprint, pinout)?;
            }
        }
        Ok(())
    }
}
