//! Generic pin header and socket generators from pitch, rows and positions (issue #976).
//!
//! # Rules
//! - Rows are 1 or 2; positions per row are 1 to 40; pitch is 1.27, 2.0 or 2.54 mm.
//! - Pinout schemes are offered by name; pad numbers follow the chosen scheme unless the map is edited.
//! - Parts have no manufacturer part number; description says they are generic generated parts.
//! - Optional voltage and current ratings are stored only when the person enters them.
//!
//! # Dependencies
//! - crates/library/src/footprint_generate.rs (`generate_footprint`)
//! - crates/library/src/online_import.rs (`generic_symbol_for`)
//! - crates/library/src/pin_pad_map.rs (`auto_fill`, `footprint_pad_labels`)
//!
//! # Do not
//! - Guess ratings or assume a pinout without an explicit choice.

use crate::footprint_generate::{LandPatternDensity, LandPatternParams, generate_footprint};
use crate::online_import::generic_symbol_for;
use crate::pin_pad_map::{PinPadMap, auto_fill, footprint_pad_labels, validate_pin_pad_map};
use crate::{FootprintDefinition, SymbolDefinition};

/// Through-hole strip the board holds (pins) or mates with a header (socket).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderConnectorKind {
    /// Pins soldered through the board; mates with a socket.
    PinHeader,
    /// Receptacle that accepts a pin header.
    Socket,
}

/// Named pin numbering for a generated header or socket.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeaderPinout {
    /// One row: pin 1 is the leftmost pad, increasing to the right.
    #[default]
    Linear,
    /// One row: pin 1 is the rightmost pad, increasing to the left.
    LinearReverse,
    /// Two rows: odd pins on the first row, even on the second, same column spacing (IDC style).
    DualInterleaved,
    /// Two rows: pins 1..N on the first row, then N+1..2N on the second.
    DualRowMajor,
}

impl HeaderPinout {
    /// Every scheme allowed for this row count.
    pub fn for_rows(rows: u32) -> &'static [HeaderPinout] {
        match rows {
            1 => &[HeaderPinout::Linear, HeaderPinout::LinearReverse],
            2 => &[HeaderPinout::DualInterleaved, HeaderPinout::DualRowMajor],
            _ => &[],
        }
    }

    /// Stable id saved in keywords and shown in the library form.
    pub fn id(self) -> &'static str {
        match self {
            HeaderPinout::Linear => "linear",
            HeaderPinout::LinearReverse => "linear_reverse",
            HeaderPinout::DualInterleaved => "dual_interleaved",
            HeaderPinout::DualRowMajor => "dual_row_major",
        }
    }

    /// Short label for the library form.
    pub fn label(self) -> &'static str {
        match self {
            HeaderPinout::Linear => "Linear 1 to N",
            HeaderPinout::LinearReverse => "Linear N to 1",
            HeaderPinout::DualInterleaved => "Dual interleaved",
            HeaderPinout::DualRowMajor => "Dual by row",
        }
    }

    /// Plain sentence describing where pin 1 sits and how numbering runs.
    pub fn numbering_sentence(self, rows: u32, positions: u32) -> String {
        let n = positions * rows;
        match self {
            HeaderPinout::Linear => {
                format!("Pin 1 is the left pad; pins count up to {n} along the row.")
            }
            HeaderPinout::LinearReverse => {
                format!("Pin 1 is the right pad; pins count up to {n} toward the left.")
            }
            HeaderPinout::DualInterleaved => {
                format!("Pin 1 is the first pad on the top row; pins zigzag by column up to {n}.")
            }
            HeaderPinout::DualRowMajor => format!(
                "Pin 1 is the first pad on the top row; the top row is 1 to {positions}, then the bottom row."
            ),
        }
    }
}

/// Smallest positions per row the generator accepts.
pub const POSITIONS_PER_ROW_MIN: u32 = 1;
/// Largest positions per row the generator accepts.
pub const POSITIONS_PER_ROW_MAX: u32 = 40;

/// Pitches in millimetres offered in the library form.
pub const PITCHES_MM: [f64; 3] = [1.27, 2.0, 2.54];

