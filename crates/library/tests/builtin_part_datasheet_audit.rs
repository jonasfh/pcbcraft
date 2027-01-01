//! Pin tables and land dimensions for every cited built-in package.
//!
//! # Dependencies
//! - crates/library/data/parts/
//! - crates/library/src/builtin_part/land.rs (pad layout rules)
//!
//! # Do not
//! - Download manufacturer PDFs inside tests.

use pcbcraft_library::{
    FootprintPad, GeneratedBuiltinPart, LandPattern, LandStyle, PackageVariant, builtin_ids,
    generate_builtin_part, load_builtin,
};

const TOL: f64 = 0.001;

fn pad<'a>(part: &'a GeneratedBuiltinPart, number: &str) -> Result<&'a FootprintPad, String> {
    part.footprint
        .pads
        .iter()
        .find(|p| p.number == number)
        .ok_or_else(|| format!("missing pad {number}"))
}

fn assert_at(part: &GeneratedBuiltinPart, number: &str, x: f64, y: f64) -> Result<(), String> {
    let got = pad(part, number)?.position;
    if (got.x - x).abs() > TOL || (got.y - y).abs() > TOL {
        return Err(format!("pad {number} at {:?}, wanted ({x}, {y})", got));
    }
    Ok(())
}

fn assert_size(part: &GeneratedBuiltinPart, number: &str, x: f64, y: f64) -> Result<(), String> {
    let got = pad(part, number)?.size;
    if (got.x - x).abs() > TOL || (got.y - y).abs() > TOL {
        return Err(format!("pad {number} size {:?}, wanted ({x}, {y})", got));
    }
    Ok(())
}

fn slot(i: usize, n: usize, pitch: f64) -> f64 {
    (i as f64 - (n as f64 - 1.0) / 2.0) * pitch
}

/// Centre of pad `number` after the dual or DIP row layout and `upright` in `land.rs`.
fn dual_pad_after_upright(
    number: usize,
    count: usize,
    land: &LandPattern,
) -> Result<(f64, f64, f64, f64), String> {
    if !count.is_multiple_of(2) {
        return Err("dual package needs an even pin count".into());
    }
    let row = count / 2;
    let index = number
        .checked_sub(1)
        .ok_or("pad number must be at least 1")?;
    if index >= count {
        return Err("pad number outside package".into());
    }
    let off = land.span_mm / 2.0;
    let column = slot(index % row, row, land.pitch_mm);
    let (x, y) = if index < row {
        (column, -off)
    } else {
        (-column, off)
    };
    let (sx, sy) = if land.pad_length_mm > 0.0 {
        (land.pad_length_mm, land.pad_width_mm)
    } else {
        (land.pad_width_mm, land.pad_width_mm)
    };
    Ok((y, x, sx, sy))
}

fn upright_pos_size(x: f64, y: f64, w: f64, h: f64) -> (f64, f64, f64, f64) {
    (y, x, h, w)
}

fn sot223_expected(number: usize, land: &LandPattern) -> (f64, f64, f64, f64) {
    let off = land.span_mm / 2.0;
    let (bx, by, w, h) = if number <= 3 {
        let i = number - 1;
        (
            slot(i, 3, land.pitch_mm),
            -off,
            land.pad_width_mm,
            land.pad_length_mm,
        )
    } else {
        (0.0, off, land.tab_width_mm, land.tab_length_mm)
    };
    upright_pos_size(bx, by, w, h)
}

fn sot25_expected(number: usize, land: &LandPattern) -> Result<(f64, f64, f64, f64), String> {
    let off = land.span_mm / 2.0;
    let (bx, by, w, h) = match number {
        1..=3 => {
            let i = number - 1;
            (
                slot(i, 3, land.pitch_mm),
                -off,
                land.pad_width_mm,
                land.pad_length_mm,
            )
        }
        4 => (land.pitch_mm, off, land.pad_width_mm, land.pad_length_mm),
        5 => (-land.pitch_mm, off, land.pad_width_mm, land.pad_length_mm),
        _ => return Err("SOT-25 has five pins".into()),
    };
    Ok(upright_pos_size(bx, by, w, h))
}

