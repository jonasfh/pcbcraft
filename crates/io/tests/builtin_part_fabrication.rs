//! Built-in part footprints must face the right way in fabrication output.
use pcbcraft_doc::{Footprint, Pad, Project};
use pcbcraft_geom::Point;
use pcbcraft_io::fabrication_point;
use pcbcraft_library::{builtin_ids, generate_builtin_part, load_builtin};

fn ccw_twice_area(points: &[Point]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

/// Pads on a placed built-in footprint turn counterclockwise in fabrication space.
#[test]
fn builtin_footprints_face_up_in_fabrication_coordinates() -> Result<(), String> {
    let mut project = Project::default();
    project.board.height = 80.0;
    project.board.drill_origin = Point::new(5.0, 10.0);
    let at = Point::new(30.0, 25.0);
    for id in builtin_ids() {
        let file = load_builtin(id)?;
        for pkg in &file.package {
            let part = generate_builtin_part(&file, &pkg.id)?;
            let pads: Vec<Pad> = part
                .footprint
                .pads
                .iter()
                .map(|pad| Pad {
                    number: pad.number.clone(),
                    offset: pad.position,
                    diameter: pad.size.x.min(pad.size.y),
                    net: None,
                    castellated: None,
                    geometry: Some(pad.clone()),
                })
                .collect();
            if pads.iter().all(|p| p.offset.y.abs() < 0.001) {
                continue;
            }
            let footprint = Footprint {
                id: 1,
                component: 1,
                position: at,
                rotation: 0.0,
                locked: None,
                side: None,
                pads,
                preserved: Default::default(),
            };
            let fab: Vec<Point> = footprint
                .pads
                .iter()
                .map(|pad| fabrication_point(&project, footprint.pad_world_position(pad)))
                .collect();
            let twice_area = ccw_twice_area(&fab);
            assert!(twice_area > 0.0, "{id} {} is mirrored in fab space", pkg.id);
        }
    }
    Ok(())
}
