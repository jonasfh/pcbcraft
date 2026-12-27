//! Firmware target mapping stored beside the schematic: MCU link, pin roles, sensors.
use crate::{Component, EmbeddedFile, Project};
use serde::{Deserialize, Serialize};

use pcbcraft_library::mcu_record::{McuRecord, parse_mcu_record};

pub const DEFAULT_DESIGN_FILE: &str = "firmware-design.toml";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FirmwareBoard {
    pub name: String,
    pub manufacturer_id: String,
    pub mcu: String,
    pub mcu_record: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PinAssignment {
    pub pin: String,
    pub function: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GyroMapping {
    pub driver: String,
    pub spi: String,
    pub cs: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FlashMapping {
    pub spi: String,
    pub cs: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SerialMapping {
    pub port: u32,
    pub tx: String,
    pub rx: String,
    pub function: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FirmwareDesign {
    pub board: FirmwareBoard,
    #[serde(default)]
    pub assignment: Vec<PinAssignment>,
    #[serde(default)]
    pub gyro: Vec<GyroMapping>,
    #[serde(default)]
    pub flash: Vec<FlashMapping>,
    #[serde(default)]
    pub serial: Vec<SerialMapping>,
    #[serde(default)]
    pub unmapped: Vec<String>,
}

/// Loaded firmware design plus its MCU table.
#[derive(Clone, Debug)]
pub struct FirmwareContext {
    pub design: FirmwareDesign,
    pub mcu: McuRecord,
    pub mcu_component: Component,
}

pub fn embedded_file<'a>(project: &'a Project, name: &str) -> Option<&'a EmbeddedFile> {
    project.files.iter().find(|f| f.name == name)
}

pub fn parse_firmware_design(text: &str) -> Result<FirmwareDesign, String> {
    let design: FirmwareDesign = toml::from_str(text).map_err(|e| e.to_string())?;
    validate_firmware_design(&design)?;
    Ok(design)
}

pub fn validate_firmware_design(design: &FirmwareDesign) -> Result<(), String> {
    if design.board.name.trim().is_empty() {
        return Err("firmware board name is required".into());
    }
    if design.board.manufacturer_id.trim().is_empty() {
        return Err("firmware manufacturer id is required".into());
    }
    if design.board.mcu.trim().is_empty() {
        return Err("firmware mcu reference is required".into());
    }
    if design.board.mcu_record.trim().is_empty() {
        return Err("firmware mcu record file name is required".into());
    }
    for a in &design.assignment {
        if a.pin.trim().is_empty() || a.function.trim().is_empty() {
            return Err("pin assignment needs pin and function".into());
        }
    }
    Ok(())
}

/// Serialise a firmware design to TOML for an embedded project file.
pub fn write_firmware_design(design: &FirmwareDesign) -> Result<String, String> {
    validate_firmware_design(design)?;
    toml::to_string(design).map_err(|e| e.to_string())
}

fn quoted_value(line: &str) -> Option<&str> {
    let after_eq = line.split_once('=')?.1.trim();
    if !after_eq.starts_with('"') || !after_eq.ends_with('"') || after_eq.len() < 2 {
        return None;
    }
    Some(&after_eq[1..after_eq.len() - 1])
}

fn line_byte_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            starts.push(index + ch.len_utf8());
        }
    }
    starts
}

fn is_table_header_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || !trimmed.starts_with('[') {
        return false;
    }
    let header_part = trimmed
        .split_once('#')
        .map(|(before, _)| before.trim())
        .unwrap_or(trimmed);
    header_part.ends_with(']')
        && header_part
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "[]_-".contains(ch))
}

fn table_header_starts(text: &str) -> Vec<usize> {
    line_byte_starts(text)
        .into_iter()
        .filter(|&offset| {
            let line = text[offset..].lines().next().unwrap_or("");
            is_table_header_line(line)
        })
        .collect()
}

fn assignment_blocks(text: &str) -> Vec<(usize, usize)> {
    let header_starts = table_header_starts(text);
    text.match_indices("[[assignment]]")
        .map(|(start, _)| {
            let end = header_starts
                .iter()
                .copied()
                .find(|&header_start| header_start > start)
                .unwrap_or(text.len());
            (start, end)
        })
        .collect()
}

