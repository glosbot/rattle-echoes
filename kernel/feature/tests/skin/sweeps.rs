// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sweeps with volumes that can be calculated by hand. Across a path the content is the area times the length, as long
//! as the middle of the area lies on the path: so do Pappus' rule for arcs and its extension to any curve.

use crate::shapes::*;
use body::{Body, Shapes, measure};
use feature::{Extrude, Stand, Sweep, Ways, extrude, sweep, sweep_by};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// A path from the origin upwards, so that outlines around the origin of the floor stand across it.
fn plain<'a>(borders: &'a [Border], path: &'a [Segment]) -> Sweep<'a> {
    Sweep { place: Frame::WORLD, borders, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true }
}

/// A solid that is closed, stands the right way out, and whose facets are close to their surfaces.
fn swept(shapes: &mut Shapes, step: &Sweep) -> Body {
    let body = sweep(shapes, step).expect("a sweep along a good path");
    sound(shapes, &body);
    assert!(!step.solid || volume(&body) > 0.0);
    body
}

/// An arc that leaves the origin upwards and bends towards x.
fn bend(radius: f64, angle: f64) -> Segment {
    let frame = Frame::new(Vec3::X * radius, Vec3::Y, -Vec3::X).expect("a frame");
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: angle }
}

fn length(path: &[Segment]) -> f64 {
    let one = |segment: &Segment| match &segment.curve {
        Curve::Line { .. } => segment.end - segment.start,
        Curve::Circle { radius, .. } => radius * (segment.end - segment.start).abs(),
        Curve::Spline(spline) => spline.length(segment.start, segment.end),
        Curve::Ellipse { .. } => panic!("not here"),
    };
    path.iter().map(one).sum()
}

#[test]
fn along_a_line_it_is_a_prism() {
    let plate = [rounded(v(-5.0, -3.0), v(5.0, 3.0), 1.0), reversed(&circle(v(2.0, 0.0), 1.5))];
    let area = 60.0 - (4.0 - PI) - PI * 2.25;
    let up = [line(Vec3::ZERO, Vec3::new(0.0, 0.0, 8.0))];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&plate, &up));
    near(measure(&shapes, &body).expect("simple surfaces").volume, 8.0 * area, 1e-6 * 8.0 * area);
    assert_eq!((kinds(&shapes), shapes.borders.len()), ([6, 5, 0, 0, 0, 0], 8));
    // An extrusion has the same facets
    let push = Extrude { place: Frame::WORLD, borders: &plate, start: 0.0, end: 8.0, taper: [0.0; 2], solid: true };
    let sorted = |body: &Body| {
        let mut points: Vec<[i64; 3]> =
            body.mesh.points.iter().map(|p| [p.x, p.y, p.z].map(|v| (v * 1e7).round() as i64)).collect();
        points.sort_unstable();
        points
    };
    let pushed = extrude(&mut Shapes::default(), &push).expect("an extrusion");
    assert_eq!(sorted(&pushed), sorted(&body));
    // The same on a slant and downwards: the area of the floor times the height
    let slant = [line(Vec3::ZERO, Vec3::new(3.0, -2.0, -8.0))];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&plate, &slant));
    near(volume(&body), 8.0 * area, 0.0005 * 8.0 * area);
    assert_eq!(kinds(&shapes), [6, 0, 0, 0, 0, 5]);
}

#[test]
fn along_an_arc_it_is_a_turned_body() {
    let path = [bend(10.0, 1.2)];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&[circle(Vec3::ZERO, 2.0)], &path));
    let exact = 4.0 * PI * 12.0;
    near(measure(&shapes, &body).expect("simple surfaces").volume, exact, 1e-6 * exact);
    assert_eq!(kinds(&shapes), [2, 0, 0, 0, 1, 0]);
    // Almost as tight as it can be, wherever the circle begins
    let place = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::new(1.0, 1.0, 0.0)).expect("a frame");
    let tight = [bend(2.01, 1.2)];
    let body = swept(&mut Shapes::default(), &Sweep { place, ..plain(&[circle(Vec3::ZERO, 2.0)], &tight) });
    near(volume(&body), exact * 0.201, 0.001 * exact);
    // Beside the path the middle of the area goes a longer way. Its sides are planes and cylinders, or cones when it
    // stands on a corner
    let mut shapes = Shapes::default();
    swept(&mut shapes, &plain(&[rectangle(v(-3.0, -1.0), v(-1.0, 2.0))], &path));
    assert_eq!(kinds(&shapes), [4, 2, 0, 0, 0, 0]);
    for (outline, area, middle) in [
        (rectangle(v(-3.0, -1.0), v(-1.0, 2.0)), 6.0, -2.0),
        (polygon(&[v(2.0, 0.0), v(4.0, 1.0), v(2.0, 2.0), v(0.0, 1.0)]), 4.0, 2.0),
        (closed_spline(&ellipse_points(2.0, 1.0, 0.4, 40)), 2.0 * PI, 0.0),
    ] {
        let body = swept(&mut Shapes::default(), &plain(&[outline], &path));
        let exact = area * (10.0 - middle) * 1.2;
        near(volume(&body), exact, 0.001 * exact);
    }
    let mut shapes = Shapes::default();
    swept(&mut shapes, &plain(&[polygon(&[v(2.0, 0.0), v(4.0, 1.0), v(2.0, 2.0), v(0.0, 1.0)])], &path));
    assert_eq!(kinds(&shapes), [2, 0, 4, 0, 0, 0]);
}

