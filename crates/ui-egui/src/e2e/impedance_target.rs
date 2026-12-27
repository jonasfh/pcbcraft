//! Impedance-target findings in the checks sheet.

use super::super::*;
use super::support::*;

#[test]
fn a_newcomer_sees_a_finding_when_the_usb_pair_impedance_misses_the_target() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.run("project.set_auto_sync", json!({"auto_sync": false}));
    for (reference, y) in [("R1", 20.0), ("R2", 34.0)] {
        let x = if reference == "R1" { 10.0 } else { 50.0 };
        app.run(
            "component.add",
            json!({"kind":"resistor","reference":reference,"value":"90 ohm","position":{"x":x,"y":y}}),
        );
    }
    for pin in ["1", "2"] {
        app.run(
            "wire.connect",
            json!({"from":{"component":1,"pin":pin},"to":{"component":2,"pin":pin}}),
        );
    }
    app.run("board.sync", json!({}));
    let nets: Vec<Id> = app
        .project
        .components
        .first()
        .ok_or("parts exist")?
        .pins
        .iter()
        .filter_map(|p| p.net)
        .collect();
    let (net_p, net_n) = (
        *nets.first().ok_or("positive net")?,
        *nets.get(1).ok_or("negative net")?,
    );
    app.run(
        "board.set_diffpair",
        json!({"name":"USB","net_p":net_p,"net_n":net_n,"gap":0.15}),
    );
    app.run(
        "net.set_impedance",
        json!({"id":net_p,"target":90.0,"tolerance_pct":10.0}),
    );
    let width = 0.25;
    for (net, y) in [(net_p, 30.0), (net_n, 30.0 + width + 0.15)] {
        app.run(
            "track.add",
            json!({"net":net,"start":{"x":12.0,"y":y},"end":{"x":48.0,"y":y},"width":width,"layer":"F.Cu"}),
        );
    }
    app.refresh();
    assert!(
        pcbcraft_rules::drc(&app.project)
            .iter()
            .any(|f| f.code == "impedance_target"),
        "tight coupling misses a 90 ohm USB target: {}",
        app.message
    );
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::open_page(&ctx, &mut app, "Checks")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let sample = pcbcraft_rules::drc(&app.project)
        .into_iter()
        .find(|f| f.code == "impedance_target")
        .ok_or("impedance finding exists")?
        .message;
    // The sheet is short and lists the louder findings first: scroll it to the row.
    assert!(
        scrolled_to_at(&ctx, &mut app, &sample, 700.0)?,
        "the checks sheet shows the impedance finding: {sample}"
    );
    Ok(())
}

/// Issue #1021: the Results tab gains a Signal integrity area that lists only
/// the signal integrity findings, separate from the board clearance checks.
#[test]
fn a_newcomer_lists_only_the_signal_integrity_findings() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.run("project.set_auto_sync", json!({"auto_sync": false}));
    for (reference, y) in [("R1", 20.0), ("R2", 34.0)] {
        let x = if reference == "R1" { 10.0 } else { 50.0 };
        app.run(
            "component.add",
            json!({"kind":"resistor","reference":reference,"value":"90 ohm","position":{"x":x,"y":y}}),
        );
    }
    for pin in ["1", "2"] {
        app.run(
            "wire.connect",
            json!({"from":{"component":1,"pin":pin},"to":{"component":2,"pin":pin}}),
        );
    }
    app.run("board.sync", json!({}));
    let nets: Vec<Id> = app
        .project
        .components
        .first()
        .ok_or("parts exist")?
        .pins
        .iter()
        .filter_map(|p| p.net)
        .collect();
    let (net_p, net_n) = (
        *nets.first().ok_or("positive net")?,
        *nets.get(1).ok_or("negative net")?,
    );
    app.run(
        "board.set_diffpair",
        json!({"name":"USB","net_p":net_p,"net_n":net_n,"gap":0.15}),
    );
    app.run(
        "net.set_impedance",
        json!({"id":net_p,"target":90.0,"tolerance_pct":10.0}),
    );
    let width = 0.25;
    for (net, y) in [(net_p, 30.0), (net_n, 30.0 + width + 0.15)] {
        app.run(
            "track.add",
            json!({"net":net,"start":{"x":12.0,"y":y},"end":{"x":48.0,"y":y},"width":width,"layer":"F.Cu"}),
        );
    }
    // A separate clearance violation on two foreign tracks 0.05 mm apart.
    let other = app.project.nets.first().ok_or("a net exists")?.id;
    app.run(
        "track.add",
        json!({"net":other,"start":{"x":5.0,"y":5.0},"end":{"x":10.0,"y":5.0},"width":0.2,"layer":"F.Cu"}),
    );
    app.run(
        "track.add",
        json!({"net":other,"start":{"x":5.0,"y":5.05},"end":{"x":10.0,"y":5.05},"width":0.2,"layer":"F.Cu"}),
    );
    app.refresh();
    assert!(
        pcbcraft_rules::drc(&app.project)
            .iter()
            .any(|f| f.code == "impedance_target"),
        "tight coupling misses a 90 ohm USB target: {}",
        app.message
    );
    let has_clearance = pcbcraft_rules::drc(&app.project)
        .iter()
        .any(|f| f.code == "clearance");
    assert!(
        has_clearance,
        "the close tracks make a clearance finding: {}",
        app.message
    );
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    // Open the Rules and checks dialog from the Edit menu.
    authoring::tests::tap(&ctx, &mut app, "Edit")?;
    authoring::tests::tap(&ctx, &mut app, "Rules and checks…")?;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(app.rules_dialog.open, "the dialog is open");
    // Run the checks.
    tap_id(&ctx, &mut app, "button:Run checks")?;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    // Pick the Signal integrity area; the list then holds only its findings.
    tap_dialog_segment(&ctx, &mut app, "All areas", 3, 5)?;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(
        paints_text(&ctx, &mut app, "Impedance target")?,
        "the signal integrity area shows the impedance finding: {}",
        app.message
    );
    // The clearance finding is not an SI finding; its own sentence must not appear.
    let clearance_text = pcbcraft_rules::drc(&app.project)
        .iter()
        .find(|f| f.code == "clearance")
        .map(|f| f.message.clone())
        .ok_or("the board has a clearance finding")?;
    assert!(
        !paints_text(&ctx, &mut app, &clearance_text)?,
        "the clearance finding is not in the signal integrity area: {clearance_text}"
    );
    Ok(())
}

