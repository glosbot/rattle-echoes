// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along curves, beside round faces, with every kind of corner and end.

#[allow(dead_code)]
#[path = "../edges/parts.rs"]
mod parts;

mod corners;
mod curves;
mod ends;
mod knots;

/// Every facet lies on its surface, and there is no edge below 0.01 mm and no crumb of a face.
#[track_caller]
fn clean(part: &parts::Part) {
    part.lies_on_its_surfaces();
    let short = part.topology.edges.iter().find(|edge| edge.length < 0.01);
    assert!(
        short.is_none(),
        "a short edge: {:?}",
        short.map(|edge| (edge.length, edge.curve.curve.point(edge.curve.start)))
    );
    let small = part.topology.faces.iter().find(|face| face.area < 1e-3);
    assert!(small.is_none(), "a small face: {:?}", small.map(|face| face.area));
}