#[test]
fn around_a_circle_it_has_no_ends() {
    let path = [bend(10.0, TAU)];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&[circle(Vec3::ZERO, 2.0)], &path));
    assert_eq!(kinds(&shapes), [0, 0, 0, 0, 1, 0]);
    let exact = 2.0 * PI * PI * 10.0 * 4.0;
    near(volume(&body), exact, 0.001 * exact);
    // The same from four pieces, with a hole and with corners
    let quarters: Vec<Segment> = (0..4)
        .map(|i| Segment { start: FRAC_PI_2 * i as f64, end: FRAC_PI_2 * (i + 1) as f64, ..bend(10.0, 1.0) })
        .collect();
    let frame = [square(2.0), reversed(&circle(Vec3::ZERO, 1.0))];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&frame, &quarters));
    near(volume(&body), (16.0 - PI) * 10.0 * TAU, 0.001 * 1000.0);
    assert_eq!(kinds(&shapes), [2, 2, 0, 0, 1, 0]);
}

/// Two bends in different planes, then a straight end that goes on smoothly.
fn wire() -> Vec<Segment> {
    let points = [
        Vec3::ZERO,
        Vec3::new(1.0, 0.0, 9.0),
        Vec3::new(9.0, 3.0, 16.0),
        Vec3::new(18.0, 12.0, 18.0),
        Vec3::new(20.0, 25.0, 12.0),
    ];
    let curve = spline(&points, Some(Vec3::Z * 10.0));
    let end = curve.curve.derivatives(curve.end)[1].unit().expect("a direction");
    let last = line(points[4], points[4] + end * 7.0);
    vec![curve, last]
}

#[test]
fn a_wire_along_a_spline_and_a_line() {
    let path = wire();
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&[circle(Vec3::ZERO, 1.2)], &path));
    let exact = PI * 1.44 * length(&path);
    near(volume(&body), exact, 0.002 * exact);
    // The bent side, the straight one, two ends; the border between the sides is stored
    assert_eq!((kinds(&shapes), shapes.borders.len()), ([2, 1, 0, 0, 0, 1], 1));
    // The last end stands across the path
    let end = path[1].end_point();
    let way = (end - path[1].start_point()).unit().expect("a direction");
    let rim = body.mesh.points.iter().filter(|p| ((**p - end).length() - 1.2).abs() < 1e-7).collect::<Vec<_>>();
    assert!(rim.len() > 40 && rim.iter().all(|p| (**p - end).dot(way).abs() < 1e-4));

    // Walked the other way, with the outline at the same end, it is the same wire
    let back: Vec<Segment> = path.iter().rev().map(Segment::reversed).collect();
    let mut again = Shapes::default();
    assert_eq!(swept(&mut again, &plain(&[circle(Vec3::ZERO, 1.2)], &back)), body);
    assert_eq!(again.surfaces, shapes.surfaces);
}

