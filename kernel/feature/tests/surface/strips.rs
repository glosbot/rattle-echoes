// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::*;
use body::{Body, Shapes, Topology, topology};
use feature::surface::{Bend, Lean, Ruled, delete_faces, ruled, ruled_between, stitch, unstitch};
use feature::{End, cone, sphere};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::sync::Arc;

fn all(parts: &Topology, face: u32) -> Vec<u32> {
    (0..).zip(&parts.edges).filter(|(_, edge)| edge.faces.contains(&face)).map(|(i, _)| i).collect()
}

fn strips(shapes: &mut Shapes, sheet: &Body, lean: Lean, length: f64, bend: Bend) -> Result<Vec<Body>> {
    let parts = topology(shapes, sheet)?;
    ruled(shapes, sheet, &parts, &Ruled { face: 0, edges: &all(&parts, 0), lean, length, bend })
}

/// The strips and the face as one surface, which shows that they fit and that the front goes on.
#[track_caller]
fn fits(shapes: &mut Shapes, sheet: &Body, strips: &[Body]) {
    let mut bodies = vec![sheet];
    bodies.extend(strips);
    let made = stitch(shapes, &bodies, 1e-5, false).expect("they lie beside each other");
    assert_eq!(made.bodies.len(), 1);
    let sum: f64 = bodies.iter().map(|body| size(shapes, body).0.area).sum();
    near(size(shapes, &made.bodies[0]).0.area, sum, 1e-6 * sum);
    // The same sides look to the front as before: every edge is walked both ways without a turn
    let mut ways = std::collections::BTreeMap::new();
    for body in &bodies {
        for t in &body.mesh.triangles {
            let p = |i: usize| body.mesh.points[t[i % 3] as usize];
            for i in 0..3 {
                let key = |p: Vec3| [p.x, p.y, p.z].map(|x| (x * 1e4).round() as i64);
                let (a, b) = (key(p(i)), key(p(i + 1)));
                *ways.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
    }
    assert!(ways.values().all(|sum: &i32| sum.abs() < 2), "a strip looks to the other side");
}

#[test]
fn around_a_rectangle() {
    let mut shapes = Shapes::default();
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [8.0, 5.0]), &[]);
    let long = 26.0;
    // Four strips, and a quarter of a disc or a square at each corner
    let made = strips(&mut shapes, &sheet, Lean::Along, 2.0, Bend::Round).expect("round");
    assert_eq!(made.len(), 1);
    area(&shapes, &made[0], 2.0 * long + PI * 4.0);
    fits(&mut shapes, &sheet, &made);
    let made = strips(&mut shapes, &sheet, Lean::Along, 2.0, Bend::Sharp).expect("sharp");
    area(&shapes, &made[0], 2.0 * long + 16.0);
    assert_eq!(size(&shapes, &made[0]).1, 1);
    // A wall
    let made = strips(&mut shapes, &sheet, Lean::Square, 2.0, Bend::Round).expect("a wall");
    area(&shapes, &made[0], 2.0 * long);
    assert_eq!(size(&shapes, &made[0]).1, 4);
    near(size(&shapes, &made[0]).0.centre.z, 1.0, 1e-9);
    fits(&mut shapes, &sheet, &made);
    // Leaning outwards by 45 degrees: a cone at each corner, or trapezes
    let tilt = 0.5f64.sqrt();
    let made = strips(&mut shapes, &sheet, Lean::Angle(FRAC_PI_4), 2.0, Bend::Round).expect("cones");
    area(&shapes, &made[0], 2.0 * long + PI * 4.0 * tilt);
    assert_eq!(size(&shapes, &made[0]).1, 8);
    fits(&mut shapes, &sheet, &made);
    let made = strips(&mut shapes, &sheet, Lean::Angle(-FRAC_PI_4), 2.0, Bend::Sharp).expect("trapezes");
    area(&shapes, &made[0], 2.0 * long + 16.0 * tilt);
    near(size(&shapes, &made[0]).0.low.z, -2.0 * tilt, 1e-9);
    fits(&mut shapes, &sheet, &made);
    // Back over the face: only as far as something is left
    let made = strips(&mut shapes, &sheet, Lean::Angle(PI * 0.75), 2.0, Bend::Round).expect("a roof");
    area(&shapes, &made[0], 2.0 * long - 16.0 * tilt);
    refused(strips(&mut shapes, &sheet, Lean::Angle(PI * 0.75), 4.0, Bend::Round), "take away all");
}

