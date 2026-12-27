//! Content checks for docs/adr-0002-hitl-serial-usb.md.
//!
//! # Rules
//! - Checks are pure over file text; `check` is the only place that reads the repo root.
//!
//! # Dependencies
//! - docs/adr-0002-hitl-serial-usb.md
//! - docs/doc-standard.md
//!
//! # Do not
//! - Call the network from CI; match on fixed substrings from the decision record.
use std::path::Path;

const ADR: &str = "docs/adr-0002-hitl-serial-usb.md";

/// Validates the hardware in the loop serial and USB ADR against the SIM-7-01 acceptance list.
pub fn check(root: &Path) -> Result<(), String> {
    let text = read(root, ADR)?;
    let errors = check_text(&text);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn check_text(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let need = |errors: &mut Vec<String>, ok: bool, msg: &str| {
        if !ok {
            errors.push(format!("{ADR}: {msg}"));
        }
    };
    need(
        &mut errors,
        text.contains("SerialPort") && text.contains("UsbDevice"),
        "expected trait names SerialPort and UsbDevice",
    );
    need(
        &mut errors,
        text.contains("WebSerial") && text.contains("WebUSB"),
        "expected WebSerial and WebUSB sections",
    );
    need(
        &mut errors,
        text.contains("| WebSerial | 89 |") && text.contains("| WebUSB | 61 |"),
        "expected browser support table rows for WebSerial 89 and WebUSB 61",
    );
    need(
        &mut errors,
        text.contains("Firefox") && text.contains("151"),
        "expected Firefox 151 for WebSerial in the support table",
    );
    need(
        &mut errors,
        text.contains("Unavailable"),
        "expected fallback Unavailable when the API is missing",
    );
    need(
        &mut errors,
        text.contains("navigator.serial") && text.contains("navigator.usb"),
        "expected navigator.serial and navigator.usb in the fallback section",
    );
    need(
        &mut errors,
        text.contains("serialport") && text.contains("MPL-2.0"),
        "expected serialport with MPL-2.0 licence",
    );
    need(
        &mut errors,
        text.contains("no native USB dependency"),
        "expected version one adds no native USB dependency",
    );
    need(
        &mut errors,
        !text.contains("USB syscalls"),
        "must not claim native USB syscalls in version one",
    );
    need(
        &mut errors,
        !text.contains("Chrome 63"),
        "must not repeat the wrong Chrome 63 WebSerial version",
    );
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn docs_check_serial_usb_traits() -> Result<(), String> {
        let root = crate::root()?;
        check(&root)
    }

    #[test]
    fn missing_unavailable_fails() -> Result<(), String> {
        let sample = "# ADR\nSerialPort UsbDevice WebSerial WebUSB\n| WebSerial | 89 |\n| WebUSB | 61 |\nFirefox 151\nserialport MPL-2.0\nno native USB dependency\nnavigator.serial navigator.usb\n";
        let errs = check_text(sample);
        if errs.is_empty() {
            return Err("expected missing Unavailable to fail".into());
        }
        Ok(())
    }

    #[test]
    fn usb_syscalls_fail() -> Result<(), String> {
        let sample = "SerialPort UsbDevice WebSerial WebUSB Unavailable navigator.serial navigator.usb serialport MPL-2.0 no native USB dependency | WebSerial | 89 | | WebUSB | 61 | Firefox 151 USB syscalls\n";
        let errs = check_text(sample);
        if errs.iter().any(|e| e.contains("USB syscalls")) {
            Ok(())
        } else {
            Err(format!("expected USB syscalls error, got {errs:?}"))
        }
    }

    #[test]
    fn check_reads_adr_from_disk() -> Result<(), String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .ok_or("no parent")?;
        check(root)
    }
}
