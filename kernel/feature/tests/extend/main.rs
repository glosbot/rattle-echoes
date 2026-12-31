// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies that go on beyond their borders, with areas found by hand.

#[path = "../edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::measure::Tree;
use body::{Body, Mesh, Shapes};
use feature::{Axis, Beyond, End, Revolve, cone, extend, offset, revolve};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Matrix, Result, Vec3};
use parts::{Part, arc, circle, close, line, outline, polygon, rectangle, sum, v};
use std::f64::consts::{PI, TAU};

const BOTH: [Beyond; 2] = [Beyond::Surface, Beyond::Straight];

/// The faces at some places of a body, as a surface body.
#[track_caller]
fn sheet(part: &Part, places: &[(f64, f64, f64)]) -> Part {
    let tree = Tree::new(&part.body.mesh).expect("triangles");
    let face = |&(x, y, z): &(f64, f64, f64)| {
        let nearest = tree.nearest(v(x, y, z));
        assert!(nearest.distance < 0.003, "nothing is at {x} {y} {z}, but {} mm beside it", nearest.distance);
        let at = |face: &body::Face| face.triangles.contains(&nearest.triangle);
        part.topology.faces.iter().position(at).expect("each triangle has a face") as u32
    };
    let faces: Vec<u32> = places.iter().map(face).collect();
    let mut shapes = part.shapes.clone();
    let body = offset(&mut shapes, &part.body, &part.topology, &faces, 0.0).expect("faces");
    Part::new(shapes, body)
}

/// The edges whose middle passes a test go on.
fn try_longer(part: &Part, edges: &[u32], distance: f64, beyond: Beyond) -> Result<Part> {
    let mut shapes = part.shapes.clone();
    let body = extend(&mut shapes, &part.body, &part.topology, edges, distance, beyond)?;
    assert!(!body.solid);
    let part = Part::new(shapes, body);
    part.lies_on_its_surfaces();
    Ok(part)
}

#[track_caller]
fn longer(part: &Part, pick: impl Fn(Vec3) -> bool, distance: f64, beyond: Beyond) -> Part {
    let edges = part.edges(pick);
    assert!(!edges.is_empty(), "no edge is there");
    try_longer(part, &edges, distance, beyond).unwrap_or_else(|error| panic!("{beyond:?}: {error}"))
}

#[track_caller]
fn refused(part: &Part, pick: impl Fn(Vec3) -> bool, distance: f64, beyond: Beyond) -> String {
    let error = try_longer(part, &part.edges(pick), distance, beyond).err().expect("an error");
    assert_eq!(error.fault, Fault::Missing);
    error.text
}

fn area(part: &Part) -> f64 {
    body::measure(&part.shapes, &part.body).expect("measures").area
}

fn plate() -> Part {
    sheet(&Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0), &[(0.0, 0.0, 20.0)])
}

#[test]
fn a_rectangle_stays_a_rectangle() {
    let plate = plate();
    for beyond in BOTH {
        close(area(&longer(&plate, |p| p.x == 20.0, 5.0, beyond)), 45.0 * 30.0);
        close(area(&longer(&plate, |p| p.x == 20.0 || p.y == -15.0, 5.0, beyond)), 45.0 * 35.0);
        close(area(&longer(&plate, |p| p.y == 0.0, 5.0, beyond)), 50.0 * 30.0);
        let all = longer(&plate, |_| true, 5.0, beyond);
        close(area(&all), 50.0 * 40.0);
        assert_eq!((all.topology.faces.len(), all.topology.edges.len()), (1, 4));
    }
}

#[test]
fn slanted_neighbours_go_on_as_lines() {
    let shape = polygon(&[(0.0, 0.0), (30.0, 0.0), (20.0, 10.0), (10.0, 10.0)]);
    let sheet = sheet(&Part::prism(&[shape], 0.0, 5.0), &[(15.0, 5.0, 5.0)]);
    let part = |low: f64, high: f64| (30.0 - 2.0 * low + 30.0 - 2.0 * high) / 2.0 * (high - low);
    close(area(&sheet), part(0.0, 10.0));
    close(area(&longer(&sheet, |p| p.y == 10.0, 3.0, Beyond::Surface)), part(0.0, 13.0));
    close(area(&longer(&sheet, |p| p.y == 0.0, 3.0, Beyond::Surface)), part(-3.0, 10.0));
    // The sides meet 5 mm above the short one
    for distance in [5.0, 6.0] {
        let text = refused(&sheet, |p| p.y == 10.0, distance, Beyond::Surface);
        assert!(text.contains("(15, 10, 5)"), "{text}");
    }
}

