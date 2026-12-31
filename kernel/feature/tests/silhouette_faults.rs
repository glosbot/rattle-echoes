// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faults that designs of silhouettes and shadows met, each with its smallest input.
//!
//! The expected areas of shadows are those of the triangles of the body thrown onto the plane and added up line by line,
//! which needs nothing that finds silhouettes. Volumes and areas of whole bodies are from formulas, or are what
//! OpenCascade measures in the STEP file.

use area2d::Area;
use body::{Body, Look, Shapes, cut, join, measure, shadow, silhouette, topology};
use feature::{
    Axis, End, Extrude, PathCorners, Pipe, PipeSection, Revolve, cone, extrude, pipe, revolve, sphere, torus,
};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}
fn line(a: Vec3, b: Vec3) -> Segment {
    let w = b - a;
    Segment { curve: Curve::Line { origin: a, direction: w.unit().unwrap() }, start: 0.0, end: w.length() }
}
fn arc(c: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: c, ..Frame::WORLD }, radius }, start, end }
}
fn border(p: impl IntoIterator<Item = Segment>) -> Border {
    (0..).zip(p).collect()
}
fn spline(points: &[Vec3]) -> Segment {
    let s = Spline::through(points, None, None).unwrap();
    let (start, end) = s.domain();
    Segment { curve: Curve::Spline(Arc::new(s)), start, end }
}
fn rod(s: &mut Shapes, a: Vec3, b: Vec3, r: f64) -> Result<Body> {
    cone(s, End { centre: a, radius: r }, End { centre: b, radius: r })
}
fn turned(s: &mut Shapes, outline: Border) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(s, &Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}
fn tube(s: &mut Shapes, path: &Segment, size: f64) -> Result<Body> {
    pipe(
        s,
        &Pipe {
            path: std::slice::from_ref(path),
            section: PipeSection::Round,
            size,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        },
    )
}
fn all_join(s: &mut Shapes, all: &[Body]) -> Result<Body> {
    join(s, &all.iter().collect::<Vec<_>>())
}
fn joined_vase(s: &mut Shapes, pipes: bool) -> Result<Body> {
    let p = [at(20.0, 0.0), at(30.0, 27.0), at(21.6, 55.0), at(12.0, 79.0), at(19.0, 100.0)];
    let outline =
        border([line(at(0.0, 0.0), p[0]), spline(&p), line(p[4], at(0.0, 100.0)), line(at(0.0, 100.0), at(0.0, 0.0))]);
    let body = turned(s, outline)?;
    let mouth = rod(s, Vec3::Z * 86.0, Vec3::Z * 110.0, 11.0)?;
    let body = cut(s, &body, &[&mouth])?;
    if !pipes {
        return Ok(body);
    }
    let mut all = vec![body];
    for side in [1.0, -1.0] {
        let q: Vec<Vec3> = [(9.0, 81.0), (27.0, 83.0), (34.0, 70.0), (16.5, 54.0)]
            .iter()
            .map(|&(x, z)| Vec3::new(side * x, 0.0, z))
            .collect();
        all.push(tube(s, &spline(&q), 6.0)?);
    }
    all_join(s, &all)
}
fn centre(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (u, v) = (b - a, c - a);
    let twice = 2.0 * (u.x * v.y - u.y * v.x);
    let (uu, vv) = (u.dot(u), v.dot(v));
    a + Vec3::new((v.y * uu - u.y * vv) / twice, (u.x * vv - v.x * uu) / twice, 0.0)
}
fn vase(shapes: &mut Shapes, radius: f64) -> Result<Body> {
    let round = at(4.0, radius - 2.0);
    let on_round = |a: f64| round + at(a.cos(), a.sin()) * radius;
    let foot = at(4.0 + (radius * radius - round.y * round.y).sqrt(), 0.0);
    let (shoulder, lip) = (on_round(55.0_f64.to_radians()), at(19.0, 100.0));
    let neck = centre(shoulder, at(12.0, 80.0), lip);
    let angle = |m: Vec3, p: Vec3| (p.y - m.y).atan2(p.x - m.x);
    let hollow = angle(neck, shoulder);
    let mut up = angle(neck, lip);
    if up > hollow {
        up -= TAU;
    }
    let outline = border([
        line(at(0.0, 0.0), foot),
        arc(round, radius, angle(round, foot), angle(round, shoulder)),
        arc(neck, (shoulder - neck).length(), hollow, up),
        line(lip, at(0.0, 100.0)),
        line(at(0.0, 100.0), at(0.0, 0.0)),
    ]);
    let body = turned(shapes, outline)?;
    let mouth = rod(shapes, Vec3::new(0.0, 0.0, 86.0), Vec3::new(0.0, 0.0, 110.0), 11.0)?;
    let body = cut(shapes, &body, &[&mouth])?;
    let mut all = vec![body];
    for side in [-1.0, 1.0] {
        let frame = Frame {
            origin: Vec3::new(side * 18.0, 0.0, 67.0),
            x: Vec3::X * side,
            y: Vec3::Z,
            z: Vec3::X.cross(Vec3::Z) * side,
        };
        let way = Segment {
            curve: Curve::Circle { frame, radius: 16.0 },
            start: -118.0_f64.to_radians(),
            end: 125.0_f64.to_radians(),
        };
        all.push(tube(shapes, &way, 6.0)?);
    }
    all_join(shapes, &all)
}
fn spoked(s: &mut Shapes, end: f64, flat: Option<bool>) -> Result<Body> {
    let middle = Vec3::Z * 52.8;
    let axis = Axis { origin: middle, direction: Vec3::Y };
    let mut all = vec![torus(s, &axis, 46.0, 6.0)?, rod(s, middle - Vec3::Y * 10.0, middle + Vec3::Y * 8.0, 13.0)?];
    for k in 0..5 {
        let angle = TAU * (f64::from(k) + 0.25) / 5.0;
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        all.push(match flat {
            None => rod(s, middle + way * 9.0, middle + way * end, 4.0)?,
            Some(wide) => {
                let (w, h) = if wide { (4.0, 3.2) } else { (3.2, 4.0) };
                let r = 3.0;
                let q = FRAC_PI_2;
                let o = border([
                    line(at(-w + r, -h), at(w - r, -h)),
                    arc(at(w - r, -h + r), r, -q, 0.0),
                    line(at(w, -h + r), at(w, h - r)),
                    arc(at(w - r, h - r), r, 0.0, q),
                    line(at(w - r, h), at(-w + r, h)),
                    arc(at(-w + r, h - r), r, q, 2.0 * q),
                    line(at(-w, h - r), at(-w, -h + r)),
                    arc(at(-w + r, -h + r), r, 2.0 * q, 3.0 * q),
                ]);
                let y = Vec3::Y;
                let x = y.cross(way);
                let place = Frame { origin: middle + way * 9.0, x, y, z: x.cross(y) };
                extrude(s, &Extrude { place, borders: &[o], start: 0.0, end: end - 9.0, taper: [0.0; 2], solid: true })?
            }
        });
    }
    all_join(s, &all)
}

