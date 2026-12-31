// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The top as one spline surface of degree 3 through all heights.

use super::Heights;
use body::exact::{self, Loop, Side};
use body::{Body, Shapes, faces};
use geom::{Curve, Ends, Frame, Segment, Spline, SplineSurface, Surface, Way};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// The surface may come no closer to the floor than this, in millimetres.
const GAP: f64 = 1e-2;

/// A solid from a table of heights whose top is one smooth spline surface of degree 3 through all of them (in a row or
/// column of two or three heights of degree 1 or 2), with exact edges: six faces, four of them upright flat walls and a
/// flat floor. The parameters of the heights are equal steps, so x and y grow evenly along the surface.
///
/// Refused when the surface comes closer than 0.01 mm to the floor between the heights. A lower floor helps.
pub fn heights_smooth(shapes: &mut Shapes, table: &Heights) -> Result<Body> {
    let laid = table.laid()?;
    let (nx, ny, floor) = (laid.nx, laid.ny, laid.floor);
    let [x0, y0] = laid.corner;
    let [dx, dy] = table.cell;
    let (x1, y1) = (x0 + dx * (nx - 1) as f64, y0 + dy * (ny - 1) as f64);
    let mut points = Vec::with_capacity(nx * ny);
    for i in 0..nx {
        for (j, row) in table.rows.iter().enumerate() {
            let x = if i == nx - 1 { x1 } else { x0 + dx * i as f64 };
            let y = if j == ny - 1 { y1 } else { y0 + dy * j as f64 };
            points.push(Vec3::new(x, y, row[i]));
        }
    }
    let way = |n| Way::even(n, 0.0, 1.0, Ends::Open);
    let top = SplineSurface::through_grid(&points, &way(nx), &way(ny))
        .map_err(|why| Error::broken(format!("heights: {why}")))?;
    if !above(&top, floor + GAP, 24) {
        return Err(Error::refused(
            "heights: the smooth surface comes down to the floor between the heights; give a lower floor",
        ));
    }

    let mut whole = exact::Body { solid: true, ..exact::Body::default() };
    let low = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    whole.corners = low.iter().map(|[x, y]| Vec3::new(*x, *y, floor)).collect();
    let [first, last] = [0, ny - 1];
    let z = [table.rows[first][0], table.rows[first][nx - 1], table.rows[last][nx - 1], table.rows[last][0]];
    whole.corners.extend(low.iter().zip(z).map(|([x, y], z)| Vec3::new(*x, *y, z)));
    let line = |from: Vec3, to: Vec3| {
        let way = to - from;
        let direction = way.unit().unwrap_or(Vec3::X);
        Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
    };
    let curve = |spline: Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    };
    let corner = whole.corners.clone();
    let mut edge =
        |segment: Segment, start: u32, end: u32| whole.edges.push(exact::Edge { curve: segment, start, end });
    // The floor, the upright edges, then the four rims of the top
    for [a, b] in [[0, 1], [1, 2], [3, 2], [0, 3]] {
        edge(line(corner[a], corner[b]), a as u32, b as u32);
    }
    for a in 0..4 {
        edge(line(corner[a], corner[a + 4]), a as u32, a as u32 + 4);
    }
    edge(curve(top.line_at_v(0.0)), 4, 5);
    edge(curve(top.line_at_u(1.0)), 5, 6);
    edge(curve(top.line_at_v(1.0)), 7, 6);
    edge(curve(top.line_at_u(0.0)), 4, 7);

    let walls: [(Surface, [(u32, bool); 4]); 5] = [
        (plane(corner[0], -Vec3::Z)?, [(3, true), (2, true), (1, false), (0, false)]),
        (plane(corner[0], -Vec3::Y)?, [(0, true), (5, true), (8, false), (4, false)]),
        (plane(corner[1], Vec3::X)?, [(1, true), (6, true), (9, false), (5, false)]),
        (plane(corner[2], Vec3::Y)?, [(2, false), (7, true), (10, true), (6, false)]),
        (plane(corner[3], -Vec3::X)?, [(3, false), (4, true), (11, true), (7, false)]),
    ];
    let face = |surface: Surface, sides: [(u32, bool); 4]| {
        let walked = sides.iter().map(|&(edge, forward)| Side { edge, forward }).collect();
        let loops = vec![Loop::Edges(walked)];
        exact::Face { name: String::new(), color: None, surface, flipped: false, loops }
    };
    whole.faces.push(face(Surface::Spline(Arc::new(top)), [(8, true), (9, true), (10, false), (11, false)]));
    whole.faces.extend(walls.into_iter().map(|(surface, sides)| face(surface, sides)));
    faces::body(shapes, &whole)
}

/// Whether all of a surface lies at this z or higher. Its control points hold it, so a piece whose control points lie
/// high enough needs no look; another one is divided, `splits` times at most. When that is not enough, the answer is no.
fn above(surface: &SplineSurface, z: f64, splits: u32) -> bool {
    if surface.points.iter().all(|p| p.z >= z) {
        return true;
    }
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let low = |a: f64, b: f64| surface.point(a, b).z < z;
    if splits == 0 || [u.0, u.1].into_iter().any(|a| low(a, v.0) || low(a, v.1)) {
        return false;
    }
    let (one, two) =
        if splits.is_multiple_of(2) { surface.split_u(u.0.midpoint(u.1)) } else { surface.split_v(v.0.midpoint(v.1)) };
    above(&one, z, splits - 1) && above(&two, z, splits - 1)
}

fn plane(origin: Vec3, normal: Vec3) -> Result<Surface> {
    let frame = Frame::around(origin, normal).ok_or_else(|| Error::broken("heights: a wall without a direction"))?;
    Ok(Surface::Plane { frame })
}
