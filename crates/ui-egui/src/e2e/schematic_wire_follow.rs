//! Draw a wire with the real controls, move the resistor, and read the wire ends.

use super::super::*;
use super::modifiers::{click, drag, sample, screen_of};
use super::support::*;
use egui::Modifiers;
use pcbcraft_geom::Point;

fn square(points: &[Point]) -> bool {
    points
        .windows(2)
        .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
}

fn joins(points: &[Point], a: Point, b: Point) -> bool {
    let ends = [points.first().copied(), points.last().copied()];
    [a, b].iter().all(|q| {
        ends.iter()
            .any(|e| e.is_some_and(|e| e.distance(*q) < 0.05))
    })
}

#[test]
fn a_newcomer_wires_a_resistor_to_3v3_and_drags_the_resistor() -> Result<(), String> {
    let (mut app, ctx) = sample(Tab::Schematic);
    let c = app.schematic.center;
    app.run(
        "component.add",
        json!({"kind":"resistor","position":{"x":c.x,"y":c.y + 18.0}}),
    );
    let r = app
        .project
        .components
        .last()
        .ok_or("the resistor should be placed")?
        .id;
    let pin = app
        .project
        .pin_position(&pcbcraft_doc::PinRef {
            component: r,
            pin: "1".into(),
            unit: None,
        })
        .ok_or("pin 1 should have a position")?;
    let port_at = canvas::snap(Point::new(pin.x - 12.0, pin.y - 14.0));
    app.run(
        "label.place",
        json!({"kind":"power","name":"3V3","position":port_at}),
    );
    let port = app
        .project
        .labels
        .last()
        .ok_or("the port should exist")?
        .position;
    let net = app
        .project
        .labels
        .last()
        .ok_or("the port should exist")?
        .net;
    click(&ctx, &mut app, screen_of(&app, pin), Modifiers::NONE);
    click(
        &ctx,
        &mut app,
        screen_of(&app, Point::new(port.x, pin.y)),
        Modifiers::NONE,
    );
    click(&ctx, &mut app, screen_of(&app, port), Modifiers::NONE);
    let wire = app
        .project
        .drawn_wires
        .last()
        .ok_or_else(|| format!("a wire should exist: {}", app.message))?
        .clone();
    assert_eq!(wire.net, Some(net), "the wire should sit on the port net");
    let start = app.schematic.center;
    let end = Point::new(start.x + 22.0, start.y + 9.0);
    drag(
        &ctx,
        &mut app,
        screen_of(&app, app.project.components.last().ok_or("part")?.position),
        screen_of(&app, end),
        Modifiers::NONE,
    );
    let pin = app
        .project
        .pin_position(&pcbcraft_doc::PinRef {
            component: r,
            pin: "1".into(),
            unit: None,
        })
        .ok_or("pin 1 should still exist")?;
    let moved = app
        .project
        .drawn_wires
        .iter()
        .find(|w| w.id == wire.id)
        .ok_or("the wire should remain")?;
    assert!(
        joins(&moved.points, pin, port),
        "moving the resistor should keep the wire on pin 1 and the 3V3 symbol: {:?}",
        moved.points
    );
    assert!(square(&moved.points), "the wire should stay square");
    let mid = moved.points[moved.points.len() / 2];
    click(&ctx, &mut app, screen_of(&app, mid), Modifiers::NONE);
    assert_eq!(
        app.selected,
        Some(wire.id),
        "clicking the wire should select it"
    );
    assert_eq!(
        app.highlight_net,
        Some(net),
        "the selected wire should light its net"
    );
    Ok(())
}
