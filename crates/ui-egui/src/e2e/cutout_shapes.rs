//! A person cuts shapes out of the board with the real controls: the shape
//! picker, clicks and drags on the canvas, and the Properties buttons.

use super::super::*;
use super::board::right_click;
use super::modifiers::{click, drag, screen_of};
use super::support::*;
use egui::Modifiers;
use pcbcraft_geom::Point;

/// An empty 60 by 40 board on the Layout tab with the Cutout tool armed.
fn bare_board() -> Result<(egui::Context, App), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.run(
        "board.set_outline",
        json!({"points":[{"x":0.0,"y":0.0},{"x":60.0,"y":0.0},{"x":60.0,"y":40.0},{"x":0.0,"y":40.0}]}),
    );
    app.change_tab(Tab::Pcb);
    app.refresh();
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], Modifiers::NONE);
    }
    tap_strip(&ctx, &mut app, "button:Cutout")?;
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    Ok((ctx, app))
}

fn click_board(ctx: &egui::Context, app: &mut App, x: f64, y: f64) {
    let at = screen_of(app, Point::new(x, y));
    click(ctx, app, at, Modifiers::NONE);
}

fn only_extent(app: &App) -> Result<(Point, Point), String> {
    match app.project.board.cutouts.as_slice() {
        [cut] => Ok(cut.extent()),
        other => Err(format!("one cut-out, not {}: {}", other.len(), app.message)),
    }
}

fn spans(app: &App, lo: (f64, f64), hi: (f64, f64)) -> Result<(), String> {
    let (a, b) = only_extent(app)?;
    let gap = a.distance(Point::new(lo.0, lo.1)) + b.distance(Point::new(hi.0, hi.1));
    if gap < 0.6 {
        Ok(())
    } else {
        Err(format!(
            "the cut spans {a:?} to {b:?}, not {lo:?} to {hi:?}"
        ))
    }
}

#[test]
fn a_newcomer_cuts_every_box_shape_with_two_clicks() -> Result<(), String> {
    for label in ["Rectangle", "Rounded", "Ellipse", "L shape", "Chamfered"] {
        let (ctx, mut app) = bare_board()?;
        authoring::tests::tap(&ctx, &mut app, label)?;
        click_board(&ctx, &mut app, 10.0, 10.0);
        click_board(&ctx, &mut app, 30.0, 22.0);
        spans(&app, (10.0, 10.0), (30.0, 22.0)).map_err(|e| format!("{label}: {e}"))?;
    }
    Ok(())
}

