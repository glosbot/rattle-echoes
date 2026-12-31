// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Keeps the free borders of a surface body, which nobody can compute from its surfaces.

use body::exact::{self, Loop};
use body::{Border, Shapes};
use geom::{Curve, Segment};

/// Stores the free edges in one loop of a face with this surface. Straight ones are seen in the triangles; only where one
/// goes on into an arc, its end is not.
pub(crate) fn keep(shapes: &mut Shapes, surface: u32, free: &[&Segment]) {
    if free.iter().all(|curve| matches!(curve.curve, Curve::Line { .. })) {
        return;
    }
    for curve in free {
        let border = Border { surfaces: [surface; 2], curve: (*curve).clone() };
        if !shapes.borders.contains(&border) {
            shapes.borders.push(border);
        }
    }
}

/// Stores all free edges of a surface body.
pub(super) fn keep_all(shapes: &mut Shapes, body: &exact::Body) {
    let sides = |border: &Loop| match border {
        Loop::Edges(sides) => sides.iter().map(|side| side.edge as usize).collect(),
        Loop::Corner(_) => Vec::new(),
    };
    let mut uses = vec![0; body.edges.len()];
    body.faces.iter().flat_map(|face| &face.loops).flat_map(sides).for_each(|edge| uses[edge] += 1);
    for face in &body.faces {
        let surface = shapes.number(face.surface.clone());
        for border in &face.loops {
            let free: Vec<&Segment> =
                sides(border).into_iter().filter(|edge| uses[*edge] == 1).map(|edge| &body.edges[edge].curve).collect();
            keep(shapes, surface, &free);
        }
    }
}
