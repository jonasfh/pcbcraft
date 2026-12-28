//! A track hidden under a part is still selected: by clicking again, from the
//! list of what is under the pointer, from the keyboard and from the Layers
//! tree (#1197).

use super::super::*;
use super::board::right_click;
use super::modifiers::{click, drag, sample, screen_of};
use super::support::*;
use crate::authoring;
use egui::Modifiers;
use pcbcraft_geom::Point;

const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

/// A spot where a track runs under a part, clear of its pads and of the
/// track's ends, with the part and the track.
fn covered(app: &mut App, ctx: &egui::Context) -> Result<(Point, Id, Id), String> {
    let part = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| {
            app.project
                .component(f.component)
                .is_some_and(|c| c.reference == "R1")
        })
        .ok_or("the sample has R1")?
        .clone();
    app.run("net.create", json!({"name":"UNDER"}));
    let net = app.project.nets.last().ok_or("a net")?.id;
    let at = part.position;
    app.run(
        "track.add",
        json!({"net":net,"width":0.3,
               "start":Point::new(at.x - 8.0, at.y),"end":Point::new(at.x + 8.0, at.y)}),
    );
    let track = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.net == net)
        .ok_or_else(|| format!("a track: {}", app.message))?
        .id;
    // Zoomed in, the middle of the part is clear of the reach of its pads.
    app.pcb.center = at;
    app.pcb.zoom *= 3.0;
    frame(ctx, app, vec![], Modifiers::NONE);
    assert!(
        app.pick_pad(at, app.pcb.zoom).is_none(),
        "clear of the pads"
    );
    Ok((at, part.id, track))
}

fn open_list(ctx: &egui::Context, app: &mut App) -> Result<(), String> {
    for letter in "select what".chars() {
        frame(
            ctx,
            app,
            vec![egui::Event::Text(letter.to_string())],
            Modifiers::NONE,
        );
    }
    key(ctx, app, egui::Key::ArrowRight);
    frame(ctx, app, vec![], Modifiers::NONE);
    Ok(())
}

#[test]
fn a_newcomer_does_not_cycle_after_selecting_the_part_from_elsewhere() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(track), "the track is under the part");
    app.select(Some(part));
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(
        app.selected,
        Some(part),
        "the first click after a non-canvas selection should keep the top item, not cycle"
    );
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_clicks_again_to_reach_the_track_under_a_part() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(part), "the part on top is first");
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_picks_the_covered_track_from_the_right_click_list() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    right_click(&ctx, &mut app, at);
    assert_eq!(
        app.selected,
        Some(part),
        "right-click keeps the part on top selected"
    );
    assert!(paints_text(&ctx, &mut app, "Select what is here")?);
    open_list(&ctx, &mut app)?;
    assert!(paints_text(&ctx, &mut app, "track on UNDER")?);
    authoring::tests::tap(&ctx, &mut app, "track on UNDER")?;
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_picks_the_covered_track_from_the_menu_with_the_pointer_alone() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    right_click(&ctx, &mut app, at);
    assert_eq!(
        app.selected,
        Some(part),
        "right-click keeps the part on top selected"
    );
    authoring::tests::tap(&ctx, &mut app, "Select what is here")?;
    authoring::tests::tap(&ctx, &mut app, "track on UNDER")?;
    assert_eq!(app.selected, Some(track), "{}", app.message);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(
        app.selected,
        Some(part),
        "after the menu pick, another click on the same spot should cycle back to the part on top"
    );
    Ok(())
}

