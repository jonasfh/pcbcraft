//! A newcomer adds overlapping parts, plans their moves without applying,
//! applies the plan with placement.legalize, and undoes it in one step.
//!
//! Story: "As a designer I want to see what legalization will move before
//! committing, so I know which locked parts will stay put."

use pcbcraft_engine::Session;
use serde_json::json;

fn id(v: &serde_json::Value) -> Result<u64, String> {
    v["result"]["id"]
        .as_u64()
        .ok_or_else(|| "the command answer has no id".to_string())
}

fn run(
    session: &mut Session,
    command: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    session
        .execute(command, params, None)
        .map_err(|e| e.to_string())
}

/// Create two overlapping footprints and return their component ids.
fn make_overlapping(session: &mut Session) -> Result<(u64, u64), String> {
    let c1 = id(&run(
        session,
        "component.add",
        json!({"kind":"resistor","reference":"R1","value":"1k","position":{"x":10,"y":10}}),
    )?)?;
    let c2 = id(&run(
        session,
        "component.add",
        json!({"kind":"resistor","reference":"R2","value":"1k","position":{"x":10,"y":10}}),
    )?)?;
    run(session, "board.sync", json!({}))?;
    // Move the second footprint to overlap the first.
    let first = session
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.component == c1)
        .ok_or("the first footprint is missing")?;
    let first_pos = first.position;
    let second = session
        .project
        .board
        .footprints
        .iter_mut()
        .find(|f| f.component == c2)
        .ok_or("the second footprint is missing")?;
    second.position = first_pos;
    Ok((c1, c2))
}

#[test]
fn plan_command_returns_moves_without_applying() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let (c1, c2) = make_overlapping(&mut s)?;
    // Run the plan command
    let result = run(
        &mut s,
        "layout.legalize.plan",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    // Verify the plan shows moves
    let plan = &result["result"];
    let Some(moves) = plan["moves"].as_array() else {
        return Err("plan result has no moves array".to_string());
    };
    assert!(!moves.is_empty(), "plan should propose at least one move");
    // Verify the plan did not apply the moves (positions unchanged)
    let f1 = s
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.component == c1)
        .ok_or("R1 footprint missing")?;
    let f2 = s
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.component == c2)
        .ok_or("R2 footprint missing")?;
    assert_eq!(
        f1.position, f2.position,
        "plan should not have applied moves (positions still same)"
    );
    Ok(())
}

#[test]
fn plan_and_apply_is_one_undo_step() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_overlapping(&mut s)?;
    // Record positions before
    let before: Vec<(u64, f64, f64)> = s
        .project
        .board
        .footprints
        .iter()
        .map(|f| (f.id, f.position.x, f.position.y))
        .collect();
    // Plan then apply
    let plan_result = run(
        &mut s,
        "layout.legalize.plan",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    let Some(moves) = plan_result["result"]["moves"].as_array() else {
        return Err("plan result has no moves array".to_string());
    };
    assert!(!moves.is_empty(), "plan should have moves");
    run(
        &mut s,
        "placement.legalize",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    // One undo step restores everything
    s.undo().map_err(|e| e.to_string())?;
    // Verify positions restored
    for (f, (id, x, y)) in s.project.board.footprints.iter().zip(&before) {
        assert_eq!(f.id, *id, "footprint id changed");
        assert_eq!(f.position.x, *x, "x not restored for {}", f.id);
        assert_eq!(f.position.y, *y, "y not restored for {}", f.id);
    }
    Ok(())
}

#[test]
fn plan_shows_locked_parts_will_not_move() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_overlapping(&mut s)?;
    // Lock the first footprint
    let locked_id = {
        let locked = s
            .project
            .board
            .footprints
            .iter_mut()
            .find(|f| f.locked != Some(true))
            .ok_or("no unlocked footprint found")?;
        locked.locked = Some(true);
        locked.id
    };
    // Plan should not propose moving the locked part
    let result = run(
        &mut s,
        "layout.legalize.plan",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    let Some(moves) = result["result"]["moves"].as_array() else {
        return Err("plan result has no moves array".to_string());
    };
    for move_obj in moves {
        let Some(move_id) = move_obj["id"].as_u64() else {
            return Err("move object has no id".to_string());
        };
        assert_ne!(move_id, locked_id, "locked part should not be in plan");
    }
    Ok(())
}

#[test]
fn locked_overlap_is_reported_with_a_plain_message() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_overlapping(&mut s)?;
    for f in &mut s.project.board.footprints {
        f.locked = Some(true);
    }
    let before: Vec<(u64, f64, f64)> = s
        .project
        .board
        .footprints
        .iter()
        .map(|f| (f.id, f.position.x, f.position.y))
        .collect();

    for cmd in ["layout.legalize.plan", "placement.legalize"] {
        let result = run(&mut s, cmd, json!({"scope": {"layers": ["F.Cu"]}}))?;
        let unresolved = result["result"]["unresolved"]
            .as_array()
            .ok_or_else(|| format!("{cmd} result has no unresolved array"))?;
        assert_eq!(
            unresolved.len(),
            1,
            "{cmd} should report the locked overlapping pair in unresolved"
        );
        let msg = result["result"]["message"]
            .as_str()
            .ok_or_else(|| format!("{cmd} result has no plain message"))?;
        assert!(
            msg.contains("R1") && msg.contains("R2"),
            "{cmd} message should name both overlapping references, got: {msg}"
        );
        assert!(
            msg.to_lowercase().contains("unlock"),
            "{cmd} message should tell the user to unlock one of them, got: {msg}"
        );
    }

    for (f, (id, x, y)) in s.project.board.footprints.iter().zip(&before) {
        assert_eq!(f.id, *id, "footprint id should not change");
        assert_eq!(
            f.position.x, *x,
            "locked footprint {} x should not move",
            f.id
        );
        assert_eq!(
            f.position.y, *y,
            "locked footprint {} y should not move",
            f.id
        );
    }
    Ok(())
}

