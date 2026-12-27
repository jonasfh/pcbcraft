//! LED and TVS generators: footprint, symbol and generic name from ratings.
//!
//! # Rules
//! - Chip LEDs use the same imperial sizes as chip passives: 0402, 0603, 0805, 1206.
//! - TVS parts use SOD land patterns with fixed body sizes per package code.
//! - Pinouts are chosen by name; symbol pin numbers always match their footprint pads.
//! - Ratings are stored as entered; nothing is guessed.
//!
//! # Dependencies
//! - crates/library/src/ipc7351.rs (`generate_footprint_from_key`)
//! - crates/library/src/footprint_generate.rs (`generate_footprint`)
//! - crates/library/src/pin_pad_map.rs (`auto_fill`, `validate_pin_pad_map`)
//!
//! # Do not
//! - Invent a manufacturer part number; parts are marked generic in keywords.

use crate::footprint_generate::{LandPatternDensity, LandPatternParams, generate_footprint};
use crate::ipc7351::generate_footprint_from_key;
use crate::pin_pad_map::{auto_fill, validate_pin_pad_map};
use crate::{
    ChamferCorners, FootprintDefinition, Graphic, PackageFamily, PackageKey, PadChamfer,
    SymbolDefinition, SymbolPin, UnitGraphic,
};
use pcbcraft_geom::Point;
use std::collections::BTreeMap;

const SILK: &str = "F.SilkS";
const GENERIC_KEYWORD: &str = "generic generated";

/// Which generator card is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedTvsKind {
    /// Chip LED generator card.
    Led,
    /// TVS diode generator card.
    Tvs,
}

/// TVS conduction topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TvsTopology {
    /// Clamps in one direction.
    OneWay,
    /// Clamps in both directions.
    TwoWay,
}

/// Allowed LED chip sizes.
pub const LED_PACKAGES: [&str; 4] = ["0402", "0603", "0805", "1206"];

/// Allowed TVS package codes.
pub const TVS_PACKAGES: [&str; 3] = ["SOD-123", "SOD-323", "SMA"];

/// A named pin to pad assignment for two terminal polar parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolarPinout {
    /// Stable id used in forms and saved parameters.
    pub id: &'static str,
    /// Symbol name for pin 1.
    pub pin1_name: &'static str,
    /// Symbol name for pin 2.
    pub pin2_name: &'static str,
    /// Footprint pad number for the cathode, or empty when symmetric.
    pub cathode_pad: &'static str,
}

/// Every polar pinout the generator offers.
pub const POLAR_PINOUTS: [PolarPinout; 2] = [
    PolarPinout {
        id: "cathode_pad_2",
        pin1_name: "A",
        pin2_name: "K",
        cathode_pad: "2",
    },
    PolarPinout {
        id: "cathode_pad_1",
        pin1_name: "K",
        pin2_name: "A",
        cathode_pad: "1",
    },
];

/// Symmetric two terminal pinout for bidirectional TVS parts.
pub const SYMMETRIC_PINOUT: PolarPinout = PolarPinout {
    id: "symmetric",
    pin1_name: "1",
    pin2_name: "2",
    cathode_pad: "",
};

/// One generated LED or TVS with symbol and footprint.
#[derive(Clone, Debug)]
pub struct GeneratedLedTvs {
    /// Generic part name such as GEN-LED-0603-green.
    pub generic_name: String,
    /// Land pattern for the chosen package.
    pub footprint: FootprintDefinition,
    /// Schematic symbol with pins aligned to the footprint.
    pub symbol: SymbolDefinition,
    /// Value field text such as a colour or standoff voltage.
    pub value: String,
    /// Extra fields stored on the placed part.
    pub parameters: BTreeMap<String, String>,
    /// Id of the pinout used to build the part.
    pub pinout_id: &'static str,
}

/// Return the pinout with this id, if it is valid for this kind and topology.
pub fn pinout_by_id(
    kind: LedTvsKind,
    topology: TvsTopology,
    id: &str,
) -> Option<&'static PolarPinout> {
    match kind {
        LedTvsKind::Led => POLAR_PINOUTS.iter().find(|p| p.id == id),
        LedTvsKind::Tvs => match topology {
            TvsTopology::OneWay => POLAR_PINOUTS.iter().find(|p| p.id == id),
            TvsTopology::TwoWay => {
                if id == SYMMETRIC_PINOUT.id {
                    Some(&SYMMETRIC_PINOUT)
                } else {
                    None
                }
            }
        },
    }
}

