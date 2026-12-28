//! Stories for moving parts and symbols with the pointer: routed tracks come
//! with their part, and every picked object is drawn moving while the drag is
//! held.

use super::super::*;
use super::support::*;

fn sample() -> Result<App, String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    Ok(app)
}

fn settle(app: &mut App, tab: Tab) -> egui::Context {
    app.change_tab(tab);
    app.needs_fit = true;
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&ctx, app, vec![], egui::Modifiers::NONE);
    }
    ctx
}

/// The sample with VCC and GND routed, on the Layout tab.
fn routed() -> Result<(egui::Context, App), String> {
    let mut app = sample()?;
    for (from, to) in [((10, "1"), (11, "1")), ((10, "2"), (12, "2"))] {
        app.run(
            "track.route",
            json!({"from":{"footprint":from.0,"pad":from.1},
                   "to":{"footprint":to.0,"pad":to.1},"mode":"octilinear"}),
        );
    }
    if app.project.board.tracks.is_empty() {
        return Err(format!("nothing was routed: {}", app.message));
    }
    let ctx = settle(&mut app, Tab::Pcb);
    Ok((ctx, app))
}

fn screen(app: &App, at: Point) -> egui::Pos2 {
    match app.tab {
        Tab::Pcb => app.pcb.screen(at, app.canvas_rect),
        _ => app.schematic.screen(at, app.canvas_rect),
    }
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Press at `from` and pull to `to`, keeping the button down.
fn hold_drag(ctx: &egui::Context, app: &mut App, from: Point, to: Point) -> egui::Pos2 {
    let (from, to) = (screen(app, from), screen(app, to));
    let mut step = |events| {
        frame(ctx, app, events, egui::Modifiers::NONE);
    };
    step(vec![egui::Event::PointerMoved(from)]);
    step(vec![egui::Event::PointerMoved(from), button(from, true)]);
    for i in 1..=6 {
        step(vec![egui::Event::PointerMoved(
            from + (to - from) * (i as f32 / 6.0),
        )]);
    }
    step(vec![]);
    to
}

fn release(ctx: &egui::Context, app: &mut App, at: egui::Pos2) {
    frame(
        ctx,
        app,
        vec![egui::Event::PointerMoved(at), button(at, false)],
        egui::Modifiers::NONE,
    );
    frame(ctx, app, vec![], egui::Modifiers::NONE);
}

/// Where the canvas paints the text `word`.
fn drawn(ctx: &egui::Context, app: &mut App, word: &str) -> Vec<egui::Pos2> {
    let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
    let canvas = app.canvas_rect;
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == word && canvas.contains(text.pos) => {
                Some(text.pos)
            }
            _ => None,
        })
        .collect()
}

/// Nets other than LED that the checks see as not joined by copper.
fn open_nets(app: &App) -> Result<usize, String> {
    let session = app.session.lock().map_err(|_| "session lock")?;
    let checks = session.checks();
    let nets = checks["airwires"].as_array().ok_or("airwires")?;
    Ok(nets
        .iter()
        .filter_map(|a| a["net"].as_u64())
        .filter(|n| {
            app.project
                .nets
                .iter()
                .any(|net| net.id == *n && net.name != "LED")
        })
        .count())
}

fn part_at(app: &App, id: Id) -> Result<Point, String> {
    app.project
        .footprint(id)
        .map(|f| f.position)
        .ok_or_else(|| "footprint".into())
}

fn undo(app: &mut App) -> Result<(), String> {
    app.session
        .lock()
        .map_err(|_| "session lock")?
        .undo()
        .map_err(|e| e.to_string())?;
    app.refresh();
    Ok(())
}

#[test]
fn a_newcomer_drags_a_routed_part_and_its_tracks_come_along() -> Result<(), String> {
    let (ctx, mut app) = routed()?;
    assert_eq!(open_nets(&app)?, 0, "VCC and GND start routed");
    let from = part_at(&app, 10)?;
    let at = hold_drag(&ctx, &mut app, from, Point::new(11.5, 29.5));
    release(&ctx, &mut app, at);
    assert!(
        part_at(&app, 10)?.distance(from) > 5.0,
        "the part moved: {}",
        app.message
    );
    assert_eq!(open_nets(&app)?, 0, "{:?}", app.project.board.tracks);
    let footprint = app.project.footprint(10).ok_or("footprint")?;
    for number in ["1", "2"] {
        let pad_at = footprint
            .pad_position(number)
            .ok_or_else(|| format!("pad {number}"))?;
        assert!(
            app.project
                .board
                .tracks
                .iter()
                .any(|t| { t.start.distance(pad_at) < 1e-6 || t.end.distance(pad_at) < 1e-6 }),
            "VCC and GND each have a track end on pad {number}: {:?}",
            app.project.board.tracks
        );
    }
    Ok(())
}

#[test]
fn a_newcomer_sees_every_picked_part_and_its_tracks_move_while_dragging() -> Result<(), String> {
    let (ctx, mut app) = routed()?;
    app.set_selection(vec![10, 11]);
    let was = app.project.board.clone();
    let before = drawn(&ctx, &mut app, "R1");
    assert!(!before.is_empty(), "R1 is drawn");
    let from = part_at(&app, 10)?;
    hold_drag(
        &ctx,
        &mut app,
        from,
        Point::new(from.x + 8.0, from.y + 10.0),
    );
    let during = drawn(&ctx, &mut app, "R1");
    assert!(
        during
            .iter()
            .all(|p| before.iter().all(|q| p.distance(*q) > 10.0)),
        "the part that is not under the pointer moves too: {before:?} {during:?}"
    );
    let view = app.drag_view().ok_or("a drag is shown")?;
    assert_ne!(view.board.tracks, was.tracks, "the tracks move too");
    assert_eq!(app.project.board, was, "nothing is committed yet");
    key(&ctx, &mut app, egui::Key::Escape);
    let after = drawn(&ctx, &mut app, "R1");
    assert!(
        after
            .iter()
            .all(|p| before.iter().any(|q| p.distance(*q) < 1.0)),
        "Escape puts them back: {before:?} {after:?}"
    );
    assert_eq!(app.project.board, was);
    Ok(())
}

