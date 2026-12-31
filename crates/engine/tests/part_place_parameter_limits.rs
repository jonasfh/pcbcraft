//! `part.place` refuses out-of-range parameter maps before it edits the design.

use pcbcraft_engine::{Session, command_params_from_json};
use serde_json::{Value, json};

fn place_with_parameters(parameters: Value) -> Result<Value, String> {
    let mut params = json!({
        "target": "schematic",
        "position": {"x": 10.0, "y": 10.0},
        "kind": "resistor",
    });
    let Some(obj) = params.as_object_mut() else {
        return Err("place params must be a JSON object".into());
    };
    obj.insert("parameters".into(), parameters);
    Ok(params)
}

fn error_text(result: Result<Value, pcbcraft_engine::Error>) -> Result<String, String> {
    match result {
        Ok(_) => Err("expected part.place to fail".into()),
        Err(e) => Ok(e.to_string()),
    }
}

#[test]
fn more_than_32_parameters_are_refused() -> Result<(), String> {
    let mut parameters = serde_json::Map::new();
    for index in 0..33 {
        parameters.insert(format!("k{index:02}"), json!("v"));
    }
    let err = error_text(Session::default().execute(
        "part.place",
        place_with_parameters(parameters.into())?,
        None,
    ))?;
    assert!(
        err.contains("at most 32 parameters can come with a placed part"),
        "unexpected error: {err}"
    );
    Ok(())
}

#[test]
fn an_empty_parameter_key_is_refused() -> Result<(), String> {
    let err = error_text(Session::default().execute(
        "part.place",
        place_with_parameters(json!({"": "value"}))?,
        None,
    ))?;
    assert!(
        err.contains("each part parameter key must be 1 to 64 bytes"),
        "unexpected error: {err}"
    );
    Ok(())
}

#[test]
fn a_parameter_key_longer_than_64_bytes_is_refused() -> Result<(), String> {
    let key = "k".repeat(65);
    let err = error_text(Session::default().execute(
        "part.place",
        place_with_parameters(json!({key: "value"}))?,
        None,
    ))?;
    assert!(
        err.contains("each part parameter key must be 1 to 64 bytes"),
        "unexpected error: {err}"
    );
    Ok(())
}

#[test]
fn a_parameter_value_longer_than_256_bytes_is_refused() -> Result<(), String> {
    let value = "v".repeat(257);
    let err = error_text(Session::default().execute(
        "part.place",
        place_with_parameters(json!({"Rating": value}))?,
        None,
    ))?;
    assert!(
        err.contains("each part parameter value must be at most 256 bytes"),
        "unexpected error: {err}"
    );
    Ok(())
}

#[test]
fn repeated_parameter_keys_are_refused() -> Result<(), String> {
    let text = r#"{"target":"schematic","position":{"x":10.0,"y":10.0},"kind":"resistor","parameters":{"dup":"1","dup":"2"}}"#;
    match command_params_from_json("part.place", text) {
        Ok(_) => Err("expected duplicate parameter keys to be refused".into()),
        Err(e) => {
            let err = e.to_string();
            assert!(
                err.contains("part parameter keys must be unique"),
                "unexpected error: {err}"
            );
            Ok(())
        }
    }
}
