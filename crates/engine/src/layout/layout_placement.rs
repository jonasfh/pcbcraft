//! Anchor and satellite placement helpers for `layout.place_suggest` and
//! `layout.rules_for`.
//!
//! # Rules
//! - Candidates stay within each rule's distance limit and on the board.
//! - Scores use `wirelength::hpwl` on the relevant net when it has two or more pads.
//! - When no candidate passes, the command is refused with a plain reason.
//!
//! # Dependencies
//! - crates/engine/src/wirelength.rs
//! - crates/doc/src/lib.rs
//! - crates/rules/src/lib.rs (`is_tvs`)
//!
//! # Do not
//! - Mutate the project.
use super::Error;
use crate::wirelength;
use pcbcraft_doc::{Component, Footprint, Id, Project};
use pcbcraft_geom::Point;
use pcbcraft_rules::is_tvs;
use serde_json::{Value, json};
use std::cmp::Ordering;

fn round_mm(x: f64) -> f64 {
    let v = (x * 10_000.0).round() / 10_000.0;
    if v == 0.0 { 0.0 } else { v }
}

/// Most placement candidates returned by one suggestion.
const MAX_CANDIDATES: usize = 16;

/// Default crystal-to-oscillator-pin distance when no project setting exists, in mm.
pub const CRYSTAL_MAX_DISTANCE_MM: f64 = 5.0;

const ANGLES: [f64; 8] = [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementRule {
    Decoupling,
    Crystal,
    Esd,
    Edge,
}

impl PlacementRule {
    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            "decoupling" => Ok(Self::Decoupling),
            "crystal" => Ok(Self::Crystal),
            "esd" => Ok(Self::Esd),
            "edge" => Ok(Self::Edge),
            _ => Err(Error::Invalid(format!(
                "placement rule '{s}' is not implemented yet"
            ))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Decoupling => "decoupling",
            Self::Crystal => "crystal",
            Self::Esd => "esd",
            Self::Edge => "edge",
        }
    }
}

fn component_footprint<'a>(p: &'a Project, component: Id) -> Result<&'a Footprint, Error> {
    let c = p
        .component(component)
        .ok_or_else(|| Error::Invalid(format!("no component with id {component}")))?;
    p.board
        .footprints
        .iter()
        .find(|f| f.component == component)
        .ok_or_else(|| {
            Error::Invalid(format!(
                "component {} is not placed on the board",
                c.reference
            ))
        })
}

fn is_crystal_kind(kind: &str) -> bool {
    let k = kind.to_ascii_lowercase();
    k == "crystal" || k == "oscillator"
}

