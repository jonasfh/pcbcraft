//! Export validation for fabrication packages (issue #415).

use pcbcraft_doc::Project;
use pcbcraft_geom::Point;
use pcbcraft_io::{
    ipc2581_text, odb_package, stored_zip_entry, stored_zip_entry_names,
    validate_fabrication_package_file, validate_ipc2581_document, validate_odb_package,
    zip_entries,
};

const BROKEN_IPC2581: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content roleRef="Owner">
    <FunctionMode mode="NOT_A_MODE"/>
  </Content>
</IPC-2581>"#;

fn sample_odb_project() -> Result<Project, String> {
    let mut project = Project {
        name: "sample_board".into(),
        ..Project::default()
    };
    project.nets.push(pcbcraft_doc::Net {
        id: 500,
        name: "GND".into(),
        ..Default::default()
    });
    project.board.tracks.push(pcbcraft_doc::Track {
        id: 501,
        net: 500,
        start: Point::new(5.0, 5.0),
        end: Point::new(40.0, 30.0),
        width: 0.3,
        layer: pcbcraft_doc::Layer::Front,
        arc: None,
        preserved: Default::default(),
    });
    project.board.vias.push(pcbcraft_doc::Via {
        id: 502,
        net: 500,
        position: Point::new(12.0, 12.0),
        diameter: 0.6,
        drill: 0.3,
        from_layer: None,
        to_layer: None,
        covering: None,
        backdrill: Default::default(),
        covering_bottom: Default::default(),
        preserved: Default::default(),
    });
    project.validate()?;
    Ok(project)
}

#[test]
fn ipc2581_schema_rejects_a_deliberately_broken_document() -> Result<(), String> {
    let err = ipc2581::validate(BROKEN_IPC2581)
        .err()
        .ok_or("invalid mode must fail schema validation")?
        .to_string();
    assert!(
        err.to_ascii_lowercase().contains("schema"),
        "schema errors are reported: {err}"
    );
    Ok(())
}

#[test]
fn sample_board_odb_package_passes_layout_validation() -> Result<(), String> {
    let bytes = odb_package(&sample_odb_project()?)?;
    validate_odb_package(&bytes)?;
    validate_fabrication_package_file("odb", "board.odb.zip", &bytes)?;
    Ok(())
}

fn odb_zip_without_entries(bytes: &[u8], drop: &[&str]) -> Result<Vec<u8>, String> {
    let names = stored_zip_entry_names(bytes)?;
    let entries: Vec<(String, Vec<u8>)> = names
        .iter()
        .filter(|name| !drop.contains(&name.as_str()))
        .map(|name| stored_zip_entry(bytes, name).map(|body| (name.clone(), body)))
        .collect::<Result<_, _>>()?;
    zip_entries(&entries)
}

fn odb_zip_with_renamed_feature(bytes: &[u8], from: &str, to: &str) -> Result<Vec<u8>, String> {
    let names = stored_zip_entry_names(bytes)?;
    let body = stored_zip_entry(bytes, from)?;
    let entries: Vec<(String, Vec<u8>)> = names
        .iter()
        .filter(|name| name.as_str() != from)
        .map(|name| stored_zip_entry(bytes, name).map(|body| (name.clone(), body)))
        .chain(std::iter::once(Ok((to.to_string(), body))))
        .collect::<Result<_, _>>()?;
    zip_entries(&entries)
}

