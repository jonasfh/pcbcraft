//! Move one firmware pin assignment onto a free alternate MCU pin.
//!
//! # Rules
//! - The function must exist on the target pin in the MCU record.
//! - Refuses when no free alternate pin supports the function.
//! - Updates gyro, flash and serial pin fields when the moved pin appears there.
//!
//! # Dependencies
//! - crates/doc/src/firmware_design.rs `load_firmware_context`, `write_firmware_design`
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

/// Move one assignment from `from_pin` onto a free alternate pin for `function`.
///
/// # Rules
/// - Picks the last matching assignment when duplicates exist on `from_pin`.
/// - Returns the updated design and the pin the function moved to.
///
/// # Dependencies
/// - crates/doc/src/firmware_design.rs
///
/// # Do not
/// - Change schematic nets; only the firmware design record moves.
pub fn relocate_assignment(
    project: &Project,
    from_pin: &str,
    function: &str,
) -> Result<(FirmwareDesign, String), String> {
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
    let used = used_pins(&design);
    let to_pin = pick_alternate(&used, &ctx.mcu, function, from_pin)?;
    design.assignment[idx].pin.clone_from(&to_pin);
    remap_pin_refs(&mut design, from_pin, &to_pin);
    Ok((design, to_pin))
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
    fn duplicate_usart_tx_on_one_pin_moves_to_pa9() -> Result<(), String> {
        let base = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let conflicting = base
            .replace("function = \"SPI1_SCK\"", "function = \"USART1_TX\"")
            .replace("pin = \"PA9\"", "pin = \"PA5\"");
        let project = firmware_project(&conflicting);
        let (design, to_pin) = relocate_assignment(&project, "PA5", "USART1_TX")?;
        assert_eq!(to_pin, "PA9");
        let pa5_tx = design
            .assignment
            .iter()
            .filter(|a| a.function == "USART1_TX" && a.pin == "PA5")
            .count();
        let pa9_tx = design
            .assignment
            .iter()
            .filter(|a| a.function == "USART1_TX" && a.pin == "PA9")
            .count();
        assert_eq!(pa5_tx, 1, "one USART1_TX should stay on PA5");
        assert_eq!(pa9_tx, 1, "one USART1_TX should move to PA9");
        Ok(())
    }

    #[test]
    fn invalid_function_moves_to_a_pin_that_supports_it() -> Result<(), String> {
        let base = include_str!("../../library/tests/fixtures/firmware-design.toml");
        let mut bad = base.replace(
            "pin = \"PA6\"\nfunction = \"SPI1_MISO\"",
            "pin = \"PA6\"\nfunction = \"USART1_TX\"",
        );
        bad = bad.replace("[[assignment]]\npin = \"PA9\"\nfunction = \"USART1_TX\"\n\n", "");
        let project = firmware_project(&bad);
        let (design, to_pin) = relocate_assignment(&project, "PA6", "USART1_TX")?;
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