/// The area that the triangles of a body cover where `thrown` puts their corners, along 6000 lines.
fn covered(body: &Body, thrown: impl Fn(Vec3) -> [f64; 2]) -> f64 {
    let points: Vec<[f64; 2]> = body.mesh.points.iter().map(|&p| thrown(p)).collect();
    let low = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let lines = 6000;
    let height = (high - low) / f64::from(lines);
    let mut across = vec![Vec::new(); lines as usize];
    for triangle in &body.mesh.triangles {
        let corners = triangle.map(|corner| points[corner as usize]);
        let [a, b, c] = corners.map(|p| (p[1] - low) / height - 0.5);
        let (first, last) = (a.min(b).min(c).ceil().max(0.0) as usize, a.max(b).max(c).floor());
        for number in first..=(last.min(f64::from(lines - 1)) as usize) {
            let y = low + (number as f64 + 0.5) * height;
            let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
            for i in 0..3 {
                let (p, q) = (corners[i], corners[(i + 1) % 3]);
                if (p[1] - y) * (q[1] - y) <= 0.0 && p[1] != q[1] {
                    let x = p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]);
                    (from, to) = (from.min(x), to.max(x));
                }
            }
            if from < to {
                across[number].push((from, to));
            }
        }
    }
    let mut sum = 0.0;
    for spans in &mut across {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = f64::NEG_INFINITY;
        for &(from, to) in spans.iter() {
            sum += (to - from.max(end)).max(0.0);
            end = end.max(to);
        }
    }
    sum * height
}