fn job_prefix(bytes: &[u8]) -> Result<String, String> {
    let names = stored_zip_entry_names(bytes)?;
    let job = names[0]
        .split('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or("ODB package has no job folder")?;
    Ok(format!("{job}/"))
}

fn four_layer_odb_project() -> Result<Project, String> {
    let mut project = Project::default();
    project.board.layer_records = vec![
        pcbcraft_doc::LayerRecord {
            name: "F.Cu".into(),
            kind: "copper".into(),
            thickness: 0.035,
            copper_role: Some("signal".into()),
            ..Default::default()
        },
        pcbcraft_doc::LayerRecord {
            name: "In1.Cu".into(),
            kind: "copper".into(),
            thickness: 0.0175,
            copper_role: Some("plane".into()),
            ..Default::default()
        },
        pcbcraft_doc::LayerRecord {
            name: "In2.Cu".into(),
            kind: "copper".into(),
            thickness: 0.0175,
            copper_role: None,
            ..Default::default()
        },
        pcbcraft_doc::LayerRecord {
            name: "B.Cu".into(),
            kind: "copper".into(),
            thickness: 0.035,
            copper_role: Some("signal".into()),
            ..Default::default()
        },
    ];
    project.validate()?;
    Ok(project)
}

#[test]
fn odb_validation_rejects_a_package_when_a_copper_feature_file_is_missing() -> Result<(), String> {
    let bytes = odb_package(&sample_odb_project()?)?;
    let prefix = job_prefix(&bytes)?;
    let missing = format!("{prefix}features/top");
    let trimmed = odb_zip_without_entries(&bytes, &[missing.as_str()])?;
    let err = validate_odb_package(&trimmed)
        .err()
        .ok_or("a copper layer file is required for every matrix row")?;
    assert!(
        err.contains(&missing),
        "missing layer files are named in the error: {err}"
    );
    Ok(())
}

#[test]
fn rejects_copper_layer_replaced_by_unrelated_features_entry() -> Result<(), String> {
    let bytes = odb_package(&sample_odb_project()?)?;
    let prefix = job_prefix(&bytes)?;
    let top = format!("{prefix}features/top");
    let bottom = format!("{prefix}features/bottom");
    let bottom_body = stored_zip_entry(&bytes, &bottom)?;
    let unrelated = format!("{prefix}features/unrelated_layer");
    let entries: Vec<(String, Vec<u8>)> = stored_zip_entry_names(&bytes)?
        .into_iter()
        .filter(|name| name != &top)
        .map(|name| stored_zip_entry(&bytes, &name).map(|body| (name, body)))
        .collect::<Result<_, _>>()?;
    let mut entries = entries;
    entries.push((unrelated.clone(), bottom_body));
    let bad = zip_entries(&entries)?;
    let err = validate_odb_package(&bad)
        .err()
        .ok_or("an unrelated features entry must be rejected")?;
    assert!(
        err.contains(&top) || err.contains(&unrelated),
        "the error names the missing or unexpected file: {err}"
    );
    Ok(())
}

#[test]
fn rejects_copper_layer_replaced_by_duplicate_other_layer_features_entry() -> Result<(), String> {
    let bytes = odb_package(&four_layer_odb_project()?)?;
    let prefix = job_prefix(&bytes)?;
    let in1 = format!("{prefix}features/in1_cu");
    let in2 = format!("{prefix}features/in2_cu");
    let in2_body = stored_zip_entry(&bytes, &in2)?;
    let duplicate = format!("{prefix}features/in2_cu_extra");
    let entries: Vec<(String, Vec<u8>)> = stored_zip_entry_names(&bytes)?
        .into_iter()
        .filter(|name| name != &in1)
        .map(|name| stored_zip_entry(&bytes, &name).map(|body| (name, body)))
        .collect::<Result<_, _>>()?;
    let mut entries = entries;
    entries.push((duplicate.clone(), in2_body));
    let bad = zip_entries(&entries)?;
    let err = validate_odb_package(&bad)
        .err()
        .ok_or("a duplicate of another layer features tree must be rejected")?;
    assert!(
        err.contains(&in1) || err.contains(&duplicate),
        "the error names the missing or unexpected file: {err}"
    );
    Ok(())
}

#[test]
fn error_message_names_missing_or_unexpected_feature_file() -> Result<(), String> {
    let bytes = odb_package(&sample_odb_project()?)?;
    let prefix = job_prefix(&bytes)?;
    let top = format!("{prefix}features/top");
    let bad =
        odb_zip_with_renamed_feature(&bytes, &top, &format!("{prefix}features/not_in_matrix"))?;
    let err = validate_odb_package(&bad)
        .err()
        .ok_or("renamed feature files must fail validation")?;
    assert!(
        err.contains(&top) || err.contains("not_in_matrix"),
        "the error names the missing or unexpected file: {err}"
    );
    Ok(())
}

#[test]
fn two_layer_package_from_odb_package_passes_validate_odb_package() -> Result<(), String> {
    let bytes = odb_package(&sample_odb_project()?)?;
    validate_odb_package(&bytes)?;
    Ok(())
}

#[test]
fn four_layer_package_from_odb_package_passes_validate_odb_package() -> Result<(), String> {
    let bytes = odb_package(&four_layer_odb_project()?)?;
    validate_odb_package(&bytes)?;
    Ok(())
}

#[test]
fn odb_validation_rejects_an_archive_without_the_job_tree() -> Result<(), String> {
    let err = validate_odb_package(b"PK\x03\x04not-a-tree")
        .err()
        .ok_or("random bytes are not an ODB++ package")?;
    assert!(
        err.contains("ZIP") || err.contains("corrupt") || err.contains("directory"),
        "zip problems are reported: {err}"
    );
    Ok(())
}

#[test]
fn legacy_ipc2581_export_is_rejected_for_fabrication_packages() -> Result<(), String> {
    // The one exporter writes the schema revision C document, so it passes.
    let text = ipc2581_text(&Project::default())?;
    validate_ipc2581_document(&text)?;
    validate_fabrication_package_file("ipc2581", "board.xml", text.as_bytes())?;
    // A document in the old custom shape is refused, alone and as a package file.
    let legacy =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<EDA3D version=\"IPC-2581\"></EDA3D>\n";
    assert!(
        validate_ipc2581_document(legacy).is_err(),
        "the legacy root element is not schema-valid"
    );
    assert!(
        validate_fabrication_package_file("ipc2581", "board.xml", legacy.as_bytes()).is_err(),
        "packages refuse legacy IPC-2581 output"
    );
    Ok(())
}