#[test]
fn round_borders_of_a_flat_ring() {
    let ring = Part::prism(&[circle(0.0, 0.0, 10.0), parts::hole(circle(0.0, 0.0, 4.0))], 0.0, 3.0);
    let ring = sheet(&ring, &[(7.0, 0.0, 3.0)]);
    let round = |p: Vec3, radius: f64| (p.x.hypot(p.y) - radius).abs() < 1e-9;
    for beyond in BOTH {
        close(area(&longer(&ring, |p| round(p, 10.0), 2.5, beyond)), PI * (156.25 - 16.0));
        close(area(&longer(&ring, |p| round(p, 4.0), 2.5, beyond)), PI * (100.0 - 2.25));
        close(area(&longer(&ring, |_| true, 2.5, beyond)), PI * (156.25 - 2.25));
        for distance in [4.0, 5.0] {
            refused(&ring, |p| round(p, 4.0), distance, beyond);
        }
    }
}

#[test]
fn a_pipe_becomes_longer() {
    let rod = sheet(&Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0), &[(10.0, 0.0, 10.0)]);
    for beyond in BOTH {
        let pipe = longer(&rod, |p| p.z == 20.0, 7.0, beyond);
        close(area(&pipe), TAU * 10.0 * 27.0);
        assert!(pipe.topology.faces.iter().all(|face| face.surface == pipe.topology.faces[0].surface));
        close(area(&longer(&rod, |_| true, 7.0, beyond)), TAU * 10.0 * 34.0);
    }
}

#[test]
fn a_bend_goes_on_around_its_axis_or_straight() {
    // The outer half of a rod
    let half = outline(vec![arc(0.0, 0.0, 10.0, 0.0, PI), line(v(-10.0, 0.0, 0.0), v(10.0, 0.0, 0.0))]);
    let half = sheet(&Part::prism(&[half], 0.0, 20.0), &[(0.0, 10.0, 10.0)]);
    let end = |p: Vec3| (p - v(10.0, 0.0, 10.0)).length() < 1e-9;
    let round = longer(&half, end, 6.0, Beyond::Surface);
    close(area(&round), (PI * 10.0 + 6.0) * 20.0);
    assert_eq!(round.topology.faces.len(), 1);
    let straight = longer(&half, end, 6.0, Beyond::Straight);
    close(area(&straight), (PI * 10.0 + 6.0) * 20.0);
    assert_eq!(straight.topology.faces.len(), 2);
    let low = straight.body.mesh.points.iter().map(|p| p.y).fold(0.0, f64::min);
    assert!((low + 6.0).abs() < 1e-9, "{low}");
    // On the other side the bend ends after half a turn
    close(area(&longer(&half, end, 10.0 * PI - 0.1, Beyond::Surface)), (TAU * 10.0 - 0.1) * 20.0);
    for distance in [10.0 * PI - 1e-7, 10.0 * PI, 10.0 * PI + 5.0] {
        refused(&half, end, distance, Beyond::Surface);
    }
    // A corner between a line and an arc: on the cylinder they meet, straight on they part
    let corner = |p: Vec3| p.z == 20.0 || end(p);
    close(area(&longer(&half, corner, 6.0, Beyond::Surface)), (PI * 10.0 + 6.0) * 26.0);
    let text = refused(&half, corner, 6.0, Beyond::Straight);
    assert!(text.contains("different directions") && text.contains("20)"), "{text}");
}

#[test]
fn a_funnel() {
    // From the radius 10 at z = 0 to 4 at z = 8: the slope is 6 : 8 : 10
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let body = cone(&mut shapes, end(0.0, 10.0), end(8.0, 4.0)).expect("a cone");
    let funnel = sheet(&Part::new(shapes, body), &[(7.0, 0.0, 4.0)]);
    let side = |a: f64, b: f64| PI * (a + b) * (a - b).abs() / 0.6;
    close(area(&funnel), side(10.0, 4.0));
    for beyond in BOTH {
        close(area(&longer(&funnel, |p| p.z == 8.0, 5.0, beyond)), side(10.0, 1.0));
        close(area(&longer(&funnel, |p| p.z == 0.0, 5.0, beyond)), side(13.0, 4.0));
        // The tip is 20 / 3 mm away
        for distance in [20.0 / 3.0 - 1e-7, 20.0 / 3.0, 7.0] {
            refused(&funnel, |p| p.z == 8.0, distance, beyond);
        }
    }
}

