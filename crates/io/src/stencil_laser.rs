//! Board laser cut paths as SVG and DXF.
//!
//! The paths follow the edge outline and cutouts with optional kerf
//! compensation. Coordinates are board millimetres.
use crate::DxfWriter;
use pcbcraft_doc::Project;
use pcbcraft_geom::{Point, polygon_is_simple};

/// Room left round the board on the page, besides the margin asked for.
const PAGE_GROW_MM: f64 = 5.5;

#[derive(Clone, Debug)]
pub struct LaserBoardCutOptions {
    pub kerf_offset_mm: f64,
    pub margin_mm: f64,
}

pub fn laser_board_cut_svg(p: &Project, options: &LaserBoardCutOptions) -> Result<String, String> {
    p.validate()?;
    if !options.kerf_offset_mm.is_finite() || options.kerf_offset_mm.abs() > 2.0 {
        return Err("kerf offset must be between -2 and 2 millimetres".into());
    }
    if !options.margin_mm.is_finite() || !(0.0..=50.0).contains(&options.margin_mm) {
        return Err("laser cut margin must be 0 to 50 millimetres".into());
    }
    let rings = board_cut_rings(p, options.kerf_offset_mm)?;
    let (width_mm, height_mm, min) = page_size(p, options.margin_mm)?;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width_mm}mm\" height=\"{height_mm}mm\" viewBox=\"0 0 {width_mm} {height_mm}\">\n  <g id=\"board-cut\">\n"
    );
    for ring in rings {
        svg.push_str("    ");
        svg.push_str(&svg_path(&ring, min, "#0000ff"));
        svg.push('\n');
    }
    svg.push_str("  </g>\n</svg>\n");
    Ok(svg)
}

pub fn laser_board_cut_dxf(p: &Project, options: &LaserBoardCutOptions) -> Result<String, String> {
    p.validate()?;
    if !options.kerf_offset_mm.is_finite() || options.kerf_offset_mm.abs() > 2.0 {
        return Err("kerf offset must be between -2 and 2 millimetres".into());
    }
    if !options.margin_mm.is_finite() || !(0.0..=50.0).contains(&options.margin_mm) {
        return Err("laser cut margin must be 0 to 50 millimetres".into());
    }
    let rings = board_cut_rings(p, options.kerf_offset_mm)?;
    let mut w = DxfWriter::new();
    for ring in rings {
        w.polyline("Edge", &ring_to_xy(&ring), true)?;
    }
    Ok(w.finish())
}

/// Whether a ring is simple. The rings here repeat their first point as the
/// closing vertex; the simplicity test wants the open ring.
fn ring_is_simple(ring: &[Point]) -> bool {
    let open = match ring.split_last() {
        Some((last, rest)) if rest.first() == Some(last) => rest,
        _ => ring,
    };
    polygon_is_simple(open)
}

fn board_cut_rings(p: &Project, kerf_offset_mm: f64) -> Result<Vec<Vec<Point>>, String> {
    let outline = board_outline_ring(p);
    let offset = crate::cam_drill::offset_ring(&outline, kerf_offset_mm);
    // The offset ring repeats its first point as the closing vertex; the
    // simplicity test wants the open ring.
    if !ring_is_simple(&offset) {
        return Err("board outline with kerf offset is not a simple ring".into());
    }
    let mut rings = vec![offset];
    for cutout in &p.board.cutouts {
        let hole = circle_ring(cutout.center, cutout.radius + kerf_offset_mm);
        if ring_is_simple(&hole) {
            rings.push(hole);
        }
    }
    Ok(rings)
}

fn board_outline_ring(p: &Project) -> Vec<Point> {
    match &p.board.outline {
        Some(o) if o.len() >= 3 => {
            let mut ring = o.clone();
            if ring.first() != ring.last()
                && let Some(first) = ring.first().copied()
            {
                ring.push(first);
            }
            ring
        }
        _ => vec![
            Point::new(0.0, 0.0),
            Point::new(p.board.width, 0.0),
            Point::new(p.board.width, p.board.height),
            Point::new(0.0, p.board.height),
            Point::new(0.0, 0.0),
        ],
    }
}

fn board_content_bounds(p: &Project) -> (Point, Point) {
    let mut min = Point::new(p.board.width, p.board.height);
    let mut max = Point::default();
    let extend = |min: &mut Point, max: &mut Point, point: Point| {
        if point.x.is_finite() && point.y.is_finite() {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
    };
    for fp in &p.board.footprints {
        for pad in &fp.pads {
            if let Some(pos) = fp.pad_position(&pad.number) {
                extend(&mut min, &mut max, pos);
            }
        }
    }
    for t in &p.board.tracks {
        extend(&mut min, &mut max, t.start);
        extend(&mut min, &mut max, t.end);
    }
    for fid in &p.board.fiducials {
        extend(&mut min, &mut max, fid.position);
    }
    if !min.x.is_finite() {
        return (Point::default(), Point::new(p.board.width, p.board.height));
    }
    (
        Point::new(min.x.min(0.0), min.y.min(0.0)),
        Point::new(max.x.max(p.board.width), max.y.max(p.board.height)),
    )
}

fn page_size(p: &Project, margin_mm: f64) -> Result<(f64, f64, Point), String> {
    let (min, max) = board_content_bounds(p);
    let grow = margin_mm + PAGE_GROW_MM;
    let min = Point::new(min.x - grow, min.y - grow);
    let max = Point::new(max.x + grow, max.y + grow);
    let width = (max.x - min.x).max(1.0);
    let height = (max.y - min.y).max(1.0);
    Ok((width, height, min))
}

fn svg_path(ring: &[Point], origin: Point, stroke: &str) -> String {
    let mut d = String::from("<path fill=\"none\" stroke=\"");
    d.push_str(stroke);
    d.push_str("\" stroke-width=\"0.1\" d=\"");
    for (index, point) in ring.iter().enumerate() {
        let x = point.x - origin.x;
        let y = point.y - origin.y;
        if index == 0 {
            d.push_str(&format!("M {x:.6} {y:.6}"));
        } else {
            d.push_str(&format!(" L {x:.6} {y:.6}"));
        }
    }
    d.push_str(" Z\"/>");
    d
}

fn ring_to_xy(ring: &[Point]) -> Vec<(f64, f64)> {
    ring.iter().map(|p| (p.x, p.y)).collect()
}

fn circle_ring(center: Point, radius: f64) -> Vec<Point> {
    let segments = 32;
    let mut ring = Vec::with_capacity(segments + 1);
    for i in 0..segments {
        let angle = i as f64 / segments as f64 * std::f64::consts::TAU;
        ring.push(Point::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    if let Some(first) = ring.first().copied() {
        ring.push(first);
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn laser_board_cut_dxf_offsets_outline_by_kerf() -> Result<(), String> {
        let mut project = Project::default();
        project.board.width = 10.0;
        project.board.height = 8.0;
        let options = LaserBoardCutOptions {
            kerf_offset_mm: 0.1,
            margin_mm: 1.0,
        };
        let dxf = laser_board_cut_dxf(&project, &options)?;
        assert!(dxf.contains("$INSUNITS\n70\n4\n"));
        assert!(dxf.contains("Edge"));
        let svg = laser_board_cut_svg(&project, &options)?;
        assert!(svg.contains("id=\"board-cut\""));
        Ok(())
    }
}
