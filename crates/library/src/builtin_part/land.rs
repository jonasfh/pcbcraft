//! Footprint pads for a cited package.
//!
//! # Do not
//! - Lay pads out with `generate_footprint`; its pads do not follow these datasheets.
//!
//! # Rules
//! - Footprint coordinates are y down. Pad numbering is counterclockwise seen from the top.
//! - Sizes and spacing come only from the part file.
//!
//! # Dependencies
//! - crates/library/src/builtin_part/parse.rs
//! - crates/library/src/footprint_generate.rs
//! - crates/library/src/footprint_generate/leaded.rs
use crate::builtin_part::parse::{CitedHole, CitedPad, LandStyle, PackageVariant};
use crate::footprint_generate::{
    LandPatternDensity, base_footprint, bounds_from_pads, smd_roundrect, th_pad, th_pad_sized,
};
use crate::{FootprintDefinition, FootprintPad, Graphic};
use pcbcraft_geom::Point;

const CORNER: f64 = 0.25;
const MARK_GAP: f64 = 0.45;

/// Fabrication rectangle axes after [`upright`], matching `leaded.rs`.
fn outline_body(style: LandStyle, length: f64, width: f64) -> (f64, f64) {
    match style {
        LandStyle::Dip | LandStyle::Dual | LandStyle::Sot223 | LandStyle::Sot25 => (width, length),
        _ => (length, width),
    }
}

/// Swap axes so two rows that were along x sit on the left and right, as in maker drawings.
fn upright(mut pads: Vec<FootprintPad>) -> Vec<FootprintPad> {
    for pad in &mut pads {
        pad.position = Point::new(pad.position.y, pad.position.x);
        pad.size = Point::new(pad.size.y, pad.size.x);
    }
    pads
}

/// Build the footprint for one package.
pub(crate) fn footprint_for_package(
    name: &str,
    pkg: &PackageVariant,
) -> Result<FootprintDefinition, String> {
    let pads = pads_for_package(pkg)?;
    let density = LandPatternDensity::Nominal;
    let (body_l, body_w) = outline_body(pkg.land.style, pkg.body_length_mm, pkg.body_width_mm);
    let (half_x, half_y) = bounds_from_pads(&pads, MARK_GAP + 0.35);
    let mut footprint = base_footprint(
        density,
        pads,
        body_l,
        body_w,
        half_x,
        half_y,
        name.to_owned(),
    );
    mark_pin_one(&mut footprint, pkg.land.style, body_l, body_w);
    footprint.name = name.to_owned();
    footprint.validate().map_err(|e| e.to_string())?;
    Ok(footprint)
}

fn pads_for_package(pkg: &PackageVariant) -> Result<Vec<FootprintPad>, String> {
    let land = &pkg.land;
    let count = pkg.pin_count as usize;
    let pitch = land.pitch_mm;
    let off = land.span_mm / 2.0;
    let wide = land.pad_width_mm;
    let long = land.pad_length_mm;
    let through = matches!(land.style, LandStyle::Dip | LandStyle::Single);
    let positive = |v: f64| v.is_finite() && v > 0.0;
    if land.style != LandStyle::Cited {
        let size_ok = positive(pitch) && positive(wide);
        let kind_ok = if through {
            positive(land.drill_mm) && land.drill_mm < wide
        } else {
            positive(long)
        };
        if !size_ok || !kind_ok || (land.style != LandStyle::Single && !positive(off)) {
            return Err(format!("package {} has an incomplete land pattern", pkg.id));
        }
    }
    // Position of slot `i` in a row of `n` pads centred on zero.
    let at = |i: usize, n: usize| (i as f64 - (n as f64 - 1.0) / 2.0) * pitch;
    let smd = |number: usize, x: f64, y: f64, w: f64, h: f64| {
        smd_roundrect(&number.to_string(), x, y, w, h, CORNER)
    };
    let wrong_count = || Err(format!("package {} has the wrong pin count", pkg.id));
    let mut pads = Vec::with_capacity(count);
    match land.style {
        LandStyle::Cited => {
            for cited in &land.pad {
                pads.push(pad_from_cited(cited)?);
            }
            for hole in &land.hole {
                pads.push(hole_from_cited(hole));
            }
        }
        LandStyle::Single => {
            for i in 0..count {
                let number = (i + 1).to_string();
                pads.push(th_pad(&number, at(i, count), 0.0, wide, land.drill_mm));
            }
        }
        LandStyle::Dip | LandStyle::Dual => {
            if !count.is_multiple_of(2) {
                return wrong_count();
            }
            let row = count / 2;
            for i in 0..count {
                let column = at(i % row, row);
                let (x, y) = if i < row {
                    (column, -off)
                } else {
                    (-column, off)
                };
                let number = (i + 1).to_string();
                pads.push(if through {
                    th_pad(&number, x, y, wide, land.drill_mm)
                } else {
                    smd(i + 1, x, y, wide, long)
                });
            }
            pads = upright(pads);
        }
        LandStyle::Quad => {
            let ep = land.exposed_pad_width_mm.is_finite()
                && land.exposed_pad_length_mm.is_finite()
                && land.exposed_pad_width_mm > 0.0
                && land.exposed_pad_length_mm > 0.0;
            let signal_count = if ep { count.saturating_sub(1) } else { count };
            if !signal_count.is_multiple_of(4) || signal_count == 0 {
                return wrong_count();
            }
            let side = signal_count / 4;
            for i in 0..signal_count {
                let along = at(i % side, side);
                pads.push(match i / side {
                    0 => smd(i + 1, -off, along, long, wide),
                    1 => smd(i + 1, along, off, wide, long),
                    2 => smd(i + 1, off, -along, long, wide),
                    _ => smd(i + 1, -along, -off, wide, long),
                });
            }
            if ep {
                pads.push(smd(
                    signal_count + 1,
                    0.0,
                    0.0,
                    land.exposed_pad_width_mm,
                    land.exposed_pad_length_mm,
                ));
            }
        }
        LandStyle::Sot223 => {
            if count != 4 || !positive(land.tab_width_mm) || !positive(land.tab_length_mm) {
                return wrong_count();
            }
            for i in 0..3 {
                pads.push(smd(i + 1, at(i, 3), -off, wide, long));
            }
            pads.push(smd(4, 0.0, off, land.tab_width_mm, land.tab_length_mm));
            pads = upright(pads);
        }
        LandStyle::Sot25 => {
            if count != 5 {
                return wrong_count();
            }
            for i in 0..3 {
                pads.push(smd(i + 1, at(i, 3), -off, wide, long));
            }
            pads.push(smd(4, pitch, off, wide, long));
            pads.push(smd(5, -pitch, off, wide, long));
            pads = upright(pads);
        }
    }
    Ok(pads)
}

