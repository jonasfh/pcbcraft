//! Same-net copper gap fabrication check on a small two-track board.
//!
//! # Dependencies
//! - crates/rules/src/same_net_gap.rs
//! - crates/rules/src/lib.rs (`drc`)
//!
//! # Do not
//! - Assert on finding count alone without checking the code and the gap direction.

use pcbcraft_doc::{
    FabRules, Footprint, Layer, LibraryFootprint, Net, Pad, Project, Track,
    component_template,
};
use pcbcraft_geom::Point;
use pcbcraft_library::{FootprintDefinition, FootprintPad};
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
fn same_net_gap_skipped_when_track_reaches_rect_pad_through_another_segment() -> Result<(), String> {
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
    let pad_centre = Point::new(11.1, 0.0);
    let mut component = component_template("resistor", 3, "U1".into(), pad_centre)
        .ok_or("component template")?;
    component.pins.truncate(1);
    component.pins[0].net = Some(1);
    let geometry = FootprintPad {
        number: "1".into(),
        shape: "rect".into(),
        pad_type: "smd".into(),
        position: Point::default(),
        rotation: 0.0,
        size: Point::new(2.0, 2.0),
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
        id: 60,
        component: 3,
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