fn quad_perimeter_pad(
    number: usize,
    perimeter: usize,
    land: &LandPattern,
) -> Result<(f64, f64, f64, f64), String> {
    if number == 0 || number > perimeter {
        return Err("perimeter pad number out of range".into());
    }
    let side = perimeter / 4;
    if side == 0 || !perimeter.is_multiple_of(4) {
        return Err("quad perimeter must be divisible by four".into());
    }
    let i = number - 1;
    let off = land.span_mm / 2.0;
    let along = slot(i % side, side, land.pitch_mm);
    let wide = land.pad_width_mm;
    let long = land.pad_length_mm;
    let (x, y, w, h) = match i / side {
        0 => (-off, along, long, wide),
        1 => (along, off, wide, long),
        2 => (off, -along, long, wide),
        _ => (-along, -off, wide, long),
    };
    Ok((x, y, w, h))
}

fn pinout_cites_a_page(pinout: &str) -> bool {
    let p = pinout.to_ascii_lowercase();
    p.contains("page") || p.contains("figure") || p.contains("table") || p.contains("sheet")
}

fn drawing_cites_a_page(drawing: &str) -> bool {
    let p = drawing.to_ascii_lowercase();
    p.contains("page") || p.contains("figure") || p.contains("drawing") || p.contains("sheet")
}

fn assert_symbol_matches_cited_pin_table(
    part_id: &str,
    pkg: &PackageVariant,
    generated: &GeneratedBuiltinPart,
) -> Result<(), String> {
    if !pinout_cites_a_page(&pkg.pinout) {
        return Err(format!(
            "{part_id} {} must cite a datasheet page in pinout",
            pkg.id
        ));
    }
    let want: Vec<_> = pkg
        .pin
        .iter()
        .map(|p| (p.number.as_str(), p.name.as_str()))
        .collect();
    let got: Vec<_> = generated
        .symbol
        .pins
        .iter()
        .map(|p| (p.number.as_str(), p.name.as_str()))
        .collect();
    if got != want {
        return Err(format!(
            "{part_id} {} pin table does not match the cited list ({})",
            pkg.id, pkg.pinout
        ));
    }
    Ok(())
}

