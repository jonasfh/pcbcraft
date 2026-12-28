//! Board part reference and value labels: zoom scaling and collision handling.
//!
//! # Dependencies
//! - crates/ui-egui/src/e2e/support.rs
use super::super::*;
use super::support::*;

const COURTYARD_MARGIN_MM: f64 = 0.9;
const BOARD_SPOT: (f64, f64) = (22.0, 22.0);

fn settle_board_shell(ctx: &egui::Context, app: &mut App) {
    app.needs_fit = false;
    for _ in 0..4 {
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    }
    pin_board_view(app, ctx);
}

fn board_camera(app: &App) -> Camera {
    Camera {
        mirror: app.pcb.mirror,
        turns: app.pcb.turns,
        up: app.pcb.up,
        center: app.pcb.center,
        zoom: app.pcb.zoom,
    }
}

fn board_output(app: &mut App, ctx: &egui::Context, zoom: f32, center: Point) -> egui::FullOutput {
    app.pcb.center = center;
    app.pcb.zoom = zoom;
    pin_board_view(app, ctx);
    frame(ctx, app, vec![], egui::Modifiers::NONE)
}

fn move_board_footprints(app: &mut App, at: Point) -> Result<(), String> {
    let ids: Vec<Id> = app.project.board.footprints.iter().map(|f| f.id).collect();
    for id in ids {
        app.run(
            "footprint.move",
            json!({"id": id, "position": {"x": at.x, "y": at.y}}),
        );
    }
    app.refresh();
    Ok(())
}

fn courtyard_top_screen_y(footprint: &pcbcraft_doc::Footprint, app: &App) -> Result<f32, String> {
    let rect = app.canvas_rect;
    let camera = board_camera(app);
    let pts: Vec<Point> = footprint
        .pads
        .iter()
        .flat_map(|pad| pad.outline_points())
        .collect();
    let first = pts.first().ok_or("the footprint has no pad outline")?;
    let (mut lo, mut hi) = (*first, *first);
    for q in &pts {
        lo = Point::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Point::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    let top_local = if camera.up {
        hi.y + COURTYARD_MARGIN_MM
    } else {
        lo.y - COURTYARD_MARGIN_MM
    };
    let mid_x = (lo.x + hi.x) / 2.0;
    Ok(camera
        .screen(
            footprint.position.offset(Point::new(mid_x, top_local)),
            rect,
        )
        .y)
}

fn text_screen_rect(text: &egui::epaint::TextShape) -> Rect {
    text.visual_bounding_rect()
}

fn footprint_screen_center(app: &App, footprint: &pcbcraft_doc::Footprint) -> Pos2 {
    board_camera(app).screen(footprint.position, app.canvas_rect)
}

fn reference_offset_from_footprint(
    app: &App,
    output: &egui::FullOutput,
    footprint: &pcbcraft_doc::Footprint,
    reference: &str,
) -> Result<egui::Vec2, String> {
    let rect = board_text_rect(app, output, reference)
        .ok_or_else(|| format!("the reference {reference} is not painted"))?;
    Ok(rect.center() - footprint_screen_center(app, footprint))
}

fn value_offset_from_footprint(
    app: &App,
    output: &egui::FullOutput,
    footprint: &pcbcraft_doc::Footprint,
    value: &str,
) -> Result<egui::Vec2, String> {
    let rect = board_text_rect(app, output, value)
        .ok_or_else(|| format!("the value {value} is not painted"))?;
    Ok(rect.center() - footprint_screen_center(app, footprint))
}

fn footprint_id_for_reference(app: &App, reference: &str) -> Result<pcbcraft_doc::Id, String> {
    app.project
        .board
        .footprints
        .iter()
        .find_map(|f| {
            app.project
                .component(f.component)
                .filter(|c| c.reference == reference)
                .map(|_| f.id)
        })
        .ok_or_else(|| format!("no footprint with reference {reference}"))
}

fn move_one_footprint(app: &mut App, reference: &str, at: Point) -> Result<(), String> {
    let id = app
        .project
        .board
        .footprints
        .iter()
        .find_map(|f| {
            app.project
                .component(f.component)
                .filter(|c| c.reference == reference)
                .map(|_| f.id)
        })
        .ok_or_else(|| format!("no footprint with reference {reference}"))?;
    app.run(
        "footprint.move",
        json!({"id": id, "position": {"x": at.x, "y": at.y}}),
    );
    app.refresh();
    Ok(())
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

fn reference_gap_above_courtyard(
    app: &App,
    output: &egui::FullOutput,
    footprint: &pcbcraft_doc::Footprint,
    reference: &str,
) -> Result<f32, String> {
    let courtyard_top = courtyard_top_screen_y(footprint, app)?;
    let rect = board_text_rect(app, output, reference)
        .ok_or_else(|| format!("the reference {reference} is not painted"))?;
    Ok(courtyard_top - rect.max.y)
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

fn painted_resistor_values(app: &App, output: &egui::FullOutput) -> Vec<(String, Rect)> {
    let canvas = app.canvas_rect;
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if canvas.intersects(text_screen_rect(text)) => {
                let body = text.galley.text();
                (body.ends_with('R')
                    && body.strip_suffix('R').is_some_and(|digits| {
                        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
                    }))
                .then(|| (body.to_owned(), text_screen_rect(text)))
            }
            _ => None,
        })
        .collect()
}

fn painted_values_overlap(values: &[(String, Rect)]) -> Option<(String, String)> {
    for i in 0..values.len() {
        for j in (i + 1)..values.len() {
            if values[i].1.intersects(values[j].1) {
                return Some((values[i].0.clone(), values[j].0.clone()));
            }
        }
    }
    None
}

fn place_hidden_value_board(app: &mut App) -> Result<Point, String> {
    let at = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    app.change_tab(Tab::Pcb);
    app.refresh();
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_SHOW",
            "value": "1R",
            "position": {"x": at.x, "y": at.y},
        }),
    );
    for index in 2..=11 {
        app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": format!("R{index}"),
                "value": format!("{index}R"),
                "position": {"x": at.x, "y": at.y},
            }),
        );
    }
    app.run("board.sync", json!({}));
    move_board_footprints(app, at)?;
    Ok(at)
}

