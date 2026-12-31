// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight faces ahead of a border.

use super::super::face::faces;
use super::super::ribbon::{End, Ribbon, holds};
use super::super::{Exact, SAME, Slant, at, fit, missing, shells, shifted};
use super::front::{Front, fronts};
use super::until::Reach;
use body::exact::{self, Loop, Side};
use body::{Body, Shapes, Topology};
use geom::{Curve, Segment};
use num::Result;
use std::collections::BTreeMap;

/// Beside each of the free edges in `chosen` a new face of straight lines that go on in
/// the direction in which the old face ends.
pub(crate) fn ahead(
    shapes: &mut Shapes,
    sheet: &Body,
    topology: &Topology,
    chosen: &[u32],
    reach: Reach,
) -> Result<Body> {
    let none = vec![0.0; topology.faces.len()];
    let Exact { body: mut result, .. } = shifted(shapes, sheet, topology, &none, Slant::Apart)?;
    let faces = faces(shapes, sheet, topology, &none, &[])?;
    // For each old corner the line that starts there
    let mut lines: BTreeMap<u32, u32> = BTreeMap::new();
    for front in fronts(topology, &faces, chosen, reach, true)? {
        let old = front.rail.curve;
        front.is_ahead(old.start, old.end)?;
        let (sides, new) = if let Some([start, end]) = front.edge.corners {
            let one = line(&mut result, &mut lines, &front, start, old.start)?;
            let two = line(&mut result, &mut lines, &front, end, old.end)?;
            (Some([one, two]), [one, two].map(|side| result.edges[side as usize].end))
        } else {
            result.corners.push(front.place(old.start)?);
            (None, [result.corners.len() as u32 - 1; 2])
        };
        let places = new.map(|corner| result.corners[corner as usize]);
        let curve = fit::curve(&front, [old.start, old.end], places, sides.is_none())?;
        result.edges.push(exact::Edge { curve, start: new[0], end: new[1] });
        // The new face lies on the other side of the old edge
        let near = Side { edge: front.number, forward: front.backwards };
        let far = Side { edge: result.edges.len() as u32 - 1, forward: !front.backwards };
        let loops = match sides {
            Some([one, two]) => {
                let [first, last] = if front.backwards { [two, one] } else { [one, two] };
                let (out, home) = (Side { edge: first, forward: true }, Side { edge: last, forward: false });
                vec![vec![near, out, far, home]]
            }
            None => vec![vec![near], vec![far]],
        };
        let curves: Vec<&Segment> =
            loops.iter().flatten().map(|side| &result.edges[side.edge as usize].curve).collect();
        let middle = old.curve.point((old.start + old.end) / 2.0);
        let normal = front.normal(middle);
        let normal = normal.ok_or_else(|| missing(&format!("{} going on from a tip", front.face.name)))?;
        let new = &result.edges[far.edge as usize].curve;
        let ribbon = Ribbon { near: old, far: End::Curve(new) };
        // Where the old surface is straight in this direction the new face lies on it
        let own = front.face.surface();
        let surface = if holds(own, &curves) { own.clone() } else { ribbon.surface()? };
        let flipped = ribbon.is_flipped(&surface, normal)?;
        let loops = loops.into_iter().map(Loop::Edges).collect();
        result.faces.push(exact::Face { name: String::new(), color: None, surface, flipped, loops });
    }
    result.shells = shells(&result);
    body::faces::body(shapes, &result)
}

/// The line that starts at an end of a front; another front that ends there has to go the same way.
fn line(body: &mut exact::Body, lines: &mut BTreeMap<u32, u32>, front: &Front, corner: u32, t: f64) -> Result<u32> {
    let (_, way) = front.start(t)?;
    let from = body.corners[corner as usize];
    let far = front.far(t)?;
    let to = from + way * far;
    if let Some(&known) = lines.get(&corner) {
        if (body.corners[body.edges[known as usize].end as usize] - to).length() < SAME {
            return Ok(known);
        }
        return Err(missing(&format!(
            "two borders that go straight on from a corner in different directions, near {}",
            at(from)
        )));
    }
    body.corners.push(to);
    let end = body.corners.len() as u32 - 1;
    let curve = Segment { curve: Curve::Line { origin: from, direction: way }, start: 0.0, end: far };
    body.edges.push(exact::Edge { curve, start: corner, end });
    let number = body.edges.len() as u32 - 1;
    lines.insert(corner, number);
    Ok(number)
}
