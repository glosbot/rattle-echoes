// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What must be true for every body that a step makes.

use crate::outlines::near;
use body::{Body, Measure, Shapes};
use geom::{DISTANCE, Surface};
use num::Vec3;
use std::collections::BTreeSet;

pub fn origin(surface: &Surface) -> Vec3 {
    match surface {
        Surface::Plane { frame }
        | Surface::Cylinder { frame, .. }
        | Surface::Cone { frame, .. }
        | Surface::Sphere { frame, .. }
        | Surface::Torus { frame, .. } => frame.origin,
        Surface::Spline(spline) => spline.points[0],
    }
}

/// A solid is closed and right side out. All points lie on their surfaces, the middles of the triangles stay within
/// the distance for facets, stored borders lie on both of their surfaces, and no triangle has lost its size.
pub fn sound(shapes: &Shapes, body: &Body) -> Measure {
    fits(shapes, body);
    let measure = body::measure(shapes, body).unwrap();
    assert!(!body.solid || measure.volume > 0.0, "inside out");
    measure
}

/// The same without a measure, which spline surfaces do not have yet.
pub fn fits(shapes: &Shapes, body: &Body) {
    fits_within(shapes, body, 0.0);
}

/// Like `sound` for walls that lean over ellipses and splines. Their surfaces lie within 1e-8 mm of the true ones, and
/// where such a wall folds, the foot of a point is known less well.
#[allow(dead_code)]
pub fn nearly_sound(shapes: &Shapes, body: &Body) -> Measure {
    fits_within(shapes, body, 1e-7);
    let measure = body::measure(shapes, body).unwrap();
    assert!(!body.solid || measure.volume > 0.0, "inside out");
    measure
}

/// `close` is how far points may lie beside a spline surface, in millimetres.
fn fits_within(shapes: &Shapes, body: &Body, close: f64) {
    let mesh = &body.mesh;
    if body.solid {
        assert_eq!(mesh.check(), Ok(()));
    }
    let mut used = vec![false; mesh.points.len()];
    let mut seen = BTreeSet::new();
    for (t, number) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let surface = &shapes.surfaces[*number as usize];
        let corners = t.map(|i| mesh.points[i as usize]);
        t.iter().for_each(|i| used[*i as usize] = true);
        let far = 1.0 + corners[0].length() + (corners[0] - origin(surface)).length();
        for (_, p) in t.iter().zip(corners).filter(|(i, _)| seen.insert((**i, *number))) {
            let off = surface.nearest(p).distance;
            let limit = if matches!(surface, Surface::Spline(_)) { 1e-12 * far + close } else { 1e-13 * far };
            assert!(off.abs() < limit, "a point at {p:?} lies {off:e} mm beside {surface:?}");
        }
        let [a, b, c] = corners;
        let off = surface.nearest((a + b + c) / 3.0).distance;
        assert!(off.abs() < 1.001 * DISTANCE, "a facet lies {off} mm beside {surface:?}");
    }
    assert!(used.iter().all(|used| *used), "a point without a triangle");
    for border in &shapes.borders {
        assert!(border.surfaces[0] < border.surfaces[1]);
        for k in 0..5 {
            let t = border.curve.start + (border.curve.end - border.curve.start) * k as f64 / 4.0;
            let p = border.curve.curve.point(t);
            for surface in border.surfaces {
                near(shapes.surfaces[surface as usize].nearest(p).distance, 0.0, 1e-12 * (1.0 + p.length()) + close);
            }
        }
    }
}
