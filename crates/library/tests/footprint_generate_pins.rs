//! Pad positions and sizes per pin number, against the maker drawings named on each test.
//! Seen from the top with +y up.
use pcbcraft_library::{
    FootprintDefinition, LandPatternDensity, LandPatternParams, generate_footprint,
};

/// Half a grid step of the generator.
const TOL: f64 = 0.005;

fn build(
    family: &str,
    pitch: f64,
    pin_count: u32,
    body: (f64, f64),
    span: f64,
) -> Result<FootprintDefinition, String> {
    let params = LandPatternParams {
        name: "PinTest".into(),
        pitch,
        pin_count,
        body_length: body.0,
        body_width: body.1,
        row_spacing: span,
        ..LandPatternParams::default()
    };
    generate_footprint(family, LandPatternDensity::Nominal, &params)
}

/// Check pad `number` sits at `at` and measures `size`.
fn pad(
    def: &FootprintDefinition,
    number: &str,
    at: (f64, f64),
    size: (f64, f64),
) -> Result<(), String> {
    let found = def
        .pads
        .iter()
        .find(|p| p.number == number)
        .ok_or_else(|| format!("there is no pad {number}"))?;
    let got = [
        found.position.x,
        found.position.y,
        found.size.x,
        found.size.y,
    ];
    let want = [at.0, at.1, size.0, size.1];
    if got.iter().zip(want).all(|(g, w)| (g - w).abs() <= TOL) {
        Ok(())
    } else {
        Err(format!(
            "pad {number} is {got:?}, the drawing says {want:?}"
        ))
    }
}

/// Check every pad of a two row package, listed in pin order.
fn pads(def: &FootprintDefinition, size: (f64, f64), at: &[(f64, f64)]) -> Result<(), String> {
    assert_eq!(def.pads.len(), at.len(), "one pad per pin");
    for (index, position) in at.iter().enumerate() {
        pad(def, &(index + 1).to_string(), *position, size)?;
    }
    Ok(())
}

/// Microchip PIC12F675 PDIP drawing C04-018B.
#[test]
fn a_dip_counts_along_one_row_and_back_along_the_other() -> Result<(), String> {
    let def = build("dip", 2.54, 8, (9.27, 6.35), 0.0)?;
    pads(
        &def,
        (1.6, 1.6),
        &[
            (-3.81, -3.81),
            (-1.27, -3.81),
            (1.27, -3.81),
            (3.81, -3.81),
            (3.81, 3.81),
            (1.27, 3.81),
            (-1.27, 3.81),
            (-3.81, 3.81),
        ],
    )
}

/// TI D0008A.
#[test]
fn soic8_matches_the_d0008a_land_pattern() -> Result<(), String> {
    let def = build("soic", 1.27, 8, (4.9, 3.9), 0.0)?;
    pads(
        &def,
        (0.6, 1.55),
        &[
            (-1.905, -2.7),
            (-0.635, -2.7),
            (0.635, -2.7),
            (1.905, -2.7),
            (1.905, 2.7),
            (0.635, 2.7),
            (-0.635, 2.7),
            (-1.905, 2.7),
        ],
    )
}

/// TI DBZ0003A: 1.3 by 0.6 pads, 2.1 between the rows.
#[test]
fn sot23_has_two_pins_below_and_one_above() -> Result<(), String> {
    let def = build("sot", 0.95, 3, (2.9, 1.3), 0.0)?;
    pads(
        &def,
        (0.6, 1.3),
        &[(-0.95, -1.05), (0.95, -1.05), (0.0, 1.05)],
    )
}

/// TI DBV0005A.
#[test]
fn sot23_5_matches_the_dbv0005a_land_pattern() -> Result<(), String> {
    let def = build("sot", 0.95, 5, (2.9, 1.6), 0.0)?;
    pads(
        &def,
        (0.6, 1.1),
        &[
            (-0.95, -1.3),
            (0.0, -1.3),
            (0.95, -1.3),
            (0.95, 1.3),
            (-0.95, 1.3),
        ],
    )
}

/// TI DBV0006A.
#[test]
fn sot23_6_matches_the_dbv0006a_land_pattern() -> Result<(), String> {
    let def = build("sot", 0.95, 6, (2.9, 1.6), 0.0)?;
    pads(
        &def,
        (0.6, 1.1),
        &[
            (-0.95, -1.3),
            (0.0, -1.3),
            (0.95, -1.3),
            (0.95, 1.3),
            (0.0, 1.3),
            (-0.95, 1.3),
        ],
    )
}

/// TI DCK0005A.
#[test]
fn sc70_5_matches_the_dck0005a_land_pattern() -> Result<(), String> {
    let def = build("sot", 0.65, 5, (2.0, 1.25), 0.0)?;
    pads(
        &def,
        (0.4, 0.95),
        &[
            (-0.65, -1.1),
            (0.0, -1.1),
            (0.65, -1.1),
            (0.65, 1.1),
            (-0.65, 1.1),
        ],
    )
}

