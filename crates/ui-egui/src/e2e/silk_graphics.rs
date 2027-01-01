//! Properties and tree labels for silk and mask graphics drawn on the board.

use super::super::*;
use super::support::*;
use crate::selection::Selection;
use pcbcraft_geom::Point;

fn add_graphic(params: serde_json::Value) -> (&'static str, serde_json::Value) {
    ("graphic.add", params)
}

fn place_text(params: serde_json::Value) -> (&'static str, serde_json::Value) {
    ("text.place", params)
}

#[test]
fn a_newcomer_edits_a_silkscreen_shape_from_the_tree_and_properties() -> Result<(), String> {
    let (mut app, ctx) = bench(
        Tab::Pcb,
        &[
            add_graphic(json!({
                "layer":"board","shape":"line","width":0.15,"sublayer":"F.SilkS",
                "points":[{"x":10.0,"y":20.0},{"x":30.0,"y":40.0}]
            })),
            place_text(json!({
                "text":"SILK","position":{"x":14.0,"y":24.0},"size":1.2
            })),
            add_graphic(json!({
                "layer":"board","shape":"text","width":1.2,"sublayer":"F.SilkS",
                "points":[{"x":12.0,"y":22.0}],"text":"LOGO"
            })),
        ],
    )?;
    let line = app
        .project
        .graphics
        .iter()
        .find(|g| g.shape == "line")
        .map(|g| g.id)
        .ok_or("the line graphic exists")?;
    let text = app
        .project
        .graphics
        .iter()
        .find(|g| g.shape == "text")
        .map(|g| g.id)
        .ok_or("the text graphic exists")?;
    let placed = app
        .project
        .board
        .texts
        .iter()
        .find(|t| t.text == "SILK")
        .map(|t| t.id)
        .ok_or("placed silk words exist")?;
    open_tree_row(&ctx, &mut app, "side:top");
    press_on(&ctx, &mut app, "side:top", egui::Key::Enter);
    press_on(&ctx, &mut app, "side:top/silk", egui::Key::Enter);
    let label = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == line)
        .map(|g| g.tree_label())
        .ok_or("tree label")?;
    assert!(
        paints_text(&ctx, &mut app, &label)?,
        "the tree names the line well enough to tell it apart: {label}"
    );
    app.select(Some(placed));
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    type_into(&ctx, &mut app, "textinput:Value", "MARK")?;
    assert_eq!(
        app.project
            .board
            .texts
            .iter()
            .find(|t| t.id == placed)
            .map(|t| t.text.as_str()),
        Some("MARK"),
        "Properties edits words placed with the drawing tool: {}",
        app.message
    );
    app.select(Some(text));
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    tap_properties_segment(&ctx, &mut app, "Side", 1, 2)?;
    assert_eq!(
        app.project
            .graphics
            .iter()
            .find(|g| g.id == text)
            .map(|g| g.sublayer.as_str()),
        Some("B.SilkS"),
        "Properties moves the text to bottom silk: {}",
        app.message
    );
    let rot_before = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == text)
        .map(|g| g.rotation)
        .ok_or("text rotation")?;
    key(&ctx, &mut app, egui::Key::R);
    let rot_after = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == text)
        .map(|g| g.rotation)
        .ok_or("text rotation after R")?;
    assert!(
        (rot_after - rot_before - 90.0).abs() < 1e-9,
        "R turns a text graphic about its anchor"
    );
    app.select(None);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    app.canvas_click(Point::new(14.0, 22.0), 10.0);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_ne!(
        app.subject,
        Selection::Object(text),
        "a turned word is not picked where the old horizontal box was"
    );
    app.canvas_click(Point::new(12.6, 20.0), 10.0);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.subject,
        Selection::Object(text),
        "a turned word is picked on its body away from the anchor: {}",
        app.message
    );
    let before = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == line)
        .map(|g| g.points.clone())
        .ok_or("line points")?;
    app.select(Some(line));
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    key(&ctx, &mut app, egui::Key::R);
    let after = app
        .project
        .graphics
        .iter()
        .find(|g| g.id == line)
        .map(|g| g.points.clone())
        .ok_or("rotated line")?;
    assert_ne!(before, after, "R turns the selected shape");
    Ok(())
}

/// An empty design with the items `build` asks for, shown on `tab`.
fn bench(tab: Tab, build: &[(&str, serde_json::Value)]) -> Result<(App, egui::Context), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    for (command, params) in build {
        let before = app.revision;
        app.run(command, params.clone());
        if app.revision == before {
            return Err(format!("{command}: {}", app.message));
        }
    }
    app.change_tab(tab);
    app.needs_fit = true;
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.finish_board_check();
    app.select(None);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    Ok((app, ctx))
}