/// List pinouts offered for this kind and TVS topology.
pub fn offered_pinouts(kind: LedTvsKind, topology: TvsTopology) -> Vec<&'static PolarPinout> {
    match kind {
        LedTvsKind::Led => POLAR_PINOUTS.iter().collect(),
        LedTvsKind::Tvs => match topology {
            TvsTopology::OneWay => POLAR_PINOUTS.iter().collect(),
            TvsTopology::TwoWay => vec![&SYMMETRIC_PINOUT],
        },
    }
}

/// Generate a chip LED.
pub fn generate_led(
    colour: &str,
    package: &str,
    pinout_id: &str,
) -> Result<GeneratedLedTvs, String> {
    let colour = colour.trim();
    if colour.is_empty() || colour.len() > 32 {
        return Err("colour must be 1 to 32 characters".into());
    }
    let pinout = pinout_by_id(LedTvsKind::Led, TvsTopology::OneWay, pinout_id)
        .ok_or_else(|| "choose a pinout from the list".to_string())?;
    let key = chip_key(package)?;
    let slug = colour_slug(colour);
    let generic_name = format!("GEN-LED-{package}-{slug}");
    let mut footprint =
        generate_footprint_from_key(&key, LandPatternDensity::Nominal, &generic_name)?;
    footprint.name.clone_from(&generic_name);
    apply_cathode_mark(&mut footprint, pinout.cathode_pad)?;
    let symbol = polar_symbol(
        &generic_name,
        "D",
        colour,
        "Generic light-emitting diode",
        "led generic",
        pinout,
        true,
    )?;
    let mut parameters = BTreeMap::new();
    parameters.insert("colour".into(), colour.into());
    parameters.insert("package".into(), package.into());
    Ok(GeneratedLedTvs {
        generic_name,
        footprint,
        symbol,
        value: colour.into(),
        parameters,
        pinout_id: pinout.id,
    })
}

/// Generate a TVS diode.
pub fn generate_tvs(
    standoff_v: f64,
    topology: TvsTopology,
    package: &str,
    pinout_id: &str,
) -> Result<GeneratedLedTvs, String> {
    if !standoff_v.is_finite() || standoff_v <= 0.0 || standoff_v > 500.0 {
        return Err("standoff voltage must be greater than 0 and at most 500 volts".into());
    }
    let pinout = pinout_by_id(LedTvsKind::Tvs, topology, pinout_id)
        .ok_or_else(|| "choose a pinout from the list".to_string())?;
    let (body_l, body_w) = tvs_body(package)?;
    let generic_name = format!(
        "GEN-TVS-{package}-{}V-{}",
        standoff_label(standoff_v),
        match topology {
            TvsTopology::OneWay => "1W",
            TvsTopology::TwoWay => "2W",
        }
    );
    let params = LandPatternParams {
        name: generic_name.clone(),
        body_length: body_l,
        body_width: body_w,
        ..LandPatternParams::default()
    };
    let mut footprint = generate_footprint("sod", LandPatternDensity::Nominal, &params)?;
    footprint.name.clone_from(&generic_name);
    if topology == TvsTopology::OneWay {
        apply_cathode_mark(&mut footprint, pinout.cathode_pad)?;
    }
    let value = format!("{standoff} V TVS", standoff = standoff_label(standoff_v));
    let description = match topology {
        TvsTopology::OneWay => "Generic unidirectional TVS, no manufacturer part number",
        TvsTopology::TwoWay => "Generic bidirectional TVS, no manufacturer part number",
    };
    let symbol = polar_symbol(
        &generic_name,
        "D",
        &value,
        description,
        "tvs generic diode",
        pinout,
        topology == TvsTopology::OneWay,
    )?;
    let mut parameters = BTreeMap::new();
    parameters.insert("standoff_v".into(), standoff_label(standoff_v));
    parameters.insert("package".into(), package.into());
    parameters.insert(
        "topology".into(),
        match topology {
            TvsTopology::OneWay => "one_way".into(),
            TvsTopology::TwoWay => "two_way".into(),
        },
    );
    Ok(GeneratedLedTvs {
        generic_name,
        footprint,
        symbol,
        value,
        parameters,
        pinout_id: pinout.id,
    })
}

fn standoff_label(v: f64) -> String {
    if (v.fract()).abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    }
}

fn colour_slug(colour: &str) -> String {
    colour
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(8)
        .collect()
}