/// The part of a ball with the radius 10 mm around the origin above a height. A turned arc, as the rim of a ball that
/// `split` cuts runs through the middles of facets, 0.0004 mm beside the ball.
fn cap(height: f64) -> Part {
    let mut shapes = Shapes::default();
    let rim = v((100.0 - height * height).sqrt(), height, 0.0);
    let arc = Curve::Circle { frame: Frame::WORLD, radius: 10.0 };
    let arc = Segment { curve: arc, start: rim.y.atan2(rim.x), end: TAU / 4.0 };
    let border = outline(vec![line(v(0.0, height, 0.0), rim), arc, line(v(0.0, 10.0, 0.0), v(0.0, height, 0.0))]);
    // The outlines lie in x and z
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: v(0.0, -1.0, 0.0) };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
    let body = revolve(&mut shapes, &step).expect("a part of a ball");
    Part::new(shapes, body)
}

#[test]
fn a_cap_of_a_ball() {
    let cap = sheet(&cap(6.0), &[(0.0, 0.0, 10.0)]);
    let open = 0.6f64.acos();
    let on_the_ball = longer(&cap, |_| true, 5.0, Beyond::Surface);
    close(area(&on_the_ball), TAU * 100.0 * (1.0 - (open + 0.5).cos()));
    let straight = longer(&cap, |_| true, 5.0, Beyond::Straight);
    // The rim has the radius 8, and the way down leads 0.6 outwards
    close(area(&straight), TAU * 100.0 * 0.4 + PI * (8.0 + 11.0) * 5.0);
    let cones = straight.topology.faces.iter().map(|face| &straight.shapes.surfaces[face.surface as usize]);
    assert_eq!(cones.filter(|surface| matches!(surface, Surface::Cone { .. })).count(), 1);
}

/// A parabola through (0, 0) with the slope 0, y = x² / 40, up to x = 20, and the wall 30 mm high above it.
fn slide() -> Part {
    let points = vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(20.0, 10.0, 0.0)];
    let bow = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let bow = Segment { curve: Curve::Spline(bow.into()), start: 0.0, end: 1.0 };
    let border = outline(vec![bow, line(v(20.0, 10.0, 0.0), v(0.0, 10.0, 0.0)), line(v(0.0, 10.0, 0.0), Vec3::ZERO)]);
    sheet(&Part::prism(&[border], 0.0, 30.0), &[(10.0, 2.5, 15.0)])
}

#[test]
fn a_spline_wall() {
    let slide = slide();
    let along = |from: f64, to: f64| sum(from, to, |x| (1.0 + x * x / 400.0).sqrt());
    close(area(&slide), along(0.0, 20.0) * 30.0);
    // Upwards it goes on straight in any case
    for beyond in BOTH {
        close(area(&longer(&slide, |p| (p.z - 30.0).abs() < 1e-9, 4.0, beyond)), along(0.0, 20.0) * 34.0);
    }
    // To the side the parabola goes on as itself, and what is measured is the way on it
    let far = |p: Vec3| (p - v(20.0, 10.0, 15.0)).length() < 1e-9;
    let round = longer(&slide, far, 4.0, Beyond::Surface);
    close(area(&round), (along(0.0, 20.0) + 4.0) * 30.0);
    let on = |p: &Vec3| (p.y - p.x * p.x / 40.0).abs() < 0.003;
    assert!(round.body.mesh.points.iter().all(on));
    let straight = longer(&slide, far, 4.0, Beyond::Straight);
    close(area(&straight), (along(0.0, 20.0) + 4.0) * 30.0);
    let end = v(20.0, 10.0, 0.0) + v(1.0, 1.0, 0.0) * (4.0 * 0.5f64.sqrt());
    assert!(straight.body.mesh.points.iter().any(|p| (*p - end).length() < 1e-9));
}

