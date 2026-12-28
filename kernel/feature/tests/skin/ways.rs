// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight lofts, outlines with different corners, lines by hand, edges as ends, closed lofts that come back turned,
//! and skins that cross themselves. Between sections in parallel planes the area of a cut is a polynomial of degree 2,
//! so the content follows from the first, the middle and the last cut: h/6 (A + 4 M + B).

use crate::shapes::*;
use body::{Shapes, measure, topology};
use feature::{Loft, LoftWays, Section, face_section};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

type Place = (Frame, Vec<Border>);

fn ruled() -> LoftWays<'static> {
    LoftWays { ruled: true, ..LoftWays::default() }
}

/// The content of the loft, after it was found sound, and its number of faces.
fn made(sections: &[Place], closed: bool, ways: &LoftWays) -> (f64, usize) {
    let mut shapes = Shapes::default();
    let body = with(&mut shapes, sections, closed, ways).expect("a loft");
    sound(&shapes, &body);
    let faces = topology(&shapes, &body).expect("faces").faces.len();
    (measure(&shapes, &body).expect("a size").volume, faces)
}

fn near(found: f64, exact: f64, off: f64) {
    assert!((found - exact).abs() <= off * exact.abs().max(1.0), "{found} instead of {exact}");
}

fn area(points: &[Vec3]) -> f64 {
    (0..points.len()).map(|i| points[i].cross(points[(i + 1) % points.len()]).z / 2.0).sum::<f64>().abs()
}

/// The content between two polygons whose corners belong together one by one.
fn prismatoid(one: &[Vec3], two: &[Vec3], height: f64) -> f64 {
    let middle: Vec<Vec3> = one.iter().zip(two).map(|(a, b)| (*a + *b) / 2.0).collect();
    height / 6.0 * (area(one) + 4.0 * area(&middle) + area(two))
}

#[test]
fn straight_from_section_to_section() {
    let frustum = |a: f64, b: f64, h: f64| h / 3.0 * (a * a + a * b + b * b) * 4.0;
    let squares = [(at(0.0), vec![square(5.0)]), (at(4.0), vec![square(3.0)]), (at(10.0), vec![square(4.0)])];
    let (volume, faces) = made(&squares, false, &ruled());
    near(volume, frustum(5.0, 3.0, 4.0) + frustum(3.0, 4.0, 6.0), 1e-12);
    assert_eq!(faces, 10);
    let round = |z: f64, r: f64| (at(z), vec![circle(Vec3::ZERO, r)]);
    let (volume, faces) = made(&[round(0.0, 5.0), round(4.0, 3.0), round(10.0, 4.0)], false, &ruled());
    near(volume, (frustum(5.0, 3.0, 4.0) + frustum(3.0, 4.0, 6.0)) * PI / 4.0, 1e-9);
    assert_eq!(faces, 4, "two cones and the ends");
    // With a hole, and with a tip
    let ring = |z: f64, a: f64, r: f64| (at(z), vec![square(a), reversed(&circle(Vec3::ZERO, r))]);
    let (volume, _) = made(&[ring(0.0, 5.0, 1.0), ring(4.0, 3.0, 2.0), ring(8.0, 5.0, 1.0)], false, &ruled());
    let hole = 2.0 * PI * 4.0 / 3.0 * (1.0 + 2.0 + 4.0);
    near(volume, 2.0 * frustum(5.0, 3.0, 4.0) - hole, 1e-9);
    let tower = [(at(0.0), vec![square(5.0)]), (at(4.0), vec![square(3.0)]), (at(10.0), vec![])];
    near(made(&tower, false, &ruled()).0, frustum(5.0, 3.0, 4.0) + 36.0 * 6.0 / 3.0, 1e-12);
}

