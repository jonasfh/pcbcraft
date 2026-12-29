//! Fabrication drawing: outline, drill map, stackup, drills and revision.
use pcbcraft_doc::{Layer, Project};
use pcbcraft_geom::Point;
use pcbcraft_geom::impedance as imp;
use std::collections::BTreeSet;

use crate::fab_export::drill_tool_groups;
use crate::{DrawPage, Hpgl, PdfPage, drill_chart_csv, pdf_bytes_from_ops, stackup_text};

const FAB_PAGE_W: f64 = 297.0;
const FAB_PAGE_H: f64 = 210.0;
const PDF_MAX_OPS: usize = 20_000;
const MAX_DRILL_MARKS: usize = 50_000;
const INK: [f64; 3] = [0.05, 0.05, 0.05];
const MUTED: [f64; 3] = [0.35, 0.35, 0.35];

/// Landscape A4 sheet bounds in millimetres for fitting vector exports.
pub(crate) fn page_bounds() -> (Point, Point) {
    (Point::new(0.0, 0.0), Point::new(FAB_PAGE_W, FAB_PAGE_H))
}

/// Draws the fabrication sheet into any vector surface.
pub(crate) fn draw(page: &mut impl DrawPage, p: &Project) -> Result<(), String> {
    let title = project_title(p);
    page.text(
        Point::new(10.0, FAB_PAGE_H - 8.0),
        4.5,
        INK,
        &format!("Fabrication drawing: {title}"),
    )?;
    draw_outline_panel(page, p)?;
    draw_drill_legend(page, p)?;
    let mut y = FAB_PAGE_H - 20.0;
    y = write_section(page, y, "Layer stackup", stackup_section_lines(p)?)?;
    y = write_section(page, y, "Drill chart", drill_section_lines(p)?)?;
    y = write_section(page, y, "Controlled impedance", impedance_section_lines(p)?)?;
    y = write_section(page, y, "Fabrication notes", notes_section_lines(p)?)?;
    y = write_section(page, y, "Board class", board_class_lines(p)?)?;
    let revision = revision_block_lines(p);
    let foot = 14.0 + 3.8 * revision.len() as f64;
    let _ = write_section(page, y.min(foot + 10.0), "Revision block", revision)?;
    Ok(())
}

/// One-page fabrication drawing with extractable text for stackup, drills and revision.
pub fn fab_drawing_pdf(p: &Project) -> Result<Vec<u8>, String> {
    p.validate()?;
    let (min, max) = page_bounds();
    let mut page = PdfPage::new();
    page.op("1 1 1 rg 0 0 842 595 re f")?;
    page.fit_to(842.0, 595.0, 8.0, min, max);
    draw(&mut page, p)?;
    pdf_bytes_from_ops(page.ops, 842.0, 595.0)
}

/// One-page fabrication drawing as an SVG document with drill map and dimensions.
pub fn fab_drawing_svg(p: &Project) -> Result<String, String> {
    p.validate()?;
    let mut page = FabSvgPage::new();
    draw(&mut page, p)?;
    page.finish("fabrication drawing")
}

/// PostScript wrapper for the fabrication drawing view.
pub(crate) fn fab_postscript(p: &Project) -> Result<String, String> {
    p.validate()?;
    let (min, max) = page_bounds();
    let mut page = PdfPage::new();
    page.pdf_font = false;
    page.fit_to(792.0, 612.0, 8.0, min, max);
    page.color([1.0, 1.0, 1.0], false)?;
    page.op("0 0 792 612 re f")?;
    draw(&mut page, p)?;
    let title = project_title(p);
    Ok(format!(
        "%!PS-Adobe-3.0\n%%Title: PCBCraft fab view of {title}\n%%BoundingBox: 0 0 792 612\n%%Pages: 1\n%%EndComments\n%%Page: 1 1\n{}showpage\n%%EOF\n",
        page.ops
    ))
}

/// HP-GL wrapper for the fabrication drawing view.
pub(crate) fn fab_hpgl(p: &Project) -> Result<String, String> {
    p.validate()?;
    let (min, max) = page_bounds();
    let mut page = Hpgl::new();
    page.fit(min, max);
    draw(&mut page, p)?;
    Ok(format!("IN;SP1;\n{}PU;\n", page.body))
}

