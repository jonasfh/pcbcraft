//! Unused inner pad connectivity: arc tracks and zone overlap (issue #2036).
use pcbcraft_doc::fill::{PlatedConnectKind, plated_item_connected_on_layer};
use pcbcraft_doc::{CopperZone, Layer, Net, Project, Track, ZoneConnect, ZonePour};
use pcbcraft_geom::Point;

fn net_one() -> Project {
    let mut p = Project::default();
    p.nets.push(Net {
        id: 1,
        name: "sig".into(),
        ..Default::default()
    });
    p
}

#[test]
fn an_arc_track_on_the_bulge_counts_as_connected_not_the_chord() -> Result<(), String> {
    let mut project = net_one();
    project.board.tracks.push(Track {
        id: 2,
        net: 1,
        start: Point::new(10.0, 0.0),
        end: Point::new(14.0, 0.0),
        width: 0.4,
        layer: Layer::Front,
        arc: Some(Point::new(12.0, 2.0)),
        preserved: Default::default(),
    });
    let pad = Point::new(12.0, 1.4);
    let chord_gap = pad.y;
    let track_limit = 0.4 / 2.0 + 0.01;
    assert!(
        chord_gap > 0.4 + track_limit,
        "the pad must sit beyond straight chord reach"
    );
    assert!(
        plated_item_connected_on_layer(&project, 1, pad, 0.4, Layer::Front, PlatedConnectKind::Pad,),
        "copper along the arc should tie the plated pad on this layer"
    );
    Ok(())
}

#[test]
fn a_zone_that_reaches_pad_copper_counts_when_the_centre_is_outside() -> Result<(), String> {
    let mut project = net_one();
    project.board.zones.push(CopperZone {
        id: 3,
        net: 1,
        layer: Layer::Front,
        outline: vec![
            Point::new(9.0, 9.0),
            Point::new(10.5, 9.0),
            Point::new(10.5, 11.0),
            Point::new(9.0, 11.0),
            Point::new(9.0, 9.0),
        ],
        cutouts: vec![],
        filled: true,
        kind: None,
        pour: None,
        preserved: Default::default(),
    });
    let pad_at = Point::new(10.8, 10.0);
    let pad_radius = 0.8;
    assert!(
        !pcbcraft_geom::point_in_polygon(pad_at, &project.board.zones[0].outline),
        "fixture: pad centre stays outside the zone outline"
    );
    assert!(
        plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "zone copper overlapping the pad disc should count as connected"
    );
    Ok(())
}

fn poured_zone_with_square_cutout() -> CopperZone {
    CopperZone {
        id: 3,
        net: 1,
        layer: Layer::Front,
        outline: vec![
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(20.0, 20.0),
            Point::new(0.0, 20.0),
            Point::new(0.0, 0.0),
        ],
        cutouts: vec![vec![
            Point::new(8.0, 8.0),
            Point::new(12.0, 8.0),
            Point::new(12.0, 12.0),
            Point::new(8.0, 12.0),
            Point::new(8.0, 8.0),
        ]],
        filled: true,
        kind: None,
        pour: None,
        preserved: Default::default(),
    }
}

fn bulge_arc_track(project: &mut Project) {
    project.board.tracks.push(Track {
        id: 2,
        net: 1,
        start: Point::new(10.0, 0.0),
        end: Point::new(14.0, 0.0),
        width: 0.4,
        layer: Layer::Front,
        arc: Some(Point::new(12.0, 2.0)),
        preserved: Default::default(),
    });
}

#[test]
fn disc_fully_inside_zone_cutout_is_not_connected() -> Result<(), String> {
    let mut project = net_one();
    project.board.zones.push(poured_zone_with_square_cutout());
    let pad_at = Point::new(10.0, 10.0);
    let pad_radius = 0.5;
    let cutout = &project.board.zones[0].cutouts[0];
    assert!(
        pcbcraft_geom::point_in_polygon(pad_at, cutout),
        "fixture: pad centre stays inside the cutout"
    );
    assert!(
        !plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "copper wholly inside a cutout should not tie to the zone fill"
    );
    Ok(())
}

