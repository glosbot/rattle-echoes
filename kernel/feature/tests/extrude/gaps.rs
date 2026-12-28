// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines that miss an arc by a few 0.000001 mm: they are drawn as tangents, or end where an arc begins that was rounded.

use crate::outlines::*;
use body::{Body, Shapes, topology};
use geom::{Frame, Surface};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// How far a line lies beside the arc that it should touch.
const MISS: f64 = 5e-6;

/// All points lie on their surfaces, but no farther beside a plane than the line missed its arc.
fn made(shapes: &mut Shapes, borders: &[Border]) -> Body {
    let body = push(shapes, Frame::WORLD, borders, 0.0, 4.0).unwrap();
    assert_eq!(body.mesh.check(), Ok(()));
    beside(shapes, &body);
    body
}

fn beside(shapes: &Shapes, body: &Body) {
    for (triangle, number) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let surface = &shapes.surfaces[*number as usize];
        let limit = if matches!(surface, Surface::Plane { .. }) { 1.01 * MISS } else { 1e-12 };
        for corner in triangle {
            near(surface.nearest(body.mesh.points[*corner as usize]).distance, 0.0, limit);
        }
    }
}

/// The heights y of the planes along x.
fn levels(shapes: &Shapes, body: &Body) -> Vec<f64> {
    let faces = topology(shapes, body).unwrap().faces;
    let mut levels: Vec<f64> = faces
        .iter()
        .filter_map(|face| match &shapes.surfaces[face.surface as usize] {
            Surface::Plane { frame } if frame.z.y.abs() > 0.9 => {
                assert_eq!((frame.z.x, frame.z.y.abs(), frame.z.z), (0.0, 1.0, 0.0), "the plane is turned");
                Some(frame.origin.y)
            }
            _ => None,
        })
        .collect();
    levels.sort_by(f64::total_cmp);
    levels
}

/// A slot whose straight sides lie a little outside of its round ends.
#[test]
fn a_wall_keeps_the_plane_of_its_line() {
    let y = 0.2 + MISS;
    let slot = border(vec![
        line(v(-3.0, -y), v(3.0, -y)),
        arc(v(3.0, 0.0), 0.2, -PI / 2.0, PI / 2.0),
        line(v(3.0, y), v(-3.0, y)),
        arc(v(-3.0, 0.0), 0.2, PI / 2.0, 1.5 * PI),
    ]);
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &[slot]);
    assert_eq!(levels(&shapes, &body), [-y, y]);
    let topology = topology(&shapes, &body).unwrap();
    assert_eq!((topology.faces.len(), topology.edges.len(), topology.corners.len()), (6, 12, 8));
    // The corners are the ends of the arcs.
    for corner in &topology.corners {
        near(corner.y.abs(), 0.2, 1e-12);
    }
    let exact = 4.0 * (6.0 * 0.4 + PI * 0.04);
    near(body::measure(&shapes, &body).unwrap().volume, exact, 4.0 * 12.0 * MISS);
}

/// Two areas share a line and lie on both sides of an arc that it misses. Their walls on the line are one face when the
/// bodies are joined, and also when both are cut out of a plate.
#[test]
fn walls_on_one_line_are_one_face() {
    let y = 2.0 + MISS;
    let half = |way: f64| arc(v(0.0, 0.0), 2.0, -way * PI / 2.0, way * PI / 2.0);
    let left = border(vec![
        half(1.0),
        line(v(0.0, y), v(-5.0, y)),
        line(v(-5.0, y), v(-5.0, -2.0)),
        line(v(-5.0, -2.0), v(0.0, -2.0)),
    ]);
    let right = border(vec![
        half(-1.0),
        line(v(0.0, -2.0), v(5.0, -2.0)),
        line(v(5.0, -2.0), v(5.0, y)),
        line(v(5.0, y), v(0.0, y)),
    ]);
    let mut shapes = Shapes::default();
    let [left, right] = [left, right].map(|border| made(&mut shapes, &[border]));
    assert_eq!(levels(&shapes, &left), [-2.0, y]);
    assert_eq!(levels(&shapes, &right), [-2.0, y]);

    let whole = body::join(&shapes, &[&left, &right]).unwrap();
    beside(&shapes, &whole);
    assert_eq!(levels(&shapes, &whole), [-2.0, y]);
    assert_eq!(topology(&shapes, &whole).unwrap().faces.len(), 6);
    near(body::measure(&shapes, &whole).unwrap().volume, 160.0, 4.0 * 10.0 * MISS);

    let plate = push(&mut shapes, Frame::WORLD, &[rectangle(v(-9.0, -9.0), v(9.0, 9.0))], 0.0, 4.0).unwrap();
    let plate = body::cut(&shapes, &plate, &[&left, &right]).unwrap();
    beside(&shapes, &plate);
    assert_eq!(levels(&shapes, &plate), [-9.0, -2.0, y, 9.0]);
    assert_eq!(topology(&shapes, &plate).unwrap().faces.len(), 10);
    near(body::measure(&shapes, &plate).unwrap().volume, 4.0 * 324.0 - 160.0, 4.0 * 10.0 * MISS);
}

/// The last 0.0019 mm of an arc run along the tangent of its end. The tangent begins 0.000009 mm beside the arc, and
/// meets it only where it ends itself: it may neither vanish nor turn its wall.
#[test]
fn a_tangent_shorter_than_its_way_to_the_arc() {
    let (radius, short) = (0.2, 0.0019);
    let from = TAU / 4.0 - short / radius;
    let piece = border(vec![
        arc(v(0.0, 0.0), radius, 0.0, from),
        line(v(short, radius), v(0.0, radius)),
        line(v(0.0, radius), v(0.0, 0.0)),
        line(v(0.0, 0.0), v(radius, 0.0)),
    ]);
    let mut shapes = Shapes::default();
    let body = push(&mut shapes, Frame::WORLD, &[piece], 0.0, 4.0).unwrap();
    assert_eq!(body.mesh.check(), Ok(()));
    assert_eq!(levels(&shapes, &body), [0.0, radius]);
    let topology = topology(&shapes, &body).unwrap();
    assert_eq!(topology.faces.len(), 6);
    let corner = Vec3::new(radius * from.cos(), radius * from.sin(), 0.0);
    assert!(topology.corners.iter().any(|p| (*p - corner).length() < 1e-12), "{:?}", topology.corners);
}