struct OutlinePanel {
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
    min_x: f64,
    min_y: f64,
    scale: f64,
}

impl OutlinePanel {
    fn for_board(p: &Project) -> Self {
        let edge = board_edge(p);
        let (min_x, max_x, min_y, max_y) = edge.iter().fold(
            (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ),
            |(min_x, max_x, min_y, max_y), pt| {
                (
                    min_x.min(pt.x),
                    max_x.max(pt.x),
                    min_y.min(pt.y),
                    max_y.max(pt.y),
                )
            },
        );
        let design_w = (max_x - min_x).max(0.001);
        let design_h = (max_y - min_y).max(0.001);
        let x0 = 10.0;
        let y0 = 58.0;
        let w = 95.0;
        let h = 95.0;
        let scale = (w / design_w).min(h / design_h);
        Self {
            x0,
            y0,
            w,
            h,
            min_x,
            min_y,
            scale,
        }
    }

    fn map(&self, pt: Point) -> Point {
        Point::new(
            self.x0 + (pt.x - self.min_x) * self.scale,
            self.y0 + (pt.y - self.min_y) * self.scale,
        )
    }

    fn design_w(&self, p: &Project) -> f64 {
        let edge = board_edge(p);
        let (min_x, max_x, _min_y, _max_y) = edge.iter().fold(
            (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ),
            |(min_x, max_x, min_y, max_y), pt| {
                (
                    min_x.min(pt.x),
                    max_x.max(pt.x),
                    min_y.min(pt.y),
                    max_y.max(pt.y),
                )
            },
        );
        (max_x - min_x).max(0.001)
    }

    fn design_h(&self, p: &Project) -> f64 {
        let edge = board_edge(p);
        let (_min_x, _max_x, min_y, max_y) = edge.iter().fold(
            (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ),
            |(min_x, max_x, min_y, max_y), pt| {
                (
                    min_x.min(pt.x),
                    max_x.max(pt.x),
                    min_y.min(pt.y),
                    max_y.max(pt.y),
                )
            },
        );
        (max_y - min_y).max(0.001)
    }
}

fn draw_outline_panel(page: &mut impl DrawPage, p: &Project) -> Result<(), String> {
    let panel = OutlinePanel::for_board(p);
    page.text(
        Point::new(panel.x0, panel.y0 + panel.h + 5.0),
        3.2,
        INK,
        "Board outline",
    )?;
    let edge = board_edge(p);
    let mut pts: Vec<Point> = edge.iter().map(|pt| panel.map(*pt)).collect();
    if pts.len() >= 2 {
        pts.push(pts[0]);
        page.path(&pts, INK, 0.25, false)?;
    }
    let mut marks = 0usize;
    let groups = drill_tool_groups(p)?;
    for group in &groups {
        let symbol = group.number - 1;
        for hit in &group.hits {
            marks += 1;
            if marks > MAX_DRILL_MARKS {
                return Err("the fabrication drawing has too many drill marks".into());
            }
            let centre = panel.map(Point::new(hit.x, hit.y));
            let symbol_r = (1.2_f64).min(panel.scale * hit.d_um as f64 / 1_000.0 * 0.45);
            draw_tool_symbol(page, symbol, centre, symbol_r.max(0.35))?;
            if hit.span_um > 0 {
                let ux = hit.ux * panel.scale;
                let uy = hit.uy * panel.scale;
                let len = ux.hypot(uy);
                if len > 1e-9 {
                    let along = Point::new(ux / len, uy / len);
                    let half = hit.span_um as f64 / 1_000.0 * panel.scale * 0.5;
                    let a = Point::new(centre.x - along.x * half, centre.y - along.y * half);
                    let b = Point::new(centre.x + along.x * half, centre.y + along.y * half);
                    page.path(&[a, b], MUTED, 0.2, false)?;
                }
            }
        }
    }
    let left = panel.x0;
    let right = panel.x0 + panel.w;
    let bottom = panel.y0;
    let top = panel.y0 + panel.h;
    let width_mm = panel.design_w(p);
    let height_mm = panel.design_h(p);
    draw_horizontal_dimension(page, left, right, bottom - 6.0, width_mm)?;
    draw_vertical_dimension(page, left - 6.0, bottom, top, height_mm)?;
    Ok(())
}