fn block_matches_assignment(block: &str, pin: &str, function: &str) -> bool {
    let mut got_pin = false;
    let mut got_function = false;
    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed
            .strip_prefix("pin = ")
            .and_then(|_| quoted_value(trimmed))
            && value == pin
        {
            got_pin = true;
        }
        if let Some(value) = trimmed
            .strip_prefix("function = ")
            .and_then(|_| quoted_value(trimmed))
            && value == function
        {
            got_function = true;
        }
    }
    got_pin && got_function
}

fn remap_pin_fields_in_file(text: &str, from_pin: &str, to_pin: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let rewritten = if let Some((key, _)) = trimmed.split_once('=') {
            let key = key.trim();
            if (key == "tx" || key == "rx" || key == "cs")
                && quoted_value(trimmed) == Some(from_pin)
            {
                format!("{key} = \"{to_pin}\"")
            } else {
                line.to_string()
            }
        } else {
            line.to_string()
        };
        lines.push(rewritten);
    }
    let mut joined = lines.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn rewrite_assignment_pin_line(block: &str, to_pin: &str) -> String {
    let suffix = &block[block.trim_end().len()..];
    let body = block.trim_end();
    let mut out = String::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let rewritten = if trimmed.starts_with("pin = ") {
            format!("pin = \"{to_pin}\"")
        } else {
            line.to_string()
        };
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&rewritten);
    }
    out.push_str(suffix);
    out
}

/// Patch an embedded firmware design file after an assignment fix.
///
/// # Rules
/// - When `to_pin` is set, rewrites the last matching assignment block and mapping tables.
/// - When `to_pin` is absent, drops the last matching assignment block.
/// - Comments and table order outside the edited block stay intact.
pub fn apply_assignment_fix_to_text(
    original: &str,
    from_pin: &str,
    function: &str,
    to_pin: Option<&str>,
) -> Result<String, String> {
    let spans = assignment_blocks(original);
    let mut match_idx = None;
    for (i, (start, end)) in spans.iter().enumerate() {
        let block = &original[*start..*end];
        if block_matches_assignment(block, from_pin, function) {
            match_idx = Some(i);
        }
    }
    let Some(idx) = match_idx else {
        return Err(format!("no assignment for {function} on {from_pin}"));
    };
    let (start, end) = spans[idx];
    let block = &original[start..end];
    let mut text = if let Some(to) = to_pin {
        let new_block = rewrite_assignment_pin_line(block, to);
        let mut patched = String::new();
        patched.push_str(&original[..start]);
        patched.push_str(&new_block);
        patched.push_str(&original[end..]);
        remap_pin_fields_in_file(&patched, from_pin, to)
    } else {
        let mut patched = String::new();
        patched.push_str(&original[..start]);
        patched.push_str(original[end..].trim_start_matches('\n'));
        patched
    };
    if text.ends_with('\n') {
        while text.contains("\n\n\n") {
            text = text.replace("\n\n\n", "\n\n");
        }
    }
    parse_firmware_design(&text)?;
    Ok(text)
}

