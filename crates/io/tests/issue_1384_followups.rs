//! Regression checks from the review follow-ups in issue #1384.

use std::path::Path;

#[test]
fn the_handedness_pad_length_fix_is_recorded_in_changes() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.changes/fix-main-pad-length.md");
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !text.contains("type: fix") {
        return Err("fix-main-pad-length changeset missing type: fix".into());
    }
    if !text.contains("area: io") {
        return Err("fix-main-pad-length changeset missing area: io".into());
    }
    if !text.contains("pad_length") {
        return Err("fix-main-pad-length summary should mention pad_length".into());
    }
    Ok(())
}

#[test]
fn footprint_handedness_keeps_pad_length_before_thermal_size() -> Result<(), String> {
    let src = include_str!("footprint_handedness.rs");
    if src.contains("thermal_size: 0.0,\n        pad_length:") {
        return Err(
            "pad_length must appear before thermal_size in LandPatternParams literals".into(),
        );
    }
    if !src.contains("pad_length: 0.0") {
        return Err("footprint_handedness should set pad_length on generated family params".into());
    }
    let pad = src
        .find("pad_length: 0.0")
        .ok_or("pad_length field not found")?;
    let thermal = src
        .find("thermal_size: 0.0")
        .ok_or("thermal_size field not found")?;
    if pad > thermal {
        return Err("pad_length must come before thermal_size in the source file".into());
    }
    Ok(())
}
