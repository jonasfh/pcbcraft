//! Pad 1 stays in the north west corner in stencil and laser SVG readback, matching top copper.
//!
//! # Rules
//! - Board space is y up; footprint space is y down. The skewed fixture marks pad 1 north west.
//! - Copper flashes are read with `gerber_parser`, independent of the writers under test.
//!
//! # Dependencies
//! - `crates/io/tests/footprint_handedness.rs` (same skewed footprint and sample R1 placement)
use gerber_parser::gerber_types::{Command, DCode, FunctionCode, Operation};
use pcbcraft_doc::Layer;
use pcbcraft_doc::LibraryFootprint;
use pcbcraft_engine::Session;
use pcbcraft_geom::Point;
use pcbcraft_io::{LaserBoardCutOptions, StencilOptions, laser_board_cut_svg, stencil_cut_svg};
use pcbcraft_library::read_footprint;
use serde_json::json;

type T = Result<(), String>;

const SKEWED: &str = "(footprint \"Skewed\" (layer \"F.Cu\") \
    (pad \"1\" smd rect (at -2 -1) (size 1 1) (layers \"F.Cu\" \"F.Mask\")) \
    (pad \"2\" smd rect (at 2 1) (size 1 1) (layers \"F.Cu\" \"F.Mask\")))";

fn run(s: &mut Session, command: &str, params: serde_json::Value) -> T {
    s.execute(command, params, None)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn skewed_sample() -> Result<Session, String> {
    let mut s = Session::sample().map_err(|e| e.to_string())?;
    let definition = read_footprint(SKEWED).map_err(|e| e.to_string())?;
    let part = s
        .project
        .components
        .iter_mut()
        .find(|c| c.reference == "R1")
        .ok_or("no R1")?;
    part.library_footprint = Some(LibraryFootprint {
        library: "project".into(),
        definition,
    });
    run(&mut s, "board.sync", json!({}))?;
    Ok(s)
}

fn flashes(text: &str) -> Result<Vec<(f64, f64)>, String> {
    let doc = gerber_parser::parse(std::io::BufReader::new(text.as_bytes()))
        .map_err(|(_, e)| e.to_string())?;
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let mut out = Vec::new();
    for command in doc.commands() {
        let Command::FunctionCode(FunctionCode::DCode(DCode::Operation(op))) = command else {
            continue;
        };
        let (Operation::Interpolate(c, _) | Operation::Move(c) | Operation::Flash(c)) = op;
        if let Some(c) = c {
            if let Some(v) = c.x {
                x = f64::from(v);
            }
            if let Some(v) = c.y {
                y = f64::from(v);
            }
        }
        if matches!(op, Operation::Flash(_)) {
            out.push((x, y));
        }
    }
    Ok(out)
}

fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 0.05
}

/// Pad 1 is left and higher than pad 2 on a top view of the board.
fn pad_one_is_north_west_of_pad_two(one: Point, two: Point) -> bool {
    one.x < two.x && one.y > two.y
}

fn opening_centroid(svg: &str) -> Result<Point, String> {
    let chunk = svg
        .split("<g id=\"paste-openings\"")
        .nth(1)
        .and_then(|t| t.split("</g>").next())
        .ok_or("paste openings group missing")?;
    let d = chunk
        .split("d=\"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .ok_or("opening path missing")?;
    let mut pts = Vec::new();
    let mut parts = d.split_whitespace();
    while let Some(cmd) = parts.next() {
        if cmd == "M" || cmd == "L" {
            let x: f64 = parts
                .next()
                .ok_or("path coordinate missing")?
                .parse()
                .map_err(|_| "path x is not a number")?;
            let y: f64 = parts
                .next()
                .ok_or("path coordinate missing")?
                .parse()
                .map_err(|_| "path y is not a number")?;
            pts.push(Point::new(x, y));
        }
    }
    if pts.is_empty() {
        return Err("opening path has no points".into());
    }
    let (sx, sy) = pts.iter().fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
    let n = pts.len() as f64;
    Ok(Point::new(sx / n, sy / n))
}

#[test]
fn stencil_cut_svg_centroid_matches_top_copper_for_pad_one() -> T {
    let s = skewed_sample()?;
    let fp = s.project.footprint(11).ok_or("no footprint")?;
    let one = fp.pad_position("1").ok_or("no pad 1")?;
    let two = fp.pad_position("2").ok_or("no pad 2")?;
    assert!(
        pad_one_is_north_west_of_pad_two(one, two),
        "fixture pad 1 at {one:?}, pad 2 at {two:?}"
    );
    let files = pcbcraft_io::gerber_files_at(&s.project, "2026-10-29T00:00:00Z")?;
    let copper = files
        .iter()
        .find(|(name, _)| name.ends_with("F.Cu.gbr"))
        .map(|(_, text)| text.as_str())
        .ok_or("no top copper")?;
    let found = flashes(copper)?;
    let flash_one = found
        .iter()
        .find(|(x, y)| near(Point::new(*x, *y), one))
        .copied()
        .ok_or_else(|| format!("copper flashes {found:?}, expected pad 1 at {one:?}"))?;
    let svg = stencil_cut_svg(&s.project, Layer::Front, &StencilOptions::default())?;
    let open = opening_centroid(&svg)?;
    assert!(
        near(open, Point::new(flash_one.0, flash_one.1)),
        "stencil opening at {open:?}, copper flash at {:?}",
        Point::new(flash_one.0, flash_one.1)
    );
    Ok(())
}

#[test]
fn laser_board_cut_svg_keeps_board_outline_y_up() -> T {
    let s = skewed_sample()?;
    let svg = laser_board_cut_svg(
        &s.project,
        &LaserBoardCutOptions {
            kerf_offset_mm: 0.0,
            margin_mm: 1.0,
        },
    )?;
    let d = svg
        .split("d=\"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .ok_or("board cut path missing")?;
    let mut pts = Vec::new();
    let mut parts = d.split_whitespace();
    while let Some(cmd) = parts.next() {
        if cmd == "M" || cmd == "L" {
            let x: f64 = parts
                .next()
                .ok_or("path coordinate missing")?
                .parse()
                .map_err(|_| "path x is not a number")?;
            let y: f64 = parts
                .next()
                .ok_or("path coordinate missing")?
                .parse()
                .map_err(|_| "path y is not a number")?;
            pts.push(Point::new(x, y));
        }
    }
    let min_y = pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let max_y = pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    assert!(
        max_y > min_y,
        "outline path should span y, got {pts:?} in {svg}"
    );
    let fp = s.project.footprint(11).ok_or("no footprint")?;
    let one = fp.pad_position("1").ok_or("no pad 1")?;
    assert!(
        one.y > min_y && one.y < max_y,
        "pad 1 at {one:?} should sit inside the board cut page vertically"
    );
    Ok(())
}