#[test]
fn around_round_borders() {
    let mut shapes = Shapes::default();
    let ring = flat(&mut shapes, Frame::WORLD, &circle([0.0, 0.0], 6.0), &[circle([1.0, 0.0], 3.0)]);
    // Outwards from 6 to 7, inwards from 3 to 2
    let made = strips(&mut shapes, &ring, Lean::Along, 1.0, Bend::Round).expect("two rings");
    assert_eq!(made.len(), 2);
    let areas = made.iter().map(|body| size(&shapes, body).0.area).sum();
    near(areas, PI * (49.0 - 36.0 + 9.0 - 4.0), 1e-6);
    fits(&mut shapes, &ring, &made);
    let made = strips(&mut shapes, &ring, Lean::Square, 1.0, Bend::Round).expect("two tubes");
    near(made.iter().map(|body| size(&shapes, body).0.area).sum(), TAU * 9.0, 1e-6);
    fits(&mut shapes, &ring, &made);
    let made = strips(&mut shapes, &ring, Lean::Angle(FRAC_PI_4), 1.0, Bend::Round).expect("two cones");
    let tilt = 0.5f64.sqrt();
    near(made.iter().map(|body| size(&shapes, body).0.area).sum(), PI * (12.0 + tilt + 6.0 - tilt), 1e-6);
    fits(&mut shapes, &ring, &made);
    // As far as the middle of the hole, as a disc and as a whole cone, and too far
    let parts = topology(&shapes, &ring).expect("borders");
    let hole = (0..2).find(|i| (parts.edges[*i as usize].length - TAU * 3.0).abs() < 1e-6).expect("the hole");
    let into = |shapes: &mut Shapes, lean: Lean, length: f64| {
        ruled(shapes, &ring, &parts, &Ruled { face: 0, edges: &[hole], lean, length, bend: Bend::Round })
    };
    let disc = into(&mut shapes, Lean::Along, 3.0).expect("a disc");
    area(&shapes, &disc[0], PI * 9.0);
    let hat = into(&mut shapes, Lean::Angle(FRAC_PI_4), 3.0 / tilt).expect("a hat");
    area(&shapes, &hat[0], PI * 9.0 / tilt);
    refused(into(&mut shapes, Lean::Along, 3.5), "too wide");
}

#[test]
fn beside_bent_faces() {
    let mut shapes = Shapes::default();
    // The rim of a tube goes on as a tube, and stands off as a ring
    let tube = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, false);
    let made = strips(&mut shapes, &tube, Lean::Along, 2.0, Bend::Round).expect("two tubes");
    near(made.iter().map(|body| size(&shapes, body).0.area).sum(), TAU * 5.0 * 4.0, 1e-6);
    fits(&mut shapes, &tube, &made);
    let made = strips(&mut shapes, &tube, Lean::Square, 2.0, Bend::Round).expect("two rings");
    near(made.iter().map(|body| size(&shapes, body).0.area).sum(), 2.0 * PI * (49.0 - 25.0), 1e-6);
    fits(&mut shapes, &tube, &made);
    // Half a ball: the lines that go on from it stand upright, the square ones lie flat
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let parts = topology(&shapes, &ball).expect("a ball");
    let ball = unstitch(&mut shapes, &ball, &parts, &[]).expect("its skin").remove(0);
    let place = level(3.0);
    let cap = feature::surface::trim(
        &mut shapes,
        &ball,
        &[feature::surface::Cutter::Plane(&place)],
        &feature::surface::Keep::Front,
    )
    .expect("a cap");
    // At the height 3 the lines fall with the slope 3 : 4
    let made = strips(&mut shapes, &cap, Lean::Along, 5.0, Bend::Round).expect("a hat");
    area(&shapes, &made[0], PI * (4.0 + 7.0) * 5.0);
    near(size(&shapes, &made[0]).0.low.z, -1.0, 1e-9);
    fits(&mut shapes, &cap, &made);
}

