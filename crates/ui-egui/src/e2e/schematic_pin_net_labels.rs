//! Net names on wires stay off pin numbers on the showcase Compute page.

use super::super::*;
use super::support::*;

const DEBUG_NETS: [&str; 4] = ["SWDIO", "SWCLK", "UART_TX", "UART_RX"];

const SCHEMATIC_SIZE: Vec2 = Vec2::new(1440.0, 940.0);

fn schematic_rect() -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, SCHEMATIC_SIZE)
}

fn showcase_compute() -> Result<App, String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.home_open = true;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Showcase board")?;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    authoring::tests::tap(&ctx, &mut app, "Schematic")?;
    app.active_page = app
        .project
        .sheets
        .iter()
        .find(|s| s.name == "Compute")
        .map(|s| s.id)
        .ok_or("the showcase has a Compute page")?;
    Ok(app)
}

fn schematic_text_boxes(app: &App) -> Vec<(String, egui::Rect)> {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(schematic_rect()),
            ..Default::default()
        },
        |root_ui| {
            egui::CentralPanel::default().show(root_ui, |ui| {
                let rect = ui.max_rect();
                app.paint_schematic(ui.painter(), rect, app.schematic, &app.project);
            });
        },
    );
    output.textures_delta.clear();
    let mut out = Vec::new();
    for clipped in output.shapes {
        if let egui::Shape::Text(text) = clipped.shape {
            let at = text.galley.rect.translate(text.pos.to_vec2());
            out.push((text.galley.text().to_string(), at));
        }
    }
    out
}

fn is_pin_number(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '~')
}

fn overlaps(a: egui::Rect, b: egui::Rect) -> bool {
    let shrink = 0.35;
    a.shrink(shrink).intersects(b.shrink(shrink))
}

fn distance_point_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

fn wire_net_labels(app: &App, texts: &[(String, egui::Rect)]) -> Vec<(String, egui::Rect)> {
    let camera = app.schematic;
    let mut out = Vec::new();
    for net in DEBUG_NETS {
        let Some(net_id) = app
            .project
            .nets
            .iter()
            .find(|n| n.name == net)
            .map(|n| n.id)
        else {
            continue;
        };
        let mut paths: Vec<Vec<Point>> = app
            .project
            .drawn_wires
            .iter()
            .filter(|w| w.net == Some(net_id))
            .map(|w| w.points.clone())
            .collect();
        paths.extend(
            app.project
                .wires
                .iter()
                .filter(|w| w.net == net_id)
                .filter_map(|w| app.project.wire_path(w)),
        );
        let matches: Vec<_> = texts.iter().filter(|(t, _)| t.as_str() == net).collect();
        let Some((_, r)) = matches.iter().find(|(_, r)| {
            let c = r.center();
            paths.iter().any(|path| {
                path.windows(2).any(|w| {
                    let rect = schematic_rect();
                    let a = camera.screen(w[0], rect);
                    let b = camera.screen(w[1], rect);
                    distance_point_to_segment(c, a, b) < 18.0
                })
            })
        }) else {
            continue;
        };
        out.push((net.to_string(), *r));
    }
    out
}

/// A newcomer on the Compute page reads debug net names without them covering pin numbers.
#[test]
fn a_newcomer_reads_pin_numbers_beside_debug_net_names() -> Result<(), String> {
    let mut app = showcase_compute()?;
    for zoom in [5.0_f32, 8.0, 14.0, 24.0] {
        for turns in 0_u8..4 {
            for mirror in [false, true] {
                app.schematic.zoom = zoom;
                app.schematic.turns = turns;
                app.schematic.mirror = mirror;
                let texts = schematic_text_boxes(&app);
                let nets = wire_net_labels(&app, &texts);
                assert_eq!(
                    nets.len(),
                    DEBUG_NETS.len(),
                    "zoom {zoom} turns {turns} mirror {mirror}: every debug net is painted on its wire: {:?}",
                    texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
                );
                let pin_numbers: Vec<_> = texts.iter().filter(|(t, _)| is_pin_number(t)).collect();
                assert!(
                    !pin_numbers.is_empty(),
                    "zoom {zoom} turns {turns} mirror {mirror}: pin numbers are painted"
                );
                for (net, net_box) in &nets {
                    for (pin, pin_box) in &pin_numbers {
                        assert!(
                            !overlaps(*net_box, *pin_box),
                            "zoom {zoom} turns {turns} mirror {mirror}: net {net} at {net_box:?} covers pin number {pin} at {pin_box:?}"
                        );
                    }
                }
            }
        }
    }
    for rotation in [0.0, 90.0, 180.0, 270.0] {
        let id = app
            .project
            .components
            .iter()
            .find(|c| c.reference == "U3")
            .map(|c| c.id)
            .ok_or("the MCU is on the showcase")?;
        if !app.tool_call("component.rotate", json!({"id": id, "degrees": rotation})) {
            return Err(format!(
                "component.rotate at {rotation} deg failed: {}",
                app.message
            ));
        }
        app.schematic.zoom = 10.0;
        let texts = schematic_text_boxes(&app);
        for (net, net_box) in wire_net_labels(&app, &texts) {
            for (pin, pin_box) in texts.iter().filter(|(t, _)| is_pin_number(t)) {
                assert!(
                    !overlaps(net_box, *pin_box),
                    "MCU at {rotation} deg: net {net} covers pin number {pin}"
                );
            }
        }
    }
    Ok(())
}
