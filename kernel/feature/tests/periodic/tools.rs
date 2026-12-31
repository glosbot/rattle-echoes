// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a periodic body has to fulfil, checked without the code that made it.

use body::{Body, Shapes, intersect, measure};
use feature::{End, cone, moved};
use geom::Frame;
use num::{Matrix, Vec3};

pub fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A block between two corners.
pub fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    let frame = Frame { origin: (low + high) / 2.0, ..Frame::WORLD };
    feature::cuboid(shapes, &frame, high - low).unwrap()
}

pub fn ball(shapes: &mut Shapes, centre: Vec3, radius: f64) -> Body {
    feature::sphere(shapes, centre, radius).unwrap()
}

pub fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

pub fn put(shapes: &mut Shapes, body: &Body, by: Vec3) -> Body {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY }).unwrap()
}

pub fn volume(shapes: &Shapes, body: &Body) -> f64 {
    measure(shapes, body).unwrap().volume
}

#[track_caller]
pub fn near(found: f64, wanted: f64) {
    assert!((found - wanted).abs() <= 1e-6 * wanted.abs().max(1.0), "{found}, not {wanted}");
}

/// The triangles that lie in a plane, as their corners from the lowest one on, moved by a way.
fn in_plane(body: &Body, origin: Vec3, normal: Vec3, by: Vec3, turned: bool) -> Vec<[Vec3; 3]> {
    let mut found = Vec::new();
    for t in &body.mesh.triangles {
        let corners = t.map(|i| body.mesh.points[i as usize]);
        if corners.iter().all(|p| (*p - origin).dot(normal).abs() < 1e-7) {
            let [a, b, c] = corners.map(|p| p + by);
            found.push(if turned { [a, c, b] } else { [a, b, c] });
        }
    }
    found
}

/// Checks the sides of a body in its cell: the triangles on the low side of each step that touch material on the high side
/// are there again one step further, turned round, to 1e-12 of the size. Gives the area that comes together at each step.
pub fn sides_fit(body: &Body, low: Vec3, steps: &[Vec3]) -> Vec<f64> {
    body.mesh.check().unwrap();
    let mut areas = Vec::new();
    for (i, &step) in steps.iter().enumerate() {
        let normal = match steps {
            [_] => step,
            [a, b] => a.cross(*b).cross(steps[1 - i]),
            _ => steps[(i + 1) % 3].cross(steps[(i + 2) % 3]),
        };
        let normal = normal.unit().unwrap();
        let below = in_plane(body, low, normal, step, true);
        let above = in_plane(body, low + step, normal, Vec3::ZERO, false);
        let size = body.mesh.points.iter().fold(step.length(), |far, p| far.max(p.length()));
        let mut area = 0.0;
        for t in &below {
            let same = |other: &&[Vec3; 3]| {
                (0..3).any(|turn| (0..3).all(|k| (t[k] - other[(k + turn) % 3]).length() <= 1e-12 * size))
            };
            if above.iter().any(|other| same(&other)) {
                area += (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0;
            }
        }
        areas.push(area);
    }
    areas
}

/// Copies one step away in every direction share no room with the body.
pub fn overlaps_nothing(shapes: &mut Shapes, body: &Body, steps: &[Vec3]) {
    let mut ways = vec![Vec3::ZERO];
    for &step in steps {
        ways = ways.iter().flat_map(|&way| [way - step, way, way + step]).collect();
    }
    for way in ways.into_iter().filter(|way| way.length() > 1e-9) {
        let other = put(shapes, body, way);
        let common = intersect(shapes, body, &other).unwrap();
        assert!(common.mesh.triangles.is_empty(), "a copy moved by {way:?} overlaps");
    }
}
