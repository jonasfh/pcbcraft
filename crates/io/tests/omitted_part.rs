//! Assembly exports for parts a build leaves off (issue 1345).
//!
//! # Dependencies
//! - crates/io/src/lib.rs for grouped bill rows and CSV
//! - crates/library/src/omitted_part.rs

use pcbcraft_doc::{Component, ComponentField, Pin, Variant};
use pcbcraft_geom::Point;
use pcbcraft_io::{BomDnp, bom_artifact_csv, bom_rows};
use pcbcraft_library::OmittedPartRecord;
use std::collections::BTreeMap;

fn sample_resistor(id: u64, reference: &str) -> Component {
    Component {
        sourcing: Default::default(),
        sheet: 0,
        instance: None,
        prototype: None,
        id,
        reference: reference.into(),
        value: "10k".into(),
        kind: "resistor".into(),
        position: Point::new(10.0, 10.0),
        rotation: 0.0,
        pins: vec![
            Pin {
                number: "1".into(),
                offset: Point::new(-1.0, 0.0),
                net: None,
                electrical_type: "passive".into(),
                direction: None,
                appearances: vec![],
                name: String::new(),
                unit: 1,
            },
            Pin {
                number: "2".into(),
                name: String::new(),
                offset: Point::new(1.0, 0.0),
                net: None,
                electrical_type: "passive".into(),
                direction: None,
                unit: 1,
                appearances: vec![],
            },
        ],
        units: vec![],
        library_symbol: None,
        library_footprint: None,
        fields: vec![
            ComponentField {
                key: "Manufacturer".into(),
                value: "Acme".into(),
            },
            ComponentField {
                key: "MPN".into(),
                value: "AC-10K-0603".into(),
            },
        ],
        compliance: Default::default(),
        include_in_bom: true,
        include_in_placement: true,
        part: None,
    }
}

fn board_with_dnp_part() -> Result<pcbcraft_doc::Project, String> {
    let mut project = pcbcraft_doc::Project::default();
    project.components.push(sample_resistor(1, "R1"));
    project.components.push(sample_resistor(2, "R2"));
    let mut omitted = BTreeMap::new();
    omitted.insert(
        2,
        OmittedPartRecord {
            reason: Some("optional pull-down".into()),
            first_value: Some("47k".into()),
            risk: Some("bus floats high".into()),
        },
    );
    project.variants.push(Variant {
        name: "Bench".into(),
        note: None,
        dnp: vec![2],
        omitted_parts: omitted,
        footprints: vec![],
    });
    project.validate()?;
    Ok(project)
}

#[test]
fn omitted_part_records_reason_and_value() -> Result<(), String> {
    let project = board_with_dnp_part()?;
    let artifact = bom_rows(&project, &[], Some("Bench"))?;
    assert_eq!(artifact.dnp_lines.len(), 1, "R2 is the only DNP line");
    let line = &artifact.dnp_lines[0];
    assert_eq!(line.omit_reason, "optional pull-down");
    assert_eq!(line.omit_first_value, "47k");
    assert_eq!(line.omit_risk, "bus floats high");
    Ok(())
}

#[test]
fn assembly_output_includes_placement_info() -> Result<(), String> {
    let project = board_with_dnp_part()?;
    let csv = bom_artifact_csv(&project, &[], Some("Bench"), BomDnp::List)?;
    assert!(
        csv.contains("Reason"),
        "the grouped bill names the reason column"
    );
    assert!(
        csv.contains("optional pull-down"),
        "the reason is written for the omitted part"
    );
    assert!(csv.contains("47k"), "the first value to try is written");
    assert!(csv.contains("bus floats high"), "the risk is written");
    Ok(())
}

#[test]
fn existing_parts_list_tests_still_pass() -> Result<(), String> {
    let project = board_with_dnp_part()?;
    let artifact = bom_rows(&project, &[], Some("Bench"))?;
    assert_eq!(
        artifact.lines.len(),
        1,
        "R1 still groups as the populated line"
    );
    assert_eq!(artifact.part_count, 1);
    let csv_off = bom_artifact_csv(&project, &[], Some("Bench"), BomDnp::Exclude)?;
    assert!(
        !csv_off.contains("optional pull-down"),
        "exclude mode still hides DNP rows"
    );
    Ok(())
}