#[test]
fn a_band_does_not_turn_around_its_path_without_a_twist() {
    // Around a screw the direction that never turns around it is known: seen from the main normal it turns back by the
    // angle of the torsion times the length (Bishop, "There is more than one way to frame a curve", 1975)
    let (radius, rise, turn) = (8.0, 3.0, 5.0f64);
    let speed = f64::hypot(radius, rise);
    let at = |t: f64| Vec3::new(radius * t.cos(), radius * t.sin(), rise * t);
    let way = |t: f64| Vec3::new(-radius * t.sin(), radius * t.cos(), rise) / speed;
    let points: Vec<Vec3> = (0..=100).map(|i| at(turn * i as f64 / 100.0)).collect();
    let through = Spline::through(&points, Some(way(0.0)), Some(way(turn))).expect("different points");
    let (start, end) = through.domain();
    let path = [Segment { curve: Curve::Spline(Arc::new(through)), start, end }];
    let place = Frame::new(at(0.0), way(0.0), Vec3::X).expect("a frame");
    let band = [rectangle(v(-1.5, -0.3), v(1.5, 0.3))];
    for twist in [0.0, 1.0] {
        let mut shapes = Shapes::default();
        let body = swept(&mut shapes, &Sweep { place, twist, ..plain(&band, &path) });
        let exact = 1.8 * speed * turn;
        near(volume(&body), exact, 0.001 * exact);
        assert_eq!(kinds(&shapes), [2, 0, 0, 0, 0, 4]);
        // The outline began with its x along the outward normal
        let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
        let angle = twist - rise / speed * turn;
        let x = out * angle.cos() + way(turn).cross(out) * angle.sin();
        let y = way(turn).cross(x);
        for corner in [(-1.5, -0.3), (1.5, -0.3), (1.5, 0.3), (-1.5, 0.3)] {
            let there = at(turn) + x * corner.0 + y * corner.1;
            let off = body.mesh.points.iter().map(|p| (*p - there).length()).fold(f64::INFINITY, f64::min);
            assert!(off < 1e-4, "the corner is {off} mm off");
        }
    }
}

#[test]
fn a_twist_turns_like_a_right_handed_screw() {
    let path = [line(Vec3::ZERO, Vec3::Z * 10.0)];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &Sweep { twist: 0.6, ..plain(&[square(2.0)], &path) });
    near(volume(&body), 160.0, 0.0005 * 160.0);
    assert_eq!(kinds(&shapes), [2, 0, 0, 0, 0, 4]);
    let corner = Vec3::new(2.0 * 0.6f64.cos() - 2.0 * 0.6f64.sin(), 2.0 * 0.6f64.sin() + 2.0 * 0.6f64.cos(), 10.0);
    assert!(body.mesh.points.iter().any(|p| (*p - corner).length() < 1e-9));
}

#[test]
fn the_scale_grows_evenly_with_the_length() {
    let up = [line(Vec3::ZERO, Vec3::Z * 10.0)];
    let mean = |scale: f64| (1.0 + scale + scale * scale) / 3.0;
    let mut shapes = Shapes::default();
    let cone = swept(&mut shapes, &Sweep { scale: 0.4, ..plain(&[circle(Vec3::ZERO, 3.0)], &up) });
    let exact = 90.0 * PI * mean(0.4);
    near(measure(&shapes, &cone).expect("simple surfaces").volume, exact, 1e-6 * exact);
    assert_eq!(kinds(&shapes), [2, 0, 1, 0, 0, 0]);
    let mut shapes = Shapes::default();
    let pyramid = swept(&mut shapes, &Sweep { scale: 2.5, ..plain(&[square(1.0)], &up) });
    near(volume(&pyramid), 40.0 * mean(2.5), 1e-9);
    assert_eq!((kinds(&shapes), pyramid.mesh.triangles.len()), ([6, 0, 0, 0, 0, 0], 12));
    // From piece to piece, and with a twist
    let (wire, small) = (wire(), [square(0.7)]);
    for twist in [0.0, 2.0] {
        let step = Sweep { scale: 1.8, twist, ..plain(&small, &wire) };
        let exact = 1.96 * length(&wire) * mean(1.8);
        near(volume(&swept(&mut Shapes::default(), &step)), exact, 0.001 * exact);
    }
}

#[test]
fn a_corner_between_two_lines_is_cut_half_way() {
    let corners = [Vec3::ZERO, Vec3::Z * 20.0, Vec3::new(30.0, 0.0, 20.0), Vec3::new(30.0, 0.0, 0.0)];
    let path = |count: usize| -> Vec<Segment> { (0..count).map(|i| line(corners[i], corners[(i + 1) % 4])).collect() };
    // A pipe with one corner
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&[circle(Vec3::ZERO, 2.0)], &path(2)));
    near(volume(&body), 4.0 * PI * 50.0, 0.001 * 4.0 * PI * 50.0);
    assert_eq!((kinds(&shapes), shapes.borders.len()), ([2, 2, 0, 0, 0, 0], 0));
    // The frame of a picture: front and back are one face each
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &plain(&[square(1.5)], &path(4)));
    near(volume(&body), 9.0 * 100.0, 1e-9);
    assert_eq!((kinds(&shapes), body.mesh.points.len()), ([10, 0, 0, 0, 0, 0], 16));
}

