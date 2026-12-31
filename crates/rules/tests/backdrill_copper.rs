//! Rule copper for back-drilled via holes (issue #2851).

use pcbcraft_doc::{BackDrill, BackDrillFrom, Id, Layer, LayerRecord, Net, Project, Track, Via};
use pcbcraft_geom::Point;

type T = Result<(), String>;

const COPPER: f64 = 0.035;

fn stack(n: u8) -> Result<Project, String> {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "VIA".into(),
        ..Default::default()
    });
    p.nets.push(Net {
        id: 2,
        name: "ROUTE".into(),
        ..Default::default()
    });
    for i in 0..n {
        p.board.layer_records.push(LayerRecord {
            name: format!("L{}", i + 1),
            kind: "copper".into(),
            thickness: COPPER,
            ..Default::default()
        });
        if i + 1 < n {
            p.board.layer_records.push(LayerRecord {
                name: format!("D{}", i + 1),
                kind: "prepreg".into(),
                thickness: 0.2,
                ..Default::default()
            });
        }
    }
    Ok(p)
}

fn backdrill_via(id: Id) -> Result<Via, String> {
    Ok(Via {
        id,
        net: 1,
        position: Point::new(12.1, 10.0),
        diameter: 1.4,
        drill: 0.4,
        from_layer: None,
        to_layer: None,
        covering: None,
        covering_bottom: None,
        backdrill: Some(BackDrill {
            from: BackDrillFrom::Bottom,
            must_not_cut: Layer::from_index(2)?,
            max_stub: 0.5,
            diameter: 0.5,
        }),
        preserved: Default::default(),
    })
}

#[test]
fn rule_reports_track_entering_back_drill_hole_or_its_clearance() -> T {
    let mut p = stack(6)?;
    let via_id = 30;
    p.board.vias.push(backdrill_via(via_id)?);
    p.board.tracks.push(Track {
        id: 31,
        net: 1,
        start: Point::new(11.0, 10.0),
        end: Point::new(13.0, 10.0),
        width: 0.25,
        layer: Layer::Front,
        arc: None,
        preserved: Default::default(),
    });
    p.board.tracks.push(Track {
        id: 32,
        net: 1,
        start: Point::new(11.0, 10.0),
        end: Point::new(13.0, 10.0),
        width: 0.25,
        layer: Layer::from_index(5)?,
        arc: None,
        preserved: Default::default(),
    });
    let track_id = 40;
    let drilled = Layer::from_index(4)?;
    p.board.tracks.push(Track {
        id: track_id,
        net: 2,
        start: Point::new(11.0, 10.35),
        end: Point::new(13.0, 10.35),
        width: 0.25,
        layer: drilled,
        arc: None,
        preserved: Default::default(),
    });
    p.validate()?;
    let findings = pcbcraft_rules::drc(&p);
    assert!(
        findings.iter().any(|f| {
            (f.code == "clearance" || f.code == "copper_short")
                && f.objects.contains(&via_id)
                && f.objects.contains(&track_id)
        }),
        "foreign track beside the back-drill hole is reported: {findings:?}"
    );
    Ok(())
}

#[test]
fn foreign_track_next_to_back_drilled_via_is_reported_by_copper_rules() -> T {
    let mut p = stack(6)?;
    let via_id = 20;
    let track_id = 21;
    p.board.vias.push(backdrill_via(via_id)?);
    p.board.tracks.push(Track {
        id: track_id,
        net: 2,
        start: Point::new(11.0, 10.35),
        end: Point::new(13.0, 10.35),
        width: 0.25,
        layer: Layer::from_index(3)?,
        arc: None,
        preserved: Default::default(),
    });
    p.validate()?;
    let findings = pcbcraft_rules::drc(&p);
    assert!(
        findings.iter().any(|f| {
            (f.code == "clearance" || f.code == "copper_short")
                && f.objects.contains(&via_id)
                && f.objects.contains(&track_id)
        }),
        "clearance checks see the back-drill obstacle: {findings:?}"
    );
    Ok(())
}

#[test]
fn non_back_drilled_layers_unchanged_for_pour_and_copper_rules() -> T {
    let mut p = stack(6)?;
    let via_id = 22;
    p.board.vias.push(backdrill_via(via_id)?);
    p.board.tracks.push(Track {
        id: 23,
        net: 1,
        start: Point::new(11.0, 10.0),
        end: Point::new(13.0, 10.0),
        width: 0.25,
        layer: Layer::Front,
        arc: None,
        preserved: Default::default(),
    });
    p.board.tracks.push(Track {
        id: 24,
        net: 1,
        start: Point::new(11.0, 10.0),
        end: Point::new(13.0, 10.0),
        width: 0.25,
        layer: Layer::from_index(2)?,
        arc: None,
        preserved: Default::default(),
    });
    let kept = Layer::from_index(2)?;
    let track_id = 25;
    p.board.tracks.push(Track {
        id: track_id,
        net: 2,
        start: Point::new(11.0, 10.35),
        end: Point::new(13.0, 10.35),
        width: 0.25,
        layer: kept,
        arc: None,
        preserved: Default::default(),
    });
    p.validate()?;
    let findings = pcbcraft_rules::drc(&p);
    assert!(
        findings.iter().any(|f| {
            (f.code == "clearance" || f.code == "copper_short")
                && f.objects.contains(&via_id)
                && f.objects.contains(&track_id)
        }),
        "kept inner layer still uses the via land for clearance: {findings:?}"
    );
    Ok(())
}
