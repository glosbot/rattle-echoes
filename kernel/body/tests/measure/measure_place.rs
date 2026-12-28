// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::shapes::*;
use body::Mesh;
use body::measure::{Place, SAME, Tree};
use num::Vec3;
use std::f64::consts::PI;

/// Inside or not by the solid angles of all triangles: slow, and another way than the one that is tested.
fn inside_by_angles(mesh: &Mesh, p: Vec3) -> bool {
    let mut angle = 0.0;
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|point| mesh.points[point as usize] - p);
        let (x, y, z) = (a.length(), b.length(), c.length());
        angle += 2.0 * a.dot(b.cross(c)).atan2(x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y);
    }
    let turns = angle / (4.0 * PI);
    assert!((turns - turns.round()).abs() < 1e-9 && (0.0..=1.0).contains(&turns.round()), "{turns}");
    turns.round() == 1.0
}

#[test]
fn every_point_of_a_lattice_in_a_block_with_a_square_hole() {
    // The lattice holds the corners, points on all edges, and points straight above and below them, so that the ray
    // runs through corners and along edges and walls.
    let mesh = tube(&square(3.0, 1), &square(1.0, 1), -2.0, 2.0, |i| i, |i| 10 + i);
    let tree = Tree::new(&mesh).unwrap();
    let mut counts = [0, 0, 0];
    for i in -8..=8 {
        for j in -8..=8 {
            for k in -8..=8 {
                let p = v(i as f64 / 2.0, j as f64 / 2.0, k as f64 / 2.0);
                let far = p.x.abs().max(p.y.abs());
                let expected = if far > 3.0 || far < 1.0 || p.z.abs() > 2.0 {
                    Place::Outside
                } else if far == 3.0 || far == 1.0 || p.z.abs() == 2.0 {
                    Place::On
                } else {
                    Place::Inside
                };
                counts[expected as usize] += 1;
                assert_eq!(tree.place(p, 0.0), Some(expected), "{p:?}");
                assert_eq!(tree.place(p, SAME), Some(expected), "{p:?}");
            }
        }
    }
    // 13 x 13 columns less 3 x 3 in the hole, 9 high; the inner ones are 11 x 11 less 5 x 5, 7 high.
    assert_eq!(counts, [96 * 7, 160 * 9 - 96 * 7, 17 * 17 * 17 - 160 * 9]);
}

#[test]
fn rays_through_the_poles_of_a_ball() {
    for (radius, far) in [(5.0, 0.0), (1e-3, 0.0), (2e4, 0.0), (5.0, 1e5)] {
        let at = v(far, -far, far);
        let tree = Tree::new(&moved(ball(radius, 12, 16), &shift(at.x, at.y, at.z))).unwrap();
        let same = SAME * radius;
        let place = |x: f64, y: f64, z: f64| tree.place(at + v(x, y, z) * radius, same).unwrap();
        assert_eq!(place(0.0, 0.0, 0.0), Place::Inside);
        assert_eq!(place(0.0, 0.0, -0.99), Place::Inside);
        assert_eq!(place(0.0, 0.0, 1.0), Place::On);
        assert_eq!(place(1.0, 0.0, 0.0), Place::On);
        assert_eq!(place(0.0, 0.0, -1.01), Place::Outside);
        assert_eq!(place(0.0, 0.0, 1.01), Place::Outside);
        assert_eq!(place(-1.01, 0.0, 0.0), Place::Outside);
        // Just inside and just outside of a corner on the widest ring.
        assert_eq!(place(0.0, 1.0 - 1e-5, 0.0), Place::Inside);
        assert_eq!(place(0.0, 1.0 + 1e-5, 0.0), Place::Outside);
    }
}

#[test]
fn random_points_against_the_solid_angle() {
    let mut random = Random(7);
    let hollow = inside_out(moved(ball(2.0, 8, 9), &shift(1.0, 0.0, 0.5)));
    let bodies = [
        together(&[ball(6.0, 9, 11), hollow]),
        drilled(5.0, 3.0, 4, -3.0, 3.0),
        together(&[
            block(v(-5.0, -5.0, -5.0), v(-1.0, 4.0, 5.0)),
            moved(bar(3.0, 7, -4.0, 1.0), &shift(3.0, 0.0, 0.0)),
        ]),
        plate(1, 5, 6.0),
    ];
    let mut inside = 0;
    for body in bodies {
        for _ in 0..5 {
            let by = random.place(50.0);
            let mesh = moved(body.clone(), &by);
            let tree = Tree::new(&mesh).unwrap();
            for _ in 0..300 {
                let p = by.point(random.point(8.0));
                let expected = inside_by_angles(&mesh, p);
                inside += expected as usize;
                assert_eq!(tree.place(p, 0.0), Some(if expected { Place::Inside } else { Place::Outside }), "{p:?}");
            }
        }
    }
    assert!((600..5000).contains(&inside), "{inside}");
}

#[test]
fn a_hollow_that_touches_the_outside_in_one_point() {
    // Both tips lie at the origin. There the nearest corner alone would not tell the hollow from the solid.
    let cone = |size: f64| {
        let (r, h) = (size, 2.0 * size);
        tetrahedron([v(r, 0.0, h), v(-r, r, h), v(-r, -r, h), Vec3::ZERO])
    };
    let solid = inside_out(cone(4.0));
    let hollow = moved(cone(1.0), &scale(1.0));
    let narrow = Mesh { points: hollow.points.iter().map(|p| v(p.x / 4.0, p.y / 4.0, p.z)).collect(), ..hollow };
    let tree = Tree::new(&together(&[solid, narrow])).unwrap();
    for height in [1e-6, 1e-3, 1.0] {
        assert_eq!(tree.place(v(0.0, 0.0, height), 0.0), Some(Place::Outside), "{height}");
        assert_eq!(tree.place(v(0.3 * height, 0.0, height), 0.0), Some(Place::Inside), "{height}");
        assert_eq!(tree.place(v(0.6 * height, 0.0, height), 0.0), Some(Place::Outside), "{height}");
        assert_eq!(tree.place(v(0.0, 0.0, -height), 0.0), Some(Place::Outside), "{height}");
    }
}

#[test]
fn tolerance_reaches_both_ways() {
    let tree = Tree::new(&block(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0))).unwrap();
    let place = |z: f64, tolerance: f64| tree.place(v(0.5, 0.5, z), tolerance).unwrap();
    assert_eq!((place(1.002, 0.003), place(0.998, 0.003)), (Place::On, Place::On));
    assert_eq!((place(1.002, 0.001), place(0.998, 0.001)), (Place::Outside, Place::Inside));
}

#[test]
fn an_open_surface_has_no_inside() {
    let mut mesh = block(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0));
    mesh.triangles.truncate(10);
    mesh.surfaces.truncate(10);
    assert_eq!(Tree::new(&mesh).unwrap().place(v(0.5, 0.5, 0.5), 0.0), None);
}
