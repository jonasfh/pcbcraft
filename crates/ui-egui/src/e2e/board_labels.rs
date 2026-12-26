//! Board part reference and value labels: zoom scaling and collision handling.
//!
//! # Dependencies
//! - crates/ui-egui/src/e2e/support.rs
use super::super::*;
use super::support::*;

fn paint_board_at_zoom(app: &App, zoom: f32) -> egui::FullOutput {
    let ctx = egui::Context::default();
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(1440.0, 940.0),
            )),
            ..Default::default()
        },
        |root_ui| {
            egui::CentralPanel::default().show(root_ui, |ui| {
                let rect = ui.max_rect();
                let mut camera = app.pcb;
                camera.zoom = zoom;
                app.paint_board(ui.painter(), rect, camera, &app.project);
            });
        },
    )
}

fn board_reference_shapes(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let body = text.galley.text();
            if body.starts_with('R') && body[1..].chars().all(|c| c.is_ascii_digit()) {
                let rect = text
                    .align
                    .anchor_size(text.pos, text.galley.size());
                Some((body.to_owned(), rect))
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
    app.refresh();
    app.run(
        "component.add",
        json!({"kind":"resistor","reference":"R_SCALE","value":"1k","position":{"x":20.0,"y":20.0}}),
    );
    app.run("board.sync", json!({}));
    app.change_tab(Tab::Pcb);
    let near = paint_board_at_zoom(&app, 12.0);
    let far = paint_board_at_zoom(&app, 6.0);
    let near_h = near
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "R_SCALE" => {
                Some(text.galley.size().y)
            }
            _ => None,
        })
        .ok_or("the reference is not painted at 12")?;
    let far_h = far
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "R_SCALE" => {
                Some(text.galley.size().y)
            }
            _ => None,
        })
        .ok_or("the reference is not painted at 6")?;
    assert!(
        near_h > far_h * 1.3,
        "the reference grows with zoom: {near_h} at 12 and {far_h} at 6"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_no_label_collisions_on_dense_board() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    fill_dense_board(&mut app)?;
    let output = paint_board_at_zoom(&app, 10.0);
    let refs = board_reference_shapes(&output);
    assert!(
        refs.len() >= 55,
        "the dense board paints every reference: got {}",
        refs.len()
    );
    let hit = references_overlap(&refs);
    assert!(
        hit.is_none(),
        "no two reference boxes overlap: {:?}",
        hit
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_value_hidden_when_colliding() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    fill_dense_board(&mut app)?;
    let output = paint_board_at_zoom(&app, 10.0);
    let values: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text().ends_with('R') => {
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