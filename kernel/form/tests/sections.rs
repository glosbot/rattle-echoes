// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages from outlines, against counts, closed formulas and each other.

use body::{Shapes, measure};
use form::{Cage, Faces, Limits, Station, extruded, lofted, smooth_body, swept, turned};
use geom::Frame;
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

fn euler(c: &Cage) -> i64 {
    c.points.len() as i64 - c.edges().len() as i64 + c.faces.len() as i64
}

fn volume(c: &Cage) -> f64 {
    (0..c.faces.len())
        .map(|f| {
            let face = &c.faces[f];
            let m = c.middle(f as u32);
            (0..face.len())
                .map(|i| m.dot(c.points[face[i] as usize].cross(c.points[face[(i + 1) % face.len()] as usize])))
                .sum::<f64>()
        })
        .sum::<f64>()
        / 6.0
}

fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} is not near {b}");
}

fn closed(c: &Cage, number: i64) {
    c.check().unwrap();
    assert!(c.is_closed());
    assert_eq!(euler(c), number);
}

fn square(a: f64) -> Vec<Vec3> {
    [(-a, -a), (a, -a), (a, a), (-a, a)].iter().map(|(x, y)| Vec3::new(*x, *y, 0.0)).collect()
}

fn circle(n: usize, r: f64, z: f64) -> Vec<Vec3> {
    (0..n).map(|i| TAU * i as f64 / n as f64).map(|a| Vec3::new(r * a.cos(), r * a.sin(), z)).collect()
}

fn flat(points: &[(f64, f64)]) -> Vec<Vec2> {
    points.iter().map(|(x, y)| Vec2::new(*x, *y)).collect()
}

#[test]
fn a_pulled_square() {
    let mut c = extruded(&square(1.0), true, Vec3::Z * 3.0, 2, true).unwrap();
    closed(&c, 2);
    assert_eq!((c.points.len(), c.faces.len()), (12, 10));
    near(volume(&c), 12.0, 1e-12);
    for e in c.edges() {
        c.creases.insert(e, f64::INFINITY);
    }
    let mut shapes = Shapes::default();
    let (body, _) = smooth_body(&mut shapes, &c, Faces::Large, &Limits::default()).unwrap();
    near(measure(&shapes, &body).unwrap().volume, 12.0, 1e-9);
}

#[test]
fn whatever_way_the_outline_runs_the_faces_look_outwards() {
    let mut back = square(1.0);
    back.reverse();
    for outline in [square(1.0), back] {
        for way in [Vec3::Z, Vec3::Z * -1.0, Vec3::new(1.0, 1.0, 1.0)] {
            let c = extruded(&outline, true, way, 1, true).unwrap();
            near(volume(&c), 4.0 * way.z.abs(), 1e-12);
        }
    }
}

#[test]
fn open_and_far_away_extrusions() {
    let line = vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0];
    let c = extruded(&line, false, Vec3::Z, 3, false).unwrap();
    assert_eq!((c.points.len(), c.faces.len()), (12, 6));
    assert!(!c.is_closed() && euler(&c) == 1);
    // The outline runs along x and is pulled along z: the faces look along x × z = -y
    assert!((c.normal(0).unwrap() + Vec3::Y).length() < 1e-12);
    let tube = extruded(&square(1.0), true, Vec3::Z, 1, false).unwrap();
    assert!(tube.rims().len() == 2 && euler(&tube) == 0);
    let base = Vec3::new(1e7, 1e7, 1e7);
    let far: Vec<Vec3> = square(1e-2).iter().map(|p| *p + base).collect();
    closed(&extruded(&far, true, Vec3::Z * 1e-2, 1, true).unwrap(), 2);
}

#[test]
fn lids_are_ladders_or_one_face() {
    // A rectangle with a point in the middle of its long sides: cut across the long direction into two quads
    let rect: Vec<Vec3> = [(0.0, 0.0), (2.0, 0.0), (4.0, 0.0), (4.0, 1.0), (2.0, 1.0), (0.0, 1.0)]
        .iter()
        .map(|p| Vec3::new(p.0, p.1, 0.0))
        .collect();
    let c = extruded(&rect, true, Vec3::Z, 1, true).unwrap();
    assert_eq!(c.faces.len(), 6 + 2 + 2);
    assert!(c.faces.iter().all(|f| f.len() == 4));
    closed(&c, 2);
    // Twelve points on a circle: five quads on each end
    let c = extruded(&circle(12, 1.0, 0.0), true, Vec3::Z, 1, true).unwrap();
    assert_eq!(c.faces.len(), 12 + 5 + 5);
    // Odd, or not convex: one face
    let c = extruded(&circle(7, 1.0, 0.0), true, Vec3::Z, 1, true).unwrap();
    assert_eq!(c.faces.len(), 7 + 2);
    let l: Vec<Vec3> = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)]
        .iter()
        .map(|p| Vec3::new(p.0, p.1, 0.0))
        .collect();
    let c = extruded(&l, true, Vec3::Z, 1, true).unwrap();
    assert_eq!(c.faces.len(), 6 + 2);
    near(volume(&c), 3.0, 1e-12);
}