fn fill_hidden_reference_board(app: &mut App) -> Result<(Point, Id), String> {
    let at = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    app.change_tab(Tab::Pcb);
    app.refresh();
    for index in 1..=11 {
        app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": format!("R{index}"),
                "value": format!("{index}R"),
                "position": {"x": at.x, "y": at.y},
            }),
        );
    }
    app.run("board.sync", json!({}));
    move_board_footprints(app, at)?;
    let last = app
        .project
        .board
        .footprints
        .iter()
        .find_map(|f| {
            app.project
                .component(f.component)
                .filter(|c| c.reference == "R11")
                .map(|_| f.id)
        })
        .ok_or("R11 footprint exists on the board")?;
    Ok((at, last))
}

fn fill_stacked_reference_board(app: &mut App) -> Result<Point, String> {
    let at = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    app.change_tab(Tab::Pcb);
    app.refresh();
    for index in 1..=6 {
        app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": format!("R{index}"),
                "value": format!("{index}R"),
                "position": {"x": at.x, "y": at.y},
            }),
        );
    }
    app.run("board.sync", json!({}));
    move_board_footprints(app, at)?;
    if app.project.board.footprints.len() < 6 {
        return Err(format!(
            "expected six stacked footprints, got {}",
            app.project.board.footprints.len()
        ));
    }
    Ok(at)
}