fn draw_drill_legend(page: &mut impl DrawPage, p: &Project) -> Result<(), String> {
    let groups = drill_tool_groups(p)?;
    if groups.is_empty() {
        return Ok(());
    }
    page.text(Point::new(10.0, 52.0), 3.0, INK, "Drill symbols")?;
    let mut y = 48.0;
    for group in &groups {
        let plated = if group.plated { "plated" } else { "unplated" };
        let label = format!(
            "T{} {:.3} mm slot {:.3} mm {plated}",
            group.number,
            group.d_um as f64 / 1_000.0,
            group.span_um as f64 / 1_000.0,
        );
        draw_tool_symbol(page, group.number - 1, Point::new(14.0, y), 1.0)?;
        page.text(Point::new(18.0, y - 0.8), 2.4, INK, &label)?;
        y -= 4.0;
        if y < 12.0 {
            return Err("fabrication drawing does not fit on one page".into());
        }
    }
    Ok(())
}

fn draw_tool_symbol(
    page: &mut impl DrawPage,
    index: usize,
    centre: Point,
    radius: f64,
) -> Result<(), String> {
    let r = radius.max(0.3);
    match index % 6 {
        0 => page.circle(centre, r, INK, 0.2, false),
        1 => {
            let h = r * 1.2;
            page.path(
                &[
                    Point::new(centre.x - h, centre.y - h),
                    Point::new(centre.x + h, centre.y - h),
                    Point::new(centre.x + h, centre.y + h),
                    Point::new(centre.x - h, centre.y + h),
                    Point::new(centre.x - h, centre.y - h),
                ],
                INK,
                0.2,
                false,
            )
        }
        2 => {
            let h = r * 1.3;
            page.path(
                &[
                    Point::new(centre.x, centre.y + h),
                    Point::new(centre.x - h, centre.y - h),
                    Point::new(centre.x + h, centre.y - h),
                    Point::new(centre.x, centre.y + h),
                ],
                INK,
                0.2,
                false,
            )
        }
        3 => {
            page.path(
                &[
                    Point::new(centre.x - r, centre.y),
                    Point::new(centre.x + r, centre.y),
                ],
                INK,
                0.25,
                false,
            )?;
            page.path(
                &[
                    Point::new(centre.x, centre.y - r),
                    Point::new(centre.x, centre.y + r),
                ],
                INK,
                0.25,
                false,
            )
        }
        4 => page.path(
            &[
                Point::new(centre.x - r, centre.y - r),
                Point::new(centre.x + r, centre.y + r),
            ],
            INK,
            0.25,
            false,
        ),
        _ => page.path(
            &[
                Point::new(centre.x - r, centre.y + r),
                Point::new(centre.x + r, centre.y - r),
            ],
            INK,
            0.25,
            false,
        ),
    }
}

fn draw_horizontal_dimension(
    page: &mut impl DrawPage,
    x1: f64,
    x2: f64,
    y: f64,
    value_mm: f64,
) -> Result<(), String> {
    page.path(&[Point::new(x1, y), Point::new(x2, y)], MUTED, 0.15, false)?;
    for x in [x1, x2] {
        page.path(
            &[Point::new(x, y - 1.2), Point::new(x, y + 1.2)],
            MUTED,
            0.15,
            false,
        )?;
        let dir = if x == x1 { 1.0 } else { -1.0 };
        page.path(
            &[Point::new(x, y), Point::new(x + 1.8 * dir, y - 0.9)],
            MUTED,
            0.15,
            false,
        )?;
        page.path(
            &[Point::new(x, y), Point::new(x + 1.8 * dir, y + 0.9)],
            MUTED,
            0.15,
            false,
        )?;
    }
    let label = format!("{value_mm:.3} mm");
    page.text(
        Point::new((x1 + x2) / 2.0 - label.len() as f64 * 0.65, y + 1.8),
        2.4,
        MUTED,
        &label,
    )
}

