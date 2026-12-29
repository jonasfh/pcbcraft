//! Pad 1 corner alignment across Layout, library preview and the 3D top view.

use super::super::*;
use super::modifiers::screen_of;
use super::support::*;
use pcbcraft_doc::LibraryFootprint;
use pcbcraft_library::read_footprint;
use serde_json::json;
use std::f64::consts::FRAC_PI_2;

const SKEWED: &str = "(footprint \"Skewed\" (layer \"F.Cu\") \
    (pad \"1\" smd rect (at -2 -1) (size 1 1) (layers \"F.Cu\" \"F.Mask\")) \
    (pad \"2\" smd rect (at 2 1) (size 1 1) (layers \"F.Cu\" \"F.Mask\")))";

fn assign_skewed_to_r1(app: &mut App) -> Result<(), String> {
    let definition = read_footprint(SKEWED).map_err(|e| e.to_string())?;
    {
        let mut session = app
            .session
            .lock()
            .map_err(|_| "could not open the design session")?;
        let part = session
            .project
            .components
            .iter_mut()
            .find(|c| c.reference == "R1")
            .ok_or("the practice design should carry R1")?;
        part.library_footprint = Some(LibraryFootprint {
            library: "project".into(),
            definition,
        });
    }
    if !app.tool_call("board.sync", json!({})) {
        return Err("the board should pick up the skewed footprint on R1".into());
    }
    Ok(())
}

fn north_west_screen(one: egui::Pos2, two: egui::Pos2) -> bool {
    one.x < two.x && one.y < two.y
}

#[test]
fn a_newcomer_sees_pin_one_in_the_same_corner_in_the_preview_and_on_the_board() -> Result<(), String>
{
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.tool_call("sample_design", json!({}));
    assign_skewed_to_r1(&mut app)?;
    app.refresh();
    let fp = app
        .project
        .board
        .footprints
        .iter()
        .find(|f| {
            app.project
                .component(f.component)
                .is_some_and(|c| c.reference == "R1")
        })
        .ok_or("R1 should have a footprint on the board")?;
    let one = fp.pad_position("1").ok_or("pad 1 should exist")?;
    let two = fp.pad_position("2").ok_or("pad 2 should exist")?;
    let ctx = egui::Context::default();
    app.change_tab(Tab::Pcb);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let on_board_one = screen_of(&app, one);
    let on_board_two = screen_of(&app, two);
    assert!(
        north_west_screen(on_board_one, on_board_two),
        "on Layout pad 1 should be north west of pad 2: {on_board_one:?} vs {on_board_two:?}"
    );
    app.change_tab(Tab::Board3d);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.view3d.yaw = -FRAC_PI_2;
    app.view3d.pitch = 1.5;
    app.view3d.fit();
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let rect = app.view3d.rect;
    let (top_one, _) = app
        .view3d
        .project_point(rect, [one.x, one.y, 0.0])
        .ok_or("pad 1 should show in the 3D top view")?;
    let (top_two, _) = app
        .view3d
        .project_point(rect, [two.x, two.y, 0.0])
        .ok_or("pad 2 should show in the 3D top view")?;
    assert!(
        north_west_screen(top_one, top_two),
        "in 3D top view pad 1 should be north west of pad 2: {top_one:?} vs {top_two:?}"
    );
    let def = read_footprint(SKEWED).map_err(|e| e.to_string())?;
    let paths = crate::library::library_geometry_paths(None, Some(&def), 1);
    let (center, extent) = crate::library::library_paths_extent(&paths);
    let n = 160.0_f64;
    let scale = ((n - 20.0) / extent.x.max(extent.y)).min(120.0);
    let to_px = |p: pcbcraft_geom::Point| {
        pcbcraft_geom::Point::new(
            (p.x - center.x) * scale + n / 2.0,
            (p.y - center.y) * scale + n / 2.0,
        )
    };
    let pad1 = def
        .pads
        .iter()
        .find(|p| p.number == "1")
        .map(|p| p.position)
        .ok_or("pad 1 in the footprint file")?;
    let pad2 = def
        .pads
        .iter()
        .find(|p| p.number == "2")
        .map(|p| p.position)
        .ok_or("pad 2 in the footprint file")?;
    let preview_one = to_px(pad1);
    let preview_two = to_px(pad2);
    assert!(
        preview_one.x < preview_two.x && preview_one.y < preview_two.y,
        "the footprint preview should keep pad 1 top left: {preview_one:?} vs {preview_two:?}"
    );
    Ok(())
}
