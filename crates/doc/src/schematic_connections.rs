//! Connection points schematic wiring may end on, and whether a spot counts as
//! one on a given page and net.
//!
//! # Rules
//! - Two points within [`SAME_SPOT`] millimetres are the same spot.
//! - A wire end may sit on a pin, power symbol, net label, port, junction, or
//!   another wire vertex of its net on the same page.
//!
//! # Dependencies
//! - crates/doc/src/lib.rs (`Project`, `DrawnWire`, `Label`)
//!
//! # Do not
//! - Treat two different nets as joinable here.

use crate::{Id, Project};
use pcbcraft_geom::Point;

/// Two points this close are the same spot, in millimetres.
pub(crate) const SAME_SPOT: f64 = 0.05;

/// True when `a` and `b` are the same schematic connection spot.
pub(crate) fn same_spot(a: Point, b: Point) -> bool {
    a.distance(b) < SAME_SPOT
}

/// Which kind of thing owns a connection point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConnectionOwner<'a> {
    Pin(Id, &'a str, u32),
    Label(Id),
    Port(Id),
}

/// One schematic spot a wire may attach to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ConnectionPoint<'a> {
    pub owner: ConnectionOwner<'a>,
    pub page: Id,
    pub net: Option<Id>,
    pub at: Point,
}

/// Every pin, label and port as a connection point. `paged` records each label's
/// page, which needs a search through the design.
pub(crate) fn connection_points(p: &Project, paged: bool) -> Vec<ConnectionPoint<'_>> {
    let mut out = vec![];
    for c in &p.components {
        for pin in &c.pins {
            let mut units: Vec<u32> = vec![pin.unit];
            units.extend(pin.appearances.iter().map(|a| a.unit));
            units.sort_unstable();
            units.dedup();
            for unit in units {
                if let Some(at) = c.pin_world_position(&pin.number, Some(unit)) {
                    out.push(ConnectionPoint {
                        owner: ConnectionOwner::Pin(c.id, &pin.number, unit),
                        page: c.sheet,
                        net: pin.net,
                        at,
                    });
                }
            }
        }
    }
    for l in &p.labels {
        if l.kind != "junction" && l.kind != "bus" {
            out.push(ConnectionPoint {
                owner: ConnectionOwner::Label(l.id),
                page: if paged { p.schematic_label_page(l) } else { 0 },
                net: Some(l.net),
                at: l.position,
            });
        }
    }
    for q in &p.ports {
        out.push(ConnectionPoint {
            owner: ConnectionOwner::Port(q.id),
            page: q.sheet,
            net: Some(q.net),
            at: q.position,
        });
    }
    out
}

/// True when `point` on `page` is held by a pin, symbol, label, port or wire
/// vertex of `net` on that page.
pub(crate) fn held_by_net(
    p: &Project,
    page: Id,
    net: Option<Id>,
    point: Point,
    skip_wire: Option<Id>,
) -> bool {
    let anchors = connection_points(p, true);
    if anchors.iter().any(|a| {
        a.page == page
            && (net.is_none() || a.net.is_none() || net == a.net)
            && same_spot(a.at, point)
    }) {
        return true;
    }
    if net.is_none() {
        return false;
    }
    let Some(net) = net else {
        return false;
    };
    for w in &p.drawn_wires {
        if Some(w.id) == skip_wire || w.net != Some(net) || p.schematic_drawn_wire_page(w) != page {
            continue;
        }
        if w.points.iter().any(|q| same_spot(*q, point)) {
            return true;
        }
    }
    for l in &p.labels {
        if l.kind == "junction"
            && l.net == net
            && p.schematic_label_page(l) == page
            && same_spot(l.position, point)
        {
            return true;
        }
    }
    false
}
