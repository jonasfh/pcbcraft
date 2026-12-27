//! Board part reference and value labels: zoom scaling and collision handling.
//!
//! # Dependencies
//! - crates/ui-egui/src/e2e/support.rs
use super::super::*;
use super::support::*;

fn settle_board_shell(ctx: &egui::Context, app: &mut App) {
    app.needs_fit = false;
    for _ in 0..4 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
    pin_board_view(app, ctx);
}

fn board_output(app: &mut App, ctx: &egui::Context, zoom: f32, center: Point) -> egui::FullOutput {
    app.pcb.center = center;
    app.pcb.zoom = zoom;
    pin_board_view(app, ctx);
    frame(ctx, app, vec![], egui::Modifiers::NONE)
}

fn text_screen_rect(text: &egui::epaint::TextShape) -> Rect {
    text.visual_bounding_rect()
}

fn board_text_rect(app: &App, output: &egui::FullOutput, label: &str) -> Option<Rect> {
    let canvas = app.canvas_rect;
    output.shapes.iter().find_map(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        if text.galley.text() != label {
            return None;
        }
        let rect = text_screen_rect(text);
        canvas.intersects(rect).then_some(rect)
    })
}

fn board_reference_top(app: &App, output: &egui::FullOutput, label: &str) -> Option<f32> {
    board_text_rect(app, output, label).map(|rect| rect.min.y)
}

fn board_reference_shapes(app: &App, output: &egui::FullOutput) -> Vec<(String, Rect)> {
    let canvas = app.canvas_rect;
    output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            if !canvas.intersects(text_screen_rect(text)) {
                return None;
            }
            let body = text.galley.text();
            if body.starts_with('R') && body[1..].chars().all(|c| c.is_ascii_digit()) {
                Some((body.to_owned(), text_screen_rect(text)))
            } else {
                None
            }
        })
        .collect()
}

fn references_overlap(shapes: &[(String, Rect)]) -> Option<(String, String)> {
    for i in 0..shapes.len() {
        for j in (i + 1)..shapes.len() {
            if shapes[i].1.intersects(shapes[j].1) {
                return Some((shapes[i].0.clone(), shapes[j].0.clone()));
            }
        }
    }
    None
}

fn painted_board_values(app: &App, output: &egui::FullOutput) -> Vec<String> {
    let canvas = app.canvas_rect;
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if canvas.intersects(text.visual_bounding_rect()) => {
                let body = text.galley.text();
                if body.ends_with('R') && body.chars().any(|c| c.is_ascii_digit()) {
                    Some(body.to_owned())
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

fn place_stacked_pair(app: &mut App) -> Point {
    let center = Point::new(12.0, 12.0);
    app.change_tab(Tab::Pcb);
    app.refresh();
    for (reference, value) in [("R_SHOW", "1R"), ("R_HIDE", "99R")] {
        app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": reference,
                "value": value,
                "position": {"x": center.x, "y": center.y},
            }),
        );
    }
    app.run("board.sync", json!({}));
    app.refresh();
    center
}

fn fill_stacked_reference_board(app: &mut App) -> Result<(), String> {
    app.change_tab(Tab::Pcb);
    app.refresh();
    for index in 1..=6 {
        app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": format!("R{index}"),
                "value": format!("{index}R"),
                "position": {"x": 8.0, "y": 8.0},
            }),
        );
    }
    app.run("board.sync", json!({}));
    app.refresh();
    app.pcb.center = Point::new(8.0, 8.0);
    app.pcb.zoom = 24.0;
    if app.project.board.footprints.len() < 6 {
        return Err(format!(
            "expected six stacked footprints, got {}",
            app.project.board.footprints.len()
        ));
    }
    Ok(())
}

#[test]
fn a_newcomer_zooms_in_and_labels_scale() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    app.refresh();
    app.run(
        "component.add",
        json!({"kind":"resistor","reference":"R_SCALE","value":"1k","position":{"x":20.0,"y":20.0}}),
    );
    app.run("board.sync", json!({}));
    app.change_tab(Tab::Pcb);
    let center = Point::new(20.0, 20.0);
    app.pcb.center = center;
    settle_board_shell(&ctx, &mut app);
    let near = board_output(&mut app, &ctx, 18.0, center);
    let far = board_output(&mut app, &ctx, 7.0, center);
    let near_top = board_reference_top(&app, &near, "R_SCALE")
        .ok_or("the reference is not painted at zoom 18")?;
    let far_top = board_reference_top(&app, &far, "R_SCALE")
        .ok_or("the reference is not painted at zoom 7")?;
    assert!(
        near_top < far_top - 4.0,
        "the reference sits farther above the part when zoomed in: {near_top} vs {far_top}"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_no_label_collisions_on_dense_board() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    fill_stacked_reference_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
    let center = Point::new(8.0, 8.0);
    let output = board_output(&mut app, &ctx, 24.0, center);
    let refs = board_reference_shapes(&app, &output);
    assert!(
        refs.len() >= 6,
        "every stacked reference paints: got {}",
        refs.len()
    );
    let hit = references_overlap(&refs);
    assert!(
        hit.is_none(),
        "stacked references must nudge apart instead of overlapping: {:?}",
        hit
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_value_hidden_when_colliding() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let center = place_stacked_pair(&mut app);
    settle_board_shell(&ctx, &mut app);
    let output = board_output(&mut app, &ctx, 20.0, center);
    let values = painted_board_values(&app, &output);
    assert!(
        values.iter().any(|value| value == "1R"),
        "the clear value paints: got {:?}",
        values
    );
    assert!(
        !values.iter().any(|value| value == "99R"),
        "the blocked value is not painted: got {:?}",
        values
    );
    Ok(())
}