#[test]
fn a_doubly_curved_border() {
    // A saddle whose borders are curves: the new border lies on the saddle, 2 mm from the old one
    let point = |i: usize, j: usize| {
        let (x, y) = (i as f64 * 10.0 - 10.0, j as f64 * 10.0 - 10.0);
        v(x, y, [5.0, -5.0, 5.0][i] - [5.0, -5.0, 5.0][j])
    };
    let net = SplineSurface {
        degree_u: 2,
        degree_v: 2,
        knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: (0..9).map(|k| point(k / 3, k % 3)).collect(),
        weights: Vec::new(),
    };
    let saddle = |p: &Vec3| (p.z - (p.x * p.x - p.y * p.y) / 20.0).abs();
    let mut shapes = Shapes::default();
    let body = whole(&mut shapes, net);
    let sheet = Part::new(shapes, body);
    let wide = longer(&sheet, |p| p.x > 9.9, 2.0, Beyond::Surface);
    assert!(wide.body.mesh.points.iter().all(|p| saddle(p) < 0.003));
    let old = &sheet.topology.edges[sheet.edges(|p| p.x > 9.9)[0] as usize].curve;
    let new = &wide.topology.edges[wide.edges(|p| p.x > 9.9)[0] as usize].curve;
    // The old border is a line of the surface itself. The new one is none: `topology` finds it in the mesh, up to 0.000004
    // mm beside the saddle
    let beside = |curve: &Segment, i: i32| {
        saddle(&curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 200.0))
    };
    for (curve, limit) in [(old, 1e-12), (new, 5e-6)] {
        let most = (0..=200).map(|i| beside(curve, i)).fold(0.0, f64::max);
        assert!(most < limit, "{most}");
    }
    for i in 1..20 {
        let place = new.curve.point(new.start + (new.end - new.start) * f64::from(i) / 20.0);
        // A bent way is a little longer than the straight one, by d³ / 24 r² at most, and r is above 10
        let straight = (old.curve.point(old.nearest(place)) - place).length();
        assert!((1.996..2.000001).contains(&straight), "{straight}");
    }
}

/// A spline surface with its four borders.
fn whole(shapes: &mut Shapes, net: SplineSurface) -> Body {
    let borders = [net.line_at_v(0.0), net.line_at_u(1.0), net.line_at_v(1.0), net.line_at_u(0.0)];
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| net.point(u, v));
    let ends = [[0, 1], [1, 2], [3, 2], [0, 3]];
    let edge = |(line, [start, end]): (Spline, [u32; 2])| {
        let curve = Segment { curve: Curve::Spline(line.into()), start: 0.0, end: 1.0 };
        body::exact::Edge { curve, start, end }
    };
    let side = |(edge, forward): (u32, bool)| body::exact::Side { edge, forward };
    let sides = [(0, true), (1, true), (2, false), (3, false)].map(side).to_vec();
    let exact = body::exact::Body {
        corners: corners.to_vec(),
        edges: borders.into_iter().zip(ends).map(edge).collect(),
        faces: vec![body::exact::Face {
            name: String::new(),
            color: None,
            surface: Surface::Spline(net.into()),
            flipped: false,
            loops: vec![body::exact::Loop::Edges(sides)],
        }],
        shells: vec![body::exact::Shell { closed: false, faces: vec![0] }],
        ..body::exact::Body::default()
    };
    body::faces::body(shapes, &exact).expect("a saddle")
}

#[test]
fn two_faces_with_an_edge_between_them() {
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let roof = sheet(&block, &[(0.0, 0.0, 20.0), (20.0, 0.0, 10.0)]);
    let end = |p: Vec3| p.y == 15.0;
    assert_eq!(roof.edges(end).len(), 2);
    for beyond in BOTH {
        let both = longer(&roof, end, 5.0, beyond);
        close(area(&both), (40.0 + 20.0) * 35.0);
        assert_eq!((both.topology.faces.len(), both.topology.edges.len()), (2, 7));
        // One of them alone leaves the other as it is
        close(area(&longer(&roof, |p| end(p) && p.z == 20.0, 5.0, beyond)), 40.0 * 35.0 + 20.0 * 30.0);
    }
    let between = roof.edges(|p| p.x == 20.0 && p.z == 20.0);
    let error = try_longer(&roof, &between, 5.0, Beyond::Surface).err().expect("no border");
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("between two faces"), "{}", error.text);
}