fn draw_vertical_dimension(
    page: &mut impl DrawPage,
    x: f64,
    y1: f64,
    y2: f64,
    value_mm: f64,
) -> Result<(), String> {
    page.path(&[Point::new(x, y1), Point::new(x, y2)], MUTED, 0.15, false)?;
    for y in [y1, y2] {
        page.path(
            &[Point::new(x - 1.2, y), Point::new(x + 1.2, y)],
            MUTED,
            0.15,
            false,
        )?;
        let dir = if y == y1 { 1.0 } else { -1.0 };
        page.path(
            &[Point::new(x, y), Point::new(x - 0.9, y + 1.8 * dir)],
            MUTED,
            0.15,
            false,
        )?;
        page.path(
            &[Point::new(x, y), Point::new(x + 0.9, y + 1.8 * dir)],
            MUTED,
            0.15,
            false,
        )?;
    }
    let label = format!("{value_mm:.3} mm");
    page.text(Point::new(x - 10.0, (y1 + y2) / 2.0), 2.4, MUTED, &label)
}

struct FabSvgPage {
    body: String,
    ops: usize,
}

impl FabSvgPage {
    fn new() -> Self {
        Self {
            body: String::new(),
            ops: 0,
        }
    }
    fn svg_y(y: f64) -> f64 {
        FAB_PAGE_H - y
    }
    fn rgb(rgb: [f64; 3]) -> String {
        format!(
            "#{:02x}{:02x}{:02x}",
            (rgb[0] * 255.0).round() as u8,
            (rgb[1] * 255.0).round() as u8,
            (rgb[2] * 255.0).round() as u8
        )
    }
    fn finish(self, name: &str) -> Result<String, String> {
        Ok(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{FAB_PAGE_W}\" height=\"{FAB_PAGE_H}\" viewBox=\"0 0 {FAB_PAGE_W} {FAB_PAGE_H}\" font-family=\"sans-serif\"><title>{}</title>{}</svg>",
            svg_escape(name),
            self.body
        ))
    }
}

/// Contract: crates/io/src/lib.rs
impl DrawPage for FabSvgPage {
    fn path(&mut self, points: &[Point], rgb: [f64; 3], w: f64, fill: bool) -> Result<(), String> {
        self.ops += 1;
        if self.ops > PDF_MAX_OPS {
            return Err("the fabrication drawing is too complex for one SVG page".into());
        }
        if points.len() < 2 {
            return Ok(());
        }
        let list: Vec<String> = points
            .iter()
            .map(|p| format!("{},{}", svg_num(p.x), svg_num(Self::svg_y(p.y))))
            .collect();
        let color = Self::rgb(rgb);
        if fill && points.len() >= 3 {
            self.body.push_str(&format!(
                "<polygon points=\"{}\" fill=\"{color}\" stroke=\"{color}\" stroke-width=\"{}\"/>\n",
                list.join(" "),
                svg_num(w.max(0.05))
            ));
        } else {
            self.body.push_str(&format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\"/>\n",
                list.join(" "),
                svg_num(w.max(0.05))
            ));
        }
        Ok(())
    }
    fn circle(
        &mut self,
        center: Point,
        radius: f64,
        rgb: [f64; 3],
        w: f64,
        fill: bool,
    ) -> Result<(), String> {
        self.ops += 1;
        if self.ops > PDF_MAX_OPS {
            return Err("the fabrication drawing is too complex for one SVG page".into());
        }
        let color = Self::rgb(rgb);
        self.body.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{color}\" stroke-width=\"{}\"/>\n",
            svg_num(center.x),
            svg_num(Self::svg_y(center.y)),
            svg_num(radius),
            if fill { color.as_str() } else { "none" },
            svg_num(w.max(0.05))
        ));
        Ok(())
    }
    fn text(&mut self, at: Point, size: f64, rgb: [f64; 3], value: &str) -> Result<(), String> {
        if value.is_empty() {
            return Ok(());
        }
        self.ops += 1;
        if self.ops > PDF_MAX_OPS {
            return Err("the fabrication drawing is too complex for one SVG page".into());
        }
        let color = Self::rgb(rgb);
        self.body.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{color}\">{}</text>\n",
            svg_num(at.x),
            svg_num(Self::svg_y(at.y)),
            svg_num(size.max(0.5)),
            svg_escape(value)
        ));
        Ok(())
    }
}

const DEFAULT_COPPER_MM: f64 = 0.035;

