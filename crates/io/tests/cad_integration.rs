//! Companion CAD import, export and cache behaviour for issue #375.
use pcbcraft_doc::Project;
use pcbcraft_geom::Point;
use pcbcraft_io::{
    MeshLayers, SolidcraftLayers, board_mesh, companion_model_cache_key, load_model_with_part,
    model_reference, solidcraft_board, write_footprint_body,
};
use pcbcraft_library::{FootprintDefinition, FootprintPad};
use serde_json::Value;
use std::path::Path;

type Check = Result<(), String>;

fn resistor_footprint() -> FootprintDefinition {
    FootprintDefinition {
        name: "R0603".into(),
        pads: vec![
            FootprintPad {
                number: "1".into(),
                position: Point::new(-0.45, 0.0),
                size: Point::new(0.55, 0.6),
                ..Default::default()
            },
            FootprintPad {
                number: "2".into(),
                position: Point::new(0.45, 0.0),
                size: Point::new(0.55, 0.6),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

#[test]
fn a_newcomer_imports_a_cad_part_as_3d_model() -> Check {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let def = resistor_footprint();
    def.validate().map_err(|e| e.to_string())?;
    let body_id = "import-body";
    let (project, _step) =
        write_footprint_body(&def, dir.path(), "pkg", body_id, 1.0).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&project).map_err(|e| e.to_string())?;
    let path = project.to_str().ok_or("path")?;
    let model = load_model_with_part(path, &bytes, None).map_err(|e| e.0)?;
    assert!(
        !model.indices.is_empty(),
        "companion stub loads STEP geometry"
    );
    assert_eq!(
        model.triangle_materials.len(),
        model.indices.len() / 3,
        "triangles carry material ids"
    );
    Ok(())
}

#[test]
fn a_newcomer_exports_a_component_to_cad_app() -> Check {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let def = resistor_footprint();
    def.validate().map_err(|e| e.to_string())?;
    let (_project, _step) =
        write_footprint_body(&def, dir.path(), "pkg", "body-1", 0.8).map_err(|e| e.to_string())?;
    let stub_path = dir.path().join("pkg.solidcraft");
    let stub_text = std::fs::read_to_string(&stub_path).map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_str(&stub_text).map_err(|e| e.to_string())?;
    let frame = doc["metadata"]["org.pcbcraft"]["frame"]
        .as_str()
        .ok_or("pad-plane frame missing")?;
    assert_eq!(frame, "footprint_pad_plane");
    let step = dir.path().join("pkg.step");
    assert!(step.is_file(), "STEP sidecar is written beside the stub");
    Ok(())
}

#[test]
fn a_newcomer_exports_board_artifact_to_cad_app() -> Check {
    let project = Project {
        name: "mini".into(),
        ..Project::default()
    };
    let mesh = board_mesh(&project, MeshLayers::default()).map_err(|e| e.to_string())?;
    let text = solidcraft_board(&project, &mesh, SolidcraftLayers::default())
        .map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let components = doc["components"].as_array().ok_or("components missing")?;
    let occurrences = doc["occurrences"].as_array().ok_or("occurrences missing")?;
    assert!(
        !components.is_empty() && !occurrences.is_empty(),
        "board export lists part definitions and placements"
    );
    assert_eq!(
        components.len(),
        occurrences.len(),
        "each component has a placement"
    );
    Ok(())
}

#[test]
fn a_newcomer_reimports_part_keeps_alignment() -> Check {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let def = resistor_footprint();
    def.validate().map_err(|e| e.to_string())?;
    let body_id = "stable-body";
    let (project, _) =
        write_footprint_body(&def, dir.path(), "pkg", body_id, 1.0).map_err(|e| e.to_string())?;
    let path = project.to_str().ok_or("path")?;
    let mut model = model_reference(path, body_id, Some("pkg"));
    model.offset = [1.5, -0.5, 0.25];
    model.rotate = [0.0, 0.0, 90.0];
    let bytes = std::fs::read(&project).map_err(|e| e.to_string())?;
    let key_a = companion_model_cache_key(path, &bytes, None);
    let step_path = dir.path().join("pkg.step");
    let mut step = std::fs::read(&step_path).map_err(|e| e.to_string())?;
    step.push(b' ');
    std::fs::write(&step_path, &step).map_err(|e| e.to_string())?;
    let bytes_b = std::fs::read(&project).map_err(|e| e.to_string())?;
    let key_b = companion_model_cache_key(path, &bytes_b, None);
    assert_eq!(key_a, key_b, "stub bytes unchanged so cache key stays");
    assert_eq!(model.body_id.as_deref(), Some(body_id));
    assert_eq!(model.offset, [1.5, -0.5, 0.25]);
    assert_eq!(model.rotate[2], 90.0);
    let stub = pcbcraft_io::parse_stub(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(stub.body_id.as_deref(), Some(body_id));
    Ok(())
}

#[test]
fn a_newcomer_replaces_model_with_cad_part() -> Check {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut session = pcbcraft_engine::Session::default();
    let mut def = resistor_footprint();
    def.name = "R_test".into();
    def.validate().map_err(|e| e.to_string())?;
    session
        .execute(
            "library.footprint.upsert",
            serde_json::json!({"definition": def}),
            None,
        )
        .map_err(|e| e.to_string())?;
    let directory = dir.path().to_str().ok_or("dir")?;
    let out = session
        .execute(
            "library.footprint.export_companion_cad",
            serde_json::json!({
                "name": "R_test",
                "directory": directory,
                "base_name": "R_test_pkg",
            }),
            None,
        )
        .map_err(|e| e.to_string())?;
    let path = out
        .pointer("/result/path")
        .and_then(Value::as_str)
        .ok_or("export path")?;
    assert!(Path::new(path).is_file());
    let stored = session
        .project
        .library
        .footprints
        .iter()
        .find(|f| f.name == "R_test")
        .and_then(|f| f.model.as_ref())
        .ok_or("model attached")?;
    assert!(pcbcraft_io::is_companion_project_path(&stored.path));
    assert!(stored.body_id.as_ref().is_some_and(|id| !id.is_empty()));
    Ok(())
}