#[test]
fn a_straight_ring() {
    // Eight equal squares around an axis: eight prisms, cut slantwise
    let count = 8;
    let place = |i: usize| {
        let (sin, cos) = (i as f64 / count as f64 * TAU).sin_cos();
        (
            Frame::new(Vec3::new(20.0 * cos, 20.0 * sin, 0.0), v(-sin, cos), v(cos, sin)).expect("a frame"),
            vec![square(2.0)],
        )
    };
    let sections: Vec<Place> = (0..count).map(place).collect();
    let (volume, faces) = made(&sections, true, &ruled());
    let polygon = |r: f64| count as f64 / 2.0 * r * r * (TAU / count as f64).sin();
    near(volume, (polygon(22.0) - polygon(18.0)) * 4.0, 1e-12);
    assert_eq!(faces, 2 * count + 2);
}

/// The square goes on turned by a corner after its way around.
#[test]
fn a_ring_that_comes_back_turned() {
    let sections = |count: usize, quarters: f64| -> Vec<Place> {
        let place = |i: usize| {
            let part = i as f64 / count as f64;
            let ((sin, cos), (turn, side)) = ((part * TAU).sin_cos(), (part * quarters * PI / 2.0).sin_cos());
            let out = v(cos, sin);
            let x = out * side + Vec3::Z * turn;
            (Frame::new(out * 20.0, v(-sin, cos), x).expect("a frame"), vec![square(3.0)])
        };
        (0..count).map(place).collect()
    };
    // The middle of the square runs along a circle, so the content is its area times that way. A curve of degree 3
    // through twice as many places is 16 times closer to it
    let exact = 36.0 * TAU * 20.0;
    for quarters in [1.0, 2.0, 3.0] {
        let (volume, faces) = made(&sections(12, quarters), true, &LoftWays::default());
        let (finer, _) = made(&sections(24, quarters), true, &LoftWays::default());
        assert_eq!(faces, 4);
        let ratio = (volume - exact) / (finer - exact);
        assert!(ratio > 12.0 && ratio < 20.0 && (finer - exact).abs() < 1e-3 * exact, "{volume} {finer} {exact}");
        // The straight one is thinner by the sagitta of its chords
        let (straight, _) = made(&sections(24, quarters), true, &ruled());
        assert!(straight < finer && straight > 0.98 * finer, "{straight} beside {finer}");
    }
}

#[test]
fn outlines_with_different_numbers_of_corners() {
    let corners = [v(5.0, 5.0), v(-5.0, 5.0), v(-5.0, -5.0), v(5.0, -5.0)];
    // A corner cut off: it belongs to the two that are left, one of which leads to a side
    let cut = [v(5.0, 4.0), v(4.0, 5.0), v(-5.0, 5.0), v(-5.0, -5.0), v(5.0, -5.0)];
    let five = [(at(0.0), vec![polygon(&corners)]), (at(6.0), vec![polygon(&cut)])];
    let (volume, faces) = made(&five, false, &LoftWays::default());
    // Of the two corners beside the cut one goes to the corner of the square, the other one to a point of a side at
    // its share of the way: 1.414 of 11.414 from the one or from the other side
    let part = 2.0_f64.sqrt() / (2.0_f64.sqrt() + 9.0);
    let there = [v(5.0, 5.0), v(5.0 - 10.0 * part, 5.0), corners[1], corners[2], corners[3]];
    near(volume, prismatoid(&there, &cut, 6.0), 1e-9);
    assert_eq!(faces, 7);
    // Every corner of the smaller number is used: a triangle to a hexagon around the same middle
    let round = |count: usize, r: f64| {
        let at = |i: usize| (i as f64 / count as f64 * TAU).sin_cos();
        (0..count).map(|i| v(r * at(i).1, r * at(i).0)).collect::<Vec<Vec3>>()
    };
    let (three, six) = (round(3, 4.0), round(6, 4.0));
    let halves: Vec<Vec3> = (0..3).flat_map(|i| [three[i], (three[i] + three[(i + 1) % 3]) / 2.0]).collect();
    let sections = [(at(0.0), vec![polygon(&three)]), (at(5.0), vec![polygon(&six)])];
    for ways in [LoftWays::default(), ruled()] {
        near(made(&sections, false, &ways).0, prismatoid(&halves, &six, 5.0), 1e-9);
    }
    // Between three sections, also with a round one, the skin stays closed
    let mixed = [
        (at(0.0), vec![square(5.0)]),
        (at(6.0), vec![polygon(&six)]),
        (at(12.0), vec![circle(Vec3::ZERO, 4.0)]),
        (at(18.0), vec![polygon(&three)]),
    ];
    for ways in [LoftWays::default(), ruled()] {
        assert!(made(&mixed, false, &ways).0 > 0.0);
    }
}