#[test]
fn disc_crossing_cutout_edge_into_zone_copper_is_connected() -> Result<(), String> {
    let mut project = net_one();
    project.board.zones.push(poured_zone_with_square_cutout());
    let pad_at = Point::new(11.5, 10.0);
    let pad_radius = 0.6;
    assert!(
        pcbcraft_geom::point_in_polygon(pad_at, &project.board.zones[0].cutouts[0]),
        "fixture: pad centre stays inside the cutout"
    );
    assert!(
        pad_at.x + pad_radius > 12.0,
        "fixture: part of the pad disc must sit in poured zone copper"
    );
    assert!(
        plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "zone copper crossing into the pad disc should count as connected"
    );
    Ok(())
}

#[test]
fn disc_on_zone_with_pad_connect_none_is_not_connected() -> Result<(), String> {
    let mut project = net_one();
    let mut zone = poured_zone_with_square_cutout();
    zone.outline = vec![
        Point::new(9.0, 9.0),
        Point::new(11.0, 9.0),
        Point::new(11.0, 11.0),
        Point::new(9.0, 11.0),
        Point::new(9.0, 9.0),
    ];
    zone.cutouts.clear();
    zone.pour = Some(ZonePour {
        pad_connect: ZoneConnect::None,
        ..ZonePour::default()
    });
    project.board.zones.push(zone);
    let pad_at = Point::new(10.0, 10.0);
    let pad_radius = 0.8;
    assert!(
        !plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "zone copper with pad connect none should not tie the plated pad"
    );
    Ok(())
}

#[test]
fn point_past_arc_endpoint_within_reach_is_connected() -> Result<(), String> {
    let mut project = net_one();
    bulge_arc_track(&mut project);
    let track = &project.board.tracks[0];
    let arc = track
        .curve()
        .ok_or_else(|| "fixture: bulge track must define an arc".to_string())?;
    let pad_radius = 0.4;
    let endpoint_reach = pad_radius + 0.01 + track.width / 2.0;
    let pad_at = Point::new(10.0, -0.5);
    let probe_angle = (pad_at.y - arc.center.y).atan2(pad_at.x - arc.center.x);
    let wrap = |a: f64| {
        let mut a = a % (2.0 * std::f64::consts::PI);
        if a < 0.0 {
            a += 2.0 * std::f64::consts::PI;
        }
        a
    };
    let span = wrap(arc.start_angle + arc.sweep - arc.start_angle);
    let on = wrap(probe_angle - arc.start_angle);
    let on_arc = if arc.sweep >= 0.0 {
        on <= span + 1e-9
    } else {
        on >= span - 1e-9
    };
    assert!(
        !on_arc,
        "fixture: probe angle sits outside the arc sweep, so endpoint reach must apply"
    );
    assert!(
        pad_at.distance(track.start) <= endpoint_reach,
        "fixture: probe stays within straight endpoint reach"
    );
    assert!(
        plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "copper within endpoint reach should tie the plated pad on this layer"
    );
    Ok(())
}

#[test]
fn point_on_arc_circle_beyond_endpoints_is_not_connected() -> Result<(), String> {
    let mut project = net_one();
    bulge_arc_track(&mut project);
    let track = &project.board.tracks[0];
    let arc = track
        .curve()
        .ok_or_else(|| "fixture: bulge track must define an arc".to_string())?;
    let pad_radius = 0.4;
    let endpoint_reach = pad_radius + 0.01 + track.width / 2.0;
    let angle = arc.start_angle + arc.sweep * 0.5 + std::f64::consts::PI;
    let pad_at = Point::new(
        arc.center.x + arc.radius * angle.cos(),
        arc.center.y + arc.radius * angle.sin(),
    );
    assert!(
        pad_at.distance(arc.point_at(0.0)) > endpoint_reach
            && pad_at.distance(arc.point_at(1.0)) > endpoint_reach,
        "fixture: probe sits on the circle but outside endpoint reach"
    );
    assert!(
        !plated_item_connected_on_layer(
            &project,
            1,
            pad_at,
            pad_radius,
            Layer::Front,
            PlatedConnectKind::Pad,
        ),
        "copper on the circle beyond the arc span should not tie the pad"
    );
    Ok(())
}