pub fn load_firmware_context(project: &Project) -> Result<FirmwareContext, String> {
    let design_name = project
        .meta
        .get("firmware_design_file")
        .map(String::as_str)
        .unwrap_or(DEFAULT_DESIGN_FILE);
    let design_file = embedded_file(project, design_name)
        .ok_or_else(|| format!("firmware design file {design_name} is missing"))?;
    let design = parse_firmware_design(&design_file.data)?;
    let mcu_file = embedded_file(project, &design.board.mcu_record)
        .ok_or_else(|| format!("mcu record {} is missing", design.board.mcu_record))?;
    let mcu = parse_mcu_record(&mcu_file.data)?;
    let mcu_component = project
        .components
        .iter()
        .find(|c| c.reference == design.board.mcu)
        .ok_or_else(|| format!("mcu reference {} is not on the schematic", design.board.mcu))?
        .clone();
    Ok(FirmwareContext {
        design,
        mcu,
        mcu_component,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;

    const MINIMAL_BOARD: &str = r#"[board]
name = "T"
manufacturer_id = "TST"
mcu = "U1"
mcu_record = "stm32f405-fixture.mcu.toml"

"#;

    #[test]
    fn design_and_mcu_load_from_embedded_files() -> Result<(), String> {
        let design_text = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let mcu_text = include_str!("../../library/tests/fixtures/stm32f405-fixture.mcu.toml");
        let mut project = Project::default();
        project.files.push(EmbeddedFile {
            name: DEFAULT_DESIGN_FILE.into(),
            data: design_text.into(),
            encoding: String::new(),
        });
        project.files.push(EmbeddedFile {
            name: "stm32f405-fixture.mcu.toml".into(),
            data: mcu_text.into(),
            encoding: String::new(),
        });
        project.components.push(Component {
            id: 1,
            reference: "U1".into(),
            value: "STM32F405".into(),
            kind: "ic_mcu".into(),
            position: pcbcraft_geom::Point { x: 0.0, y: 0.0 },
            rotation: 0.0,
            pins: vec![],
            units: vec![],
            library_symbol: None,
            library_footprint: None,
            part: None,
            fields: vec![],
            sourcing: Default::default(),
            compliance: Default::default(),
            sheet: 0,
            instance: Default::default(),
            prototype: Default::default(),
            include_in_bom: true,
            include_in_placement: true,
        });
        let ctx = load_firmware_context(&project)?;
        assert_eq!(ctx.design.board.name, "TESTFC");
        assert_eq!(ctx.mcu.chip.id, "STM32F405");
        Ok(())
    }

    #[test]
    fn assignment_fix_keeps_leading_lines_when_removing_a_duplicate() -> Result<(), String> {
        let original = format!(
            "# board pin map\n\n{MINIMAL_BOARD}[[assignment]]\npin = \"PA5\"\nfunction = \"USART1_TX\"\n\n[[assignment]]\npin = \"PA5\"\nfunction = \"USART1_TX\"\n"
        );
        let original = original.as_str();
        let patched = apply_assignment_fix_to_text(original, "PA5", "USART1_TX", None)?;
        assert!(
            patched.starts_with("# board pin map"),
            "the comment should stay"
        );
        assert_eq!(
            patched.matches("[[assignment]]").count(),
            1,
            "one assignment block should remain"
        );
        Ok(())
    }

    #[test]
    fn assignment_fix_rewrites_pin_without_reserialising_the_whole_file() -> Result<(), String> {
        let original = format!(
            "# keep me\nunmapped = [\"UNKNOWN_PART\"]\n\n{MINIMAL_BOARD}[[assignment]]\npin = \"PA6\"\nfunction = \"USART1_TX\"\n\n[[serial]]\nport = 0\ntx = \"PA6\"\nrx = \"PA10\"\nfunction = \"USART1\"\n"
        );
        let original = original.as_str();
        let patched = apply_assignment_fix_to_text(original, "PA6", "USART1_TX", Some("PA9"))?;
        assert!(patched.contains("# keep me"), "the comment should stay");
        assert!(
            patched.contains("pin = \"PA9\""),
            "the assignment pin should update"
        );
        assert!(
            patched.contains("tx = \"PA9\""),
            "serial tx should follow the move"
        );
        Ok(())
    }

    #[test]
    fn assignment_fix_on_last_assignment_leaves_following_tables_unchanged() -> Result<(), String> {
        let original = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let gyro_marker = "[[gyro]]";
        let orig_tail = &original[original
            .find(gyro_marker)
            .ok_or("fixture needs gyro table")?..];
        let patched = apply_assignment_fix_to_text(original, "PB15", "SPI2_MOSI", Some("PA8"))?;
        let patch_tail = &patched[patched
            .find(gyro_marker)
            .ok_or("patched design should keep gyro table")?..];
        assert_eq!(
            patch_tail, orig_tail,
            "tables after the last assignment block should be byte-identical"
        );
        Ok(())
    }

    #[test]
    fn assignment_fix_stops_at_table_header_with_trailing_comment() -> Result<(), String> {
        let original = format!(
            "{MINIMAL_BOARD}[[assignment]]\npin = \"PB15\"\nfunction = \"SPI2_MOSI\"\n\n[[gyro]]\ndriver = \"BMI270\"\nspi = \"SPI1\"\ncs = \"PB2\"\n\n[[serial]] # debug port\nport = 0\ntx = \"PA9\"\nrx = \"PA10\"\nfunction = \"USART1\"\n"
        );
        let original = original.as_str();
        let serial_marker = "[[serial]] # debug port";
        let orig_tail = &original[original
            .find(serial_marker)
            .ok_or("fixture needs serial table with comment")?..];
        let patched = apply_assignment_fix_to_text(original, "PB15", "SPI2_MOSI", Some("PA8"))?;
        let patch_tail = &patched[patched
            .find(serial_marker)
            .ok_or("patched design should keep serial table")?..];
        assert_eq!(
            patch_tail, orig_tail,
            "the serial table after a commented header should be byte-identical"
        );
        assert!(
            patched.contains("pin = \"PA8\""),
            "the assignment pin should update"
        );
        Ok(())
    }
}