/// The shadow has the area that the triangles cover, and this many holes. It is raised to a plate with its volume.
fn shadow_is_right(shapes: &mut Shapes, body: &Body, look: Look, place: Frame, holes: usize) {
    let parts = topology(shapes, body).unwrap();
    let areas: Vec<Area> = shadow(shapes, body, &parts, look, &place).unwrap();
    assert_eq!(areas.iter().map(|area| area.borders.len() - 1).sum::<usize>(), holes);
    let size: f64 = areas.iter().map(|area| area.size).sum();
    let thrown = |p: Vec3| {
        let way = match look {
            Look::Along(direction) => direction,
            Look::From(eye) => p - eye,
        };
        let local = place.local(p + way * ((place.origin - p).dot(place.z) / way.dot(place.z)));
        [local.x, local.y]
    };
    // The triangles lie within 0.002 mm of the surfaces, thrown onto the plane at most twice as far
    let around: f64 = areas.iter().flat_map(|area| area.borders.iter().flatten()).map(|(_, s)| s.length()).sum();
    let expected = covered(body, thrown);
    assert!((size - expected).abs() < 0.004 * around, "{size} and {expected}, border {around}");
    for area in &areas {
        let step = Extrude { place, borders: &area.borders, start: 0.0, end: 0.8, taper: [0.0; 2], solid: true };
        let plate = extrude(shapes, &step).unwrap();
        let volume = measure(shapes, &plate).unwrap().volume;
        assert!((volume - area.size * 0.8).abs() < 1e-6 * volume, "{volume} and {}", area.size * 0.8);
    }
}

fn sun(height: f64, turn: f64) -> Look {
    let (h, t) = (height.to_radians(), turn.to_radians());
    Look::Along(Vec3::new(h.cos() * t.cos(), h.cos() * t.sin(), -h.sin()))
}

