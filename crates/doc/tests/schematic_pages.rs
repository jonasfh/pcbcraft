//! The schematic page map each wire and label carries round-trips in the project file.

use pcbcraft_doc::Project;

#[test]
fn schematic_pages_round_trip_in_project_json() -> Result<(), String> {
    let mut p = Project::default();
    p.schematic_pages.insert(42, 7);
    p.schematic_pages.insert(99, 7);
    let json = serde_json::to_string(&p).map_err(|e| e.to_string())?;
    assert!(
        json.contains("\"schematic_pages\""),
        "the map is stored in the saved design"
    );
    let back: Project = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    assert_eq!(back.schematic_pages.get(&42), Some(&7));
    assert_eq!(back.schematic_pages.get(&99), Some(&7));
    back.validate().map_err(|e| e.to_string())?;
    Ok(())
}