/// TI PW0014A.
#[test]
fn tssop14_matches_the_pw0014a_land_pattern() -> Result<(), String> {
    let def = build("tssop", 0.65, 14, (5.0, 4.4), 0.0)?;
    pad(&def, "1", (-1.95, -2.9), (0.45, 1.5))?;
    pad(&def, "7", (1.95, -2.9), (0.45, 1.5))?;
    pad(&def, "8", (1.95, 2.9), (0.45, 1.5))?;
    pad(&def, "14", (-1.95, 2.9), (0.45, 1.5))
}

/// TI DGK0008A.
#[test]
fn msop8_matches_the_dgk0008a_land_pattern() -> Result<(), String> {
    let def = build("msop", 0.65, 8, (3.0, 3.0), 0.0)?;
    pad(&def, "1", (-0.975, -2.2), (0.45, 1.4))?;
    pad(&def, "4", (0.975, -2.2), (0.45, 1.4))?;
    pad(&def, "5", (0.975, 2.2), (0.45, 1.4))?;
    pad(&def, "8", (-0.975, 2.2), (0.45, 1.4))
}

/// TI DB0014A.
#[test]
fn ssop14_matches_the_db0014a_land_pattern() -> Result<(), String> {
    let def = build("ssop", 0.65, 14, (6.2, 5.3), 0.0)?;
    pad(&def, "1", (-1.95, -3.5), (0.45, 1.85))?;
    pad(&def, "8", (1.95, 3.5), (0.45, 1.85))
}

/// ST LQFP48 footprint example, turned so pin 1 is at the top of the left side.
#[test]
fn lqfp48_matches_the_st_footprint() -> Result<(), String> {
    let def = build("qfp", 0.5, 48, (7.0, 7.0), 9.0)?;
    let (side, end) = ((1.2, 0.3), (0.3, 1.2));
    pad(&def, "1", (-4.25, 2.75), side)?;
    pad(&def, "12", (-4.25, -2.75), side)?;
    pad(&def, "13", (-2.75, -4.25), end)?;
    pad(&def, "24", (2.75, -4.25), end)?;
    pad(&def, "25", (4.25, -2.75), side)?;
    pad(&def, "36", (4.25, 2.75), side)?;
    pad(&def, "37", (2.75, 4.25), end)?;
    pad(&def, "48", (-2.75, 4.25), end)
}

/// TI RHB0032E.
#[test]
fn qfn32_matches_the_rhb0032e_land_pattern() -> Result<(), String> {
    let def = build("qfn", 0.5, 32, (5.0, 5.0), 0.0)?;
    let (side, end) = ((0.6, 0.25), (0.25, 0.6));
    pad(&def, "1", (-2.4, 1.75), side)?;
    pad(&def, "8", (-2.4, -1.75), side)?;
    pad(&def, "9", (-1.75, -2.4), end)?;
    pad(&def, "16", (1.75, -2.4), end)?;
    pad(&def, "17", (2.4, -1.75), side)?;
    pad(&def, "24", (2.4, 1.75), side)?;
    pad(&def, "25", (1.75, 2.4), end)?;
    pad(&def, "32", (-1.75, 2.4), end)
}

/// TI DSG0008A.
#[test]
fn dfn8_matches_the_dsg0008a_land_pattern() -> Result<(), String> {
    let def = build("dfn", 0.5, 8, (2.0, 2.0), 0.0)?;
    pads(
        &def,
        (0.5, 0.25),
        &[
            (-0.95, 0.75),
            (-0.95, 0.25),
            (-0.95, -0.25),
            (-0.95, -0.75),
            (0.95, -0.75),
            (0.95, -0.25),
            (0.95, 0.25),
            (0.95, 0.75),
        ],
    )
}

#[test]
fn pads_of_neighbouring_sides_never_touch() -> Result<(), String> {
    let def = build("qfn", 0.65, 16, (3.0, 3.0), 0.0)?;
    for a in &def.pads {
        for b in def.pads.iter().filter(|b| b.number > a.number) {
            let apart_x = (a.position.x - b.position.x).abs() - (a.size.x + b.size.x) / 2.0;
            let apart_y = (a.position.y - b.position.y).abs() - (a.size.y + b.size.y) / 2.0;
            assert!(
                apart_x > 0.0 || apart_y > 0.0,
                "pads {} and {} overlap",
                a.number,
                b.number
            );
        }
    }
    Ok(())
}

#[test]
fn a_lead_span_inside_the_body_is_refused() {
    let refused = build("soic", 1.27, 8, (4.9, 3.9), 3.0);
    assert!(
        matches!(&refused, Err(message) if message.contains("lead span")),
        "a span narrower than the body cannot be right"
    );
}