fn shared_nets(a: &Component, b: &Component) -> Vec<Id> {
    let mut out = Vec::new();
    for pin in &a.pins {
        let Some(net) = pin.net else { continue };
        if b.pins.iter().any(|p| p.net == Some(net)) {
            out.push(net);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn anchor_pin_on_net<'a>(anchor: &'a Component, net: Id) -> Result<&'a pcbcraft_doc::Pin, Error> {
    anchor
        .pins
        .iter()
        .find(|p| p.net == Some(net))
        .ok_or_else(|| {
            Error::Invalid(format!(
                "anchor {} has no pin on the shared net",
                anchor.reference
            ))
        })
}

fn net_hpwl_with_satellite_at(p: &Project, net: Id, satellite: Id, centre: Point) -> f64 {
    let Some(sat_fp) = p.board.footprints.iter().find(|f| f.component == satellite) else {
        return f64::INFINITY;
    };
    let delta = Point::new(centre.x - sat_fp.position.x, centre.y - sat_fp.position.y);
    let mut points = Vec::new();
    for f in &p.board.footprints {
        for pad in &f.pads {
            if pad.net != Some(net) {
                continue;
            }
            let mut pt = f.pad_world_position(pad);
            if f.component == satellite {
                pt = Point::new(pt.x + delta.x, pt.y + delta.y);
            }
            points.push(pt);
        }
    }
    wirelength::hpwl(&points)
}

fn satellite_on_board_at(p: &Project, satellite: Id, centre: Point) -> bool {
    let Some(sat_fp) = p.board.footprints.iter().find(|f| f.component == satellite) else {
        return false;
    };
    let delta = Point::new(centre.x - sat_fp.position.x, centre.y - sat_fp.position.y);
    sat_fp.pads.iter().all(|pad| {
        let pt = sat_fp.pad_world_position(pad);
        let moved = Point::new(pt.x + delta.x, pt.y + delta.y);
        p.board_contains(moved)
    })
}

struct AnchorPin {
    component: Id,
    pin_number: String,
    point: Point,
    net: Option<Id>,
}

fn decoupling_anchor_id(p: &Project, satellite: Id) -> Result<Id, Error> {
    let sat = p
        .component(satellite)
        .ok_or_else(|| Error::Invalid(format!("no component with id {satellite}")))?;
    for other in &p.components {
        if other.id == satellite {
            continue;
        }
        if !other
            .pins
            .iter()
            .any(|pin| pin.electrical_type == "power_in")
        {
            continue;
        }
        if shared_nets(sat, other).is_empty() {
            continue;
        }
        return Ok(other.id);
    }
    Err(Error::Invalid(format!(
        "no integrated circuit power pin shares a net with {}",
        sat.reference
    )))
}

fn decoupling_anchor(p: &Project, satellite: Id, anchor: Option<Id>) -> Result<AnchorPin, Error> {
    let anchor_id = match anchor {
        Some(id) => id,
        None => decoupling_anchor_id(p, satellite)?,
    };
    let anchor_component = p
        .component(anchor_id)
        .ok_or_else(|| Error::Invalid(format!("no component with id {anchor_id}")))?;
    let anchor_fp = component_footprint(p, anchor_id)?;
    let power_pin = anchor_component
        .pins
        .iter()
        .find(|pin| pin.electrical_type == "power_in")
        .ok_or_else(|| {
            Error::Invalid(format!(
                "component {} has no power_in pin for decoupling placement",
                anchor_component.reference
            ))
        })?;
    let pin_point = anchor_fp.pad_position(&power_pin.number).ok_or_else(|| {
        Error::Invalid(format!(
            "pin {} of {} is not placed",
            power_pin.number, anchor_component.reference
        ))
    })?;
    let net = power_pin.net;
    Ok(AnchorPin {
        component: anchor_id,
        pin_number: power_pin.number.clone(),
        point: pin_point,
        net,
    })
}

fn infer_ic_anchor(p: &Project, satellite: &Component) -> Result<AnchorPin, Error> {
    let mut best: Option<(Id, Id, String, Point)> = None;
    for other in &p.components {
        if other.id == satellite.id {
            continue;
        }
        let ic = matches!(other.kind.as_str(), "ic" | "mcu");
        if !ic {
            continue;
        }
        for net in shared_nets(satellite, other) {
            let fp = component_footprint(p, other.id)?;
            let pin = anchor_pin_on_net(other, net)?;
            let pt = fp.pad_position(&pin.number).ok_or_else(|| {
                Error::Invalid(format!(
                    "pin {} of {} is not placed",
                    pin.number, other.reference
                ))
            })?;
            best = Some((other.id, net, pin.number.clone(), pt));
            break;
        }
        if best.is_some() {
            break;
        }
    }
    let Some((component, net, pin_number, point)) = best else {
        return Err(Error::Invalid(format!(
            "no integrated circuit shares a net with {} for crystal placement",
            satellite.reference
        )));
    };
    Ok(AnchorPin {
        component,
        pin_number,
        point,
        net: Some(net),
    })
}

fn esd_anchor(p: &Project, satellite: &Component, anchor: Option<Id>) -> Result<AnchorPin, Error> {
    if !is_tvs(satellite) {
        return Err(Error::Invalid(format!(
            "component {} is not an ESD protection part",
            satellite.reference
        )));
    }
    if let Some(anchor_id) = anchor {
        let connector = p
            .component(anchor_id)
            .ok_or_else(|| Error::Invalid(format!("no component with id {anchor_id}")))?;
        if connector.kind != "connector" {
            return Err(Error::Invalid(format!(
                "component {} is not a connector for ESD placement",
                connector.reference
            )));
        }
        let nets = shared_nets(satellite, connector);
        let net = *nets.first().ok_or_else(|| {
            Error::Invalid(format!(
                "{} and {} share no net for ESD placement",
                satellite.reference, connector.reference
            ))
        })?;
        let fp = component_footprint(p, anchor_id)?;
        let pin = anchor_pin_on_net(connector, net)?;
        let point = fp.pad_position(&pin.number).ok_or_else(|| {
            Error::Invalid(format!(
                "pin {} of {} is not placed",
                pin.number, connector.reference
            ))
        })?;
        return Ok(AnchorPin {
            component: anchor_id,
            pin_number: pin.number.clone(),
            point,
            net: Some(net),
        });
    }
    for connector in p.components.iter().filter(|c| c.kind == "connector") {
        let nets = shared_nets(satellite, connector);
        let Some(net) = nets.first() else {
            continue;
        };
        let fp = component_footprint(p, connector.id).ok();
        let Some(fp) = fp else { continue };
        let pin = anchor_pin_on_net(connector, *net).ok();
        let Some(pin) = pin else { continue };
        let point = fp.pad_position(&pin.number).ok_or_else(|| {
            Error::Invalid(format!(
                "pin {} of {} is not placed",
                pin.number, connector.reference
            ))
        })?;
        return Ok(AnchorPin {
            component: connector.id,
            pin_number: pin.number.clone(),
            point,
            net: Some(*net),
        });
    }
    Err(Error::Invalid(format!(
        "no connector on the same net as {} for ESD placement",
        satellite.reference
    )))
}

fn crystal_anchor(
    p: &Project,
    satellite: &Component,
    anchor: Option<Id>,
) -> Result<AnchorPin, Error> {
    if !is_crystal_kind(&satellite.kind) {
        return Err(Error::Invalid(format!(
            "component {} is not a crystal for crystal placement",
            satellite.reference
        )));
    }
    if let Some(anchor_id) = anchor {
        let anchor_component = p
            .component(anchor_id)
            .ok_or_else(|| Error::Invalid(format!("no component with id {anchor_id}")))?;
        let nets = shared_nets(satellite, anchor_component);
        let net = *nets.first().ok_or_else(|| {
            Error::Invalid(format!(
                "{} and {} share no net for crystal placement",
                satellite.reference, anchor_component.reference
            ))
        })?;
        let fp = component_footprint(p, anchor_id)?;
        let pin = anchor_pin_on_net(anchor_component, net)?;
        let point = fp.pad_position(&pin.number).ok_or_else(|| {
            Error::Invalid(format!(
                "pin {} of {} is not placed",
                pin.number, anchor_component.reference
            ))
        })?;
        return Ok(AnchorPin {
            component: anchor_id,
            pin_number: pin.number.clone(),
            point,
            net: Some(net),
        });
    }
    infer_ic_anchor(p, satellite)
}

fn candidates_around(
    p: &Project,
    satellite: Id,
    anchor: &AnchorPin,
    max_dist: f64,
    score_net: Option<Id>,
) -> Result<Vec<Value>, Error> {
    let mut raw = Vec::new();
    for angle in ANGLES {
        let rad = angle.to_radians();
        let dx = max_dist * rad.cos();
        let dy = max_dist * rad.sin();
        let centre = Point::new(anchor.point.x + dx, anchor.point.y + dy);
        if !satellite_on_board_at(p, satellite, centre) {
            continue;
        }
        let dist = centre.distance(anchor.point);
        if dist > max_dist + 1e-6 {
            continue;
        }
        let hpwl = score_net.map(|n| net_hpwl_with_satellite_at(p, n, satellite, centre));
        raw.push((centre, dist, hpwl));
    }
    if raw.is_empty() {
        return Err(Error::Invalid(
            "No position meets the rule distance and keeps the part on the board.".into(),
        ));
    }
    let min_hpwl = raw
        .iter()
        .filter_map(|(_, _, h)| *h)
        .fold(f64::INFINITY, f64::min);
    let mut candidates: Vec<Value> = raw
        .into_iter()
        .map(|(centre, dist, hpwl)| {
            let score = if let Some(h) = hpwl {
                if min_hpwl.is_finite() && min_hpwl > 0.0 {
                    round_mm(h / min_hpwl)
                } else {
                    0.0
                }
            } else {
                round_mm(dist / max_dist)
            };
            json!({
                "position": {"x": round_mm(centre.x), "y": round_mm(centre.y)},
                "score": score,
                "distance_mm": round_mm(dist),
            })
        })
        .collect();
    candidates.sort_by(|a, b| {
        let sa = a["score"].as_f64().unwrap_or(f64::INFINITY);
        let sb = b["score"].as_f64().unwrap_or(f64::INFINITY);
        sa.partial_cmp(&sb).unwrap_or(Ordering::Equal)
    });
    candidates.truncate(MAX_CANDIDATES);
    Ok(candidates)
}

fn edge_candidates(p: &Project, satellite: Id) -> Result<Vec<Value>, Error> {
    let sat = p
        .component(satellite)
        .ok_or_else(|| Error::Invalid(format!("no component with id {satellite}")))?;
    if sat.kind != "connector" {
        return Err(Error::Invalid(format!(
            "component {} is not a connector for edge placement",
            sat.reference
        )));
    }
    let fp = component_footprint(p, satellite)?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, 0.0_f64, 0.0_f64);
    for pad in &fp.pads {
        let Some(center) = fp.pad_position(&pad.number) else {
            continue;
        };
        let radius = pad.bounding_radius();
        min_x = min_x.min(center.x - radius);
        min_y = min_y.min(center.y - radius);
        max_x = max_x.max(center.x + radius);
        max_y = max_y.max(center.y + radius);
    }
    if min_x > max_x {
        return Err(Error::Invalid(
            "that connector has no copper to place against a board edge".into(),
        ));
    }
    let edges = [
        ("left", 0.0 - min_x, 0.0_f64),
        ("right", p.board.width - max_x, 0.0),
        ("bottom", 0.0, 0.0 - min_y),
        ("top", 0.0, p.board.height - max_y),
    ];
    let mut candidates = Vec::new();
    for (name, sx, sy) in edges {
        if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
            continue;
        }
        let centre = Point::new(fp.position.x + sx, fp.position.y + sy);
        if !satellite_on_board_at(p, satellite, centre) {
            continue;
        }
        candidates.push(json!({
            "position": {"x": round_mm(centre.x), "y": round_mm(centre.y)},
            "score": round_mm(0.0),
            "distance_mm": round_mm(0.0),
            "edge": name,
        }));
    }
    if candidates.is_empty() {
        return Err(Error::Invalid(
            "This connector is already flush on every board edge, so nothing moved.".into(),
        ));
    }
    candidates.sort_by(|a, b| {
        a["edge"].as_str().cmp(&b["edge"].as_str()).then_with(|| {
            a["position"]["x"]
                .as_f64()
                .unwrap_or(0.0)
                .partial_cmp(&b["position"]["x"].as_f64().unwrap_or(0.0))
                .unwrap_or(Ordering::Equal)
        })
    });
    candidates.truncate(MAX_CANDIDATES);
    Ok(candidates)
}