#[test]
fn a_round_bar_along_a_knot_of_lines_however_it_stands() {
    // The bar passes itself, and where two of its pieces meet, their sides touch in two points of the corner
    let knot = [
        [3.0, -3.0, -1.0],
        [3.0, -3.0, 1.0],
        [-1.0, -3.0, 1.0],
        [-1.0, 3.0, 1.0],
        [-1.0, 3.0, -3.0],
        [1.0, 3.0, -3.0],
        [1.0, -1.0, -3.0],
        [1.0, -1.0, 3.0],
        [-3.0, -1.0, 3.0],
        [-3.0, 1.0, 3.0],
        [-3.0, 1.0, -1.0],
        [3.0, 1.0, -1.0],
    ];
    let ways = [[0.0, 0.0, 1.0], [0.7, -1.6, 1.0], [0.3, 0.2, 1.0], [-1.0, 0.45, 0.2], [1.0, 1.0, 1.3]];
    for (way, size) in ways.into_iter().flat_map(|way| [2.5, 3.0, 3.5, 4.0].map(|size| (way, size))) {
        let turned = Frame::new(Vec3::ZERO, Vec3::new(way[0], way[1], way[2]), v(1.0, 0.3)).expect("a frame");
        let points = knot.map(|p| turned.point(Vec3::new(p[0], p[1], p[2]) * 3.5));
        let path: Vec<Segment> = (0..12).map(|i| line(points[i], points[(i + 1) % 12])).collect();
        let place = Frame::new(points[0], points[1] - points[0], points[2] - points[1]).expect("a frame");
        let mut shapes = Shapes::default();
        let borders = [circle(Vec3::ZERO, size / 2.0)];
        let body = swept(&mut shapes, &Sweep { place, ..plain(&borders, &path) });
        let known = measure(&shapes, &body).expect("simple surfaces");
        let (round, long) = (PI * size, 48.0 * 3.5);
        near(known.volume, round * size / 4.0 * long, 1e-6);
        near(known.area, round * long, 1e-6);
    }
}

#[test]
fn an_outline_that_keeps_its_direction() {
    // All cuts that are parallel to the outline are the same (Cavalieri): the area times the height
    let arc = [bend(12.0, 1.1)];
    let height = 12.0 * 1.1f64.sin();
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &Sweep { keeps_direction: true, ..plain(&[square(4.0)], &arc) });
    near(volume(&body), 64.0 * height, 0.0005 * 64.0 * height);
    assert_eq!(kinds(&shapes), [4, 2, 0, 0, 0, 0]);
    let round = [circle(v(3.0, 1.0), 6.0)];
    let body = swept(&mut Shapes::default(), &Sweep { keeps_direction: true, ..plain(&round, &arc) });
    near(volume(&body), 36.0 * PI * height, 0.0005 * 36.0 * PI * height);
    // A path with a corner beside a curve is no problem then
    let points = [Vec3::ZERO, Vec3::new(3.0, 2.0, 4.0), Vec3::new(4.0, -1.0, 9.0)];
    let path = [spline(&points, None), line(points[2], Vec3::new(-6.0, 0.0, 12.0))];
    let mut shapes = Shapes::default();
    let step = Sweep { keeps_direction: true, scale: 1.0, ..plain(&round, &path) };
    near(volume(&swept(&mut shapes, &step)), 36.0 * PI * 12.0, 0.0005 * 36.0 * PI * 12.0);
    assert_eq!((kinds(&shapes), shapes.borders.len()), ([2, 0, 0, 0, 0, 2], 0));
}

#[test]
fn open_outlines_leave_a_sheet() {
    let bent = [border(vec![line(v(-2.0, 0.0), v(1.0, 0.0)), line(v(1.0, 0.0), v(1.0, 3.0))])];
    let mut shapes = Shapes::default();
    let body = swept(&mut shapes, &Sweep { solid: false, ..plain(&bent, &[bend(10.0, 0.8)]) });
    assert!(!body.solid && kinds(&shapes) == [1, 1, 0, 0, 0, 0]);
    // A piece of a ring between two radii, and a cylinder
    near(size(&body.mesh).area, (144.0 - 81.0) * 0.4 + 9.0 * 3.0 * 0.8, 0.01);
    // A closed outline without ends
    let mut shapes = Shapes::default();
    let tube = swept(&mut shapes, &Sweep { solid: false, ..plain(&[circle(Vec3::ZERO, 2.0)], &[bend(10.0, 0.8)]) });
    near(size(&tube.mesh).area, 4.0 * PI * 8.0, 0.001 * 32.0 * PI);
    assert_eq!(kinds(&shapes), [0, 0, 0, 0, 1, 0]);
}