fn pick_sheet_group(ctx: &egui::Context, app: &mut App, entry: &str) -> Result<(), String> {
    tap_id(ctx, app, "combobox:Group")?;
    for _ in 0..3 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
    authoring::tests::tap(ctx, app, entry)?;
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    Ok(())
}

fn pick_sheet_group_keyboard(ctx: &egui::Context, app: &mut App) -> Result<(), String> {
    tap_id(ctx, app, "combobox:Group")?;
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    key(ctx, app, egui::Key::ArrowDown);
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    key(ctx, app, egui::Key::Enter);
    frame(ctx, app, vec![], egui::Modifiers::NONE);
    Ok(())
}

fn open_finding_from_the_sheet(
    ctx: &egui::Context,
    app: &mut App,
    message: &str,
) -> Result<(), String> {
    assert!(
        scrolled_to_at(ctx, app, message, 700.0)?,
        "the sheet lists the finding: {message}"
    );
    authoring::tests::tap(ctx, app, message)?;
    for _ in 0..3 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
    Ok(())
}

fn board_with_single_ended_impedance_miss(app: &mut App) -> Result<(Id, Id), String> {
    app.run("project.set_auto_sync", json!({"auto_sync": false}));
    let sig = app.project.nets.first().ok_or("a net exists")?.id;
    app.run(
        "net.set_impedance",
        json!({"id": sig, "target": 50.0, "tolerance_pct": 10.0}),
    );
    app.run(
        "track.add",
        json!({"net": sig, "start":{"x":10.0,"y":15.0},"end":{"x":40.0,"y":15.0},"width":0.15,"layer":"F.Cu"}),
    );
    app.refresh();
    let track = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.net == sig)
        .ok_or("a track exists")?
        .id;
    assert!(
        pcbcraft_rules::drc(&app.project)
            .iter()
            .any(|f| f.code == "impedance_target"),
        "narrow track misses the target: {}",
        app.message
    );
    Ok((sig, track))
}

#[test]
fn a_newcomer_sees_the_signal_integrity_finding_and_its_net_properties() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    let (sig, _track) = board_with_single_ended_impedance_miss(&mut app)?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::open_page(&ctx, &mut app, "Checks")?;
    pick_sheet_group_keyboard(&ctx, &mut app)?;
    let sample = pcbcraft_rules::drc(&app.project)
        .into_iter()
        .find(|f| f.code == "impedance_target")
        .ok_or("impedance finding exists")?
        .message;
    assert!(
        paints_text(&ctx, &mut app, &sample)?,
        "signal integrity group lists the finding: {sample}"
    );
    open_finding_from_the_sheet(&ctx, &mut app, &sample)?;
    assert_eq!(
        app.highlight_net,
        Some(sig),
        "the finding highlights its net"
    );
    assert!(
        paints_text(&ctx, &mut app, &t!("si.section.impedance"))?,
        "Properties shows the impedance section: {}",
        app.message
    );
    assert!(
        paints_text(&ctx, &mut app, "hammerstad-microstrip")?,
        "Properties shows method text"
    );
    Ok(())
}

#[test]
fn a_newcomer_applies_the_suggested_width_to_fix_an_impedance_finding() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    let (sig, track) = board_with_single_ended_impedance_miss(&mut app)?;
    let widths_before: Vec<f64> = app
        .project
        .board
        .tracks
        .iter()
        .filter(|t| t.net == sig)
        .map(|t| t.width)
        .collect();
    let sample = pcbcraft_rules::drc(&app.project)
        .into_iter()
        .find(|f| f.code == "impedance_target")
        .ok_or("impedance finding exists")?
        .message;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::open_page(&ctx, &mut app, "Checks")?;
    pick_sheet_group(&ctx, &mut app, "Signal integrity")?;
    open_finding_from_the_sheet(&ctx, &mut app, &sample)?;
    let w = pcbcraft_rules::suggested_width(&app.project, track).ok_or("suggested width")?;
    let label = t!("si.fix_width", width = format!("{w:.2}"));
    assert!(
        paints_text(&ctx, &mut app, &label)?,
        "Properties offers the fix button: {}",
        app.message
    );
    tap_id(&ctx, &mut app, &format!("button:{label}"))?;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(
        pcbcraft_rules::drc(&app.project)
            .iter()
            .all(|f| f.code != "impedance_target"),
        "finding clears after fix: {}",
        app.message
    );
    let widths_after: Vec<f64> = app
        .project
        .board
        .tracks
        .iter()
        .filter(|t| t.net == sig)
        .map(|t| t.width)
        .collect();
    assert_ne!(
        widths_before, widths_after,
        "track widths change in one command"
    );
    Ok(())
}
