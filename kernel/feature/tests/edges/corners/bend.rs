// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings with the bend of their neighbours. Their cross-section is the curve of degree 5 with the points
//! A, A + a (X - A), A + 2a (X - A), and the same from B: volumes are integrals over it, worked out here from Bernstein's
//! polynomials. That the bend agrees is read from the second derivatives of the surfaces on both sides of an edge.

use crate::parts::*;
use body::Shapes;
use feature::{Radius, Rounding, chosen, fillet};
use geom::{Curve, Segment, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

fn smooth(part: &mut Part, edges: Vec<u32>, radius: f64) -> Result<Part> {
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: true };
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding], true)?;
    Ok(Part::new(part.shapes.clone(), body))
}

/// What the rounding takes from an edge where the faces stand at this angle: the area, and how far the middle of this
/// area lies from the edge along each of both faces (as shares of oblique axes).
fn section(degrees: f64, radius: f64) -> (f64, f64) {
    let angle = degrees.to_radians();
    let length = radius / (angle / 2.0).tan();
    let a = 42.0 / (81.0 + (1024.0 + 1512.0 / (angle / 2.0).tan().powi(2)).sqrt());
    // One coordinate along the curve is f(t), the other f(1 - t).
    let points = [1.0, 1.0 - a, 1.0 - 2.0 * a, 0.0, 0.0, 0.0];
    let times = [1.0, 5.0, 10.0, 10.0, 5.0, 1.0];
    let f =
        |t: f64| (0..6).map(|i| times[i] * points[i] * t.powi(i as i32) * (1.0 - t).powi(5 - i as i32)).sum::<f64>();
    // Simpson's rule for the area below the curve and its moment
    let steps = 2000;
    let (mut area, mut moment) = (0.0, 0.0);
    for k in 0..steps {
        let (from, to) = (f64::from(k) / f64::from(steps), f64::from(k + 1) / f64::from(steps));
        let (low, high) = (f(from), f(to));
        let middle = f((from + to) / 2.0);
        let across = [from, (from + to) / 2.0, to].map(|t| f(1.0 - t));
        let step = low - high;
        area += step * (across[0] + 4.0 * across[1] + across[2]) / 6.0;
        moment += step * (across[0] * low + 4.0 * across[1] * middle + across[2] * high) / 6.0;
    }
    (area * length * length * angle.sin(), moment / area * length)
}

/// How a surface bends beside a place in a direction, seen along the normal out of the body.
fn bend(surface: &Surface, reversed: bool, p: Vec3, along: Vec3) -> (Vec3, f64) {
    let foot = surface.nearest(p);
    assert!(foot.distance.abs() < 1e-4, "{} mm beside the surface", foot.distance);
    let all = surface.derivatives(foot.u, foot.v);
    let up = all.u.cross(all.v);
    let normal = up.unit().expect("a normal");
    let across = normal.cross(along).unit().expect("a direction");
    let whole = up.dot(normal);
    let (a, b) = (across.cross(all.v).dot(normal) / whole, all.u.cross(across).dot(normal) / whole);
    let bend = (all.uu * (a * a) + all.uv * (2.0 * a * b) + all.vv * (b * b)).dot(normal);
    if reversed { (-normal, -bend) } else { (normal, bend) }
}