/// A piece of a tube behind a slanted cut: its border is an ellipse whose lines lean another way at every point.
#[test]
fn along_an_ellipse() {
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 20.0, false);
    let slope = plane(at(0.0, 0.0, 10.0), at(1.0, 0.0, 1.0));
    let low = feature::surface::trim(
        &mut shapes,
        &tube,
        &[feature::surface::Cutter::Plane(&slope)],
        &feature::surface::Keep::Back,
    )
    .expect("the lower part");
    let parts = topology(&shapes, &low).expect("borders");
    let cut = (0..).zip(&parts.edges).find(|(_, edge)| edge.length > TAU * 5.0 + 1.0).expect("the ellipse").0;
    let strip = |shapes: &mut Shapes, lean: Lean| {
        ruled(shapes, &low, &parts, &Ruled { face: 0, edges: &[cut], lean, length: 2.0, bend: Bend::Round })
    };
    // Square to the tube: with z = 10 - 5 cos t the lines have the length 2, and the height is not touched
    let steps = 4000;
    let mean =
        |f: &dyn Fn(f64) -> f64| (0..steps).map(|i| f(TAU * i as f64 / steps as f64)).sum::<f64>() * TAU / steps as f64;
    let inner = |t: f64| {
        // The edge (5 cos t, 5 sin t, 10 - 5 cos t) and the line (cos t, sin t, 0) at the distance v
        let mut sum = 0.0;
        for (v, w) in [(1.0 - 0.6f64.sqrt(), 5.0 / 9.0), (1.0, 8.0 / 9.0), (1.0 + 0.6f64.sqrt(), 5.0 / 9.0)] {
            sum += w * (5.0 + v).hypot(5.0 * t.sin());
        }
        sum
    };
    let made = strip(&mut shapes, Lean::Square).expect("a collar");
    near(size(&shapes, &made[0]).0.area, mean(&inner), 1e-4);
    fits(&mut shapes, &low, &made);
    // In a direction it is exact: the shadow of the ellipse along z is the circle
    let made = strip(&mut shapes, Lean::Direction(Vec3::Z)).expect("a tube");
    area(&shapes, &made[0], TAU * 5.0 * 2.0);
    let made = strip(&mut shapes, Lean::Along).expect("a rim");
    fits(&mut shapes, &low, &made);
    refused(strip(&mut shapes, Lean::Direction(Vec3::Y)), "along the edge");
}

#[test]
fn between_two_curves() {
    let mut shapes = Shapes::default();
    let saddle = ruled_between(
        &mut shapes,
        &line(at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0)),
        &line(at(0.0, 4.0, 0.0), at(4.0, 4.0, 4.0)),
    )
    .expect("a saddle");
    // z = x y / 4 over a square of 4: the integral of sqrt(1 + (x² + y²) / 16)
    let steps = 400;
    let step = 4.0 / steps as f64;
    let sum: f64 = (0..steps * steps)
        .map(|i| [(i % steps) as f64 + 0.5, (i / steps) as f64 + 0.5].map(|x| x * step))
        .map(|[x, y]| (1.0 + (x * x + y * y) / 16.0).sqrt() * step * step)
        .sum();
    near(size(&shapes, &saddle).0.area, sum, 1e-4);
    let ring = |z: f64, radius: f64| circle_at(level(z), radius);
    let tube = ruled_between(&mut shapes, &ring(0.0, 3.0), &ring(4.0, 3.0)).expect("a tube");
    area(&shapes, &tube, TAU * 12.0);
    let cup = ruled_between(&mut shapes, &ring(0.0, 3.0), &ring(4.0, 6.0)).expect("a cup");
    area(&shapes, &cup, PI * 9.0 * 5.0);
    assert!(matches!(shapes.surfaces[cup.mesh.surfaces[0] as usize], Surface::Cone { .. }));
    let disc = ruled_between(&mut shapes, &ring(1.0, 3.0), &ring(1.0, 6.0)).expect("a ring");
    area(&shapes, &disc, PI * 27.0);
    // Refused
    let a = line(at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0));
    let b = line(at(4.0, 3.0, 0.0), at(0.0, 3.0, 0.0));
    refused(ruled_between(&mut shapes, &a, &b), "against each other");
    refused(ruled_between(&mut shapes, &a, &ring(3.0, 1.0)), "closed");
    refused(ruled_between(&mut shapes, &a, &line(at(0.0, 0.0, 0.0), at(4.0, 3.0, 0.0))), "touch");
}

