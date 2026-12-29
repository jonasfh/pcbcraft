//! Stories for the selection outline of a schematic part: it wraps the whole
//! drawn part, carries a square handle on each corner, and dragging a corner
//! resizes the part.
//!
//! Fixture: the showcase board, one part of each kind it has.

use super::super::*;
use super::support::*;
use pcbcraft_doc::{Component, Project};

fn showcase() -> Result<(egui::Context, App), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.home_open = true;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Showcase board")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Schematic")?;
    // Every page's parts sit on Main, so open them all up to click any of them.
    app.main_open.all = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    Ok((ctx, app))
}

/// One part per showcase kind: the one standing farthest from every other part,
/// so a click on it cannot land on a neighbour. Connectors come first.
fn one_of_each_kind(app: &App) -> Vec<(String, Id, Point)> {
    let mut kinds: Vec<String> = app
        .project
        .components
        .iter()
        .map(|c| c.kind.clone())
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds.sort_by_key(|k| k != "connector");
    kinds
        .into_iter()
        .filter_map(|kind| {
            // Main places each page's parts at their own spot on the one sheet, so the
            // spot to click is where the sheet view puts the part, not the part's own position.
            let spot = |id: Id| app.sheet_view().component(id).map(|c| c.position);
            app.project
                .components
                .iter()
                .filter(|c| c.kind == kind)
                .filter_map(|c| {
                    let at = spot(c.id)?;
                    let near = app
                        .project
                        .components
                        .iter()
                        .filter(|o| o.id != c.id)
                        .filter_map(|o| spot(o.id))
                        .map(|o| o.distance(at))
                        .fold(f64::INFINITY, f64::min);
                    Some((near, c.id, at))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id, at)| (kind, id, at))
        })
        .collect()
}

/// Screen labels `view` paints, including connector net names on generic pins.
fn part_label_strings(view: &Component, project: &Project) -> Vec<String> {
    let mut labels = vec![view.reference.clone(), view.value.clone()];
    let is_connector = view.library_symbol.is_none() && view.kind == "connector";
    for pin in &view.pins {
        labels.push(pin.number.clone());
        if is_connector {
            let generic = pin.name.len() <= 1 || pin.name.starts_with("Pin");
            let name = match pin.net {
                Some(net) if generic => project.net_name(net).to_string(),
                _ => pin.name.clone(),
            };
            labels.push(name);
        }
    }
    labels
}

/// Furthest a body or pin mark sits from the part centre on screen, in points.
fn part_body_reach(app: &App, view: &Component) -> (egui::Pos2, f32) {
    let camera = app.schematic;
    let sheet = app.canvas_rect;
    let center = camera.screen(view.position, sheet);
    let at =
        |local: Point| camera.screen(view.position.offset(local.rotate(-view.rotation)), sheet);
    let mut reach = 0.0f32;
    for point in view.drawing_points() {
        reach = reach.max(center.distance(at(point)));
    }
    for pin in &view.pins {
        reach = reach.max(center.distance(at(pin.offset)));
    }
    (center, reach + 12.0)
}

fn is_resize_handle(rect: egui::Rect) -> bool {
    (rect.width() - 9.0).abs() < 0.5 && (rect.height() - 9.0).abs() < 0.5
}

fn shape_bounds(shape: &egui::Shape) -> Option<egui::Rect> {
    match shape {
        egui::Shape::Text(text) => Some(text.galley.rect.translate(text.pos.to_vec2())),
        egui::Shape::Circle(circle) => Some(egui::Rect::from_center_size(
            circle.center,
            egui::Vec2::splat(circle.radius * 2.0),
        )),
        egui::Shape::Rect(square) => Some(square.rect),
        egui::Shape::LineSegment { points, .. } => {
            Some(egui::Rect::from_two_pos(points[0], points[1]))
        }
        egui::Shape::Path(path) if !path.points.is_empty() => {
            let mut bounds = egui::Rect::NOTHING;
            for point in &path.points {
                bounds.extend_with(*point);
            }
            Some(bounds)
        }
        egui::Shape::Vec(shapes) => shapes
            .iter()
            .filter_map(shape_bounds)
            .reduce(|a, b| a.union(b)),
        _ => None,
    }
}

