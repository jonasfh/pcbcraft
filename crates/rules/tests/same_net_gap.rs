//! Same-net copper gap fabrication check on a small two-track board.
//!
//! # Dependencies
//! - crates/rules/src/same_net_gap.rs
//! - crates/rules/src/lib.rs (`drc`)
//!
//! # Do not
//! - Assert on finding count alone without checking the code and the gap direction.

use pcbcraft_doc::{
    FabRules, Footprint, Layer, LibraryFootprint, Net, Pad, Project, Track, component_template,
};
use pcbcraft_geom::Point;
use pcbcraft_library::{Drill, FootprintDefinition, FootprintPad};
use pcbcraft_rules::{Finding, drc};

const CODE: &str = "same_net_gap";
const LIMIT: f64 = 0.5;
const WIDTH: f64 = 0.2;

fn board_with_y_offset(edge_gap_mm: f64) -> Project {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(LIMIT),
        ..FabRules::default()
    });
    let y1 = 10.0;
    let y2 = y1 + WIDTH + edge_gap_mm;
    let segment = |id: u64, y: f64| Track {
        id,
        net: 1,
        start: Point::new(0.0, y),
        end: Point::new(10.0, y),
        width: WIDTH,
        layer: Layer::Front,
        arc: None,
        preserved: pcbcraft_doc::PreservedSource::default(),
    };
    p.board.tracks.push(segment(10, y1));
    p.board.tracks.push(segment(11, y2));
    p
}

fn same_net(findings: &[Finding]) -> Vec<&Finding> {
    findings.iter().filter(|f| f.code == CODE).collect()
}

#[test]
fn same_net_gap_below_limit_reports_finding() -> Result<(), String> {
    let p = board_with_y_offset(0.2);
    let findings = drc(&p);
    let hits = same_net(&findings);
    assert_eq!(hits.len(), 1, "expected one same_net_gap finding: {hits:?}");
    assert!(
        hits[0].objects.contains(&10) && hits[0].objects.contains(&11),
        "both tracks appear: {:?}",
        hits[0].objects
    );
    assert!(
        hits[0].message.contains("0.200"),
        "message names the gap: {}",
        hits[0].message
    );
    Ok(())
}

#[test]
fn same_net_gap_above_limit_no_finding() -> Result<(), String> {
    let p = board_with_y_offset(0.55);
    assert!(
        same_net(&drc(&p)).is_empty(),
        "edge gap at or above the limit stays quiet"
    );
    Ok(())
}

#[test]
fn same_net_pieces_touching_no_finding() -> Result<(), String> {
    let p = board_with_y_offset(0.0);
    assert!(
        same_net(&drc(&p)).is_empty(),
        "touching same-net copper is not a gap finding"
    );
    Ok(())
}

#[test]
fn same_net_arc_track_does_not_warn_against_itself() -> Result<(), String> {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(0.15),
        ..FabRules::default()
    });
    let start = Point::new(3.0, 0.0);
    let end = Point::new(0.0, 3.0);
    let mid = Point::new(
        3.0 * std::f64::consts::FRAC_1_SQRT_2,
        3.0 * std::f64::consts::FRAC_1_SQRT_2,
    );
    p.board.tracks.push(Track {
        id: 20,
        net: 1,
        start,
        end,
        width: 0.15,
        layer: Layer::Front,
        arc: Some(mid),
        preserved: pcbcraft_doc::PreservedSource::default(),
    });
    assert!(
        same_net(&drc(&p)).is_empty(),
        "arc chord samples must not report same_net_gap against themselves"
    );
    Ok(())
}

