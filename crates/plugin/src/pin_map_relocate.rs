//! Fix one firmware pin assignment: drop a duplicate or move an invalid mapping.
//!
//! # Rules
//! - Duplicated functions drop the chosen assignment instead of moving it.
//! - Invalid functions move onto a free alternate pin in the MCU record.
//! - Updates gyro, flash and serial pin fields when a move changes pins.
//!
//! # Dependencies
//! - crates/doc/src/firmware_design.rs `load_firmware_context`
//! - crates/library/src/mcu_record.rs `McuRecord`
//!
//! # Do not
//! - Mutate the project; the engine writes the embedded file.
use pcbcraft_doc::Project;
use pcbcraft_doc::firmware_design::{FirmwareDesign, load_firmware_context};
use std::collections::BTreeSet;

const MAX_PIN_NAME: usize = 32;
const MAX_FUNCTION: usize = 64;

fn bounded(label: &str, value: &str, max: usize) -> Result<(), String> {
    if value.is_empty() || value.len() > max {
        return Err(format!("{label} must be 1 to {max} bytes"));
    }
    Ok(())
}

fn used_pins(design: &FirmwareDesign) -> BTreeSet<&str> {
    design.assignment.iter().map(|a| a.pin.as_str()).collect()
}

fn pin_supports_function(
    record: &pcbcraft_library::mcu_record::McuRecord,
    pin: &str,
    function: &str,
) -> bool {
    record
        .pins
        .iter()
        .find(|p| p.name == pin)
        .is_some_and(|p| p.functions.iter().any(|f| f == function))
}

fn remap_pin_refs(design: &mut FirmwareDesign, from: &str, to: &str) {
    for serial in &mut design.serial {
        if serial.tx == from {
            serial.tx = to.to_string();
        }
        if serial.rx == from {
            serial.rx = to.to_string();
        }
    }
    for gyro in &mut design.gyro {
        if gyro.cs == from {
            gyro.cs = to.to_string();
        }
    }
    for flash in &mut design.flash {
        if flash.cs == from {
            flash.cs = to.to_string();
        }
    }
}

fn pick_alternate(
    used: &BTreeSet<&str>,
    record: &pcbcraft_library::mcu_record::McuRecord,
    function: &str,
    from_pin: &str,
) -> Result<String, String> {
    let mut candidates: Vec<String> = record
        .pins
        .iter()
        .filter(|p| p.functions.iter().any(|f| f == function))
        .map(|p| p.name.clone())
        .filter(|name| name != from_pin && !used.contains(name.as_str()))
        .collect();
    candidates.sort();
    candidates
        .into_iter()
        .next()
        .ok_or_else(|| format!("no free pin supports {function}"))
}

/// Fix one assignment on `from_pin` for `function`.
///
/// # Rules
/// - Drops the last matching row when the function is duplicated.
/// - Moves onto a free alternate pin when the function is invalid on `from_pin`.
/// - Returns the updated design and the destination pin when a move happened.
///
/// # Dependencies
/// - crates/doc/src/firmware_design.rs
///
/// # Do not
/// - Change schematic nets; only the firmware design record changes.
pub fn relocate_assignment(
    project: &Project,
    from_pin: &str,
    function: &str,
) -> Result<(FirmwareDesign, Option<String>), String> {
    bounded("pin", from_pin, MAX_PIN_NAME)?;
    bounded("function", function, MAX_FUNCTION)?;
    let ctx = load_firmware_context(project)?;
    let mut design = ctx.design;
    let matches: Vec<usize> = design
        .assignment
        .iter()
        .enumerate()
        .filter(|(_, a)| a.pin == from_pin && a.function == function)
        .map(|(i, _)| i)
        .collect();
    if matches.is_empty() {
        return Err(format!("no assignment for {function} on {from_pin}"));
    }
    let idx = *matches
        .last()
        .ok_or_else(|| "no assignment index".to_string())?;
    let function_count = design
        .assignment
        .iter()
        .filter(|a| a.function == function)
        .count();
    if function_count > 1 {
        design.assignment.remove(idx);
        return Ok((design, None));
    }
    let valid_on_pin = pin_supports_function(&ctx.mcu, from_pin, function);
    if !valid_on_pin {
        let used = used_pins(&design);
        let to_pin = pick_alternate(&used, &ctx.mcu, function, from_pin)?;
        design.assignment[idx].pin.clone_from(&to_pin);
        remap_pin_refs(&mut design, from_pin, &to_pin);
        return Ok((design, Some(to_pin)));
    }
    Err(format!("{function} on {from_pin} has nothing to fix"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcbcraft_doc::{Component, EmbeddedFile, Project};
    use pcbcraft_geom::Point;

    fn firmware_project(design_text: &str) -> Project {
        let mcu_text = include_str!("../../library/tests/fixtures/stm32f405-fixture.mcu.toml");
        let mut project = Project::default();
        project.files.push(EmbeddedFile {
            name: "firmware-design.toml".into(),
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
            kind: "mcu".into(),
            position: Point::default(),
            rotation: 0.0,
            pins: vec![],
            units: vec![],
            library_symbol: None,
            library_footprint: None,
            fields: vec![],
            sheet: 0,
            compliance: Default::default(),
            include_in_bom: true,
            include_in_placement: true,
            instance: Default::default(),
            part: None,
            prototype: Default::default(),
            sourcing: Default::default(),
        });
        project
    }

    #[test]
    fn duplicate_usart_tx_on_one_pin_drops_the_extra_row() -> Result<(), String> {
        let base = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let conflicting = base
            .replace("function = \"SPI1_SCK\"", "function = \"USART1_TX\"")
            .replace("pin = \"PA9\"", "pin = \"PA5\"");
        let project = firmware_project(&conflicting);
        let (design, to_pin) = relocate_assignment(&project, "PA5", "USART1_TX")?;
        assert!(
            to_pin.is_none(),
            "duplicate functions should be removed, not moved"
        );
        let tx_rows = design
            .assignment
            .iter()
            .filter(|a| a.function == "USART1_TX")
            .count();
        assert_eq!(tx_rows, 1, "one USART1_TX row should remain");
        Ok(())
    }

    #[test]
    fn invalid_function_moves_to_a_pin_that_supports_it() -> Result<(), String> {
        let base = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let mut bad = base.replace(
            "pin = \"PA6\"\nfunction = \"SPI1_MISO\"",
            "pin = \"PA6\"\nfunction = \"USART1_TX\"",
        );
        bad = bad.replace(
            "[[assignment]]\npin = \"PA9\"\nfunction = \"USART1_TX\"\n\n",
            "",
        );
        let project = firmware_project(&bad);
        let (design, to_pin) = relocate_assignment(&project, "PA6", "USART1_TX")?;
        let to_pin = to_pin.ok_or("invalid functions should move to a free pin")?;
        assert_eq!(to_pin, "PA9");
        assert!(
            design
                .assignment
                .iter()
                .any(|a| a.pin == "PA9" && a.function == "USART1_TX"),
            "USART1_TX should sit on PA9 after the move"
        );
        assert!(
            !design
                .assignment
                .iter()
                .any(|a| a.pin == "PA6" && a.function == "USART1_TX"),
            "PA6 should not keep USART1_TX"
        );
        Ok(())
    }
}
