//! Named bridge rectifier pinouts: which schematic terminal drives which footprint pad.
//!
//! # Rules
//! - Each pinout names pad numbers 1 to 4 exactly once for plus, minus and two AC terminals.
//! - Symbol pin numbers match pad numbers; pin names carry the terminal letter.
//!
//! # Dependencies
//! - crates/library/src/pin_pad_map.rs (`auto_fill`, `validate_pin_pad_map`)
//!
//! # Do not
//! - Assume one pin order for every package; the UI must show the mapping before place.

use crate::pin_pad_map::{auto_fill, validate_pin_pad_map};
use crate::{FootprintDefinition, SymbolDefinition};

/// Footprint families the bridge generator knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgePackage {
    /// Through-hole DIP, 2.54 mm pitch.
    Dip4,
    /// Surface-mount SOIC, 1.27 mm pitch.
    Soic4,
}

impl BridgePackage {
    /// Stable token in generated names and descriptions.
    pub fn token(self) -> &'static str {
        match self {
            Self::Dip4 => "DIP-4",
            Self::Soic4 => "SOIC-4",
        }
    }
}

/// One schematic terminal on a four pin bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BridgeTerminal {
    /// DC positive output.
    Plus,
    /// DC negative output.
    Minus,
    /// First AC input.
    AcA,
    /// Second AC input.
    AcB,
}

impl BridgeTerminal {
    /// The short label shown on the symbol pin.
    pub fn label(self) -> &'static str {
        match self {
            Self::Plus => "+",
            Self::Minus => "-",
            Self::AcA => "~1",
            Self::AcB => "~2",
        }
    }

    /// Every terminal in a fixed order for geometry checks.
    pub const ALL: [Self; 4] = [Self::Plus, Self::Minus, Self::AcA, Self::AcB];
}

/// A named bridge pinout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgePinout {
    /// Stable id for presets and generated names.
    pub id: &'static str,
    /// Plain sentence for the Library form.
    pub label: &'static str,
    /// Footprint pad number for the positive terminal.
    pub plus_pad: u32,
    /// Footprint pad number for the negative terminal.
    pub minus_pad: u32,
    /// Footprint pad number for the first AC terminal.
    pub ac_a_pad: u32,
    /// Footprint pad number for the second AC terminal.
    pub ac_b_pad: u32,
}

impl BridgePinout {
    /// Footprint pad number for one terminal.
    pub fn pad_for(self, terminal: BridgeTerminal) -> u32 {
        match terminal {
            BridgeTerminal::Plus => self.plus_pad,
            BridgeTerminal::Minus => self.minus_pad,
            BridgeTerminal::AcA => self.ac_a_pad,
            BridgeTerminal::AcB => self.ac_b_pad,
        }
    }

    /// Which terminal sits on a pad when it is 1 to 4.
    pub fn terminal_on_pad(self, pad: u32) -> Option<BridgeTerminal> {
        BridgeTerminal::ALL
            .into_iter()
            .find(|t| self.pad_for(*t) == pad)
    }

    /// True when pads 1 to 4 are used exactly once.
    pub fn is_valid(self) -> bool {
        let pads = [self.plus_pad, self.minus_pad, self.ac_a_pad, self.ac_b_pad];
        pads.iter().all(|&p| (1..=4).contains(&p))
            && pads.iter().collect::<std::collections::BTreeSet<_>>().len() == 4
    }
}

const DIP_PLUS_AC_AC_MINUS: BridgePinout = BridgePinout {
    id: "dip-plus-ac-ac-minus",
    label: "+ ~ ~ - on pins 1 2 3 4",
    plus_pad: 1,
    ac_a_pad: 2,
    ac_b_pad: 3,
    minus_pad: 4,
};

const DIP_AC_AC_PLUS_MINUS: BridgePinout = BridgePinout {
    id: "dip-ac-ac-plus-minus",
    label: "~ ~ + - on pins 1 2 3 4",
    plus_pad: 3,
    ac_a_pad: 1,
    ac_b_pad: 2,
    minus_pad: 4,
};

const DIP_MINUS_AC_AC_PLUS: BridgePinout = BridgePinout {
    id: "dip-minus-ac-ac-plus",
    label: "- ~ ~ + on pins 1 2 3 4",
    plus_pad: 4,
    ac_a_pad: 2,
    ac_b_pad: 3,
    minus_pad: 1,
};

const DIP_AC_AC_MINUS_PLUS: BridgePinout = BridgePinout {
    id: "dip-ac-ac-minus-plus",
    label: "~ ~ - + on pins 1 2 3 4",
    plus_pad: 4,
    ac_a_pad: 1,
    ac_b_pad: 2,
    minus_pad: 3,
};

/// Pinouts offered for both bridge packages (same pad numbering).
pub fn bridge_pinouts() -> &'static [BridgePinout] {
    &[
        DIP_PLUS_AC_AC_MINUS,
        DIP_AC_AC_PLUS_MINUS,
        DIP_MINUS_AC_AC_PLUS,
        DIP_AC_AC_MINUS_PLUS,
    ]
}

/// Look up a preset pinout by its stable id.
pub fn bridge_pinout_by_id(id: &str) -> Option<BridgePinout> {
    bridge_pinouts().iter().copied().find(|p| p.id == id)
}

/// Apply terminal names to a four pin symbol.
pub fn apply_terminal_names(symbol: &mut SymbolDefinition, pinout: BridgePinout) {
    for pin in &mut symbol.pins {
        if let Ok(num) = pin.number.parse::<u32>()
            && let Some(term) = pinout.terminal_on_pad(num)
        {
            pin.name = term.label().into();
        }
    }
}

fn symbol_matches_pinout(symbol: &SymbolDefinition, pinout: BridgePinout) -> bool {
    for terminal in BridgeTerminal::ALL {
        let pad = pinout.pad_for(terminal);
        let number = pad.to_string();
        let Some(pin) = symbol.pins.iter().find(|p| p.number == number) else {
            return false;
        };
        if pin.name != terminal.label() {
            return false;
        }
    }
    true
}

/// Pin to pad agreement for a generated bridge.
pub fn validate_bridge_geometry(
    symbol: &SymbolDefinition,
    footprint: &FootprintDefinition,
    pinout: BridgePinout,
) -> Result<(), String> {
    if !pinout.is_valid() {
        return Err("each terminal must use a different pad among 1 to 4".into());
    }
    if !symbol_matches_pinout(symbol, pinout) {
        return Err("symbol pin names do not match the pinout".into());
    }
    let map = auto_fill(symbol, footprint);
    let findings = validate_pin_pad_map(symbol, footprint, &map);
    if findings.is_empty() {
        Ok(())
    } else {
        Err(findings[0].message.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge_generator::{BridgeRatings, generate_bridge};

    #[test]
    fn every_offered_bridge_pinout_matches_its_footprint() -> Result<(), String> {
        let ratings = BridgeRatings {
            vrrm_v: 600.0,
            if_a: 1.5,
        };
        for package in [BridgePackage::Dip4, BridgePackage::Soic4] {
            for &pinout in bridge_pinouts() {
                let part = generate_bridge(package, pinout, &ratings)?;
                validate_bridge_geometry(&part.symbol, &part.footprint, pinout)?;
            }
        }
        Ok(())
    }
}