#[test]
fn same_net_gap_skipped_when_middle_segment_fills_the_space() -> Result<(), String> {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(0.15),
        ..FabRules::default()
    });
    let track = |id: u64, start: Point, end: Point| Track {
        id,
        net: 1,
        start,
        end,
        width: 0.2,
        layer: Layer::Front,
        arc: None,
        preserved: pcbcraft_doc::PreservedSource::default(),
    };
    p.board
        .tracks
        .push(track(30, Point::new(0.0, 0.0), Point::new(10.0, 0.0)));
    p.board
        .tracks
        .push(track(31, Point::new(10.0, 0.0), Point::new(10.3, 0.0)));
    p.board
        .tracks
        .push(track(32, Point::new(10.3, 0.0), Point::new(20.0, 0.0)));
    assert!(
        same_net(&drc(&p)).is_empty(),
        "collinear middle copper between end segments must not count as a gap"
    );
    Ok(())
}

#[test]
fn same_net_u_shaped_parallel_tracks_still_report_the_long_slot() -> Result<(), String> {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(0.15),
        ..FabRules::default()
    });
    let track = |id: u64, start: Point, end: Point| Track {
        id,
        net: 1,
        start,
        end,
        width: 0.2,
        layer: Layer::Front,
        arc: None,
        preserved: pcbcraft_doc::PreservedSource::default(),
    };
    p.board
        .tracks
        .push(track(50, Point::new(0.0, 0.0), Point::new(10.0, 0.0)));
    p.board
        .tracks
        .push(track(51, Point::new(0.0, 0.3), Point::new(10.0, 0.3)));
    p.board
        .tracks
        .push(track(52, Point::new(0.0, 0.0), Point::new(0.0, 0.3)));
    assert_eq!(
        same_net(&drc(&p)).len(),
        1,
        "a connector at one end must not hide the facing gap along the rest of the run"
    );
    Ok(())
}

#[test]
fn same_net_u_shape_out_of_parallel_still_reports_the_long_slot() {
    let mut p = board_with_limit(0.15);
    p.board.tracks.extend([
        track(50, Point::new(0.0, 0.0), Point::new(10.0, 0.0)),
        track(51, Point::new(0.0, 0.3), Point::new(10.0, 0.31)),
        track(52, Point::new(0.0, 0.0), Point::new(0.0, 0.3)),
    ]);
    let findings = drc(&p);
    let hits = same_net(&findings);
    assert_eq!(
        hits.len(),
        1,
        "a connector at the closest end must not hide the slot that widens slightly: {hits:?}"
    );
    assert_eq!(
        hits[0].objects,
        [50, 51],
        "the two long tracks are reported"
    );
}

#[test]
fn same_net_gap_skipped_at_a_square_jog_between_two_tracks() {
    let mut p = board_with_limit(0.15);
    p.board.tracks.extend([
        track(50, Point::new(0.0, 0.0), Point::new(10.0, 0.0)),
        track(51, Point::new(10.0, 0.0), Point::new(10.0, 0.3)),
        track(52, Point::new(10.0, 0.3), Point::new(20.0, 0.3)),
    ]);
    let findings = drc(&p);
    let hits = same_net(&findings);
    assert!(
        hits.is_empty(),
        "the corners of a short jog are continuous copper, not a slot: {hits:?}"
    );
}

/// Two pads of net 1 with edges 0.1 mm apart, joined by a 0.2 mm track between their centres.
fn joined_pads(shape: &str, size: Point) -> Result<Project, String> {
    let mut p = board_with_limit(0.15);
    let second = Point::new(size.x + 0.1, 0.0);
    add_pad(&mut p, 60, 3, Point::default(), shape, size)?;
    add_pad(&mut p, 61, 4, second, shape, size)?;
    p.board.tracks.push(track(62, Point::default(), second));
    Ok(p)
}

#[test]
fn same_net_gap_skipped_when_a_track_fills_the_space_between_two_pads() -> Result<(), String> {
    for (shape, size) in [
        ("rect", Point::new(1.0, 0.3)),
        ("circle", Point::new(0.6, 0.6)),
    ] {
        let mut p = joined_pads(shape, size)?;
        let findings = drc(&p);
        let hits = same_net(&findings);
        assert!(
            hits.is_empty(),
            "a track across the space joins two {shape} pads: {hits:?}"
        );
        p.board.tracks.clear();
        assert_eq!(
            same_net(&drc(&p)).len(),
            1,
            "without the track the same two {shape} pads have a real gap"
        );
    }
    Ok(())
}