fn write_section(
    page: &mut impl DrawPage,
    mut y: f64,
    heading: &str,
    lines: Vec<String>,
) -> Result<f64, String> {
    if lines.is_empty() {
        return Ok(y);
    }
    if y < 14.0 {
        return Err("fabrication drawing does not fit on one page".into());
    }
    page.text(Point::new(118.0, y), 3.8, INK, heading)?;
    y -= 4.5;
    for line in lines {
        if y < 12.0 {
            return Err("fabrication drawing does not fit on one page".into());
        }
        page.text(Point::new(120.0, y), 3.0, INK, &line)?;
        y -= 3.5;
    }
    y -= 2.0;
    Ok(y)
}

fn stackup_section_lines(p: &Project) -> Result<Vec<String>, String> {
    if p.board.layer_records.is_empty() {
        return Ok(vec![]);
    }
    let raw = stackup_text(p)?;
    let mut out = Vec::new();
    let mut in_table = false;
    for line in raw.lines() {
        if line.starts_with("NAME,KIND,THICKNESS_MM") {
            in_table = true;
            out.push(line.to_string());
            continue;
        }
        if in_table {
            if line.is_empty() || line.starts_with("Total recorded") {
                if line.starts_with("Total recorded") {
                    out.push(line.to_string());
                }
                break;
            }
            out.push(line.to_string());
        }
    }
    if let Some(m) = &p.board.machining {
        if let Some(v) = m.drill_tolerance {
            out.push(format!("Drill tolerance +/-{v:.3} mm"));
        }
        if let Some(v) = m.edge_tolerance {
            out.push(format!("Edge tolerance +/-{v:.3} mm"));
        }
        if let Some(v) = m.edge_plating {
            out.push(format!("Edge plating: {}", if v { "yes" } else { "no" }));
        }
    }
    Ok(out)
}

fn drill_section_lines(p: &Project) -> Result<Vec<String>, String> {
    let csv = drill_chart_csv(p)?;
    let mut rows: Vec<String> = Vec::new();
    for line in csv.lines() {
        if line.starts_with("TOOL,")
            || (line.starts_with('T') && line.contains(',') && !line.starts_with("TOTAL"))
        {
            rows.push(line.to_string());
        }
    }
    if rows.len() <= 1 {
        return Ok(vec![]);
    }
    Ok(rows)
}

fn dielectric_for(p: &Project, layer: Layer) -> (f64, f64) {
    p.dielectric_beside(&p.layer_name(layer))
        .unwrap_or((p.board.thickness, p.board.er))
}

fn copper_thickness(p: &Project, layer: Layer) -> f64 {
    let name = p.layer_name(layer);
    p.board
        .layer_records
        .iter()
        .find(|r| r.name == name && r.kind == "copper" && r.thickness > 0.0)
        .map(|r| r.thickness)
        .unwrap_or(DEFAULT_COPPER_MM)
}

fn widest(p: &Project, net: u64) -> Option<(f64, Layer)> {
    p.board
        .tracks
        .iter()
        .filter(|t| t.net == net)
        .fold(None, |best: Option<(f64, Layer)>, t| match best {
            Some((w, _)) if w >= t.width => best,
            _ => Some((t.width, t.layer)),
        })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn impedance_section_lines(p: &Project) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let mut seen_pairs: BTreeSet<String> = BTreeSet::new();
    for net in &p.nets {
        let Some((width, layer)) = widest(p, net.id) else {
            continue;
        };
        let copper = copper_thickness(p, layer);
        let (height, er) = dielectric_for(p, layer);
        let Some(m) = imp::microstrip(width, height, copper, er) else {
            continue;
        };
        let mut line = format!(
            "{} {} mm on {}: {:.2} ohm",
            net.name,
            round2(width),
            p.layer_name(layer),
            round2(m.ohms)
        );
        if let Some(pair) = p
            .board
            .diff_pairs
            .iter()
            .find(|d| d.net_p == net.id || d.net_n == net.id)
            && seen_pairs.insert(pair.name.clone())
            && let Some(c) = imp::coupled_microstrip(width, pair.gap, height, er)
        {
            line.push_str(&format!(
                ", pair {} Zdiff {:.2} ohm",
                pair.name,
                round2(c.z_diff())
            ));
        }
        lines.push(line);
    }
    Ok(lines)
}