/// Along all edges where a face of a rounding goes on into another face without a kink, both bend alike. Returns how many
/// edges these are.
#[track_caller]
fn bends_alike(part: &Part) -> usize {
    let mut beside = vec![Vec::new(); part.topology.edges.len()];
    for face in &part.topology.faces {
        for (edge, _) in face.loops.iter().flat_map(|around| &around.edges) {
            beside[*edge as usize].push(face);
        }
    }
    let mut found = 0;
    for (edge, faces) in part.topology.edges.iter().zip(&beside) {
        let [one, other] = faces[..] else { continue };
        let mut smooth = true;
        let mut most = 0.0f64;
        for step in 1..10 {
            let share = f64::from(step) / 10.0;
            let [p, along, _] =
                edge.curve.curve.derivatives(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
            let looks =
                [one, other].map(|face| bend(&part.shapes.surfaces[face.surface as usize], face.reversed, p, along));
            smooth &= looks[0].0.cross(looks[1].0).length() < 1e-4;
            most = most.max((looks[0].1 - looks[1].1).abs());
        }
        if smooth {
            assert!(most < 1e-4, "the bends differ by {most} 1/mm at {:?}", edge.curve);
            found += 1;
        }
    }
    found
}

/// One edge at each of these angles, outer and inner.
#[test]
fn smooth_edges_at_many_angles() {
    for degrees in [30.0f64, 60.0, 90.0, 120.0, 160.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let radius = 0.8 * (degrees / 90.0).min(1.0);
        let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0 * cos, 20.0 * sin)])], 0.0, 7.0);
        let edge = part.edges(|p| p.x.abs() < 1e-9 && p.y.abs() < 1e-9);
        let before = part.volume();
        let done = smooth(&mut part, edge, radius).expect("a rounding");
        let (area, _) = section(degrees, radius);
        assert!((before - done.volume() - 7.0 * area).abs() < 1e-6, "{degrees}: {}", before - done.volume());
        assert_eq!(bends_alike(&done), 2);
        done.lies_on_its_surfaces();

        let notch = [(0.0, 0.0), (20.0 * cos, 20.0 * sin), (-40.0, 40.0), (-40.0, -30.0), (20.0, -30.0), (20.0, 0.0)];
        let mut part = Part::prism(&[polygon(&notch)], 0.0, 7.0);
        let edge = part.edges(|p| p.x.abs() < 1e-9 && p.y.abs() < 1e-9);
        let before = part.volume();
        let done = smooth(&mut part, edge, radius).expect("a rounding");
        assert!((done.volume() - before - 7.0 * area).abs() < 1e-6, "{degrees}: {}", done.volume() - before);
        assert_eq!(bends_alike(&done), 2);
    }
}

/// Across the rounding the bend grows from 0 to the middle and falls to 0, without a dip.
#[test]
fn the_bend_has_one_top() {
    for degrees in [30.0f64, 60.0, 90.0, 120.0, 160.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0 * cos, 20.0 * sin)])], 0.0, 7.0);
        let edge = part.edges(|p| p.x.abs() < 1e-9 && p.y.abs() < 1e-9);
        let done = smooth(&mut part, edge, 0.5).expect("a rounding");
        let spline = |surface: &Surface| match surface {
            Surface::Spline(spline) => Some(spline.line_at_v(0.5)),
            _ => None,
        };
        let line = done.topology.faces.iter().find_map(|face| spline(&done.shapes.surfaces[face.surface as usize]));
        let line = line.expect("the rounding");
        let bend = |k: i32| {
            let [_, way, turn] = line.derivatives(f64::from(k) / 100.0);
            way.cross(turn).length() / way.length().powi(3)
        };
        assert!(bend(0) < 1e-9 && bend(100) < 1e-9);
        assert!((0..50).all(|k| bend(k) <= bend(k + 1) + 1e-7), "{degrees}");
        assert!((50..100).all(|k| bend(k) >= bend(k + 1) - 1e-7), "{degrees}");
        assert!(bend(50) * 0.5 > 1.2 && bend(50) * 0.5 < 1.25, "{degrees}: {}", bend(50));
    }
}