#[test]
fn an_edge_as_the_end() {
    let edge = |z: f64, half: f64| (at(z), vec![border(vec![line(v(-half, 0.0), v(half, 0.0))])]);
    let base = (at(0.0), vec![square(5.0)]);
    // A roof: the cut in the middle is 5 + half wide and 5 deep
    for half in [5.0, 2.0, 7.0] {
        for ways in [LoftWays::default(), ruled()] {
            let (volume, faces) = made(&[base.clone(), edge(6.0, half)], false, &ways);
            near(volume, 6.0 / 6.0 * (100.0 + 4.0 * (5.0 + half) * 5.0), 1e-12);
            assert_eq!(faces, 5);
        }
    }
    // From edge to edge with a square between them
    let (volume, _) = made(&[edge(-12.0, 4.0), base.clone(), edge(6.0, 2.0)], false, &ruled());
    near(volume, 2.0 * (100.0 + 4.0 * 9.0 * 5.0) + 100.0 + 4.0 * 7.0 * 5.0, 1e-12);
    // A round outline meets the edge at both of its ends
    let disc = (at(0.0), vec![circle(Vec3::ZERO, 4.0)]);
    let (volume, faces) = made(&[disc, edge(6.0, 4.0)], false, &LoftWays::default());
    // Arc and edge at equal shares of their lengths: x = (1 - t) r cos a + t r (1 - 2 a / pi), y = (1 - t) r sin a
    let (r, h) = (4.0, 6.0);
    near(volume, 2.0 * r * r * h * (PI / 2.0 / 3.0 + 2.0 / PI * 2.0 / 6.0), 1e-6);
    assert_eq!(faces, 3);
}

#[test]
fn corners_joined_by_hand() {
    let corners = [v(5.0, 5.0), v(-5.0, 5.0), v(-5.0, -5.0), v(5.0, -5.0)];
    let sections = [(at(0.0), vec![square(5.0)]), (at(6.0), vec![square(5.0)])];
    // One line turns the whole outline by a corner; the cut in the middle is a square with half the area
    let up = |k: usize| corners[k % 4] + Vec3::Z * 6.0;
    for joined in [vec![vec![corners[0], up(1)]], (0..4).map(|k| vec![corners[k], up(k + 1)]).collect()] {
        for ruled in [false, true] {
            let ways = LoftWays { joined: &joined, ruled, ..LoftWays::default() };
            near(made(&sections, false, &ways).0, 6.0 / 6.0 * (100.0 + 4.0 * 50.0 + 100.0), 1e-9);
        }
    }
    // Two lines from one corner: the corner of the square opens to a side of the pentagon
    let five = [v(5.0, 3.0), v(3.0, 5.0), v(-5.0, 5.0), v(-5.0, -5.0), v(5.0, -5.0)];
    let there = [0, 0, 1, 2, 3].map(|k| corners[k]);
    let joined: Vec<Vec<Vec3>> = (0..5).map(|k| vec![there[k], five[k] + Vec3::Z * 6.0]).collect();
    let sections = [(at(0.0), vec![square(5.0)]), (at(6.0), vec![polygon(&five)])];
    let (volume, faces) = made(&sections, false, &LoftWays { joined: &joined, ..LoftWays::default() });
    near(volume, prismatoid(&there, &five, 6.0), 1e-12);
    assert_eq!(faces, 7);
    // On a round outline the lines say where the corners go
    let round = [(at(0.0), vec![square(5.0)]), (at(6.0), vec![circle(Vec3::ZERO, 5.0)])];
    let on = |angle: f64| v(5.0 * angle.cos(), 5.0 * angle.sin()) + Vec3::Z * 6.0;
    let turned = |off: f64| -> Vec<Vec<Vec3>> {
        (0..4).map(|k| vec![corners[k], on(PI / 4.0 + PI / 2.0 * k as f64 + off)]).collect()
    };
    let own = made(&round, false, &LoftWays::default()).0;
    near(made(&round, false, &LoftWays { joined: &turned(0.0), ..LoftWays::default() }).0, own, 1e-8);
    assert!(made(&round, false, &LoftWays { joined: &turned(0.5), ..LoftWays::default() }).0 < 0.99 * own);
}