fn notes_section_lines(p: &Project) -> Result<Vec<String>, String> {
    const REVISION_KEYS: &[&str] = &[
        "title", "revision", "date", "company", "drawn_by", "contact",
    ];
    let mut lines = Vec::new();
    if let Some(v) = p.meta.get("notes").filter(|s| !s.is_empty()) {
        lines.push(v.clone());
    }
    for (key, value) in &p.meta {
        if value.is_empty() || REVISION_KEYS.contains(&key.as_str()) {
            continue;
        }
        if key == "notes" || key == "ipc_class" || key == "impedance" {
            continue;
        }
        lines.push(format!("{key}: {value}"));
    }
    if let Some(v) = p.meta.get("impedance").filter(|s| !s.is_empty()) {
        lines.push(format!("Impedance notes: {v}"));
    }
    if !p.board.finish.trim().is_empty() {
        lines.push(format!("Surface finish: {}", p.board.finish.trim()));
    }
    Ok(lines)
}

fn board_class_lines(p: &Project) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    if let Some(v) = p.meta.get("ipc_class").filter(|s| !s.is_empty()) {
        lines.push(format!("IPC class: {v}"));
    }
    for class in &p.net_classes {
        lines.push(format!(
            "Net class {}: clearance {:.3} mm, width {:.3} mm",
            class.name, class.clearance, class.width
        ));
    }
    Ok(lines)
}

fn page_settings(p: &Project) -> pcbcraft_doc::PageSettings {
    p.page_settings
        .iter()
        .find(|s| s.sheet == 0)
        .cloned()
        .unwrap_or_else(|| pcbcraft_doc::PageSettings::new(0))
}

fn meta_or_page<'a>(p: &'a Project, key: &str, page: &'a str) -> Option<&'a str> {
    if !page.is_empty() {
        return Some(page);
    }
    p.meta
        .get(key)
        .map(|s| s.as_str())
        .filter(|s| !s.is_empty())
}

fn revision_block_lines(p: &Project) -> Vec<String> {
    let page = page_settings(p);
    let mut lines = vec![
        format!(
            "Title: {}",
            meta_or_page(p, "title", p.page_name(0).unwrap_or_default())
                .unwrap_or(project_title(p))
        ),
        format!(
            "Revision: {}",
            meta_or_page(p, "revision", page.revision.as_str()).unwrap_or("-")
        ),
        format!(
            "Date: {}",
            meta_or_page(p, "date", page.date.as_str()).unwrap_or("-")
        ),
        format!(
            "Company: {}",
            meta_or_page(p, "company", page.company.as_str()).unwrap_or("-")
        ),
        format!(
            "Drawn by: {}",
            meta_or_page(p, "drawn_by", page.drawn_by.as_str()).unwrap_or("-")
        ),
    ];
    if let Some(v) = p.meta.get("contact").filter(|s| !s.is_empty()) {
        lines.push(format!("Contact: {v}"));
    }
    lines
}

fn board_edge(p: &Project) -> Vec<Point> {
    match &p.board.outline {
        Some(o) => o.clone(),
        None => vec![
            Point::new(0.0, 0.0),
            Point::new(p.board.width, 0.0),
            Point::new(p.board.width, p.board.height),
            Point::new(0.0, p.board.height),
        ],
    }
}

fn project_title(p: &Project) -> &str {
    if p.name.trim().is_empty() {
        "untitled board"
    } else {
        p.name.trim()
    }
}

fn svg_num(v: f64) -> String {
    format!("{:.3}", v + 0.0)
}