/// Around an axis the middle of the cross-section goes the way around (Pappus).
#[test]
fn smooth_rims_of_a_pin_and_a_hole() {
    for radius in [0.5, 2.0, 4.0] {
        let (area, middle) = section(90.0, radius);
        let mut pin = Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 12.0);
        let rim = pin.edges(|p| p.z > 11.0);
        let done = smooth(&mut pin, rim, radius).expect("a rounding");
        close(done.volume(), PI * 100.0 * 12.0 - area * TAU * (10.0 - middle));
        assert_eq!(bends_alike(&done), 2);

        let mut plate = Part::prism(&[rectangle(40.0, 40.0), hole(circle(0.0, 0.0, 10.0))], 0.0, 12.0);
        let rim = plate.edges(|p| p.z > 11.0 && p.x.hypot(p.y) < 11.0);
        let before = plate.volume();
        let done = smooth(&mut plate, rim, radius).expect("a rounding");
        close(before - done.volume(), area * TAU * (10.0 + middle));
        assert_eq!(bends_alike(&done), 2);
    }
}

/// The foot of a pin on a plate, an inner edge.
#[test]
fn a_smooth_foot() {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 40.0)], 0.0, 5.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, 6.0)], 4.0, 20.0);
    let body = body::join(&shapes, &[&plate, &pin]).expect("one body");
    let mut part = Part::new(shapes, body);
    let foot = part.edges(|p| (p.z - 5.0).abs() < 1e-9 && p.x.hypot(p.y) < 7.0);
    let before = part.volume();
    let done = smooth(&mut part, foot, 3.0).expect("a rounding");
    let (area, middle) = section(90.0, 3.0);
    close(done.volume() - before, area * TAU * (6.0 + middle));
    assert_eq!(bends_alike(&done), 2);
    done.lies_on_its_surfaces();
}

/// Lines and arcs that go on into each other, and an end in a slanted wall.
#[test]
fn a_smooth_chain() {
    let mut plate = Part::prism(&[rounded(30.0, 20.0, 5.0)], 0.0, 8.0);
    let rim = plate.edges(|p| p.z > 7.0);
    assert_eq!(rim.len(), 8);
    let before = plate.volume();
    let done = smooth(&mut plate, rim, 2.0).expect("a rounding");
    let (area, middle) = section(90.0, 2.0);
    close(before - done.volume(), area * (2.0 * (20.0 + 10.0) + TAU * (5.0 - middle)));
    // Two contacts for each edge; where line and arc meet, the walls beside them do not bend alike
    assert_eq!(done.topology.faces.len(), 6 + 4 + 8);

    let mut wedge = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (14.0, 12.0), (0.0, 12.0)])], 0.0, 6.0);
    let edge = wedge.edges(|p| p.y == 0.0 && p.z == 6.0);
    let before = wedge.volume();
    let done = smooth(&mut wedge, edge, 2.0).expect("a rounding");
    close(before - done.volume(), area * (20.0 - middle * 0.5));
    assert_eq!(bends_alike(&done), 2);
}

/// Beside round walls the bend is that of the wall: the upright edges of half a cylinder.
#[test]
fn smooth_beside_round_walls() {
    let mut part = Part::prism(&[half(10.0)], 0.0, 12.0);
    let edges = part.edges(|p| p.y.abs() < 1e-9 && p.x.abs() > 9.0);
    assert_eq!(edges.len(), 2);
    for radius in [0.5, 1.5, 3.0] {
        let done = smooth(&mut part, edges.clone(), radius).expect("a rounding");
        assert_eq!(bends_alike(&done), 4, "{radius}");
        done.lies_on_its_surfaces();
        assert!(done.volume() < part.volume());
    }
}

/// Where three meet, a soft corner: it has the tangent planes around it, not the bend.
#[test]
fn smooth_edges_all_around_a_block() {
    let mut part = Part::prism(&[rectangle(20.0, 18.0)], 0.0, 16.0);
    let all = part.edges(|_| true);
    let done = smooth(&mut part, all, 2.0).expect("roundings");
    assert_eq!(done.topology.faces.len(), 6 + 12 + 8);
    assert_eq!(long_borders(&done), 24);
}