/// A generated generic header or socket with matching symbol and footprint.
#[derive(Clone, Debug)]
pub struct GeneratedHeader {
    /// Project-library symbol name; not a manufacturer part number.
    pub name: String,
    /// Land pattern pads numbered for the chosen pinout.
    pub footprint: FootprintDefinition,
    /// Schematic symbol with one pin per connector position.
    pub symbol: SymbolDefinition,
    /// Pin numbering scheme used for pads and symbol pins.
    pub pinout: HeaderPinout,
    /// Pin header or socket strip.
    pub kind: HeaderConnectorKind,
    /// Centre-to-centre pad pitch in millimetres.
    pub pitch_mm: f64,
    /// Number of pad rows (1 or 2).
    pub rows: u32,
    /// Pads along one row before the next row starts.
    pub positions_per_row: u32,
    /// Optional voltage rating text from the form.
    pub voltage_rating: Option<String>,
    /// Optional current rating text from the form.
    pub current_rating: Option<String>,
    /// Symbol pin numbers tied to footprint pad labels.
    pub pin_pad_map: PinPadMap,
}

/// Inputs to build one header or socket.
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderGeneratorInput {
    /// Pin header or socket strip.
    pub kind: HeaderConnectorKind,
    /// Centre-to-centre pad pitch in millimetres.
    pub pitch_mm: f64,
    /// Number of pad rows (1 or 2).
    pub rows: u32,
    /// Pads along one row before the next row starts.
    pub positions_per_row: u32,
    /// Pin numbering scheme for pads and symbol pins.
    pub pinout: HeaderPinout,
    /// Optional voltage rating text; blank means unknown.
    pub voltage_rating: Option<String>,
    /// Optional current rating text; blank means unknown.
    pub current_rating: Option<String>,
    /// When set, pad numbers follow this map instead of the default pinout fill.
    pub pin_pad_map: Option<PinPadMap>,
}

/// Map each physical pad slot to a pin number for the chosen pinout.
fn pin_for_slot(pinout: HeaderPinout, positions: u32, slot: usize) -> u32 {
    let per = positions as usize;
    match pinout {
        HeaderPinout::Linear => slot as u32 + 1,
        HeaderPinout::LinearReverse => positions - slot as u32,
        HeaderPinout::DualInterleaved => {
            if slot < per {
                (2 * slot + 1) as u32
            } else {
                (2 * (slot - per) + 2) as u32
            }
        }
        HeaderPinout::DualRowMajor => {
            if slot < per {
                slot as u32 + 1
            } else {
                positions + (slot - per) as u32 + 1
            }
        }
    }
}

fn apply_pinout_numbers(footprint: &mut FootprintDefinition, pinout: HeaderPinout, positions: u32) {
    for (slot, pad) in footprint.pads.iter_mut().enumerate() {
        pad.number = pin_for_slot(pinout, positions, slot).to_string();
    }
}

fn align_footprint_to_map(
    footprint: &mut FootprintDefinition,
    map: &PinPadMap,
) -> Result<(), String> {
    let labels = footprint_pad_labels(footprint);
    let mut pin_for_label = std::collections::BTreeMap::new();
    for row in &map.rows {
        for pad in &row.pads {
            if pin_for_label.insert(pad.clone(), row.pin.clone()).is_some() {
                return Err("each pad can connect to only one pin".into());
            }
        }
    }
    for (i, pad) in footprint.pads.iter_mut().enumerate() {
        let label = &labels[i];
        if let Some(pin) = pin_for_label.get(label) {
            pad.number = pin.clone();
        }
    }
    Ok(())
}

fn validate_pitch(pitch: f64) -> Result<(), String> {
    if !PITCHES_MM.iter().any(|p| (*p - pitch).abs() < 0.001) {
        return Err("pitch must be 1.27, 2.0 or 2.54 mm".into());
    }
    Ok(())
}

fn validate_counts(rows: u32, positions: u32) -> Result<(), String> {
    if rows != 1 && rows != 2 {
        return Err("rows must be 1 or 2".into());
    }
    if !(POSITIONS_PER_ROW_MIN..=POSITIONS_PER_ROW_MAX).contains(&positions) {
        return Err(format!(
            "positions per row must be {} to {}",
            POSITIONS_PER_ROW_MIN, POSITIONS_PER_ROW_MAX
        ));
    }
    Ok(())
}

fn validate_pinout(rows: u32, pinout: HeaderPinout) -> Result<(), String> {
    if !HeaderPinout::for_rows(rows).contains(&pinout) {
        return Err("this pinout does not match the row count".into());
    }
    Ok(())
}

