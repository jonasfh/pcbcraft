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

fn board_canvas_text_height(app: &App, output: &egui::FullOutput, label: &str) -> Option<f32> {
    let canvas = app.canvas_rect;
    output.shapes.iter().find_map(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        if text.galley.text() != label {
            return None;
        }
        let rect = text_screen_rect(text);
        if !canvas.intersects(rect) {
            return None;
        }
        Some(text.galley.size().y)
    })
}

fn text_screen_rect(text: &egui::epaint::TextShape) -> Rect {
    text.visual_bounding_rect()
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

fn fill_dense_board(app: &mut App) -> Result<(), String> {
    app.change_tab(Tab::Pcb);
    app.refresh();
    let pitch = 4.0;
    let mut index = 1;
    for row in 0..7 {
        for col in 0..8 {
            let reference = format!("R{index}");
            app.run(
                "component.add",
                json!({
                    "kind": "resistor",
                    "reference": reference,
                    "value": format!("{index}R"),
                    "position": {"x": col as f64 * pitch, "y": row as f64 * pitch},
                }),
            );
            index += 1;
        }
    }
    app.run("board.sync", json!({}));
    app.refresh();
    app.pcb.center = Point::new(14.0, 12.0);
    app.pcb.zoom = 12.0;
    if app.project.board.footprints.len() < 55 {
        return Err(format!(
            "expected at least 55 footprints, got {}",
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
    let near_h = board_canvas_text_height(&app, &near, "R_SCALE")
        .ok_or("the reference is not painted at 18")?;
    let far_h = board_canvas_text_height(&app, &far, "R_SCALE")
        .ok_or("the reference is not painted at 7")?;
    assert!(
        near_h > far_h * 1.3,
        "the reference grows with zoom: {near_h} at 18 and {far_h} at 7"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_no_label_collisions_on_dense_board() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    fill_dense_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
    let center = Point::new(14.0, 12.0);
    let output = board_output(&mut app, &ctx, 12.0, center);
    let refs = board_reference_shapes(&app, &output);
    assert!(
        refs.len() >= 55,
        "the dense board paints every reference: got {}",
        refs.len()
    );
    let hit = references_overlap(&refs);
    assert!(hit.is_none(), "no two reference boxes overlap: {:?}", hit);
    Ok(())
}

#[test]
fn a_newcomer_sees_value_hidden_when_colliding() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    fill_dense_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
    let center = Point::new(14.0, 12.0);
    let output = board_output(&mut app, &ctx, 12.0, center);
    let canvas = app.canvas_rect;
    let values: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if canvas.intersects(text.visual_bounding_rect())
                    && text.galley.text().ends_with('R') =>
            {
                Some(text.galley.text().to_owned())
            }
            _ => None,
        })
        .collect();
    assert!(
        values.len() < app.project.components.len(),
        "some values hide on a tight grid: painted {} of {}",
        values.len(),
        app.project.components.len()
    );
    Ok(())
}