#[test]
fn same_net_gap_reports_open_slots_beside_a_narrow_track_between_wide_pads() -> Result<(), String> {
    let p = joined_pads("rect", Point::new(1.0, 2.0))?;
    let findings = drc(&p);
    let hits = same_net(&findings);
    assert_eq!(
        hits.len(),
        1,
        "0.9 mm of open slot remains on each side of the joining track: {hits:?}"
    );
    assert_eq!(hits[0].objects, [60, 61], "the two pads are reported");
    Ok(())
}

fn board_with_limit(min_space: f64) -> Project {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(min_space),
        ..FabRules::default()
    });
    p
}

fn track(id: u64, start: Point, end: Point) -> Track {
    Track {
        id,
        net: 1,
        start,
        end,
        width: WIDTH,
        layer: Layer::Front,
        arc: None,
        preserved: pcbcraft_doc::PreservedSource::default(),
    }
}

/// Place a one-pad surface part of net 1.
fn add_pad(
    p: &mut Project,
    id: u64,
    component_id: u64,
    pad_centre: Point,
    shape: &str,
    size: Point,
) -> Result<(), String> {
    let mut component = component_template(
        "resistor",
        component_id,
        format!("U{component_id}"),
        pad_centre,
    )
    .ok_or("component template")?;
    component.pins.truncate(1);
    component.pins[0].net = Some(1);
    let geometry = FootprintPad {
        number: "1".into(),
        shape: shape.into(),
        pad_type: "smd".into(),
        position: Point::default(),
        rotation: 0.0,
        size,
        layers: vec!["F.Cu".into()],
        drill: None,
        roundrect_ratio: None,
        chamfer: None,
        polygon: vec![],
        raw_source: String::new(),
    };
    component.library_footprint = Some(LibraryFootprint {
        library: "test".into(),
        definition: FootprintDefinition {
            name: "pad".into(),
            pads: vec![geometry.clone()],
            ..Default::default()
        },
    });
    p.components.push(component);
    p.board.footprints.push(Footprint {
        id,
        component: component_id,
        position: pad_centre,
        rotation: 0.0,
        locked: None,
        side: None,
        pads: vec![Pad {
            number: "1".into(),
            offset: Point::default(),
            diameter: geometry.size.x.min(geometry.size.y),
            net: Some(1),
            castellated: None,
            geometry: Some(geometry),
        }],
        preserved: pcbcraft_doc::PreservedSource::default(),
    });
    Ok(())
}

#[test]
fn same_net_gap_skipped_when_track_reaches_rect_pad_through_another_segment() -> Result<(), String>
{
    let mut p = board_with_limit(0.15);
    add_pad(
        &mut p,
        60,
        3,
        Point::new(11.1, 0.0),
        "rect",
        Point::new(2.0, 2.0),
    )?;
    p.board
        .tracks
        .push(track(61, Point::new(0.0, 0.0), Point::new(9.9, 0.0)));
    p.board
        .tracks
        .push(track(62, Point::new(9.9, 0.0), Point::new(10.6, 0.0)));
    assert!(
        same_net(&drc(&p)).is_empty(),
        "a bridge segment into a rectangular pad must join the approaching track"
    );
    Ok(())
}

fn six_layer_board_with_limit(min_space: f64) -> Project {
    let mut p = Project::default();
    for i in 1..=6 {
        p.board.layer_records.push(pcbcraft_doc::LayerRecord {
            name: format!("L{i}"),
            kind: "copper".into(),
            thickness: 0.035,
            copper_role: None,
            ..Default::default()
        });
        if i < 6 {
            p.board.layer_records.push(pcbcraft_doc::LayerRecord {
                name: format!("P{i}"),
                kind: "prepreg".into(),
                thickness: 0.2,
                copper_role: None,
                ..Default::default()
            });
        }
    }
    p.nets.push(Net {
        id: 1,
        name: "SIG".into(),
        ..Default::default()
    });
    p.board.rules = Some(FabRules {
        min_space: Some(min_space),
        ..FabRules::default()
    });
    p
}