#[test]
fn a_newcomer_zooms_in_and_labels_scale() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    app.refresh();
    app.run(
        "component.add",
        json!({"kind":"resistor","reference":"R_SCALE","value":"1k","position":{"x":BOARD_SPOT.0,"y":BOARD_SPOT.1}}),
    );
    app.run("board.sync", json!({}));
    move_board_footprints(&mut app, Point::new(BOARD_SPOT.0, BOARD_SPOT.1))?;
    app.change_tab(Tab::Pcb);
    let center = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    app.pcb.center = center;
    settle_board_shell(&ctx, &mut app);
    let footprint = app
        .project
        .board
        .footprints
        .first()
        .ok_or("a footprint exists after sync")?
        .clone();
    let near = board_output(&mut app, &ctx, 18.0, center);
    let far = board_output(&mut app, &ctx, 7.0, center);
    let gap_near = reference_gap_above_courtyard(&app, &near, &footprint, "R_SCALE")?;
    let gap_far = reference_gap_above_courtyard(&app, &far, &footprint, "R_SCALE")?;
    let anchor_near = crate::canvas::edge_gap_px(18.0);
    let anchor_far = crate::canvas::edge_gap_px(7.0);
    assert!(
        anchor_near > anchor_far,
        "the layout gap grows with zoom: {anchor_near} vs {anchor_far}"
    );
    assert!(
        gap_near > gap_far + 4.0 && gap_near > gap_far * 1.2,
        "the painted courtyard gap grows with zoom, not a fixed offset: near {gap_near} far {gap_far}"
    );
    assert!(
        (gap_near - anchor_near).abs() < 3.0,
        "zoom 18 keeps the painted gap near the layout anchor gap: painted {gap_near} anchor {anchor_near}"
    );
    assert!(
        (gap_far - anchor_far).abs() < 3.0,
        "zoom 7 keeps the painted gap near the layout anchor gap: painted {gap_far} anchor {anchor_far}"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_no_label_collisions_on_dense_board() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let center = fill_stacked_reference_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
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
fn a_newcomer_sees_stable_reference_when_panning() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    app.change_tab(Tab::Pcb);
    app.refresh();
    let main_at = Point::new(22.0, 20.0);
    // East by one courtyard width so the neighbour body overlaps R_MAIN's reference box. Pan west
    // until the blocker label is off the canvas while R_MAIN stays in view.
    let block_at = Point::new(30.0, 20.0);
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_MAIN",
            "value": "2R",
            "position": {"x": main_at.x, "y": main_at.y},
        }),
    );
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_BLOCK",
            "value": "1R",
            "position": {"x": block_at.x, "y": block_at.y},
        }),
    );
    app.run("board.sync", json!({}));
    move_one_footprint(&mut app, "R_MAIN", main_at)?;
    move_one_footprint(&mut app, "R_BLOCK", block_at)?;
    settle_board_shell(&ctx, &mut app);
    let main_fp = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| {
            app.project
                .component(f.component)
                .is_some_and(|c| c.reference == "R_MAIN")
        })
        .ok_or("R_MAIN footprint exists on the board")?
        .clone();
    let zoom = 16.0_f32;
    let near_center = main_at;
    let panned_center = Point::new(14.0, 20.0);
    let near = board_output(&mut app, &ctx, zoom, near_center);
    let near_offset = reference_offset_from_footprint(&app, &near, &main_fp, "R_MAIN")?;
    assert!(
        board_text_rect(&app, &near, "R_BLOCK").is_some(),
        "the blocker must paint before pan so its obstacles affect layout"
    );
    let solo = {
        let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
        let mut solo_app = App::create(shared, Preferences::default(), None, None);
        solo_app.change_tab(Tab::Pcb);
        solo_app.refresh();
        solo_app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": "R_MAIN",
                "value": "2R",
                "position": {"x": main_at.x, "y": main_at.y},
            }),
        );
        solo_app.run("board.sync", json!({}));
        move_one_footprint(&mut solo_app, "R_MAIN", main_at)?;
        settle_board_shell(&ctx, &mut solo_app);
        let output = board_output(&mut solo_app, &ctx, zoom, near_center);
        reference_offset_from_footprint(&solo_app, &output, &main_fp, "R_MAIN")?
    };
    assert!(
        (near_offset.x - solo.x).abs() > 0.5 || (near_offset.y - solo.y).abs() > 0.5,
        "the blocker must displace R_MAIN before pan: solo {:?} stacked {:?}",
        solo,
        near_offset
    );
    let panned = board_output(&mut app, &ctx, zoom, panned_center);
    assert!(
        board_text_rect(&app, &panned, "R_MAIN").is_some(),
        "R_MAIN must stay on the canvas after pan"
    );
    assert!(
        board_text_rect(&app, &panned, "R_BLOCK").is_none(),
        "the blocker must leave the canvas after pan so viewport obstacle culling would change layout"
    );
    let panned_offset = reference_offset_from_footprint(&app, &panned, &main_fp, "R_MAIN")?;
    assert!(
        (near_offset.x - panned_offset.x).abs() < 0.5
            && (near_offset.y - panned_offset.y).abs() < 0.5,
        "panning must not change how R_MAIN sits on its footprint: {:?} vs {:?}",
        near_offset,
        panned_offset
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_selected_reference_when_layout_hides_it() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let (center, hidden_id) = fill_hidden_reference_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
    let unselected = board_output(&mut app, &ctx, 20.0, center);
    assert!(
        board_text_rect(&app, &unselected, "R11").is_none(),
        "the last stacked reference hides when every candidate is blocked"
    );
    app.select(Some(hidden_id));
    let selected = board_output(&mut app, &ctx, 20.0, center);
    assert!(
        board_text_rect(&app, &selected, "R11").is_some(),
        "selecting a footprint paints its reference at the natural anchor when layout hides it"
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_value_hidden_when_colliding() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let center = place_hidden_value_board(&mut app)?;
    settle_board_shell(&ctx, &mut app);
    let output = board_output(&mut app, &ctx, 20.0, center);
    let values = painted_resistor_values(&app, &output);
    assert!(
        values.iter().any(|(value, _)| value == "1R"),
        "the first stacked value paints: got {:?}",
        values.iter().map(|(v, _)| v).collect::<Vec<_>>()
    );
    assert!(
        !values.iter().any(|(value, _)| value == "11R"),
        "the last stacked value hides when every candidate is blocked: got {:?}",
        values.iter().map(|(v, _)| v).collect::<Vec<_>>()
    );
    assert!(
        values.len() < 11,
        "some stacked values hide when every candidate is blocked; eleven cannot all paint: got {:?}",
        values.iter().map(|(v, _)| v).collect::<Vec<_>>()
    );
    let overlap = painted_values_overlap(&values);
    assert!(
        overlap.is_none(),
        "painted values must not overlap each other: {:?}",
        overlap
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_front_reference_clear_of_back_through_pad() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let at = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    app.change_tab(Tab::Pcb);
    app.refresh();
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_FRONT",
            "value": "1k",
            "position": {"x": at.x, "y": at.y},
        }),
    );
    app.run(
        "component.add",
        json!({
            "kind": "connector",
            "reference": "J_THRU",
            "value": "HDR",
            "position": {"x": at.x, "y": at.y},
        }),
    );
    app.run("board.sync", json!({}));
    move_one_footprint(&mut app, "R_FRONT", at)?;
    move_one_footprint(&mut app, "J_THRU", at)?;
    let thru_id = footprint_id_for_reference(&app, "J_THRU")?;
    app.run("footprint.flip", json!({"id": thru_id}));
    app.refresh();
    settle_board_shell(&ctx, &mut app);
    let main_fp = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| {
            app.project
                .component(f.component)
                .is_some_and(|c| c.reference == "R_FRONT")
        })
        .ok_or("R_FRONT footprint exists on the board")?
        .clone();
    let zoom = 18.0_f32;
    let stacked = board_output(&mut app, &ctx, zoom, at);
    let stacked_offset =
        reference_offset_from_footprint(&app, &stacked, &main_fp, "R_FRONT")?;
    let solo = {
        let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
        let mut solo_app = App::create(shared, Preferences::default(), None, None);
        solo_app.change_tab(Tab::Pcb);
        solo_app.refresh();
        solo_app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": "R_FRONT",
                "value": "1k",
                "position": {"x": at.x, "y": at.y},
            }),
        );
        solo_app.run("board.sync", json!({}));
        move_one_footprint(&mut solo_app, "R_FRONT", at)?;
        settle_board_shell(&ctx, &mut solo_app);
        let output = board_output(&mut solo_app, &ctx, zoom, at);
        reference_offset_from_footprint(&solo_app, &output, &main_fp, "R_FRONT")?
    };
    assert!(
        (stacked_offset.x - solo.x).abs() > 0.5 || (stacked_offset.y - solo.y).abs() > 0.5,
        "a back-side through-hole part must nudge the front reference: solo {:?} stacked {:?}",
        solo,
        stacked_offset
    );
    Ok(())
}