fn shape_within(shape: &egui::Shape, center: egui::Pos2, reach: f32) -> bool {
    let close = |point: &egui::Pos2| center.distance(*point) <= reach;
    match shape {
        egui::Shape::Circle(circle) => close(&circle.center),
        egui::Shape::Rect(square) => close(&square.rect.center()),
        egui::Shape::LineSegment { points, .. } => points.iter().all(close),
        egui::Shape::Path(path) => path.points.iter().all(close),
        egui::Shape::Vec(shapes) => shapes.iter().all(|s| shape_within(s, center, reach)),
        _ => false,
    }
}

fn walk_shapes(
    shape: &egui::Shape,
    center: egui::Pos2,
    body_reach: f32,
    labels: &[String],
    painted: &mut egui::Rect,
    any: &mut bool,
) {
    match shape {
        egui::Shape::Text(text) => {
            let body = text.galley.text();
            if labels.iter().any(|label| label == body) {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                if rect.center().distance(center) <= body_reach + 45.0 {
                    *painted = painted.union(rect);
                    *any = true;
                }
            }
        }
        egui::Shape::Vec(shapes) => shapes
            .iter()
            .for_each(|inner| walk_shapes(inner, center, body_reach, labels, painted, any)),
        _ => {
            if let Some(bounds) = shape_bounds(shape) {
                if !is_resize_handle(bounds) && shape_within(shape, center, body_reach) {
                    *painted = painted.union(bounds);
                    *any = true;
                }
            }
        }
    }
}

/// Screen rectangle that wraps the body, pins and text this part paints.
fn painted_part_bounds(
    output: &egui::FullOutput,
    app: &App,
    view: &Component,
) -> Result<egui::Rect, String> {
    let canvas = app.canvas_rect;
    let (center, body_reach) = part_body_reach(app, view);
    let labels = part_label_strings(view, &app.project);
    let mut painted = egui::Rect::NOTHING;
    let mut any = false;
    for clipped in &output.shapes {
        if !canvas.intersects(clipped.clip_rect) {
            continue;
        }
        walk_shapes(
            &clipped.shape,
            center,
            body_reach,
            &labels,
            &mut painted,
            &mut any,
        );
    }
    if any {
        Ok(painted)
    } else {
        Err(format!(
            "the {} paints nothing recognisable near its centre",
            view.reference
        ))
    }
}

#[test]
fn a_newcomer_selects_schematic_parts_and_outlines_cover_them() -> Result<(), String> {
    let (ctx, mut app) = showcase()?;
    let parts = one_of_each_kind(&app);
    assert!(
        parts.len() >= 12,
        "the showcase exposes one part per kind, got {}",
        parts.len()
    );
    for (kind, id, at) in parts {
        app.schematic.zoom = 8.0;
        app.schematic.center = at;
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let screen = app.schematic.screen(at, app.canvas_rect);
        tap_at(&ctx, &mut app, screen)?;
        assert_eq!(app.selected, Some(id), "a click on the {kind} selects it");
        canvas::LAST_OUTLINE.with(|cell| cell.set(None));
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let (outline, _) = canvas::LAST_OUTLINE
            .with(|cell| cell.get())
            .ok_or_else(|| format!("the selected {kind} paints an outline"))?;
        let sheet = app.sheet_view();
        let view = sheet
            .component(id)
            .ok_or_else(|| format!("the showcase still holds the selected {kind}"))?;
        let painted = painted_part_bounds(&output, &app, &view)?;
        let margin = canvas::OUTLINE_MARGIN;
        assert!(
            outline.contains_rect(painted),
            "the {kind} outline {outline:?} misses part of what was painted {painted:?}"
        );
        assert!(
            (outline.left() - painted.left() + margin).abs() < 1.0
                && (outline.right() - painted.right() - margin).abs() < 1.0
                && (outline.top() - painted.top() + margin).abs() < 1.0
                && (outline.bottom() - painted.bottom() - margin).abs() < 1.0,
            "the {kind} outline {outline:?} is not the painted box {painted:?} plus the {margin} point margin"
        );
        // A resize handle: a 9 pixel square is painted on every outline corner.
        let corners = [
            outline.left_top(),
            outline.right_top(),
            outline.right_bottom(),
            outline.left_bottom(),
        ];
        for corner in corners {
            let handle = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(square) => {
                    (square.rect.width() - 9.0).abs() < 0.5
                        && (square.rect.height() - 9.0).abs() < 0.5
                        && square.rect.center().distance(corner) < 1.0
                }
                _ => false,
            });
            assert!(
                handle,
                "the {kind} outline has no handle on corner {corner:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_newcomer_moves_and_rotates_schematic_parts() -> Result<(), String> {
    let (ctx, mut app) = showcase()?;
    let (_, id, at) = one_of_each_kind(&app)
        .into_iter()
        .next()
        .ok_or("the showcase has schematic parts")?;
    let before = app
        .project
        .component(id)
        .map(|c| c.rotation)
        .ok_or("the part still exists")?;
    app.schematic.zoom = 8.0;
    app.schematic.center = at;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let screen = app.schematic.screen(at, app.canvas_rect);
    tap_at(&ctx, &mut app, screen)?;
    assert_eq!(app.selected, Some(id), "a click on the part selects it");
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    authoring::tests::tap_icon(&ctx, &mut app, "handle-move")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        matches!(app.tool, Tool::Move),
        "the move handle arms the Move tool"
    );
    authoring::tests::tap_icon(&ctx, &mut app, "handle-rotate")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let after = app
        .project
        .component(id)
        .map(|c| c.rotation)
        .ok_or("the part still exists")?;
    assert!(
        (after - before).abs() > 1e-6,
        "the rotate handle turned the part: {before} -> {after}"
    );
    Ok(())
}