#[test]
fn a_newcomer_drags_two_parts_and_undoes_once() -> Result<(), String> {
    let (ctx, mut app) = routed()?;
    app.set_selection(vec![10, 11]);
    let was = app.project.board.clone();
    let from = part_at(&app, 10)?;
    let at = hold_drag(&ctx, &mut app, from, Point::new(from.x, from.y + 10.0));
    release(&ctx, &mut app, at);
    assert!(part_at(&app, 11)?.y > 20.0, "{}", app.message);
    assert_eq!(open_nets(&app)?, 0, "{:?}", app.project.board.tracks);
    undo(&mut app)?;
    assert_eq!(app.project.board, was, "one undo puts both parts back");
    Ok(())
}

#[test]
fn a_newcomer_sees_every_picked_symbol_and_its_wires_move_while_dragging() -> Result<(), String> {
    let mut app = sample()?;
    let ctx = settle(&mut app, Tab::Schematic);
    let part = |app: &App, name: &str| -> Result<(Id, Point), String> {
        app.project
            .components
            .iter()
            .find(|c| c.reference == name)
            .map(|c| (c.id, c.position))
            .ok_or_else(|| "part".into())
    };
    let (j1, from) = part(&app, "J1")?;
    let (r1, _) = part(&app, "R1")?;
    app.set_selection(vec![j1, r1]);
    let wires = app.project.drawn_wires.clone();
    assert!(!wires.is_empty(), "the sample is wired");
    let before = drawn(&ctx, &mut app, "R1");
    assert!(!before.is_empty(), "R1 is drawn");
    hold_drag(&ctx, &mut app, from, Point::new(from.x, from.y + 10.0));
    let during = drawn(&ctx, &mut app, "R1");
    assert!(
        during
            .iter()
            .all(|p| before.iter().all(|q| p.distance(*q) > 10.0)),
        "the symbol that is not under the pointer moves too: {before:?} {during:?}"
    );
    let view = app.drag_view().ok_or("a drag is shown")?;
    assert_ne!(view.drawn_wires, wires, "the wires move too");
    assert!(pcbcraft_doc::schematic_wiring_breaks(&view).is_empty());
    key(&ctx, &mut app, egui::Key::Escape);
    let after = drawn(&ctx, &mut app, "R1");
    assert!(
        after
            .iter()
            .all(|p| before.iter().any(|q| p.distance(*q) < 1.0)),
        "Escape puts them back: {before:?} {after:?}"
    );
    assert_eq!(app.project.drawn_wires, wires);
    Ok(())
}

#[test]
fn a_newcomer_clicks_empty_schematic_space() -> Result<(), String> {
    let mut app = sample()?;
    let ctx = settle(&mut app, Tab::Schematic);
    let empty = Point::new(-40.0, -40.0);
    assert!(app.pick_object(empty, 10.0).is_none());
    let at = screen(&app, empty);
    tap_at(&ctx, &mut app, at)?;
    assert!(app.selected.is_none());
    Ok(())
}

#[test]
fn a_newcomer_moves_more_than_a_batch_of_pads_and_undoes_once() -> Result<(), String> {
    let (ctx, mut app) = routed()?;
    for i in 0..130 {
        app.tool_call(
            "pad.add",
            json!({"shape":"circle","width":0.5,
                   "position":{"x":2.0 + f64::from(i % 26) * 2.0,"y":2.0 + f64::from(i / 26) * 2.0}}),
        );
    }
    let _ = &ctx;
    let ids: Vec<Id> = app.project.board.footprints.iter().map(|f| f.id).collect();
    assert!(ids.len() > 128, "{}: {}", ids.len(), app.message);
    let commands: Vec<pcbcraft_engine::Command> = ids
        .iter()
        .map(|id| pcbcraft_engine::Command {
            command: "object.nudge".into(),
            params: json!({"id":id,"dx":0.0,"dy":1.0}),
        })
        .collect();
    let was = app.project.board.clone();
    let mut batches = 0;
    for chunk in commands.chunks(128) {
        let rev = app.revision;
        app.session
            .lock()
            .map_err(|_| "session lock")?
            .batch(chunk, Some(rev))
            .map_err(|e| e.to_string())?;
        app.refresh();
        batches += 1;
    }
    if batches > 1 {
        app.session
            .lock()
            .map_err(|_| "session lock")?
            .squash_last_undo(batches);
    }
    assert!(
        app.project
            .board
            .footprints
            .iter()
            .zip(&was.footprints)
            .all(|(now, old)| (now.position.y - old.position.y - 1.0).abs() < 1e-9),
        "{}",
        app.message
    );
    assert_eq!(
        open_nets(&app)?,
        0,
        "routed nets stay joined after a large move"
    );
    undo(&mut app)?;
    assert_eq!(app.project.board, was, "one undo puts every part back");
    Ok(())
}