fn trim_rating(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_owned())
    }
}

fn part_name(kind: HeaderConnectorKind, pitch: f64, rows: u32, positions: u32) -> String {
    let prefix = match kind {
        HeaderConnectorKind::PinHeader => "GEN-HDR",
        HeaderConnectorKind::Socket => "GEN-SKT",
    };
    let pitch_key = (pitch * 100.0).round() as u32;
    format!("{prefix}-{pitch_key}-{rows}x{positions}")
}

fn build_description(
    kind: HeaderConnectorKind,
    pinout: HeaderPinout,
    rows: u32,
    positions: u32,
    voltage: &Option<String>,
    current: &Option<String>,
) -> String {
    let kind_word = match kind {
        HeaderConnectorKind::PinHeader => "Pin header strip",
        HeaderConnectorKind::Socket => "Socket strip",
    };
    let mut out = format!(
        "{kind_word}, generic generated part, no manufacturer part number. Pinout: {}. {}",
        pinout.label(),
        pinout.numbering_sentence(rows, positions)
    );
    if let Some(v) = voltage {
        out.push_str(" Voltage rating: ");
        out.push_str(v);
        out.push('.');
    }
    if let Some(a) = current {
        out.push_str(" Current rating: ");
        out.push_str(a);
        out.push('.');
    }
    out
}

/// Build footprint, symbol and pin map for a valid configuration.
pub fn generate_header(input: &HeaderGeneratorInput) -> Result<GeneratedHeader, String> {
    validate_pitch(input.pitch_mm)?;
    validate_counts(input.rows, input.positions_per_row)?;
    validate_pinout(input.rows, input.pinout)?;
    let voltage_rating = input.voltage_rating.as_ref().and_then(|s| trim_rating(s));
    let current_rating = input.current_rating.as_ref().and_then(|s| trim_rating(s));
    let pin_count = input.positions_per_row * input.rows;
    let name = part_name(
        input.kind,
        input.pitch_mm,
        input.rows,
        input.positions_per_row,
    );
    let family = if input.rows <= 1 {
        "header_single"
    } else {
        "header_double"
    };
    let row_spacing = if input.rows > 1 { input.pitch_mm } else { 0.0 };
    let params = LandPatternParams {
        name: name.clone(),
        description: String::new(),
        keywords: format!(
            "generic header socket connector {} {}",
            input.kind.kind_keyword(),
            input.pinout.id()
        ),
        pitch: input.pitch_mm,
        pin_count,
        body_length: 0.0,
        body_width: 0.0,
        row_spacing,
        ..LandPatternParams::default()
    };
    let mut footprint = generate_footprint(family, LandPatternDensity::Nominal, &params)?;
    footprint.name.clone_from(&name);
    apply_pinout_numbers(&mut footprint, input.pinout, input.positions_per_row);
    footprint.description = build_description(
        input.kind,
        input.pinout,
        input.rows,
        input.positions_per_row,
        &voltage_rating,
        &current_rating,
    );
    footprint.validate().map_err(|e| e.to_string())?;
    let mut symbol = generic_symbol_for(&footprint).map_err(|e| e.to_string())?;
    let pin_pad_map = input
        .pin_pad_map
        .clone()
        .unwrap_or_else(|| auto_fill(&symbol, &footprint));
    if input.pin_pad_map.is_some() {
        align_footprint_to_map(&mut footprint, &pin_pad_map)?;
        footprint.validate().map_err(|e| e.to_string())?;
        symbol = generic_symbol_for(&footprint).map_err(|e| e.to_string())?;
    }
    let findings = validate_pin_pad_map(&symbol, &footprint, &pin_pad_map);
    if !findings.is_empty() {
        return Err(findings
            .first()
            .map(|f| f.message.clone())
            .unwrap_or_else(|| "pin to pad map is not valid".into()));
    }
    Ok(GeneratedHeader {
        name,
        footprint,
        symbol,
        pinout: input.pinout,
        kind: input.kind,
        pitch_mm: input.pitch_mm,
        rows: input.rows,
        positions_per_row: input.positions_per_row,
        voltage_rating,
        current_rating,
        pin_pad_map,
    })
}

impl HeaderConnectorKind {
    fn kind_keyword(self) -> &'static str {
        match self {
            HeaderConnectorKind::PinHeader => "pin_header",
            HeaderConnectorKind::Socket => "socket",
        }
    }
}