fn chip_key(code: &str) -> Result<PackageKey, String> {
    let (length, width) = match code {
        "0402" => (1.0, 0.5),
        "0603" => (1.6, 0.8),
        "0805" => (2.0, 1.25),
        "1206" => (3.2, 1.6),
        _ => return Err(format!("unknown chip size {code}")),
    };
    Ok(PackageKey {
        family: PackageFamily::Chip,
        pin_count: 2,
        pitch_mm: 0.0,
        body_length_mm: length,
        body_width_mm: width,
        lead_span_mm: 0.0,
        exposed_pad_mm: 0.0,
        height_mm: 0.0,
        courtyard_half_x: None,
        courtyard_half_y: None,
    })
}

fn tvs_body(package: &str) -> Result<(f64, f64), String> {
    match package {
        "SOD-123" => Ok((3.2, 1.6)),
        "SOD-323" => Ok((1.7, 1.25)),
        "SMA" => Ok((5.2, 2.6)),
        _ => Err(format!("unknown TVS package {package}")),
    }
}

fn apply_cathode_mark(
    footprint: &mut FootprintDefinition,
    cathode_pad: &str,
) -> Result<(), String> {
    if cathode_pad.is_empty() {
        return Ok(());
    }
    let pad = footprint
        .pads
        .iter()
        .find(|p| p.number == cathode_pad)
        .ok_or_else(|| "footprint is missing the cathode pad".to_string())?;
    let (cx, cy) = (pad.position.x, pad.position.y);
    let half_w = pad.size.x / 2.0;
    let half_h = pad.size.y / 2.0;
    let line_x = if cx >= 0.0 {
        cx + half_w + 0.25
    } else {
        cx - half_w - 0.25
    };
    footprint.graphics.push(Graphic::Line {
        start: Point::new(line_x, cy - half_h),
        end: Point::new(line_x, cy + half_h),
        width: 0.2,
        layer: SILK.into(),
    });
    if let Some(pad) = footprint.pads.iter_mut().find(|p| p.number == cathode_pad) {
        pad.shape = "chamfered".into();
        pad.roundrect_ratio = None;
        pad.chamfer = Some(PadChamfer {
            ratio: 0.3,
            corners: ChamferCorners {
                top_left: cx < 0.0,
                top_right: cx >= 0.0,
                bottom_left: false,
                bottom_right: false,
            },
        });
    }
    Ok(())
}

fn polar_symbol(
    name: &str,
    reference: &str,
    value: &str,
    description: &str,
    kind_words: &str,
    pinout: &PolarPinout,
    diode_body: bool,
) -> Result<SymbolDefinition, String> {
    let pins = vec![
        symbol_pin("1", pinout.pin1_name, -5.08, 0.0, 0.0),
        symbol_pin("2", pinout.pin2_name, 5.08, 0.0, 180.0),
    ];
    let mut graphics = if diode_body {
        led_diode_graphics()
    } else {
        vec![sym_rect((-1.27, -1.27), (1.27, 1.27))]
    };
    graphics.push(sym_line((-2.54, 0.0), (-1.27, 0.0)));
    graphics.push(sym_line((1.27, 0.0), (2.54, 0.0)));
    let keywords = format!("{kind_words} {GENERIC_KEYWORD}");
    let symbol = SymbolDefinition {
        name: name.to_owned(),
        reference: reference.into(),
        value: value.into(),
        description: description.into(),
        keywords,
        footprint: name.to_owned(),
        set: String::new(),
        pins,
        graphics,
        extends: None,
        raw_source: String::new(),
        unsupported: Vec::new(),
        retained: Vec::new(),
    };
    symbol
        .validate()
        .map_err(|e| format!("the generated symbol is not usable: {e}"))?;
    Ok(symbol)
}

fn symbol_pin(number: &str, name: &str, x: f64, y: f64, angle: f64) -> SymbolPin {
    SymbolPin {
        number: number.into(),
        name: name.into(),
        position: Point::new(x, y),
        angle,
        length: 2.54,
        electrical_type: "passive".into(),
        unit: 1,
        body_style: 1,
        graphical_style: "line".into(),
        visible: true,
    }
}

fn sym_line(a: (f64, f64), b: (f64, f64)) -> UnitGraphic {
    UnitGraphic {
        unit: 1,
        body_style: 1,
        primitive: Graphic::Line {
            start: Point::new(a.0, a.1),
            end: Point::new(b.0, b.1),
            width: 0.254,
            layer: String::new(),
        },
    }
}