/// A rectangle in the plane of x and z from the axis to the radius `r`.
fn profile(r: f64, h: f64) -> Vec<Vec3> {
    [(0.0, 0.0), (r, 0.0), (r, h), (0.0, h)].iter().map(|p| Vec3::new(p.0, 0.0, p.1)).collect()
}

#[test]
fn a_turned_rectangle_is_a_cylinder() {
    let c = turned(&profile(2.0, 3.0), true, &Frame::WORLD, TAU, 8, false).unwrap();
    closed(&c, 2);
    // Two rings of 8 and two poles; 8 sides and 4 quads at each end
    assert_eq!((c.points.len(), c.faces.len()), (18, 16));
    // A prism over the regular octagon: 2 √2 r² h
    near(volume(&c), 2.0 * 2f64.sqrt() * 4.0 * 3.0, 1e-12);
    let same =
        form::cylinder(&Frame::WORLD, 2.0, 3.0, 8, 1, form::Ends::Fan { sharp: false }, form::Meets::Cage).unwrap();
    near(volume(&same), volume(&c), 1e-12);
    let odd = turned(&profile(2.0, 3.0), true, &Frame::WORLD, TAU, 5, false).unwrap();
    assert_eq!(odd.faces.len(), 15);
    closed(&odd, 2);
}

#[test]
fn part_turns() {
    for around in [1, 3, 6] {
        let c = turned(&profile(2.0, 3.0), true, &Frame::WORLD, PI / 2.0, around, true).unwrap();
        closed(&c, 2);
        let step = PI / 2.0 / f64::from(around);
        near(volume(&c), 3.0 * f64::from(around) * 0.5 * 4.0 * step.sin(), 1e-12);
    }
    let c = turned(&profile(2.0, 3.0), true, &Frame::WORLD, PI, 4, false).unwrap();
    assert!(!c.is_closed());
}

#[test]
fn rings_cones_and_balls_by_turning() {
    // Off the axis: a ring
    let outline: Vec<Vec3> =
        [(3.0, 0.0), (4.0, 0.0), (4.0, 1.0), (3.0, 1.0)].iter().map(|p| Vec3::new(p.0, 0.0, p.1)).collect();
    let c = turned(&outline, true, &Frame::WORLD, TAU, 12, true).unwrap();
    closed(&c, 0);
    near(volume(&c), 12.0 * 0.5 * (16.0 - 9.0) * (TAU / 12.0).sin(), 1e-12);
    // A cone: two caps share one ring
    for around in [5, 6, 12] {
        let cone = [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)];
        let c = turned(&cone, true, &Frame::WORLD, TAU, around, false).unwrap();
        closed(&c, 2);
    }
    // Half a circle that ends on the axis, open: a ball
    let half: Vec<Vec3> = (0..=6).map(|i| PI * f64::from(i) / 6.0).map(|a| Vec3::new(a.sin(), 0.0, -a.cos())).collect();
    closed(&turned(&half, false, &Frame::WORLD, TAU, 12, false).unwrap(), 2);
    // A slanted line with discs
    let line = [Vec3::new(2.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 1.0)];
    for around in [3, 4, 7, 8] {
        closed(&turned(&line, false, &Frame::WORLD, TAU, around, true).unwrap(), 2);
    }
    assert!(!turned(&line, false, &Frame::WORLD, TAU, 8, false).unwrap().is_closed());
}

#[test]
fn a_loft() {
    let sections = [circle(8, 2.0, 0.0), circle(8, 1.0, 2.0), circle(8, 2.0, 4.0)];
    let c = lofted(&sections, true, false, true).unwrap();
    closed(&c, 2);
    assert_eq!((c.points.len(), c.faces.len()), (24, 16 + 3 + 3));
    // Two frustums of regular octagons: h (A + a + √(A a)) / 3 with A = 8 √2 and a = 2 √2
    near(volume(&c), 2.0 * 2.0 * 2f64.sqrt() * (8.0 + 2.0 + 4.0) / 3.0, 1e-12);
    let open = lofted(&sections, false, false, false).unwrap();
    assert!(euler(&open) == 1 && open.faces.len() == 14);
    // Sections around a ring
    let around: Vec<Vec<Vec3>> = (0..8)
        .map(|k| {
            let a = TAU * f64::from(k) / 8.0;
            let out = Vec3::new(a.cos(), a.sin(), 0.0);
            vec![out * 4.0, out * 5.0, out * 5.0 + Vec3::Z, out * 4.0 + Vec3::Z]
        })
        .collect();
    let c = lofted(&around, true, true, true).unwrap();
    closed(&c, 0);
    near(volume(&c), 8.0 * 0.5 * (25.0 - 16.0) * (TAU / 8.0).sin(), 1e-12);
}