const EYE: Vec3 = Vec3::new(-140.0, -200.0, 0.0);
/// The plane y = 60, with x and z.
const WALL: Frame = Frame { origin: Vec3::new(0.0, 60.0, 0.0), x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

/// The pipes go along splines, whose edges on the body differ in the last digits from one search to the next.
#[test]
fn a_joined_vase_with_spline_handles_has_a_silhouette() {
    let mut shapes = Shapes::default();
    let body = joined_vase(&mut shapes, true).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let wires = silhouette(&shapes, &body, &parts, Look::From(EYE)).unwrap();
    assert!(!wires.is_empty());
    // Where the look only touches a face, the normal is square to it
    for piece in wires.iter().flat_map(|wire| &wire.pieces) {
        for share in [0.1, 0.5, 0.9] {
            let p = piece.curve.curve.point(piece.curve.start + (piece.curve.end - piece.curve.start) * share);
            let touches = piece.faces.iter().any(|&face| {
                let surface = &shapes.surfaces[parts.faces[face as usize].surface as usize];
                let foot = surface.nearest(p);
                let normal = surface.normal(foot.u, foot.v).unwrap();
                foot.distance.abs() < 1e-5 && normal.dot((p - EYE).unit().unwrap()).abs() < 1e-4
            });
            assert!(touches, "{p:?}");
        }
    }
    shadow_is_right(&mut shapes, &body, Look::From(EYE), WALL, 2);
}

/// The round belly reaches 26 or 32 to 34.67 mm from the axis. Edges ended beside their corners, by up to 0.0032 mm.
#[test]
fn a_vase_with_ring_handles_has_a_shadow() {
    for radius in [22.0, 28.0, 28.67, 29.33, 30.0, 30.67] {
        let mut shapes = Shapes::default();
        let body = vase(&mut shapes, radius).unwrap();
        shadow_is_right(&mut shapes, &body, Look::From(EYE), WALL, 2);
    }
}

/// Spokes that barely reach into the ring, and light along a line of facets of the spokes.
#[test]
fn a_ring_with_round_spokes_has_a_shadow() {
    for end in [41.2, 41.5, 46.0] {
        for turn in [-75.0, -55.0] {
            let mut shapes = Shapes::default();
            let body = spoked(&mut shapes, end, None).unwrap();
            shadow_is_right(&mut shapes, &body, sun(45.0, turn), Frame::WORLD, 5);
        }
    }
}

/// A join that once used an edge twice. Volume and area are those that OpenCascade measures.
#[test]
fn flat_spokes_are_joined_to_a_ring() {
    for (wide, volume, area) in [(true, 48191.743, 16261.348), (false, 48212.348, 16274.463)] {
        let mut shapes = Shapes::default();
        let body = spoked(&mut shapes, 46.0, Some(wide)).unwrap();
        let size = measure(&shapes, &body).unwrap();
        assert!((size.volume - volume).abs() < 0.01 && (size.area - area).abs() < 0.01, "{size:?}");
    }
}

/// The seam of the ball runs through the holes of the rod. OpenCascade reads the same area in the STEP file.
#[test]
fn a_rod_through_the_seam_of_a_ball() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 19.0).unwrap();
    let bar = rod(&mut shapes, Vec3::X * -44.0, Vec3::X * 44.0, 11.0).unwrap();
    let body = join(&mut shapes, &[&ball, &bar]).unwrap();
    let within = (19.0f64 * 19.0 - 11.0 * 11.0).sqrt();
    // The zone of the ball, the two ends of the rod and their discs
    let area = 4.0 * PI * 19.0 * within + 2.0 * TAU * 11.0 * (44.0 - within) + TAU * 121.0;
    let size = measure(&shapes, &body).unwrap();
    assert!((size.area - area).abs() < 1e-5 * area, "{} and {area}", size.area);
}

/// The centre of the circle of the outline lies beyond the axis. OpenCascade reads the same face in the STEP file.
#[test]
fn a_ring_whose_centre_circle_has_a_negative_radius() {
    let (a, b) = (at(20.0, 0.0), at(21.6, 55.0));
    let c = centre(a, at(30.0, 28.0), b);
    let angle = |p: Vec3| (p.y - c.y).atan2(p.x - c.x);
    let radius = (a - c).length();
    let outline = border([
        line(at(0.0, 0.0), a),
        arc(c, radius, angle(a), angle(b)),
        line(b, at(0.0, 55.0)),
        line(at(0.0, 55.0), at(0.0, 0.0)),
    ]);
    let mut shapes = Shapes::default();
    let body = turned(&mut shapes, outline).unwrap();
    assert!(c.x < 0.0);
    // Pappus: the length of the arc times the way of its centre of mass
    let round = TAU * radius * (c.x * (angle(b) - angle(a)) + radius * (angle(b).sin() - angle(a).sin()));
    let area = round + PI * (20.0 * 20.0 + 21.6 * 21.6);
    let size = measure(&shapes, &body).unwrap();
    assert!((size.area - area).abs() < 1e-5 * area, "{} and {area}", size.area);
}