#[test]
fn an_outline_with_one_corner_leaves_two_faces() {
    // A drop from one curve: r = 2 sin(t) runs from the corner in the origin around and back
    let points: Vec<Vec3> = (0..=40)
        .map(|i| {
            let t = 0.4 + (PI - 0.8) * i as f64 / 40.0;
            v((t.sin() - 0.4f64.sin()) * t.cos(), (t.sin() - 0.4f64.sin()) * t.sin()) * 2.0
        })
        .collect();
    let drop = [border(vec![spline(&points, None)])];
    let mut shapes = Shapes::default();
    swept(&mut shapes, &plain(&drop, &[bend(10.0, 1.0)]));
    assert_eq!((kinds(&shapes), shapes.borders.len()), ([2, 0, 0, 0, 0, 2], 1));
}

fn refusal(step: &Sweep) -> String {
    let result: Result<Body> = sweep(&mut Shapes::default(), step);
    result.expect_err("this cannot be swept").to_string()
}

#[test]
fn what_cannot_be_swept_is_said() {
    let round = [circle(Vec3::ZERO, 3.0)];
    let up = line(Vec3::ZERO, Vec3::Z * 5.0);
    let after = |to: Vec3| vec![up.clone(), line(up.end_point(), to)];
    let open = [border(vec![line(v(0.0, 0.0), v(3.0, 0.0))])];
    for (path, words) in [
        (vec![], "has no curves"),
        (vec![bend(2.5, 1.0)], "bends more tightly"),
        (vec![line(Vec3::ZERO, Vec3::X * 5.0)], "does not leave it"),
        (vec![up.clone(), Segment { start: 0.1, ..bend(9.0, 1.0) }], "the path is open"),
        (vec![up.clone(), line(up.end_point(), Vec3::Z * 2.0)], "goes back the way it came"),
        (after(Vec3::new(9.0, 0.0, -3.0)), "bends more tightly"),
        (vec![line(Vec3::Z, Vec3::Z * 5.0)], "a path that begins 1 mm beside the plane of the outline is not written"),
        (vec![up.clone(), Segment { end: f64::NAN, ..up.clone() }], "not a finite number"),
    ] {
        let text = refusal(&plain(&round, &path));
        assert!(text.contains(words), "{text}");
    }
    // Around once with a turn that no square can hide
    let (square, circle) = ([square(1.0)], [bend(10.0, TAU)]);
    let text = refusal(&Sweep { twist: 1.0, ..plain(&square, &circle) });
    assert!(text.contains("do not meet themselves"), "{text}");
    let path = [up.clone()];
    let step = plain(&round, &path);
    for (step, words) in [
        (Sweep { scale: 0.0, ..step.clone() }, "a scale greater than 0"),
        (Sweep { twist: f64::NAN, ..step.clone() }, "a twist that is a number"),
        (Sweep { twist: 1.0, keeps_direction: true, ..step.clone() }, "cannot turn around the path"),
        (Sweep { borders: &open, ..step.clone() }, "needs closed outlines"),
        (Sweep { borders: &[], ..step.clone() }, "needs an outline"),
    ] {
        let text = refusal(&step);
        assert!(text.contains(words), "{text}");
    }
}

#[test]
fn what_is_not_written_yet_is_said() {
    // A surface body whose outline turns on a path with a corner
    let open = [border(vec![line(v(-1.0, 0.0), v(1.0, 0.0))])];
    let up = line(Vec3::ZERO, Vec3::Z * 5.0);
    let path = [up.clone(), line(up.end_point(), Vec3::new(6.0, 0.0, 5.0))];
    let text = refusal(&Sweep { path: &path, twist: 1.0, solid: false, ..plain(&open, &[]) });
    assert!(text.contains("a surface body with a corner in which the outline turns or grows"), "{text}");
}

#[test]
fn what_an_outline_cannot_follow_is_said() {
    // OpenCascade carries the outline straight ahead in the first two; here nothing is guessed
    let (square, path) = ([square(1.0)], [line(Vec3::ZERO, Vec3::Z * 20.0)]);
    let step = plain(&square, &path);
    for (ways, words) in [
        (Ways { stand: Stand::Bent, ..Ways::default() }, "no bend to follow"),
        (Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() }, "runs along the direction"),
        (Ways { behind: 0.0, ahead: 0.0, ..Ways::default() }, "nothing is left of the path"),
        (Ways { ahead: 1.5, ..Ways::default() }, "shares between 0 and 1"),
    ] {
        let text = sweep_by(&mut Shapes::default(), &step, &ways).expect_err("this cannot be swept").to_string();
        assert!(text.contains(words), "{text}");
    }
}