#[test]
fn a_newcomer_picks_the_covered_track_with_the_keyboard_alone() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    app.select(Some(part));
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::F10,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        }],
        Modifiers::SHIFT,
    );
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], Modifiers::NONE);
    }
    assert!(app.canvas_menu.is_some(), "Shift+F10 opens the canvas menu");
    assert_eq!(
        app.selected,
        Some(part),
        "Shift+F10 keeps the part on top selected"
    );
    assert!(
        paints_text(&ctx, &mut app, "Select what is here")?,
        "the covered-item list is visible"
    );
    open_list(&ctx, &mut app)?;
    let row = app
        .items_under(spot, app.pcb.zoom)
        .iter()
        .position(|id| *id == track)
        .ok_or("the track is listed")?;
    key(&ctx, &mut app, egui::Key::Home);
    for _ in 0..row {
        key(&ctx, &mut app, egui::Key::ArrowDown);
    }
    key(&ctx, &mut app, egui::Key::Enter);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_opens_the_covered_list_with_shift_f10_on_the_selection_alone() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    app.select(Some(track));
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::F10,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        }],
        Modifiers::SHIFT,
    );
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], Modifiers::NONE);
    }
    assert!(app.canvas_menu.is_some(), "Shift+F10 opens the canvas menu");
    assert!(
        app.items_under(spot, app.pcb.zoom).contains(&track),
        "the track sits under the selection centre in this fixture"
    );
    assert!(
        app.items_under(spot, app.pcb.zoom).contains(&part),
        "the part on top is in the stack at the selection centre"
    );
    assert!(
        paints_text(&ctx, &mut app, "Select what is here")?,
        "the covered-item list is visible"
    );
    let row = app
        .items_under(spot, app.pcb.zoom)
        .iter()
        .position(|id| *id == part)
        .ok_or("the part on top is listed")?;
    key(&ctx, &mut app, egui::Key::Home);
    for _ in 0..row {
        key(&ctx, &mut app, egui::Key::ArrowDown);
    }
    key(&ctx, &mut app, egui::Key::Enter);
    assert_eq!(
        app.selected,
        Some(part),
        "the keyboard can reach the item on top from the selection-centre menu"
    );
    Ok(())
}

#[test]
fn a_newcomer_uses_alt_click_to_reach_the_track_under_a_part() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(part), "the part on top is first");
    click(&ctx, &mut app, at, ALT);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_cycles_with_a_plain_click_after_alt_reached_the_track_under_a_part(
) -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(part), "the part on top is first");
    click(&ctx, &mut app, at, ALT);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(
        app.selected,
        Some(part),
        "a plain click on the same spot should cycle after Alt reached the covered track"
    );
    Ok(())
}

#[test]
fn a_newcomer_uses_alt_click_at_a_stack_when_something_else_is_selected() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let other = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.id != part)
        .ok_or("another footprint on the sample board")?
        .id;
    app.select(Some(other));
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, ALT);
    assert_eq!(
        app.selected,
        Some(part),
        "Alt+click at the stack picks the top item when the prior selection is not in the stack"
    );
    click(&ctx, &mut app, at, ALT);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    Ok(())
}

#[test]
fn a_newcomer_drags_the_selected_track_even_with_a_part_on_top() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let part_y = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.id == part)
        .ok_or("the part")?
        .position
        .y;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(track), "the track is selected");
    let before = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.id == track)
        .ok_or("the track")?
        .start
        .y;
    drag(
        &ctx,
        &mut app,
        at,
        at + egui::vec2(0.0, 48.0),
        Modifiers::NONE,
    );
    let after = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.id == track)
        .ok_or("the track")?
        .start
        .y;
    assert_ne!(before, after, "the track moved");
    let still = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| f.id == part)
        .ok_or("the part")?
        .position
        .y;
    assert_eq!(still, part_y, "the part on top did not move");
    Ok(())
}

#[test]
fn a_newcomer_finds_a_covered_track_listed_under_its_net_in_the_layers_tree() -> Result<(), String>
{
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    let net = app
        .project
        .board
        .tracks
        .iter()
        .find(|t| t.id == track)
        .ok_or("the track")?
        .net;
    let at = screen_of(&app, spot);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(
        app.selected,
        Some(part),
        "the part on top is picked first on the canvas"
    );
    for key in [
        "side:top/copper".to_owned(),
        format!("side:top/copper/net:{net}"),
    ] {
        app.tree.expanded.insert(key);
    }
    frame(&ctx, &mut app, vec![], Modifiers::NONE);
    assert!(
        paints_text(&ctx, &mut app, "UNDER")?,
        "the net stays visible in the tree while the part covers the track on the canvas"
    );
    assert!(
        paints_text(&ctx, &mut app, "Track 0.30 mm")?,
        "the covered track stays listed under its net without a tree search"
    );
    click(&ctx, &mut app, at, Modifiers::NONE);
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(app.selected, Some(track), "{}", app.message);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], Modifiers::NONE);
    }
    assert_eq!(
        app.tree.cursor.as_deref(),
        Some(format!("side:top/copper/net:{net}/track:{track}").as_str()),
        "the covered track stays under its net in the tree"
    );
    Ok(())
}
