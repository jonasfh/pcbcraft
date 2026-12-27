//! A track hidden under a part is still selected: by clicking again, from the
//! list of what is under the pointer, from the keyboard and from the Layers
//! tree (#1197).

use super::super::*;
use super::board::right_click;
use super::modifiers::{click, sample, screen_of};
use super::support::*;
use egui::Modifiers;
use pcbcraft_geom::Point;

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
fn a_newcomer_reads_what_is_here_in_the_right_click_menu() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, _, _) = covered(&mut app, &ctx)?;
    let at = screen_of(&app, spot);
    right_click(&ctx, &mut app, at);
    assert!(paints_text(&ctx, &mut app, "Select what is here")?);
    open_list(&ctx, &mut app)?;
    assert!(paints_text(&ctx, &mut app, "track on UNDER")?);
    Ok(())
}

#[test]
fn a_newcomer_picks_the_covered_track_with_the_keyboard_alone() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Pcb);
    let (spot, part, track) = covered(&mut app, &ctx)?;
    app.select(Some(part));
    let at = screen_of(&app, spot);
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(at)],
        Modifiers::NONE,
    );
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