pub(super) fn infer_rule_for_component(
    p: &Project,
    satellite: Id,
) -> Result<(PlacementRule, Option<Id>, f64), Error> {
    let sat = p
        .component(satellite)
        .ok_or_else(|| Error::Invalid(format!("no component with id {satellite}")))?;
    component_footprint(p, satellite)?;
    if sat.kind == "capacitor" {
        return Ok((
            PlacementRule::Decoupling,
            None,
            p.decoupling.max_distance_mm,
        ));
    }
    if is_crystal_kind(&sat.kind) {
        return Ok((PlacementRule::Crystal, None, CRYSTAL_MAX_DISTANCE_MM));
    }
    if is_tvs(sat) {
        return Ok((PlacementRule::Esd, None, p.esd_max_distance_mm));
    }
    if sat.kind == "connector" {
        return Ok((PlacementRule::Edge, None, 0.0));
    }
    Err(Error::Invalid(format!(
        "no placement rule applies to {}",
        sat.reference
    )))
}

pub(super) fn rules_for(p: &Project, params: &Value) -> Result<Value, Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        component: Id,
    }
    let a: Params = super::parse_params(params)?;
    let (rule, _, max_mm) = infer_rule_for_component(p, a.component)?;
    let sat = p
        .component(a.component)
        .ok_or_else(|| Error::Invalid(format!("no component with id {}", a.component)))?;
    match rule {
        PlacementRule::Decoupling => {
            for other in &p.components {
                if other.id == a.component {
                    continue;
                }
                if !other
                    .pins
                    .iter()
                    .any(|pin| pin.electrical_type == "power_in")
                {
                    continue;
                }
                if shared_nets(sat, other).is_empty() {
                    continue;
                }
                return Ok(json!({
                    "component": a.component,
                    "reference": sat.reference,
                    "rule": rule.name(),
                    "anchor": other.id,
                    "anchor_reference": other.reference,
                    "max_distance_mm": max_mm,
                }));
            }
            Err(Error::Invalid(format!(
                "no integrated circuit power pin shares a net with {}",
                sat.reference
            )))
        }
        PlacementRule::Crystal => {
            let anchor_pin = crystal_anchor(p, sat, None)?;
            let anchor_ref = p
                .component(anchor_pin.component)
                .map(|c| c.reference.clone())
                .unwrap_or_default();
            Ok(json!({
                "component": a.component,
                "reference": sat.reference,
                "rule": rule.name(),
                "anchor": anchor_pin.component,
                "anchor_reference": anchor_ref,
                "max_distance_mm": max_mm,
            }))
        }
        PlacementRule::Esd => {
            let anchor_pin = esd_anchor(p, sat, None)?;
            let anchor_ref = p
                .component(anchor_pin.component)
                .map(|c| c.reference.clone())
                .unwrap_or_default();
            Ok(json!({
                "component": a.component,
                "reference": sat.reference,
                "rule": rule.name(),
                "anchor": anchor_pin.component,
                "anchor_reference": anchor_ref,
                "max_distance_mm": max_mm,
            }))
        }
        PlacementRule::Edge => Ok(json!({
            "component": a.component,
            "reference": sat.reference,
            "rule": rule.name(),
            "max_distance_mm": max_mm,
        })),
    }
}

