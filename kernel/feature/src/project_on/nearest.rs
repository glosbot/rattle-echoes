// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Each place of a curve to the nearest place of the faces.

use super::square::foot;
use super::{ONE, stands, unbroken, unfollowed};
use body::{Body, Piece, Shapes, Topology, Trimmed, by_parameter};
use geom::{Finder, Foot, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// So many places of a curve are looked at to find where the nearest place goes over to another face, edge or corner.
const LOOKS: usize = 128;
/// A face counts before its edges when its place is at most this much farther away, in millimetres: only rounding.
const EVEN: f64 = 1e-10;
/// A place this close to a corner is the corner, in millimetres.
const CORNER: f64 = 1e-9;

/// On what the nearest place lies.
#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    Face(u32),
    Edge(u32),
    Corner(Vec3),
}

struct Search<'a> {
    trimmed: &'a Trimmed<'a>,
    topology: &'a Topology,
    finders: BTreeMap<u32, Finder<'a>>,
    edges: Vec<u32>,
}

pub fn thrown(
    shapes: &Shapes,
    (_, topology): (&Body, &Topology),
    trimmed: &Trimmed,
    curve: &Segment,
) -> Result<(Vec<Piece>, Vec<Vec3>)> {
    let mut edges: Vec<u32> = Vec::new();
    let mut finders = BTreeMap::new();
    for face in trimmed.numbers() {
        let own = &topology.faces[face as usize];
        edges.extend(own.loops.iter().flat_map(|own| &own.edges).map(|(edge, _)| *edge));
        if let Surface::Spline(spline) = &shapes.surfaces[own.surface as usize] {
            finders.insert(face, spline.finder());
        }
    }
    edges.sort_unstable();
    edges.dedup();
    let search = Search { trimmed, topology, finders, edges };
    let part = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64;
    let on = |t: f64| search.nearest(curve.curve.point(t));
    let Some(mut now) = on(curve.start)? else { return Ok((Vec::new(), Vec::new())) };
    // The first look can lie just where something else begins
    if let Some(next) = on(curve.start + (curve.end - curve.start) * 1e-9)? {
        now = next;
    }
    let (mut stretches, mut start) = (Vec::new(), curve.start);
    for i in 1..=LOOKS {
        let mut low = if i == 1 { start } else { part(i - 1) };
        // Several may follow each other between two looks
        for _ in 0..16 {
            let there = on(part(i))?.unwrap_or(now);
            if there == now || i == LOOKS && (part(i) - low).abs() <= 1e-9 * (curve.end - curve.start).abs() {
                break;
            }
            let (mut a, mut b) = (low, part(i));
            let mut next = there;
            for _ in 0..60 {
                let half = (a + b) / 2.0;
                let own = on(half)?.unwrap_or(now);
                if own == now { a = half } else { (b, next) = (half, own) }
            }
            stretches.push((now, start, a));
            (now, start, low) = (next, b, b);
        }
    }
    stretches.push((now, start, curve.end));
    let (mut pieces, mut points) = (Vec::new(), Vec::new());
    let speed = curve.curve.derivatives(curve.start)[1].length();
    for (on, start, end) in stretches {
        let at = |t: f64| search.place(on, curve.curve.point(t));
        let faces = match on {
            On::Face(face) => vec![face],
            On::Edge(edge) => topology.edges[edge as usize].faces.clone(),
            On::Corner(point) => {
                points.push(point);
                continue;
            }
        };
        let parts = unbroken(&at, curve, start, end);
        if parts.is_empty() && (end - start).abs() * speed > 10.0 * ONE {
            return Err(Error::refused("a curve in the axis of a round face has no nearest place on it"));
        }
        for [start, end] in parts {
            if let Some(point) = stands(&at, start, end) {
                points.push(point);
            } else if (end - start).abs() * speed > ONE {
                let found = by_parameter(&at, start, end).ok_or_else(|| unfollowed(curve.curve.point(start)))?;
                pieces.push(Piece { curve: found, faces: faces.clone(), others: Vec::new() });
            }
        }
    }
    Ok((pieces, points))
}

impl Search<'_> {
    fn foot(&self, face: u32, p: Vec3) -> Foot {
        self.finders.get(&face).map_or_else(|| self.trimmed.surface(face).nearest(p), |finder| finder.nearest(p))
    }

    /// The place on one thing, as far as that goes on.
    fn place(&self, on: On, p: Vec3) -> Option<Vec3> {
        Some(match on {
            On::Face(face) if !matches!(self.trimmed.surface(face), Surface::Plane { .. } | Surface::Spline(_)) => {
                foot(self.trimmed.surface(face), p)?
            }
            On::Face(face) => {
                let foot = self.foot(face, p);
                self.trimmed.surface(face).point(foot.u, foot.v)
            }
            On::Edge(edge) => {
                let curve = &self.topology.edges[edge as usize].curve;
                curve.curve.point(curve.nearest(p))
            }
            On::Corner(point) => point,
        })
    }

    fn nearest(&self, p: Vec3) -> Result<Option<On>> {
        let mut best: Option<(f64, On)> = None;
        for &edge in &self.edges {
            let curve = &self.topology.edges[edge as usize].curve;
            let t = curve.nearest(p);
            let point = curve.curve.point(t);
            let far = (point - p).length();
            if best.is_none_or(|(least, _)| far < least) {
                let is_round = (curve.start_point() - curve.end_point()).length() <= ONE;
                let is_end =
                    [curve.start_point(), curve.end_point()].into_iter().find(|&end| (end - point).length() <= CORNER);
                best = Some((far, is_end.filter(|_| !is_round).map_or(On::Edge(edge), On::Corner)));
            }
        }
        let mut feet = Vec::new();
        for face in self.trimmed.numbers() {
            let foot = self.foot(face, p);
            feet.push((foot.distance.abs(), face, self.trimmed.surface(face).point(foot.u, foot.v)));
        }
        feet.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (far, face, point) in feet {
            if best.is_some_and(|(least, _)| far > least + EVEN) {
                break;
            }
            if self.trimmed.has(face, point)? {
                best = Some((far, On::Face(face)));
                break;
            }
        }
        Ok(best.map(|(_, on)| on))
    }
}