#[test]
fn a_newcomer_cuts_a_polygon_and_a_freehand_shape() -> Result<(), String> {
    let (ctx, mut app) = bare_board()?;
    authoring::tests::tap(&ctx, &mut app, "Polygon")?;
    click_board(&ctx, &mut app, 30.0, 20.0);
    click_board(&ctx, &mut app, 38.0, 20.0);
    let first = app.project.board.cutouts.first().ok_or("a polygon")?;
    assert_eq!(first.edges().0.len(), 6, "{}", app.message);
    authoring::tests::tap(&ctx, &mut app, "Freehand")?;
    for (x, y) in [(5.0, 5.0), (15.0, 5.0), (10.0, 14.0)] {
        click_board(&ctx, &mut app, x, y);
    }
    key(&ctx, &mut app, egui::Key::Enter);
    let drawn = app.project.board.cutouts.get(1).ok_or("a freehand cut")?;
    assert_eq!(drawn.edges().0.len(), 3, "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_reshapes_a_cutout_by_its_handles_and_undoes_it() -> Result<(), String> {
    let (ctx, mut app) = bare_board()?;
    authoring::tests::tap(&ctx, &mut app, "Rectangle")?;
    click_board(&ctx, &mut app, 10.0, 10.0);
    click_board(&ctx, &mut app, 30.0, 22.0);
    let id = app.project.board.cutouts.first().ok_or("a cut")?.id;
    app.tool = Tool::Select;
    app.select(Some(id));
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    // Drag the corner at (10, 10) outward.
    let from = screen_of(&app, Point::new(10.0, 10.0));
    let to = screen_of(&app, Point::new(5.0, 5.0));
    drag(&ctx, &mut app, from, to, Modifiers::NONE);
    spans(&app, (5.0, 5.0), (30.0, 22.0))?;
    // Bend a side by dragging the round curve marker on the right edge (not the stroke).
    let from = screen_of(&app, Point::new(30.7, 16.0));
    let to = screen_of(&app, Point::new(34.7, 16.0));
    drag(&ctx, &mut app, from, to, Modifiers::NONE);
    let (_, arcs) = app.project.board.cutouts.first().ok_or("a cut")?.edges();
    assert!(arcs.iter().any(Option::is_some), "{}", app.message);
    app.tool_call("undo", json!({}));
    app.refresh();
    let (_, arcs) = app.project.board.cutouts.first().ok_or("a cut")?.edges();
    assert!(arcs.iter().all(Option::is_none), "one undo step per edit");
    Ok(())
}

#[test]
fn a_newcomer_turns_a_drawn_box_into_a_cutout() -> Result<(), String> {
    let (ctx, mut app) = bare_board()?;
    app.run(
        "graphic.add",
        json!({"layer":"board","shape":"rect","points":[{"x":12.0,"y":8.0},{"x":24.0,"y":18.0}],"width":0.15,"sublayer":"F.SilkS"}),
    );
    app.refresh();
    let id = app.project.graphics.first().ok_or("a drawn box")?.id;
    app.tool = Tool::Select;
    app.select(Some(id));
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Cut out this shape")?;
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    spans(&app, (12.0, 8.0), (24.0, 18.0))?;
    assert!(
        app.project.graphics.is_empty(),
        "the drawing became the cut"
    );
    Ok(())
}

/// A rectangle cut-out from (10, 10) to (30, 22), selected with the Select tool.
fn selected_box() -> Result<(egui::Context, App), String> {
    let (ctx, mut app) = bare_board()?;
    authoring::tests::tap(&ctx, &mut app, "Rectangle")?;
    click_board(&ctx, &mut app, 10.0, 10.0);
    click_board(&ctx, &mut app, 30.0, 22.0);
    let id = app.project.board.cutouts.first().ok_or("a cut")?.id;
    app.tool = Tool::Select;
    app.select(Some(id));
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    Ok((ctx, app))
}

#[test]
fn a_newcomer_moves_a_side_by_dragging_and_with_the_arrows() -> Result<(), String> {
    let (ctx, mut app) = selected_box()?;
    // Grab the right side away from its curve marker.
    let from = screen_of(&app, Point::new(30.0, 13.0));
    let to = screen_of(&app, Point::new(36.0, 13.0));
    drag(&ctx, &mut app, from, to, Modifiers::NONE);
    spans(&app, (10.0, 10.0), (36.0, 22.0))?;
    key(&ctx, &mut app, egui::Key::ArrowRight);
    let (_, hi) = only_extent(&app)?;
    assert!((hi.x - 36.5).abs() < 1e-6, "one grid step: {hi:?}");
    app.tool_call("undo", json!({}));
    app.tool_call("undo", json!({}));
    app.refresh();
    spans(&app, (10.0, 10.0), (30.0, 22.0))
}

#[test]
fn a_newcomer_moves_a_side_with_the_typed_offset_in_properties() -> Result<(), String> {
    let (ctx, mut app) = selected_box()?;
    click_board(&ctx, &mut app, 30.0, 13.0);
    type_into(&ctx, &mut app, "spinbutton:Side offset", "3")?;
    authoring::tests::tap(&ctx, &mut app, "Move side")?;
    spans(&app, (10.0, 10.0), (33.0, 22.0))
}

#[test]
fn a_newcomer_removes_a_corner_from_the_right_click_menu_without_picking_first()
-> Result<(), String> {
    let (ctx, mut app) = selected_box()?;
    let corner = screen_of(&app, Point::new(30.0, 22.0));
    right_click(&ctx, &mut app, corner);
    assert!(
        paints_text(&ctx, &mut app, "Remove corner")?,
        "right click on a corner opens remove: {}",
        app.message
    );
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        Modifiers::NONE,
    );
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], Modifiers::NONE);
    }
    let cut = app.project.board.cutouts.first().ok_or("the cut stays")?;
    assert_eq!(cut.edges().0.len(), 3, "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_removes_a_corner_with_delete_and_keeps_the_cutout() -> Result<(), String> {
    let (ctx, mut app) = selected_box()?;
    click_board(&ctx, &mut app, 30.0, 22.0);
    key(&ctx, &mut app, egui::Key::Delete);
    let cut = app.project.board.cutouts.first().ok_or("the cut stays")?;
    assert_eq!(cut.edges().0.len(), 3, "{}", app.message);
    click_board(&ctx, &mut app, 10.0, 10.0);
    key(&ctx, &mut app, egui::Key::Delete);
    let cut = app.project.board.cutouts.first().ok_or("the cut stays")?;
    assert_eq!(cut.edges().0.len(), 3, "never below three: {}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_moves_a_side_and_removes_a_corner_on_a_drawn_board_polygon() -> Result<(), String> {
    let (ctx, mut app) = bare_board()?;
    app.run(
        "graphic.add",
        json!({
            "layer": "board",
            "shape": "polygon",
            "points": [
                {"x": 10.0, "y": 10.0},
                {"x": 25.0, "y": 10.0},
                {"x": 25.0, "y": 20.0},
                {"x": 10.0, "y": 20.0}
            ],
            "width": 0.15,
            "sublayer": "F.SilkS"
        }),
    );
    app.refresh();
    let id = app
        .project
        .graphics
        .iter()
        .find(|g| g.layer == "board" && g.shape == "polygon")
        .ok_or("a board polygon")?
        .id;
    app.tool = Tool::Select;
    app.select(Some(id));
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    let from = screen_of(&app, Point::new(25.0, 14.0));
    let to = screen_of(&app, Point::new(30.0, 14.0));
    drag(&ctx, &mut app, from, to, Modifiers::NONE);
    let graphic = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == id)
        .ok_or("the polygon stays")?;
    let hi_x = graphic
        .points
        .iter()
        .map(|p| p.x)
        .fold(f64::NEG_INFINITY, f64::max);
    if (hi_x - 30.0).abs() > 0.6 {
        return Err(format!(
            "the right side moved outward to about 30 mm, not {hi_x}: {}",
            app.message
        ));
    }
    click_board(&ctx, &mut app, 30.0, 20.0);
    key(&ctx, &mut app, egui::Key::Delete);
    let graphic = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == id)
        .ok_or("the polygon stays")?;
    assert_eq!(
        graphic.points.len(),
        3,
        "corner delete leaves three corners: {}",
        app.message
    );
    Ok(())
}

#[test]
fn a_newcomer_deletes_a_board_corner() -> Result<(), String> {
    let (ctx, mut app) = bare_board()?;
    app.tool = Tool::Select;
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    click_board(&ctx, &mut app, 60.0, 40.0);
    key(&ctx, &mut app, egui::Key::Delete);
    assert_eq!(
        app.project.board.outline.as_ref().map(Vec::len),
        Some(3),
        "{}",
        app.message
    );
    Ok(())
}