fn sym_rect(a: (f64, f64), b: (f64, f64)) -> UnitGraphic {
    UnitGraphic {
        unit: 1,
        body_style: 1,
        primitive: Graphic::Rectangle {
            start: Point::new(a.0, a.1),
            end: Point::new(b.0, b.1),
            width: 0.254,
            fill: "background".into(),
            layer: String::new(),
        },
    }
}

fn led_diode_graphics() -> Vec<UnitGraphic> {
    vec![
        UnitGraphic {
            unit: 1,
            body_style: 1,
            primitive: Graphic::Polyline {
                points: vec![
                    Point::new(-1.27, -1.27),
                    Point::new(-1.27, 1.27),
                    Point::new(1.27, 0.0),
                    Point::new(-1.27, -1.27),
                ],
                width: 0.254,
                fill: "none".into(),
                layer: String::new(),
            },
        },
        sym_line((1.27, -1.27), (1.27, 1.27)),
        sym_line((0.0, -2.0), (1.4, -3.4)),
        sym_line((1.2, -2.0), (2.6, -3.4)),
    ]
}

/// True when every symbol pin number matches a footprint pad for this part.
pub fn pins_match_pads(part: &GeneratedLedTvs) -> bool {
    if part.symbol.pins.len() != 2 || part.footprint.pads.len() != 2 {
        return false;
    }
    let map = auto_fill(&part.symbol, &part.footprint);
    if !validate_pin_pad_map(&part.symbol, &part.footprint, &map).is_empty() {
        return false;
    }
    let pads: std::collections::BTreeSet<&str> = part
        .footprint
        .pads
        .iter()
        .map(|p| p.number.as_str())
        .collect();
    part.symbol
        .pins
        .iter()
        .all(|p| pads.contains(p.number.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cathode_pad_marked(footprint: &FootprintDefinition, cathode_pad: &str) -> bool {
        if cathode_pad.is_empty() {
            return true;
        }
        footprint
            .pads
            .iter()
            .any(|p| p.number == cathode_pad && p.chamfer.is_some())
    }

    const LED_COLOURS: [&str; 5] = ["Red", "Green", "Blue", "Amber", "White"];

    #[test]
    fn every_led_pinout_maps_symbol_pins_to_chip_footprint_pads() -> Result<(), String> {
        for colour in LED_COLOURS {
            for package in LED_PACKAGES {
                for pinout in offered_pinouts(LedTvsKind::Led, TvsTopology::OneWay) {
                    let part = generate_led(colour, package, pinout.id)?;
                    assert!(pins_match_pads(&part), "{}", part.generic_name);
                    assert!(cathode_pad_marked(&part.footprint, pinout.cathode_pad));
                    assert!(part.symbol.keywords.contains("generic"));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn every_tvs_pinout_maps_symbol_pins_to_sod_footprint_pads() -> Result<(), String> {
        for package in TVS_PACKAGES {
            for pinout in offered_pinouts(LedTvsKind::Tvs, TvsTopology::OneWay) {
                let part = generate_tvs(5.0, TvsTopology::OneWay, package, pinout.id)?;
                assert!(pins_match_pads(&part), "{}", part.generic_name);
                assert!(cathode_pad_marked(&part.footprint, pinout.cathode_pad));
            }
            let part = generate_tvs(12.0, TvsTopology::TwoWay, package, SYMMETRIC_PINOUT.id)?;
            assert!(pins_match_pads(&part));
            assert!(
                part.footprint.pads.iter().all(|p| p.chamfer.is_none()),
                "a two way TVS has no cathode chamfer"
            );
        }
        Ok(())
    }

    #[test]
    fn a_bad_led_colour_is_refused() {
        assert!(generate_led("", "0603", POLAR_PINOUTS[0].id).is_err());
    }

    #[test]
    fn a_bad_tvs_voltage_is_refused() {
        assert!(generate_tvs(0.0, TvsTopology::OneWay, "SOD-323", POLAR_PINOUTS[0].id).is_err());
        assert!(generate_tvs(600.0, TvsTopology::OneWay, "SOD-323", POLAR_PINOUTS[0].id).is_err());
    }

    #[test]
    fn a_two_way_tvs_refuses_polar_pinouts() {
        assert!(generate_tvs(5.0, TvsTopology::TwoWay, "SOD-323", POLAR_PINOUTS[0].id).is_err());
    }
}