/// Rows for the pin to pad preview: symbol pin number and footprint pad label.
pub fn pin_pad_preview_rows(symbol: &SymbolDefinition, map: &PinPadMap) -> Vec<(String, String)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for pin in &symbol.pins {
        if !seen.insert(pin.number.clone()) {
            continue;
        }
        let pad = map
            .pads_for_pin(&pin.number)
            .and_then(|pads| pads.first().cloned())
            .unwrap_or_else(|| "-".into());
        out.push((pin.number.clone(), pad));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base_input(
        kind: HeaderConnectorKind,
        rows: u32,
        pinout: HeaderPinout,
    ) -> HeaderGeneratorInput {
        HeaderGeneratorInput {
            kind,
            pitch_mm: 2.54,
            rows,
            positions_per_row: 5,
            pinout,
            voltage_rating: None,
            current_rating: None,
            pin_pad_map: None,
        }
    }

    #[test]
    fn every_pinout_for_pin_headers_aligns_pins_and_pads() -> Result<(), String> {
        for &pinout in HeaderPinout::for_rows(1) {
            let part = generate_header(&base_input(HeaderConnectorKind::PinHeader, 1, pinout))?;
            assert!(
                validate_pin_pad_map(&part.symbol, &part.footprint, &part.pin_pad_map).is_empty()
            );
        }
        for &pinout in HeaderPinout::for_rows(2) {
            let part = generate_header(&base_input(HeaderConnectorKind::PinHeader, 2, pinout))?;
            assert!(
                validate_pin_pad_map(&part.symbol, &part.footprint, &part.pin_pad_map).is_empty()
            );
        }
        Ok(())
    }

    #[test]
    fn every_pinout_for_sockets_aligns_pins_and_pads() -> Result<(), String> {
        for &pinout in HeaderPinout::for_rows(1) {
            let part = generate_header(&base_input(HeaderConnectorKind::Socket, 1, pinout))?;
            assert!(
                validate_pin_pad_map(&part.symbol, &part.footprint, &part.pin_pad_map).is_empty()
            );
        }
        for &pinout in HeaderPinout::for_rows(2) {
            let part = generate_header(&base_input(HeaderConnectorKind::Socket, 2, pinout))?;
            assert!(
                validate_pin_pad_map(&part.symbol, &part.footprint, &part.pin_pad_map).is_empty()
            );
        }
        Ok(())
    }

    #[test]
    fn a_bad_pitch_rows_or_pinout_is_refused() {
        let mut input = base_input(HeaderConnectorKind::PinHeader, 1, HeaderPinout::Linear);
        input.pitch_mm = 3.0;
        assert!(generate_header(&input).is_err());
        input.pitch_mm = 2.54;
        input.positions_per_row = 0;
        assert!(generate_header(&input).is_err());
        input.positions_per_row = 5;
        input.pinout = HeaderPinout::DualInterleaved;
        assert!(generate_header(&input).is_err());
    }

    #[test]
    fn changing_the_pin_pad_map_changes_the_saved_footprint() -> Result<(), String> {
        let input = base_input(HeaderConnectorKind::PinHeader, 1, HeaderPinout::Linear);
        let base = generate_header(&input)?;
        let labels = footprint_pad_labels(&base.footprint);
        let mut map = base.pin_pad_map.clone();
        map.set_pin_pad("1", &labels[4]);
        map.set_pin_pad("5", &labels[0]);
        let mut edited = input;
        edited.pin_pad_map = Some(map);
        let other = generate_header(&edited)?;
        assert_ne!(
            base.footprint.pads[0].number, other.footprint.pads[0].number,
            "the edited map should renumber pads"
        );
        assert!(
            validate_pin_pad_map(&other.symbol, &other.footprint, &other.pin_pad_map).is_empty()
        );
        Ok(())
    }

    #[test]
    fn ratings_are_stored_only_when_entered() -> Result<(), String> {
        let mut input = base_input(HeaderConnectorKind::Socket, 2, HeaderPinout::DualRowMajor);
        input.voltage_rating = Some(" 30 V ".into());
        input.current_rating = Some("".into());
        let part = generate_header(&input)?;
        assert_eq!(part.voltage_rating.as_deref(), Some("30 V"));
        assert!(part.current_rating.is_none());
        assert!(part.footprint.description.contains("30 V"));
        Ok(())
    }
}