#[test]
fn a_straight_sweep_is_an_extrusion() {
    let outline = flat(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]);
    let path = [Vec3::ZERO, Vec3::Z, Vec3::Z * 4.0];
    let c = swept(&outline, true, &path, false, None, true).unwrap();
    closed(&c, 2);
    near(volume(&c), 16.0, 1e-12);
    // Scaled from 1 to 2: a frustum h (A + a + √(A a)) / 3
    let grow = [1.0, 1.25, 2.0].map(|scale| Station { scale, twist: 0.0 });
    let c = swept(&outline, true, &path, false, Some(&grow), true).unwrap();
    near(volume(&c), 1.0 * (4.0 + 6.25 + 5.0) / 3.0 + 3.0 * (6.25 + 16.0 + 10.0) / 3.0, 1e-12);
    let twist = [0.0, PI / 2.0, 0.0].map(|twist| Station { scale: 1.0, twist });
    closed(&swept(&outline, true, &path, false, Some(&twist), true).unwrap(), 2);
}

#[test]
fn a_sweep_around_a_circle_is_a_ring() {
    let n = 16;
    let section: Vec<Vec2> = (0..8).map(|i| TAU * f64::from(i) / 8.0).map(|a| Vec2::new(a.cos(), a.sin())).collect();
    let c = swept(&section, true, &circle(n, 5.0, 0.0), true, None, false).unwrap();
    closed(&c, 0);
    // All sections stand the same way to the path: every point has its turned twin
    for p in &c.points {
        let a = TAU / n as f64;
        let q = Vec3::new(p.x * a.cos() - p.y * a.sin(), p.x * a.sin() + p.y * a.cos(), p.z);
        assert!(c.points.iter().any(|r| (*r - q).length() < 1e-9));
    }
    // Area of the octagon times the length of the chords of the path, narrowed by cos(π/n) since the sections are
    // not stretched at the bends
    let turn = PI / n as f64;
    near(volume(&c), 2.0 * 2f64.sqrt() * (n as f64 * 10.0 * turn.sin()) * turn.cos(), 1e-12);
}

#[test]
fn a_frame_does_not_twist_on_a_skew_path() {
    // A closed path out of one plane: what is left after a round is spread, and the skin stays without bow-ties
    let path: Vec<Vec3> = (0..24)
        .map(|i| TAU * f64::from(i) / 24.0)
        .map(|a| Vec3::new(10.0 * a.cos(), 10.0 * a.sin(), 3.0 * (2.0 * a).sin()))
        .collect();
    let section = flat(&[(-1.0, -0.5), (1.0, -0.5), (1.0, 0.5), (-1.0, 0.5)]);
    let c = swept(&section, true, &path, true, None, true).unwrap();
    closed(&c, 0);
    let length: f64 = (0..24).map(|i| (path[(i + 1) % 24] - path[i]).length()).sum();
    near(volume(&c), 2.0 * length, 0.02);
    // Neighbouring sections turn by little: no corner moves much farther than the path does
    for k in 0..24 {
        let step = (path[(k + 1) % 24] - path[k]).length();
        for i in 0..4 {
            assert!((c.points[((k + 1) % 24) * 4 + i] - c.points[k * 4 + i]).length() < 1.5 * step);
        }
    }
}

#[test]
fn wrong_input() {
    let s = square(1.0);
    let w = &Frame::WORLD;
    let o = flat(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
    let z = [Vec3::ZERO, Vec3::Z];
    let cross = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 1.0)];
    let over_pole = [Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, Vec3::Z, Vec3::new(-1.0, 0.0, 1.0)];
    let refused = [
        extruded(&s[..2], true, Vec3::Z, 1, true),
        extruded(&[s[0], s[0], s[1]], true, Vec3::Z, 1, true),
        extruded(&s, true, Vec3::X, 1, true),
        extruded(&s, true, Vec3::ZERO, 1, true),
        extruded(&s, true, Vec3::Z, 0, true),
        extruded(&s, false, Vec3::Z, 1, true),
        turned(&cross, true, w, TAU, 8, false),
        turned(&over_pole, false, w, TAU, 8, false),
        turned(&profile(1.0, 1.0), true, w, 0.0, 8, false),
        turned(&profile(1.0, 1.0), true, w, 7.0, 8, false),
        turned(&profile(1.0, 1.0), true, w, TAU, 2, false),
        turned(&profile(1.0, 1.0), false, w, 1.0, 2, true),
        turned(&[Vec3::ZERO, Vec3::Z], false, w, TAU, 8, false),
        lofted(&[s.clone()], true, false, true),
        lofted(&[s.clone(), circle(5, 1.0, 1.0)], true, false, true),
        lofted(&[s.clone(), s.clone()], true, false, true),
        lofted(&[s.clone(), circle(4, 1.0, 1.0)], false, false, true),
        swept(&o, true, &[Vec3::ZERO], false, None, true),
        swept(&o, true, &[Vec3::ZERO, Vec3::Z, Vec3::ZERO], false, None, true),
        swept(&o, true, &z, false, Some(&[Station::default()]), true),
        swept(&o, true, &z, false, Some(&[Station { scale: 0.0, twist: 0.0 }; 2]), true),
        swept(&o, false, &z, false, None, true),
    ];
    for (number, r) in refused.into_iter().enumerate() {
        assert_eq!(r.expect_err(&number.to_string()).fault, Fault::Refused, "{number}");
    }
}