fn svg_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcbcraft_doc::{LayerRecord, MachiningNotes, Net, Via};
    use std::collections::BTreeMap;

    fn drill_groups_from_csv(text: &str) -> BTreeMap<usize, (f64, f64, bool, usize)> {
        let mut out = BTreeMap::new();
        for line in text.lines() {
            if !line.starts_with('T') || line.starts_with("TOTAL") || line.starts_with("TOOL,") {
                continue;
            }
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() < 5 {
                continue;
            }
            let n: usize = parts[0].trim_start_matches('T').parse().unwrap_or(0);
            let d: f64 = parts[1].parse().unwrap_or(0.0);
            let span: f64 = parts[2].parse().unwrap_or(0.0);
            let plated = parts[3] == "yes";
            let count: usize = parts[4].parse().unwrap_or(0);
            out.insert(n, (d, span, plated, count));
        }
        out
    }

    fn drill_groups_from_tools(
        tools: &[crate::cam_drill::DrillTool],
    ) -> BTreeMap<usize, (f64, f64, bool, usize)> {
        let mut out = BTreeMap::new();
        for (index, group) in tools.iter().enumerate() {
            out.insert(
                index + 1,
                (
                    group.diameter_mm,
                    group.slot_mm,
                    group.plated,
                    group.hits.len(),
                ),
            );
        }
        out
    }

    #[test]
    fn fab_drawing_pdf_lists_stackup_drills_and_revision() -> Result<(), String> {
        let mut project = Project::default();
        project.meta.insert("revision".into(), "B".into());
        project.meta.insert("company".into(), "Example Co".into());
        project.board.layer_records.push(LayerRecord {
            name: "L1".into(),
            kind: "copper".into(),
            thickness: 0.035,
            ..Default::default()
        });
        project.board.layer_records.push(LayerRecord {
            name: "core".into(),
            kind: "core".into(),
            thickness: 1.2,
            ..Default::default()
        });
        project.board.machining = Some(MachiningNotes {
            drill_tolerance: Some(0.05),
            ..Default::default()
        });
        project.nets.push(Net {
            id: 1,
            name: "SIG".into(),
            ..Default::default()
        });
        project.board.tracks.push(pcbcraft_doc::Track {
            id: 2,
            net: 1,
            start: Point::new(5.0, 5.0),
            end: Point::new(15.0, 5.0),
            width: 0.25,
            layer: pcbcraft_doc::Layer::Front,
            arc: None,
            preserved: Default::default(),
        });
        project.board.vias.push(Via {
            id: 3,
            net: 1,
            position: Point::new(10.0, 10.0),
            diameter: 0.8,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.validate()?;
        let pdf = fab_drawing_pdf(&project)?;
        let text = String::from_utf8(pdf).map_err(|_| "PDF uses ASCII")?;
        assert!(
            text.contains("L1,copper,0.035"),
            "stackup row is extractable"
        );
        assert!(text.contains("T1,0.300"), "drill chart row is extractable");
        assert!(
            text.contains("Revision block"),
            "revision heading is present"
        );
        assert!(text.contains("Revision: B"), "revision value is present");
        assert!(text.contains("SIG"), "impedance line names the net");
        Ok(())
    }

    #[test]
    fn fab_drawing_omits_empty_stackup_and_drill_sections() -> Result<(), String> {
        let project = Project::default();
        project.validate()?;
        let pdf = fab_drawing_pdf(&project)?;
        let text = String::from_utf8(pdf).map_err(|_| "PDF uses ASCII")?;
        assert!(!text.contains("Layer stackup"), "empty stackup is omitted");
        assert!(
            !text.contains("Drill chart"),
            "empty drill chart is omitted"
        );
        assert!(text.contains("Revision block"), "revision block stays");
        Ok(())
    }

    #[test]
    fn fab_drawing_svg_contains_dimensions_and_drill_table() -> Result<(), String> {
        let mut project = Project::default();
        project.board.width = 100.0;
        project.board.height = 50.0;
        project.board.layer_records.push(LayerRecord {
            name: "L1".into(),
            kind: "copper".into(),
            thickness: 0.035,
            ..Default::default()
        });
        project.board.vias.push(Via {
            id: 3,
            net: 1,
            position: Point::new(10.0, 10.0),
            diameter: 0.8,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.nets.push(Net {
            id: 1,
            name: "SIG".into(),
            ..Default::default()
        });
        project.validate()?;
        let svg = fab_drawing_svg(&project)?;
        assert!(svg.contains("100.000 mm"), "SVG shows width dimension");
        assert!(svg.contains("50.000 mm"), "SVG shows height dimension");
        assert!(
            svg.contains("T1,0.300"),
            "SVG must contain drill table row per tool"
        );
        Ok(())
    }

    #[test]
    fn fab_drawing_marks_every_hit_with_its_tool_symbol() -> Result<(), String> {
        let mut project = Project::default();
        project.board.width = 40.0;
        project.board.height = 30.0;
        project.board.vias.push(Via {
            id: 1,
            net: 1,
            position: Point::new(5.0, 5.0),
            diameter: 0.6,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.board.vias.push(Via {
            id: 2,
            net: 1,
            position: Point::new(15.0, 8.0),
            diameter: 0.6,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.board.holes.push(pcbcraft_doc::Hole {
            id: 3,
            position: Point::new(20.0, 20.0),
            diameter: 2.0,
            end: None,
        });
        project.nets.push(Net {
            id: 4,
            name: "SIG".into(),
            ..Default::default()
        });
        project.board.vias[0].net = 4;
        project.board.vias[1].net = 4;
        project.validate()?;
        let svg = fab_drawing_svg(&project)?;
        let symbols = svg.matches("<polyline").count() + svg.matches("<circle").count();
        assert!(
            symbols >= 4,
            "three drill hits and the outline need mark geometry, got {symbols}"
        );
        assert!(
            svg.contains("Drill symbols"),
            "legend heading names the symbol list"
        );
        assert!(
            svg.contains("T1") && svg.contains("T2"),
            "legend lists each tool"
        );
        Ok(())
    }

    #[test]
    fn fab_drawing_dimensions_the_outline() -> Result<(), String> {
        let mut project = Project::default();
        project.board.width = 80.0;
        project.board.height = 30.0;
        project.validate()?;
        let svg = fab_drawing_svg(&project)?;
        assert!(
            svg.contains("80.000 mm"),
            "horizontal dimension value is drawn"
        );
        assert!(
            svg.contains("30.000 mm"),
            "vertical dimension value is drawn"
        );
        let arrow_lines = svg.matches("<polyline").count();
        assert!(
            arrow_lines >= 6,
            "dimension arrow segments appear beside the outline"
        );
        Ok(())
    }

    #[test]
    fn fab_view_exports_to_all_four_formats() -> Result<(), String> {
        let mut project = Project::default();
        project.board.width = 50.0;
        project.board.height = 40.0;
        project.board.vias.push(Via {
            id: 1,
            net: 1,
            position: Point::new(10.0, 10.0),
            diameter: 0.6,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.nets.push(Net {
            id: 2,
            name: "SIG".into(),
            ..Default::default()
        });
        project.board.vias[0].net = 2;
        project.validate()?;
        let pdf = crate::pdf_document(&project, "fab")?;
        assert!(pdf.starts_with(b"%PDF-1.4"), "fab PDF opens");
        let svg = fab_drawing_svg(&project)?;
        assert!(svg.starts_with("<svg"), "fab SVG opens");
        let ps = crate::postscript(&project, "fab")?;
        assert!(ps.starts_with("%!PS-Adobe-3.0"), "fab PostScript opens");
        let hpgl = crate::hpgl_plot(&project, "fab")?;
        assert!(hpgl.starts_with("IN;SP1;"), "fab HP-GL opens");
        Ok(())
    }

    #[test]
    fn drill_chart_and_drill_file_group_tools_alike() -> Result<(), String> {
        let mut project = Project::default();
        project.board.vias.push(Via {
            id: 1,
            net: 1,
            position: Point::new(5.0, 5.0),
            diameter: 0.6,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.board.vias.push(Via {
            id: 2,
            net: 1,
            position: Point::new(7.0, 5.0),
            diameter: 0.6,
            drill: 0.3,
            from_layer: None,
            to_layer: None,
            covering: None,
            backdrill: Default::default(),
            covering_bottom: Default::default(),
            preserved: Default::default(),
        });
        project.board.holes.push(pcbcraft_doc::Hole {
            id: 3,
            position: Point::new(1.5, 1.5),
            diameter: 3.2,
            end: None,
        });
        project.board.holes.push(pcbcraft_doc::Hole {
            id: 4,
            position: Point::new(10.0, 10.0),
            diameter: 1.0,
            end: Some(Point::new(14.0, 10.0)),
        });
        project.nets.push(Net {
            id: 5,
            name: "SIG".into(),
            ..Default::default()
        });
        project.board.vias[0].net = 5;
        project.board.vias[1].net = 5;
        project.validate()?;
        let chart = drill_groups_from_csv(&drill_chart_csv(&project)?);
        let file = drill_groups_from_tools(&crate::cam_drill::drill_tools(&project)?);
        assert_eq!(
            chart, file,
            "chart and drill file list the same tool groups"
        );
        Ok(())
    }
}