pub(super) fn suggest(p: &Project, params: &Value) -> Result<Value, Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        satellite: Id,
        anchor: Option<Id>,
        rule: Option<String>,
    }
    let a: Params = super::parse_params(params)?;
    let rule = match &a.rule {
        Some(s) => PlacementRule::from_str(s)?,
        None => infer_rule_for_component(p, a.satellite)?.0,
    };
    let sat_component = p
        .component(a.satellite)
        .ok_or_else(|| Error::Invalid(format!("no component with id {}", a.satellite)))?;
    component_footprint(p, a.satellite)?;

    match rule {
        PlacementRule::Decoupling => {
            let anchor = decoupling_anchor(p, a.satellite, a.anchor)?;
            let max_dist = p.decoupling.max_distance_mm;
            let candidates = candidates_around(p, a.satellite, &anchor, max_dist, anchor.net)?;
            let anchor_ref = p
                .component(anchor.component)
                .map(|c| c.reference.clone())
                .unwrap_or_default();
            Ok(json!({
                "satellite": {"id": a.satellite, "reference": sat_component.reference},
                "anchor": {"id": anchor.component, "reference": anchor_ref, "pin": anchor.pin_number},
                "rule": "decoupling",
                "max_distance_mm": max_dist,
                "candidates": candidates,
            }))
        }
        PlacementRule::Crystal => {
            let anchor = crystal_anchor(p, sat_component, a.anchor)?;
            let candidates =
                candidates_around(p, a.satellite, &anchor, CRYSTAL_MAX_DISTANCE_MM, anchor.net)?;
            let anchor_ref = p
                .component(anchor.component)
                .map(|c| c.reference.clone())
                .unwrap_or_default();
            Ok(json!({
                "satellite": {"id": a.satellite, "reference": sat_component.reference},
                "anchor": {"id": anchor.component, "reference": anchor_ref, "pin": anchor.pin_number},
                "rule": "crystal",
                "max_distance_mm": CRYSTAL_MAX_DISTANCE_MM,
                "candidates": candidates,
            }))
        }
        PlacementRule::Esd => {
            let anchor = esd_anchor(p, sat_component, a.anchor)?;
            let max_dist = p.esd_max_distance_mm;
            let candidates = candidates_around(p, a.satellite, &anchor, max_dist, anchor.net)?;
            let anchor_ref = p
                .component(anchor.component)
                .map(|c| c.reference.clone())
                .unwrap_or_default();
            Ok(json!({
                "satellite": {"id": a.satellite, "reference": sat_component.reference},
                "anchor": {"id": anchor.component, "reference": anchor_ref, "pin": anchor.pin_number},
                "rule": "esd",
                "max_distance_mm": max_dist,
                "candidates": candidates,
            }))
        }
        PlacementRule::Edge => {
            let candidates = edge_candidates(p, a.satellite)?;
            Ok(json!({
                "satellite": {"id": a.satellite, "reference": sat_component.reference},
                "rule": "edge",
                "candidates": candidates,
            }))
        }
    }
}