/// The long borders between the roundings and the flat faces.
fn long_borders(part: &Part) -> usize {
    let long = |curve: &Segment| matches!(curve.curve, Curve::Line { .. }) && (curve.end - curve.start).abs() > 7.0;
    part.topology.edges.iter().filter(|edge| long(&edge.curve)).count()
}

/// A rounding with the bend and one without on edges that go on into each other: both end flat there.
#[test]
fn smooth_beside_an_ordinary_one() {
    let mut plate = Part::prism(&[rounded(30.0, 20.0, 5.0)], 0.0, 8.0);
    let straight = plate.edges(|p| p.z > 7.0 && p.y == 10.0);
    let turn = plate.edges(|p| p.z > 7.0 && p.x > 10.0 && p.x < 15.0 && p.y > 5.0 && p.y < 10.0);
    assert_eq!((straight.len(), turn.len()), (1, 1));
    let one = |edges: Vec<u32>, smooth: bool| Rounding { edges, radius: Radius::Constant(2.0), smooth };
    let before = plate.volume();
    let roundings = [one(straight, true), one(turn, false)];
    let body = fillet(&mut plate.shapes, &plate.body, &plate.topology, &roundings, true).expect("roundings");
    let done = Part::new(plate.shapes.clone(), body);
    let (area, _) = section(90.0, 2.0);
    let quarter = std::f64::consts::FRAC_PI_4;
    let middle = 2.0 * (5.0 / 6.0 - quarter) / (1.0 - quarter);
    let arc = (1.0 - quarter) * 4.0 * PI / 2.0 * (5.0 - middle);
    close(before - done.volume(), 20.0 * area + arc);
}

#[test]
fn refused_smooth_roundings() {
    let mut part = Part::prism(&[rectangle(20.0, 18.0)], 0.0, 6.0);
    let edge = part.edges(|p| p.z == 6.0 && p.y == 9.0);
    let mut fault = |radius: f64| smooth(&mut part, edge.clone(), radius).err().map(|error| error.fault);
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, 6.1, 30.0] {
        assert_eq!(fault(radius), Some(Fault::Refused), "{radius}");
    }
    assert_eq!(fault(5.9), None);
    // The rule is told
    let rounding = [Rounding { edges: edge.clone(), radius: Radius::Constant(1.0), smooth: true }];
    assert_eq!(chosen(&part.shapes, &part.topology, &rounding).expect("rules").len(), 1);
    // Up to the axis
    let mut pin = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, 12.0);
    let rim = pin.edges(|p| p.z > 11.0);
    assert!(smooth(&mut pin, rim.clone(), 4.9).is_ok());
    assert!(smooth(&mut pin, rim, 5.0).is_err_and(|error| error.fault == Fault::Missing));
}

/// The corners between smooth roundings lie on the contacts. With the third power of the distance as their height above
/// the wall, they once came out up to 0.0021 mm beside it, or twice.
#[test]
fn corners_lie_on_the_contacts() {
    let (x, y, turn, high) = (24.0, 85.0, 16.0, 16.0);
    let mut part = Part::prism(&[rounded(2.0 * x, 2.0 * y, turn)], 0.0, high);
    let rim = part.edges(|p| p.z > high - 1e-6);
    for r in [2.0, 3.3, 5.0, 6.5] {
        let done = smooth(&mut part, rim.clone(), r).expect("a rounding");
        assert_eq!(done.topology.corners.len(), 24);
        for p in &done.topology.corners {
            let inside = if p.z == high { r } else { 0.0 };
            assert!(p.z == 0.0 || p.z == high || (p.z - high + r).abs() < 1e-9, "{r}: {p:?}");
            let one = (p.x.abs() - x + inside).hypot(p.y.abs() - y + turn);
            let other = (p.x.abs() - x + turn).hypot(p.y.abs() - y + inside);
            assert!(one.min(other) < 1e-9, "{r}: {p:?}");
        }
        // This takes long, so it is done for one of them
        if r == 2.0 {
            done.lies_on_its_surfaces();
        }
    }
}