#[test]
fn a_solvable_overlap_has_no_message() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_overlapping(&mut s)?;

    let plan_result = run(
        &mut s,
        "layout.legalize.plan",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    assert!(
        plan_result["result"].get("message").is_none(),
        "a solvable plan should not include a message"
    );

    let apply_result = run(
        &mut s,
        "placement.legalize",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    assert!(
        apply_result["result"].get("message").is_none(),
        "a solvable legalize should not include a message"
    );
    Ok(())
}

/// Stack two parts on a board too small to separate them.
fn make_cramped(session: &mut Session) -> Result<(u64, u64), String> {
    let ids = make_overlapping(session)?;
    session.project.board.width = 4.0;
    session.project.board.height = 3.0;
    for f in &mut session.project.board.footprints {
        f.position.x = 2.0;
        f.position.y = 1.5;
    }
    Ok(ids)
}

#[test]
fn a_locked_part_the_scope_may_move_is_not_reported_as_locked() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_cramped(&mut s)?;
    for f in &mut s.project.board.footprints {
        f.locked = Some(true);
    }
    let scope = json!({"scope": {"layers": ["F.Cu"], "respect_locked": false}});
    for cmd in ["layout.legalize.plan", "placement.legalize"] {
        let result = run(&mut s, cmd, scope.clone())?;
        assert_eq!(
            result["result"]["unresolved"].as_array().map(Vec::len),
            Some(1),
            "{cmd} should still report the pair that has no room"
        );
        assert!(
            result["result"].get("message").is_none(),
            "{cmd} should not blame a lock the scope ignores: {}",
            result["result"]["message"]
        );
    }
    Ok(())
}

#[test]
fn an_overlap_with_a_part_outside_the_scope_is_reported() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let (c1, _) = make_cramped(&mut s)?;
    for cmd in ["layout.legalize.plan", "placement.legalize"] {
        let result = run(&mut s, cmd, json!({"scope": {"components": [c1]}}))?;
        let msg = result["result"]["message"]
            .as_str()
            .ok_or_else(|| format!("{cmd} result has no plain message"))?;
        assert!(
            msg.contains("R1 and R2") && msg.contains("outside the scope"),
            "{cmd} message should name the pair and the scope, got: {msg}"
        );
    }
    Ok(())
}

#[test]
fn several_locked_overlaps_say_which_parts_overlap_which() -> Result<(), String> {
    let mut s = Session::default();
    s.project.auto_sync = false;
    let _ = make_overlapping(&mut s)?;
    for reference in ["R3", "R4"] {
        run(
            &mut s,
            "component.add",
            json!({"kind":"resistor","reference":reference,"value":"1k","position":{"x":40,"y":30}}),
        )?;
    }
    run(&mut s, "board.sync", json!({}))?;
    for (index, f) in s.project.board.footprints.iter_mut().enumerate() {
        let (x, y) = if index < 2 {
            (10.0, 10.0)
        } else {
            (40.0, 30.0)
        };
        f.position.x = x;
        f.position.y = y;
        f.locked = Some(true);
    }
    let result = run(
        &mut s,
        "layout.legalize.plan",
        json!({"scope": {"layers": ["F.Cu"]}}),
    )?;
    let msg = result["result"]["message"]
        .as_str()
        .ok_or("the plan has no plain message")?;
    assert!(
        msg.contains("R1 and R2") && msg.contains("R3 and R4"),
        "the message should keep each overlapping pair together, got: {msg}"
    );
    Ok(())
}
