//! Regression checks from issue #1283 (moving placed items follow-ups).

use pcbcraft_doc::Layer;
use pcbcraft_engine::{Command, Error, Session};
use pcbcraft_geom::Point;
use serde_json::{Value, json};

const J1: u64 = 10;

fn missing() -> Error {
    Error::Invalid("missing".into())
}

fn run(s: &mut Session, id: &str, params: Value) -> Result<Value, Error> {
    Ok(s.execute(id, params, None)?["result"].clone())
}

fn route(s: &mut Session, from: (u64, &str), to: (u64, &str)) -> Result<(), Error> {
    run(
        s,
        "track.route",
        json!({"from":{"footprint":from.0,"pad":from.1},
               "to":{"footprint":to.0,"pad":to.1},"mode":"octilinear"}),
    )?;
    Ok(())
}

fn pad(s: &Session, footprint: u64, number: &str) -> Result<Point, Error> {
    s.project
        .board
        .footprints
        .iter()
        .find(|f| f.id == footprint)
        .and_then(|f| f.pad_position(number))
        .ok_or_else(missing)
}

fn net(s: &Session, name: &str) -> Result<u64, Error> {
    s.project
        .nets
        .iter()
        .find(|n| n.name == name)
        .map(|n| n.id)
        .ok_or_else(missing)
}

fn unrouted_findings(s: &Session) -> Vec<String> {
    s.checks()["drc"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["code"].as_str() == Some("unrouted"))
        .filter_map(|f| f["message"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_failed_copper_follow_shows_unrouted_in_findings() -> Result<(), Error> {
    let mut s = Session::sample()?;
    route(&mut s, (J1, "1"), (11, "1"))?;
    let led = net(&s, "LED")?;
    let vcc = net(&s, "VCC")?;
    let at = pad(&s, J1, "1")?;
    let mut cover = s.project.board.tracks.first().ok_or_else(missing)?.clone();
    cover.id = 9000;
    cover.net = led;
    cover.layer = Layer::Back;
    cover.width = 12.0;
    cover.start = Point::new(at.x - 6.0, at.y);
    cover.end = Point::new(at.x + 6.0, at.y);
    s.project.board.tracks.push(cover);
    let result = run(
        &mut s,
        "footprint.move",
        json!({"id":J1,"position":{"x":11.5,"y":29.5}}),
    )?;
    assert!(
        result["unfollowed"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{result}"
    );
    let open: Vec<u64> = s.checks()["airwires"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["net"].as_u64())
        .collect();
    assert!(
        open.contains(&vcc),
        "ratsnest should list the open net: {open:?}"
    );
    let unrouted = unrouted_findings(&s);
    assert!(
        unrouted.iter().any(|m| m.contains("VCC")),
        "Findings should list an unrouted row for VCC: {unrouted:?}"
    );
    Ok(())
}

fn part(s: &mut Session, x: f64, y: f64) -> Result<u64, Error> {
    run(
        s,
        "component.add",
        json!({"kind":"resistor","position":{"x":x,"y":y}}),
    )
    .and_then(|v| v["id"].as_u64().ok_or_else(missing))
}

#[test]
fn a_later_move_in_a_batch_can_refuse_while_earlier_peeks_still_pass() -> Result<(), Error> {
    let mut s = Session::default();
    let a = part(&mut s, 0.0, 0.0)?;
    let pa = s.project.component(a).ok_or_else(missing)?.position;
    let good = Command {
        command: "component.move".into(),
        params: json!({"id": a, "position": {"x": pa.x + 5.0, "y": pa.y}}),
    };
    let bad = Command {
        command: "wire.draw".into(),
        params: json!({"points":[{"x":0.0,"y":0.0},{"x":1.0,"y":0.0}],"sheet":999}),
    };
    assert!(s.peek("component.move", good.params.clone()).is_ok());
    assert!(s.preview(&[good.clone(), bad.clone()]).is_err());
    let mut kept = Vec::new();
    for candidate in [good, bad] {
        let mut trial = kept.clone();
        trial.push(candidate.clone());
        if s.preview(&trial).is_ok() {
            kept.push(candidate);
        }
    }
    assert_eq!(
        kept.len(),
        1,
        "the growing batch should keep only the moves preview accepts"
    );
    Ok(())
}