fn circle_at(frame: Frame, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
}

#[test]
fn free_curves_and_what_is_refused() {
    let mut shapes = Shapes::default();
    // Under a wave: outwards the strip is nearly as wide as its narrowest bend allows
    let points = [at(0.0, 5.0, 0.0), at(3.0, 6.0, 0.0), at(6.0, 4.0, 0.0), at(9.0, 5.0, 0.0)];
    let wave = Spline::through(&points, None, None).expect("a wave");
    let (start, end) = wave.domain();
    let mut outline = lines(&[[9.0, 5.0], [9.0, 0.0], [0.0, 0.0], [0.0, 5.0]], false);
    let top = Segment { curve: Curve::Spline(Arc::new(wave)), start, end };
    outline.push((7, top.clone()));
    let sheet = flat(&mut shapes, Frame::WORLD, &outline, &[]);
    let parts = topology(&shapes, &sheet).expect("borders");
    let edge = (0..).zip(&parts.edges).find(|(_, edge)| matches!(edge.curve.curve, Curve::Spline(_))).expect("it").0;
    let mut strip = |lean: Lean, length: f64, edges: &[u32], bend: Bend| {
        let made = ruled(&mut shapes, &sheet, &parts, &Ruled { face: 0, edges, lean, length, bend })?;
        Ok(size(&shapes, &made[0]).0.area)
    };
    // An offset by d of an open curve covers its length times d and half its turn times d²
    let long = parts.edges[edge as usize].length;
    let way = |t: f64| top.curve.tangent(t).expect("a way");
    let turn = way(end).y.atan2(way(end).x) - way(start).y.atan2(way(start).x);
    let covered = strip(Lean::Along, 0.5, &[edge], Bend::Round).expect("a border");
    near(covered, 0.5 * long - turn * 0.125, 1e-5);
    let wall = strip(Lean::Square, 2.0, &[edge], Bend::Round).expect("a wall");
    near(wall, 2.0 * long, 1e-5);
    refused(strip(Lean::Along, 40.0, &[edge], Bend::Round), "folds");
    let whole: Vec<u32> = all(&parts, 0);
    let around = strip(Lean::Along, 0.5, &whole, Bend::Round).expect("all around");
    near(around, 0.5 * (long + 19.0) + PI * 0.25, 1e-5);
    let error = strip(Lean::Along, 0.5, &whole, Bend::Sharp).expect_err("a sharp corner beside a wave");
    assert_eq!(error.fault, Fault::Missing);
    refused(strip(Lean::Along, 0.0, &whole, Bend::Round), "length");
    refused(strip(Lean::Along, 1.0, &[], Bend::Round), "no edge");
    refused(strip(Lean::Along, 1.0, &[99], Bend::Round), "no border");
    refused(strip(Lean::Direction(Vec3::ZERO), 1.0, &whole, Bend::Round), "direction");
    refused(strip(Lean::Angle(4.0), 1.0, &whole, Bend::Round), "angle");
}

/// A face that looks against the normal of its surface, taken out of a solid.
#[test]
fn from_the_faces_of_a_solid() {
    let mut shapes = Shapes::default();
    let end = |radius: f64, z: f64| End { centre: at(0.0, 0.0, z), radius };
    let solid = cone(&mut shapes, end(6.0, 0.0), end(3.0, 4.0)).expect("a cone");
    let parts = topology(&shapes, &solid).expect("faces");
    for face in 0..3 {
        let others: Vec<u32> = (0..3).filter(|other| *other != face).collect();
        let sheet = delete_faces(&mut shapes, &solid, &parts, &others).expect("one face");
        for lean in [Lean::Along, Lean::Square, Lean::Angle(-FRAC_PI_2), Lean::Angle(1.0)] {
            let made = strips(&mut shapes, &sheet, lean, 1.0, Bend::Round).expect("strips");
            fits(&mut shapes, &sheet, &made);
        }
    }
}