fn pad_from_cited(cited: &CitedPad) -> Result<FootprintPad, String> {
    let kind = cited.pad_type.trim().to_ascii_lowercase();
    let height = if cited.height_mm.is_finite() && cited.height_mm > 0.0 {
        cited.height_mm
    } else {
        cited.width_mm
    };
    let mut pad = match kind.as_str() {
        "smd" => smd_roundrect(
            &cited.number,
            cited.x_mm,
            cited.y_mm,
            cited.width_mm,
            height,
            CORNER,
        ),
        "tht" | "npth" => {
            let drill_w = if cited.drill_mm.is_finite() && cited.drill_mm > 0.0 {
                cited.drill_mm
            } else {
                return Err(format!(
                    "cited pad {} needs a drill diameter for through-hole",
                    cited.number
                ));
            };
            let drill_h = if cited.drill_height_mm.is_finite() && cited.drill_height_mm > 0.0 {
                cited.drill_height_mm
            } else {
                drill_w
            };
            let mut pad = th_pad_sized(
                &cited.number,
                cited.x_mm,
                cited.y_mm,
                cited.width_mm,
                height,
                drill_w,
                drill_h,
            );
            if kind == "npth" {
                pad.pad_type = "unplated".into();
                pad.layers = vec!["*.Mask".into()];
            }
            pad
        }
        _ => {
            return Err(format!(
                "cited pad {} has unknown pad_type {}",
                cited.number, cited.pad_type
            ));
        }
    };
    let shape = cited.shape.trim().to_ascii_lowercase();
    if shape == "oval" || shape == "circle" {
        pad.shape = if shape == "circle" {
            "circle".into()
        } else {
            "oval".into()
        };
        pad.roundrect_ratio = None;
    }
    Ok(pad)
}

fn hole_from_cited(hole: &CitedHole) -> FootprintPad {
    let drill = hole.drill_mm;
    FootprintPad {
        number: String::new(),
        pad_type: "unplated".into(),
        shape: "circle".into(),
        position: Point::new(hole.x_mm, hole.y_mm),
        rotation: 0.0,
        // A bare hole has no land. A size here would read as a pad the drill has to fit inside.
        size: Point::default(),
        layers: vec!["*.Mask".into()],
        drill: Some(crate::Drill {
            size: Point::new(drill, drill),
            offset: Point::default(),
        }),
        roundrect_ratio: None,
        chamfer: None,
        polygon: vec![],
        raw_source: String::new(),
    }
}

/// Move the silk dot next to pad 1 without covering the body.
fn mark_pin_one(footprint: &mut FootprintDefinition, style: LandStyle, body_l: f64, body_w: f64) {
    let Some(first) = footprint.pads.first() else {
        return;
    };
    let mark = match style {
        LandStyle::Quad => {
            let at = first.position;
            let size = first.size;
            Point::new(at.x - size.x / 2.0 - MARK_GAP, at.y)
        }
        LandStyle::Dip | LandStyle::Dual | LandStyle::Cited => {
            let top = (first.position.y - first.size.y / 2.0).min(-body_w / 2.0);
            Point::new(-(body_l / 2.0 + MARK_GAP), top - MARK_GAP)
        }
        _ => {
            let at = first.position;
            let size = first.size;
            Point::new(at.x, at.y - size.y / 2.0 - MARK_GAP)
        }
    };
    for graphic in &mut footprint.graphics {
        if let Graphic::Circle { center, .. } = graphic {
            *center = mark;
        }
    }
}
