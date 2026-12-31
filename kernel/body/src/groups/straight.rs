// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Free borders that are polygons.

use super::sound;
use crate::{Body, Border, Shapes};
use geom::{Curve, Segment, Surface};
use num::{Result, Vec3};
use std::collections::BTreeMap;

/// Two sides of triangles go on in one line where the point between them lies no farther beside it, in millimetres.
const BESIDE: f64 = 1e-9;

/// Keeps the free borders of flat faces as the straight lines that they are.
///
/// Without this a free border is found from its points, and a polygon whose corners lie on a circle counts as that circle:
/// right for a body with round edges, wrong for one that was made of triangles and never had any. Does nothing for a body
/// without free borders.
pub fn keep_straight(shapes: &mut Shapes, body: &Body) -> Result<()> {
    let mesh = &body.mesh;
    sound(mesh)?;
    let mut sides: BTreeMap<[u32; 2], (u32, [u32; 2], u32)> = BTreeMap::new();
    for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for k in 0..3 {
            let way = [t[k], t[(k + 1) % 3]];
            let [a, b] = way;
            sides.entry([a.min(b), a.max(b)]).or_insert((0, way, surface)).0 += 1;
        }
    }
    // For each surface and point the free sides that begin there
    let mut begins: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    let mut ends: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for (count, [from, to], surface) in sides.into_values() {
        if count == 1 && matches!(shapes.surfaces.get(surface as usize), Some(Surface::Plane { .. })) {
            begins.entry((surface, from)).or_default().push(to);
            ends.entry((surface, to)).or_default().push(from);
        }
    }
    let place = |p: u32| mesh.points[p as usize];
    let goes_on = |a: u32, b: u32, c: u32| {
        let (one, two) = (place(b) - place(a), place(c) - place(b));
        let whole = one + two;
        one.dot(two) > 0.0 && one.cross(whole).length() <= BESIDE * whole.length()
    };
    let mut lines = Vec::new();
    for (&(surface, from), all) in &begins {
        for &to in all {
            if let Some([before]) = ends.get(&(surface, from)).map(Vec::as_slice)
                && all.len() == 1
                && goes_on(*before, from, to)
            {
                continue;
            }
            let (mut last, mut end) = (from, to);
            // A straight way never comes back, so this ends
            while let (Some([next]), Some([_])) =
                (begins.get(&(surface, end)).map(Vec::as_slice), ends.get(&(surface, end)).map(Vec::as_slice))
                && goes_on(last, end, *next)
            {
                (last, end) = (end, *next);
            }
            lines.extend(line(place(from), place(end)).map(|curve| Border { surfaces: [surface; 2], curve }));
        }
    }
    shapes.store(lines);
    Ok(())
}

/// `None` where both places are the same.
fn line(from: Vec3, to: Vec3) -> Option<Segment> {
    let (direction, end) = ((to - from).unit()?, (to - from).length());
    Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end })
}