fn assert_land_matches_cited_drawing(
    part_id: &str,
    pkg: &PackageVariant,
    generated: &GeneratedBuiltinPart,
) -> Result<(), String> {
    if !drawing_cites_a_page(&pkg.drawing) {
        return Err(format!("{part_id} {} must cite a package drawing", pkg.id));
    }
    let land = &pkg.land;
    let count = pkg.pin_count as usize;
    match land.style {
        LandStyle::Cited | LandStyle::ModuleU | LandStyle::Explicit => Ok(()),
        LandStyle::Dip | LandStyle::Dual => {
            let (x, y, sx, sy) = dual_pad_after_upright(1, count, land)?;
            assert_at(generated, "1", x, y)?;
            assert_size(generated, "1", sx, sy)?;
            if matches!(land.style, LandStyle::Dip) {
                assert_size(generated, "1", land.pad_width_mm, land.pad_width_mm)?;
            }
            let mid = (count / 2).to_string();
            let (x, y, _, _) = dual_pad_after_upright(count / 2, count, land)?;
            assert_at(generated, &mid, x, y)?;
            let last = count.to_string();
            let (x, y, _, _) = dual_pad_after_upright(count, count, land)?;
            assert_at(generated, &last, x, y)?;
            Ok(())
        }
        LandStyle::Quad => {
            let thermal = land.thermal_size_mm;
            let tab = land.tab_width_mm > 0.0 && land.tab_length_mm > 0.0;
            let (perimeter, exposed_number) = if thermal > 0.0 {
                (count - 1, "EP".to_owned())
            } else if tab {
                (count - 1, count.to_string())
            } else if count.is_multiple_of(4) {
                (count, String::new())
            } else {
                return Err(format!("{part_id} {} has invalid quad pin count", pkg.id));
            };
            let (x, y, w, h) = quad_perimeter_pad(1, perimeter, land)?;
            assert_at(generated, "1", x, y)?;
            assert_size(generated, "1", w, h)?;
            let corner = (perimeter / 4).to_string();
            let (x, y, _, _) = quad_perimeter_pad(perimeter / 4, perimeter, land)?;
            assert_at(generated, &corner, x, y)?;
            let last = perimeter.to_string();
            let (x, y, _, _) = quad_perimeter_pad(perimeter, perimeter, land)?;
            assert_at(generated, &last, x, y)?;
            if !exposed_number.is_empty() {
                let ep = pad(generated, &exposed_number)?;
                if thermal > 0.0 {
                    assert_size(generated, &exposed_number, thermal, thermal)?;
                } else {
                    assert_size(
                        generated,
                        &exposed_number,
                        land.tab_width_mm,
                        land.tab_length_mm,
                    )?;
                }
                if ep.position.x.abs() > TOL || ep.position.y.abs() > TOL {
                    return Err(format!(
                        "{part_id} {} exposed pad {exposed_number} should centre on the origin",
                        pkg.id
                    ));
                }
            }
            Ok(())
        }
        LandStyle::Single => {
            if count != 3 {
                return Err(format!(
                    "{part_id} {} single row expects three pins",
                    pkg.id
                ));
            }
            assert_at(generated, "1", -land.pitch_mm, 0.0)?;
            assert_at(generated, "2", 0.0, 0.0)?;
            assert_at(generated, "3", land.pitch_mm, 0.0)?;
            Ok(())
        }
        LandStyle::Sot223 => {
            if count != 4 {
                return Err(format!("{part_id} {} SOT-223 expects four pins", pkg.id));
            }
            for number in 1..=4 {
                let (x, y, w, h) = sot223_expected(number, land);
                let num = number.to_string();
                assert_at(generated, &num, x, y)?;
                assert_size(generated, &num, w, h)?;
            }
            Ok(())
        }
        LandStyle::Sot25 => {
            if count != 5 {
                return Err(format!("{part_id} {} SOT-25 expects five pins", pkg.id));
            }
            for number in 1..=5 {
                let (x, y, w, h) = sot25_expected(number, land)?;
                let num = number.to_string();
                assert_at(generated, &num, x, y)?;
                assert_size(generated, &num, w, h)?;
            }
            Ok(())
        }
    }
}

#[test]
fn each_builtin_package_symbol_matches_its_cited_pin_table() -> Result<(), String> {
    for part_id in builtin_ids() {
        let file = load_builtin(part_id)?;
        for pkg in &file.package {
            let generated = generate_builtin_part(&file, &pkg.id)
                .map_err(|e| format!("{part_id} {}: {e}", pkg.id))?;
            assert_symbol_matches_cited_pin_table(part_id, pkg, &generated)?;
        }
    }
    Ok(())
}

#[test]
fn each_builtin_package_land_matches_its_cited_drawing() -> Result<(), String> {
    for part_id in builtin_ids() {
        let file = load_builtin(part_id)?;
        for pkg in &file.package {
            if matches!(
                pkg.land.style,
                LandStyle::Cited | LandStyle::ModuleU | LandStyle::Explicit
            ) {
                continue;
            }
            let generated = generate_builtin_part(&file, &pkg.id)
                .map_err(|e| format!("{part_id} {}: {e}", pkg.id))?;
            assert_land_matches_cited_drawing(part_id, pkg, &generated).map_err(|e| {
                format!(
                    "{part_id} {} land ({}, basis {:?}): {e}",
                    pkg.id, pkg.drawing, pkg.land.basis
                )
            })?;
        }
    }
    Ok(())
}