#[test]
fn a_newcomer_sees_wide_value_nudge_clear_of_neighbour_pad() -> Result<(), String> {
    const LONG_VALUE: &str = "RESISTOR_VALUE_10K_1PCT";
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    let at = Point::new(BOARD_SPOT.0, BOARD_SPOT.1);
    let east = Point::new(at.x + 7.0, at.y);
    app.change_tab(Tab::Pcb);
    app.refresh();
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_WIDE",
            "value": LONG_VALUE,
            "position": {"x": at.x, "y": at.y},
        }),
    );
    app.run(
        "component.add",
        json!({
            "kind": "resistor",
            "reference": "R_EAST",
            "value": "2k",
            "position": {"x": east.x, "y": east.y},
        }),
    );
    app.run("board.sync", json!({}));
    move_one_footprint(&mut app, "R_WIDE", at)?;
    move_one_footprint(&mut app, "R_EAST", east)?;
    settle_board_shell(&ctx, &mut app);
    let wide_fp = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| {
            app.project
                .component(f.component)
                .is_some_and(|c| c.reference == "R_WIDE")
        })
        .ok_or("R_WIDE footprint exists on the board")?
        .clone();
    let zoom = 20.0_f32;
    let stacked = board_output(&mut app, &ctx, zoom, at);
    assert!(
        board_text_rect(&app, &stacked, LONG_VALUE).is_some(),
        "the wide value paints on a dense board"
    );
    let nudged =
        value_offset_from_footprint(&app, &stacked, &wide_fp, LONG_VALUE)?;
    let solo = {
        let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
        let mut solo_app = App::create(shared, Preferences::default(), None, None);
        solo_app.change_tab(Tab::Pcb);
        solo_app.refresh();
        solo_app.run(
            "component.add",
            json!({
                "kind": "resistor",
                "reference": "R_WIDE",
                "value": LONG_VALUE,
                "position": {"x": at.x, "y": at.y},
            }),
        );
        solo_app.run("board.sync", json!({}));
        move_one_footprint(&mut solo_app, "R_WIDE", at)?;
        settle_board_shell(&ctx, &mut solo_app);
        let output = board_output(&mut solo_app, &ctx, zoom, at);
        value_offset_from_footprint(&solo_app, &output, &wide_fp, LONG_VALUE)?
    };
    assert!(
        (nudged.x - solo.x).abs() > 0.5 || (nudged.y - solo.y).abs() > 0.5,
        "the neighbour pad must nudge the wide value off its natural slot: solo {:?} nudged {:?}",
        solo,
        nudged
    );
    Ok(())
}