#[test]
fn two_walls_that_lean_until_they_meet() {
    // A channel 40 mm wide at the floor and 20 mm at the height 10: its walls lean by 45 degrees and meet at 20 mm
    let part = Part::prism(&[polygon(&[(0.0, 0.0), (40.0, 0.0), (30.0, 10.0), (10.0, 10.0)])], 0.0, 30.0);
    let channel = sheet(&part, &[(20.0, 0.0, 15.0), (35.0, 5.0, 15.0), (5.0, 5.0, 15.0)]);
    let (top, wall) = (|p: Vec3| p.y == 10.0, 200f64.sqrt());
    for distance in [5.0, wall - 1e-3] {
        let larger = longer(&channel, top, distance, Beyond::Surface);
        close(area(&larger), (40.0 + 2.0 * (wall + distance)) * 30.0);
    }
    for distance in [wall + 1e-3, 20.0] {
        for beyond in [Beyond::Surface, Beyond::Straight] {
            let text = refused(&channel, top, distance, beyond);
            assert!(text.contains("runs into itself, near (20, 20"), "{distance}: {text}");
        }
    }
}

#[test]
fn what_is_refused() {
    let plate = plate();
    let fault = |edges: &[u32], distance: f64| {
        try_longer(&plate, edges, distance, Beyond::Surface).err().expect("an error").fault
    };
    assert_eq!(fault(&[], 1.0), Fault::Argument);
    assert_eq!(fault(&[9], 1.0), Fault::Argument);
    for distance in [0.0, -1.0, 1e-4, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(&[0], distance), Fault::Refused);
    }
    let block = Part::prism(&[rectangle(40.0, 30.0)], 0.0, 20.0);
    let error = try_longer(&block, &[0], 1.0, Beyond::Surface).err().expect("a solid has no border");
    assert_eq!(error.fault, Fault::Refused);
}

/// The wall over the parabola y = x² / 40 from x = 0 to 20, 30 mm high, with nothing but its triangles: its edges are
/// found again on the surface, and run with the lines of it or against them. `turned` tells which way u and v go.
fn bow(turned: [bool; 2]) -> Part {
    let points = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(20.0, 10.0, 0.0)];
    let ends = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let line = Spline { degree: 2, knots: ends, points: points.to_vec(), weights: Vec::new() };
    let line = if turned[0] { line.reversed() } else { line };
    let up = v(0.0, 0.0, 30.0);
    let surface = if turned[1] {
        SplineSurface::extruded(&line.moved(&Matrix { origin: up, ..Matrix::IDENTITY }), -up)
    } else {
        SplineSurface::extruded(&line, up)
    };
    let ways = (surface.domain_u(), surface.domain_v());
    let surface = Surface::Spline(surface.into());
    let patch = surface.facets(ways.0, ways.1, 0.002, (&[], &[])).expect("triangles");
    let mesh = Mesh { surfaces: vec![0; patch.triangles.len()], points: patch.points, triangles: patch.triangles };
    Part::new(Shapes { surfaces: vec![surface], ..Shapes::default() }, Body { mesh, solid: false })
}

/// Length of the parabola from x = 0 to 20: with s = x / 20 it is 10 (s √(1 + s²) + asinh s) at s = 1.
fn along_the_bow() -> f64 {
    10.0 * (2.0f64.sqrt() + 1.0f64.asinh())
}

const TURNS: [[bool; 2]; 4] = [[false, false], [true, false], [false, true], [true, true]];

#[test]
fn a_sheet_whose_edges_run_against_their_curves() {
    for turned in TURNS {
        let sheet = bow(turned);
        for beyond in BOTH {
            // The parabolas go on beyond the upper end of the wall as they are
            close(area(&longer(&sheet, |p| (p.z - 30.0).abs() < 1e-9, 4.0, beyond)), along_the_bow() * 34.0);
            for x in [0.0, 20.0] {
                let more = longer(&sheet, |p| (p.x - x).abs() < 1e-9, 4.0, beyond);
                close(area(&more), (along_the_bow() + 4.0) * 30.0);
            }
        }
    }
}