#[test]
fn same_net_gap_skipped_when_track_fills_space_past_a_slotted_inner_barrel_end()
-> Result<(), String> {
    let mut p = six_layer_board_with_limit(0.15);
    let inner = Layer::from_index(2).map_err(|e| e.to_string())?;
    let pad_centre = Point::new(12.0, 10.0);
    let pad_geom = FootprintPad {
        number: "1".into(),
        pad_type: "thru_hole".into(),
        shape: "oval".into(),
        position: Point::default(),
        rotation: 0.0,
        size: Point::new(1.2, 2.8),
        layers: vec!["*.Cu".into(), "*.Mask".into()],
        drill: Some(Drill {
            size: Point::new(1.0, 2.4),
            offset: Point::default(),
        }),
        roundrect_ratio: None,
        chamfer: None,
        polygon: vec![],
        raw_source: String::new(),
    };
    let part_id = 10_u64;
    let fp_id = 12_u64;
    if let Some(mut c) = component_template("resistor", part_id, "R1".into(), pad_centre) {
        c.pins.truncate(1);
        for pin in &mut c.pins {
            pin.net = Some(1);
        }
        c.library_footprint = Some(LibraryFootprint {
            library: "test".into(),
            definition: FootprintDefinition {
                name: "TH".into(),
                pads: vec![pad_geom.clone()],
                ..Default::default()
            },
        });
        p.components.push(c);
    }
    p.board.footprints.push(Footprint {
        id: fp_id,
        component: part_id,
        position: pad_centre,
        rotation: 0.0,
        locked: None,
        side: None,
        pads: vec![Pad {
            number: "1".into(),
            offset: Point::default(),
            // The bridge comes within 0.7 mm of the pad centre. The 0.6 mm contact
            // radius of this narrow land stays short of it, so the inner land is
            // left out and the barrel is what gets measured.
            diameter: 1.2,
            net: Some(1),
            castellated: None,
            geometry: Some(pad_geom),
        }],
        preserved: pcbcraft_doc::PreservedSource::default(),
    });
    let inner_track = |id: u64, start: Point, end: Point| Track {
        id,
        net: 1,
        start,
        end,
        width: 0.2,
        layer: inner,
        arc: None,
        preserved: pcbcraft_doc::PreservedSource::default(),
    };
    // Beyond the +Y slot end (centre 10.0 + half length 1.2); a bridge reaches the run track.
    // Run centre y=11.44 leaves 0.14 mm edge gap (limit 0.15); y=11.45 would sit on the limit.
    let run_y = 11.44;
    // Bridge from the +Y barrel cap (slot end 10.7 + radius 0.5); do not start
    // above 11.2 or the filler walk sees air between cap and bridge. The cap
    // arc is 1 mm wide, so the bridge must span it or the slot walk fails.
    let mut bridge = inner_track(70, Point::new(12.0, 11.2), Point::new(12.0, run_y));
    bridge.width = 1.0;
    p.board.tracks.push(bridge);
    p.board.tracks.push(inner_track(
        71,
        Point::new(12.0, run_y),
        Point::new(25.0, run_y),
    ));
    p.validate()?;
    let footprint = p.board.footprints.first().ok_or("footprint missing")?;
    let pad = footprint.pads.first().ok_or("pad missing")?;
    assert!(
        !pcbcraft_doc::fill::pad_exports_on_layer(&p, footprint, pad, inner),
        "the inner land must be left out, or this test measures the land and not the barrel"
    );
    assert!(
        same_net(&drc(&p)).is_empty(),
        "filler copper past the slotted barrel end must quiet same_net_gap on the inner layer"
    );
    p.board.tracks.retain(|t| t.id != 70);
    assert_eq!(
        same_net(&drc(&p)).len(),
        1,
        "without the bridge the inner barrel and the run track still have a real gap"
    );
    Ok(())
}
