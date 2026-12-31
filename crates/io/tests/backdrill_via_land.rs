//! Gerber copper omits via lands on back-drilled layers (issue #2849).

mod common;

use common::board;
use pcbcraft_doc::{
    BackDrill, BackDrillFrom, FabRules, Layer, Net, Project, Track, Via, layer_obstacles,
};
use pcbcraft_geom::Point;

type T = Result<(), String>;

fn coord_mm(value: f64) -> i64 {
    (value * 1_000_000.0).round() as i64
}

fn fab_copper_file_key(p: &Project, layer: Layer) -> Result<String, String> {
    let index = layer.index() as usize;
    let bottom = p.bottom_layer().index() as usize;
    let label = if index == 0 {
        "F.Cu".into()
    } else if index == bottom {
        "B.Cu".into()
    } else {
        p.layer_name(layer)
    };
    Ok(format!("pcb-{label}.gbr"))
}

fn flashes_at(text: &str, x_microns: i64, y_microns: i64) -> bool {
    text.lines().any(|line| {
        line.contains("D03*")
            && line.contains(&format!("X{x_microns}"))
            && line.contains(&format!("Y{y_microns}"))
    })
}

fn via_fixture(pad_removal: bool) -> Result<Project, String> {
    let mut p = board(6);
    p.board.rules = Some(FabRules {
        remove_unused_inner_pads: Some(pad_removal),
        ..Default::default()
    });
    if !p.nets.iter().any(|n| n.id == 1) {
        p.nets.push(Net {
            id: 1,
            name: "N1".into(),
            ..Default::default()
        });
    }
    let via_x = 12.1;
    let via_y = 10.0;
    p.board.vias.push(Via {
        preserved: pcbcraft_doc::PreservedSource::default(),
        id: 30,
        net: 1,
        position: Point::new(via_x, via_y),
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
    });
    for (id, layer) in [(31, 0), (32, 5)] {
        p.board.tracks.push(Track {
            preserved: pcbcraft_doc::PreservedSource::default(),
            id,
            net: 1,
            start: Point::new(11.0, 10.0),
            end: Point::new(13.0, 10.0),
            width: 0.25,
            layer: Layer::from_index(layer)?,
            arc: None,
        });
    }
    p.validate()?;
    Ok(p)
}

#[test]
fn export_omits_full_via_land_on_back_drilled_layer() -> T {
    let p = via_fixture(false)?;
    let drilled = Layer::from_index(4)?;
    let top = Layer::from_index(0)?;
    let x = coord_mm(p.board.vias[0].position.x);
    let y = coord_mm(p.board.vias[0].position.y);
    let back_text = pcbcraft_io::gerber_copper(&p, drilled)?;
    assert!(
        !flashes_at(&back_text, x, y),
        "Gerber must not flash a via land on a back-drilled layer"
    );
    let top_text = pcbcraft_io::gerber_copper(&p, top)?;
    assert!(
        flashes_at(&top_text, x, y),
        "Gerber should still flash the via on a conducting layer"
    );
    Ok(())
}

#[test]
fn fab_package_omits_via_land_on_back_drilled_layer() -> T {
    for pad_removal in [false, true] {
        let p = via_fixture(pad_removal)?;
        let via = &p.board.vias[0];
        let drilled = Layer::from_index(4)?;
        let top = Layer::from_index(0)?;
        let x = coord_mm(via.position.x);
        let y = coord_mm(via.position.y);
        let files = pcbcraft_io::gerber_files(&p)?;
        let drilled_key = fab_copper_file_key(&p, drilled)?;
        let drilled_text = files
            .get(&drilled_key)
            .ok_or_else(|| format!("missing fabrication copper {drilled_key}"))?;
        assert!(
            !flashes_at(drilled_text, x, y),
            "fab package must not flash a via land on a back-drilled layer (pad removal {pad_removal})"
        );
        let top_key = fab_copper_file_key(&p, top)?;
        let top_text = files
            .get(&top_key)
            .ok_or_else(|| format!("missing fabrication copper {top_key}"))?;
        assert!(
            flashes_at(top_text, x, y),
            "fab package should still flash the via on a conducting layer (pad removal {pad_removal})"
        );
    }
    Ok(())
}

#[test]
fn rules_pour_and_export_agree_on_via_land_layers() -> T {
    let p = via_fixture(false)?;
    let via = &p.board.vias[0];
    for layer in p.copper_layers() {
        let export = pcbcraft_io::gerber_copper(&p, layer)?;
        let x = coord_mm(via.position.x);
        let y = coord_mm(via.position.y);
        let flashes = flashes_at(&export, x, y);
        let pour_sees = layer_obstacles(&p, layer)?.contains(&via.id);
        let conducts = p.via_conducting_layers(via).contains(&layer);
        assert_eq!(
            pour_sees,
            conducts,
            "pour obstacle list disagrees with conducting layers on layer {}",
            layer.index()
        );
        let fab_land = p.via_fab_land_layers(via).contains(&layer);
        if fab_land
            && p.remove_unused_inner_pads_enabled()
            && !p.copper_layer_is_end(layer)
            && !pcbcraft_doc::fill::plated_item_connected_on_layer(
                &p,
                via.net,
                via.position,
                via.diameter / 2.0,
                layer,
                pcbcraft_doc::fill::PlatedConnectKind::Via,
            )
        {
            assert!(
                !flashes,
                "unused inner pad removal should skip the land on layer {}",
                layer.index()
            );
        } else {
            assert_eq!(
                flashes,
                fab_land,
                "Gerber export disagrees with fabrication land layers on layer {}",
                layer.index()
            );
        }
    }
    Ok(())
}