/// The part to resize: one on Main's own page (a part of another page is
/// read-only there) that draws a body rectangle, and stands farthest from the
/// others so a click on it cannot land on a neighbour.
fn resizable_part(app: &App) -> Result<(Id, Point), String> {
    let spot = |id: Id| app.sheet_view().component(id).map(|c| c.position);
    app.project
        .components
        .iter()
        .filter(|c| c.sheet == 0 && app.symbol_body_half(c.id).is_some())
        .filter_map(|c| {
            let at = spot(c.id)?;
            let near = app
                .project
                .components
                .iter()
                .filter(|o| o.id != c.id)
                .filter_map(|o| spot(o.id))
                .map(|o| o.distance(at))
                .fold(f64::INFINITY, f64::min);
            Some((near, c.id, at))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id, at)| (id, at))
        .ok_or_else(|| "the showcase has a part with a resizable body".to_string())
}

fn session_revision(app: &App) -> Result<u64, String> {
    app.session
        .lock()
        .map(|s| s.revision)
        .map_err(|_| "session unavailable".to_string())
}

#[test]
fn a_newcomer_drags_a_corner_to_resize_a_part() -> Result<(), String> {
    let (ctx, mut app) = showcase()?;
    let (id, at) = resizable_part(&app)?;
    app.schematic.zoom = 8.0;
    app.schematic.center = at;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let screen = app.schematic.screen(at, app.canvas_rect);
    tap_at(&ctx, &mut app, screen)?;
    assert_eq!(app.selected, Some(id), "a click on the part selects it");
    canvas::LAST_OUTLINE.with(|cell| cell.set(None));
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (outline, _) = canvas::LAST_OUTLINE
        .with(|cell| cell.get())
        .ok_or("the selected part paints an outline")?;
    let before = app.symbol_body_half(id).ok_or("the part draws a body")?;
    let revision = session_revision(&app)?;

    // Take the bottom right square and pull it outward.
    let from = outline.right_bottom();
    let to = from + egui::vec2(24.0, 24.0);
    super::modifiers::drag(&ctx, &mut app, from, to, egui::Modifiers::NONE);

    let grown = app
        .symbol_body_half(id)
        .ok_or("the part still draws a body")?;
    assert!(
        grown.x > before.x + 0.5 && grown.y > before.y + 0.5,
        "the body grew, got {grown:?} from {before:?}"
    );
    assert_eq!(
        session_revision(&app)?,
        revision + 1,
        "the whole drag is one undo step"
    );

    app.tool_call("undo", json!({}));
    let back = app
        .symbol_body_half(id)
        .ok_or("the part still draws a body")?;
    assert!(
        (back.x - before.x).abs() < 1e-6 && (back.y - before.y).abs() < 1e-6,
        "undo restored the size, got {back:?} from {before:?}"
    );
    Ok(())
}
