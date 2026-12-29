//! Pointer cancellation: drags cancel with Escape and toolbar tools arm on release.

use super::super::*;
use super::modifiers::{centre_of, hover, press, sample, screen_of};
use super::support::*;
use egui::{Modifiers, Pos2, vec2};

fn session_undo_unchanged(app: &App, revision: u64, undoable: bool) -> Result<(), String> {
    let s = app.session.lock().map_err(|_| "session is busy")?;
    assert_eq!(s.revision, revision, "the design revision is unchanged");
    assert_eq!(s.can_undo(), undoable, "the undo history is unchanged");
    Ok(())
}

/// Press at `from`, move partway toward `to`, Escape, then release so a buggy
/// cancel cannot pass without clearing drag state before commit.
fn drag_then_escape(ctx: &egui::Context, app: &mut App, from: Pos2, to: Pos2) {
    hover(ctx, app, from, Modifiers::NONE);
    press(ctx, app, from, true, Modifiers::NONE);
    let mid = from + (to - from) * 0.5;
    hover(ctx, app, mid, Modifiers::NONE);
    key(ctx, app, egui::Key::Escape);
    frame(ctx, app, vec![], Modifiers::NONE);
    press(ctx, app, mid, false, Modifiers::NONE);
    frame(ctx, app, vec![], Modifiers::NONE);
}

#[test]
fn escape_during_a_drag_leaves_the_design_and_the_history_unchanged() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let id = 10;
    let before = app
        .project
        .footprint(id)
        .ok_or("the sample board should carry footprint 10")?
        .position;
    let (revision, undoable) = {
        let s = app.session.lock().map_err(|_| "session is busy")?;
        (s.revision, s.can_undo())
    };
    let from = centre_of(&app, id)?;
    let to = from + vec2(48.0, 32.0);
    drag_then_escape(&ctx, &mut app, from, to);
    assert_eq!(
        app.project
            .footprint(id)
            .ok_or("footprint should remain")?
            .position,
        before,
        "Escape during a move drag restores the part position"
    );
    assert!(
        app.edit.press.is_none() && app.drag.is_none(),
        "the move drag state is cleared"
    );
    session_undo_unchanged(&app, revision, undoable)?;

    app.tool = Tool::Route(None);
    let pad = app
        .project
        .footprint(id)
        .and_then(|f| f.pad_position("1"))
        .ok_or("footprint 10 should expose pad 1")?;
    let track_count = app.project.board.tracks.len();
    let (revision, undoable) = {
        let s = app.session.lock().map_err(|_| "session is busy")?;
        (s.revision, s.can_undo())
    };
    let from = screen_of(&app, pad);
    let to = from + vec2(60.0, 40.0);
    drag_then_escape(&ctx, &mut app, from, to);
    assert_eq!(
        app.project.board.tracks.len(),
        track_count,
        "Escape during a route drag must not add copper"
    );
    assert!(!app.route_drag.active(), "the route drag state is cleared");
    session_undo_unchanged(&app, revision, undoable)?;

    let net = app
        .project
        .footprint(id)
        .and_then(|f| f.pads.first())
        .and_then(|p| p.net)
        .ok_or("footprint 10 pad 1 should carry a net")?;
    app.run(
        "track.add",
        json!({
            "net": net,
            "start": {"x": pad.x, "y": pad.y},
            "end": {"x": pad.x + 5.0, "y": pad.y},
            "width": 0.25
        }),
    );
    let track_id = app
        .project
        .board
        .tracks
        .last()
        .ok_or("a track was added")?
        .id;
    let end_before = app.project.board.tracks.last().ok_or("track end")?.end;
    app.tool = Tool::Select;
    app.select(Some(track_id));
    let (revision, undoable) = {
        let s = app.session.lock().map_err(|_| "session is busy")?;
        (s.revision, s.can_undo())
    };
    let from = screen_of(&app, end_before);
    hover(&ctx, &mut app, from, Modifiers::NONE);
    press(&ctx, &mut app, from, true, Modifiers::NONE);
    let nudge = from + vec2(6.0, 0.0);
    hover(&ctx, &mut app, nudge, Modifiers::NONE);
    assert!(
        app.route_drag.active(),
        "the track end handle drag must start before Escape"
    );
    key(&ctx, &mut app, egui::Key::Escape);
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    press(&ctx, &mut app, nudge, false, Modifiers::NONE);
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    let track = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.id == track_id)
        .ok_or("the track should remain")?;
    assert_eq!(
        track.end, end_before,
        "Escape during a track end drag must not move the end"
    );
    assert!(
        !app.route_drag.active(),
        "the track end drag state is cleared"
    );
    session_undo_unchanged(&app, revision, undoable)?;
    Ok(())
}

#[test]
fn a_toolbar_button_acts_on_release_not_on_press() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    assert!(matches!(app.tool, Tool::Select));
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    let pos = control_center_within(&ctx, &mut app, "icon:tool-route", 0.0, TOOL_BAR_BOTTOM)?;
    hover(&ctx, &mut app, pos, Modifiers::NONE);
    press(&ctx, &mut app, pos, true, Modifiers::NONE);
    assert!(
        matches!(app.tool, Tool::Select),
        "holding Route down must not arm the tool yet"
    );
    press(&ctx, &mut app, pos, false, Modifiers::NONE);
    assert!(
        matches!(app.tool, Tool::Route(_)),
        "releasing on Route arms the tool"
    );
    Ok(())
}