#[test]
fn a_skin_that_crosses_itself_is_refused_with_the_place() {
    // The hole swings out between the second and the third section
    let hole = |z: f64, x: f64| (at(z), vec![square(5.0), reversed(&circle(v(x, 0.0), 1.0))]);
    let sections = [hole(0.0, 0.0), hole(6.0, 3.9), hole(12.0, 3.9), hole(18.0, 0.0)];
    let error = with(&mut Shapes::default(), &sections, false, &LoftWays::default()).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    let text = error.to_string();
    assert!(text.contains("crosses itself near") && text.contains("between section 2 and 3"), "{text}");
    // Straight lines do not swing out
    assert!(with(&mut Shapes::default(), &sections, false, &ruled()).is_ok());
    // Turned by nearly half a turn, the sides go through each other
    let slab = |z: f64, a: f64, b: f64| (at(z), vec![rectangle(v(-a, -b), v(a, b))]);
    let sections = [slab(0.0, 5.0, 1.0), slab(6.0, 5.0, 1.0)];
    let there = [v(5.0, 1.0), v(-5.0, 1.0), v(-5.0, -1.0), v(5.0, -1.0)];
    let half: Vec<Vec<Vec3>> = (0..4).map(|k| vec![there[k], there[(k + 2) % 4] + Vec3::Z * 6.0]).collect();
    let error = with(&mut Shapes::default(), &sections, false, &LoftWays { joined: &half, ..LoftWays::default() });
    assert!(error.is_err());
}

#[test]
fn a_face_of_a_body_is_a_section() {
    let mut shapes = Shapes::default();
    let ring = |z: f64| (at(z), vec![square(5.0), reversed(&circle(Vec3::ZERO, 2.0))]);
    let body = solid(&mut shapes, &[ring(0.0), ring(4.0)]);
    let topology = topology(&shapes, &body).expect("faces");
    let top = topology.faces.iter().position(|face| (face.centre.z - 4.0).abs() < 1e-9).expect("a top");
    let section = face_section(&shapes, &body, top).expect("a flat face");
    assert!((section.place.z - Vec3::Z).length() < 1e-12);
    let sections = [(section.place, section.borders), ring(9.0)];
    let next = with(&mut shapes, &sections, false, &LoftWays::default()).expect("a loft");
    near(measure(&shapes, &next).expect("a size").volume, 5.0 * (100.0 - 4.0 * PI), 1e-9);
    let side =
        topology.faces.iter().position(|face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. }));
    if let Some(side) = side {
        let error = face_section(&shapes, &body, side).unwrap_err();
        assert!(error.to_string().contains("only a flat face"), "{error}");
    }
}

#[test]
fn rails_that_change_sides_and_come_back() {
    // Half way the right side of a round bar lies left of the left one: twice it is flat, and between inside out
    let round = |z: f64| (at(z), vec![circle(Vec3::ZERO, 4.0)]);
    let rail = |side: f64| {
        let there = Vec3::new(-side, 0.0, 4.0);
        vec![line(v(4.0 * side, 0.0), there), line(there, Vec3::new(4.0 * side, 0.0, 8.0))]
    };
    let (one, two) = (round(0.0), round(8.0));
    let sections = [&one, &two].map(|(place, borders)| Section { place: *place, borders });
    let rails = [rail(1.0), rail(-1.0)];
    let step = Loft { sections: &sections, rails: &rails, centre_line: None, closed: false, solid: true };
    let error = feature::loft(&mut Shapes::default(), &step).unwrap_err().to_string();
    assert!(error.contains("the skin crosses itself near") || error.contains("rails meet"), "{error}");
}
