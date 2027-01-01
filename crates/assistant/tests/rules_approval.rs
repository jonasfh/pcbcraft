//! Assistant approval for design rules, net classes and check severity (issue #1339).

use pcbcraft_assistant::{Mode, RULES_EDIT_REASON, Verdict, request, tool_rules_edit_detail};
use pcbcraft_engine::Session;
use serde_json::json;

#[test]
fn assistant_rule_change_shows_old_and_new_values_before_apply() -> Result<(), String> {
    let session = Session::sample().map_err(|e| e.to_string())?;
    let args = json!({
        "command": "board.clearance.set",
        "params": {"clearance": session.project.board.clearance + 0.05},
    });
    assert_eq!(
        request("execute", &args, Mode::Edits, 0, &[]),
        Verdict::Ask(RULES_EDIT_REASON.into())
    );
    let detail =
        tool_rules_edit_detail("execute", &args, &session).ok_or("rules detail missing")?;
    assert!(detail.contains("clearance"));
    assert!(detail.contains("->"));
    Ok(())
}

#[test]
fn assistant_net_class_change_requires_approval_before_apply() -> Result<(), String> {
    let mut session = Session::sample().map_err(|e| e.to_string())?;
    let class = session
        .execute(
            "netclass.add",
            json!({"name": "APR1339", "clearance": 0.2, "width": 0.25}),
            None,
        )
        .map_err(|e| e.to_string())?["result"]["id"]
        .as_u64()
        .ok_or("class id")?;
    let args = json!({
        "command": "netclass.set",
        "params": {"class": class, "width": 0.5},
    });
    assert!(matches!(
        request("execute", &args, Mode::Edits, 0, &[]),
        Verdict::Ask(_)
    ));
    let before = session.project.clone();
    let detail = tool_rules_edit_detail("execute", &args, &session).unwrap_or_default();
    assert!(detail.contains("width"));
    assert_eq!(session.project, before, "reject leaves the board unchanged");
    session
        .execute("netclass.set", json!({"class": class, "width": 0.5}), None)
        .map_err(|e| e.to_string())?;
    let width = session
        .project
        .net_classes
        .iter()
        .find(|c| c.id == class)
        .ok_or("class")?
        .width;
    assert!((width - 0.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn assistant_class_pair_clearance_requires_approval_before_apply() -> Result<(), String> {
    let mut session = Session::sample().map_err(|e| e.to_string())?;
    let class_a = session
        .execute(
            "netclass.add",
            json!({"name": "A", "clearance": 0.2, "width": 0.25}),
            None,
        )
        .map_err(|e| e.to_string())?["result"]["id"]
        .as_u64()
        .ok_or("class a")?;
    let class_b = session
        .execute(
            "netclass.add",
            json!({"name": "B", "clearance": 0.2, "width": 0.25}),
            None,
        )
        .map_err(|e| e.to_string())?["result"]["id"]
        .as_u64()
        .ok_or("class b")?;
    let args = json!({
        "command": "rules.class_pair_set",
        "params": {"class_a": class_a, "class_b": class_b, "clearance": 0.35},
    });
    assert_eq!(
        request("execute", &args, Mode::Edits, 0, &[]),
        Verdict::Ask(RULES_EDIT_REASON.into())
    );
    let detail = tool_rules_edit_detail("execute", &args, &session).ok_or("rules detail")?;
    assert!(detail.contains("class pair"));
    assert!(detail.contains("0.35"));
    Ok(())
}

#[test]
fn assistant_profile_apply_detail_lists_classes_pairs_and_numbers() -> Result<(), String> {
    let mut session = Session::default();
    session
        .execute("net.create", json!({"name": "USB_D+"}), None)
        .map_err(|e| e.to_string())?;
    let args = json!({
        "command": "rules.profile_apply",
        "params": {"id": "usb2"},
    });
    let detail = tool_rules_edit_detail("execute", &args, &session).ok_or("rules detail")?;
    assert!(detail.contains("interface profile"));
    assert!(detail.contains("USB"));
    assert!(detail.contains("->"));
    assert!(detail.contains("90"));
    Ok(())
}

#[test]
fn assistant_finding_severity_change_requires_approval_before_apply() -> Result<(), String> {
    let session = Session::sample().map_err(|e| e.to_string())?;
    let args = json!({
        "command": "rules.severity",
        "params": {"code": "track_width", "severity": "info"},
    });
    assert_eq!(
        request("execute", &args, Mode::Ask, 0, &[]),
        Verdict::Ask(RULES_EDIT_REASON.into())
    );
    let detail = tool_rules_edit_detail("execute", &args, &session).ok_or("rules detail")?;
    assert!(detail.contains("track_width severity"));
    Ok(())
}
