// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of bodies that look like pipes. A pipe is made along a known path, and the path has to come back.

use crate::{line, v};
use body::{Body, Shapes, Topology, measure, topology};
use feature::helpers::middle_line;
use feature::{End, PathCorners, Pipe, PipeSection, cone, cuboid, pipe, sphere};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// An arc that begins at a point in a direction and turns around an axis.
fn bend(from: Vec3, along: Vec3, axis: Vec3, radius: f64, angle: f64) -> Segment {
    let centre = from + axis.cross(along) * radius;
    let frame = Frame::new(centre, axis, from - centre).unwrap();
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: angle }
}

/// The flat faces whose centres are nearest to two points.
fn ends(shapes: &Shapes, parts: &Topology, at: [Vec3; 2]) -> [u32; 2] {
    at.map(|at| {
        let flat = (0u32..)
            .zip(&parts.faces)
            .filter(|(_, face)| matches!(shapes.surfaces[face.surface as usize], geom::Surface::Plane { .. }));
        flat.min_by(|a, b| (a.1.centre - at).length().total_cmp(&(b.1.centre - at).length())).unwrap().0
    })
}

fn middle(shapes: &Shapes, body: &Body, at: [Vec3; 2]) -> Result<(Vec<Segment>, f64)> {
    let parts = topology(shapes, body)?;
    let clock = std::time::Instant::now();
    let result = middle_line(shapes, body, &parts, ends(shapes, &parts, at));
    println!("{} triangles, {:?}", body.mesh.triangles.len(), clock.elapsed());
    if let Ok((pieces, far)) = &result {
        for piece in pieces {
            println!("  {} {:.9}", kind(piece), piece.length());
        }
        println!("  far {far:e}");
    }
    if let Ok((pieces, _)) = &result {
        // Each piece begins where the one before ends
        for pair in pieces.windows(2) {
            let gap = (pair[1].start_point() - pair[0].end_point()).length();
            assert!(gap < 1e-9, "{gap:e} mm between two pieces");
        }
    }
    result
}

fn kind(piece: &Segment) -> &'static str {
    match piece.curve {
        Curve::Line { .. } => "line",
        Curve::Circle { .. } => "arc",
        Curve::Ellipse { .. } => "ellipse",
        Curve::Spline(_) => "spline",
    }
}

/// Makes a pipe along a path and compares its middle line with it: the same kinds, lengths and ends.
fn round_trip(path: &[Segment], section: PipeSection, size: f64, wall: Option<f64>) {
    let mut shapes = Shapes::default();
    let step = Pipe { path, section, size, wall, corners: PathCorners::Cut, part: 1.0 };
    let body = pipe(&mut shapes, &step).unwrap();
    let last = path.len() - 1;
    let (pieces, far) = middle(&shapes, &body, [path[0].start_point(), path[last].end_point()]).unwrap();
    let kinds: Vec<_> = pieces.iter().map(kind).collect();
    assert_eq!(kinds, path.iter().map(kind).collect::<Vec<_>>());
    for (one, other) in pieces.iter().zip(path) {
        let limit = if kind(one) == "spline" { 1e-3 } else { 2e-6 };
        assert!((one.length() - other.length()).abs() < limit, "{} for {}", one.length(), other.length());
        assert!((one.start_point() - other.start_point()).length() < limit, "{one:?} {other:?}");
        assert!((one.end_point() - other.end_point()).length() < limit, "{one:?} {other:?}");
    }
    assert!(far < 5e-4, "{far}");
}

fn two_bends() -> Vec<Segment> {
    let first = line(Vec3::ZERO, v(60.0, 0.0, 0.0));
    let one = bend(first.end_point(), Vec3::X, Vec3::Z, 30.0, FRAC_PI_2);
    let second = line(one.end_point(), one.end_point() + Vec3::Y * 40.0);
    // The second bend leaves the plane of the first
    let two = bend(second.end_point(), Vec3::Y, Vec3::X, 25.0, PI / 3.0);
    let way = two.curve.tangent(two.end).unwrap();
    let third = line(two.end_point(), two.end_point() + way * 50.0);
    vec![first, one, second, two, third]
}

#[test]
fn straight() {
    round_trip(&[line(v(5.0, 5.0, 5.0), v(40.0, 25.0, 90.0))], PipeSection::Round, 12.0, None);
}

#[test]
fn bends_round_and_hollow() {
    round_trip(&two_bends(), PipeSection::Round, 16.0, None);
    round_trip(&two_bends(), PipeSection::Round, 16.0, Some(2.0));
}

#[test]
fn bends_square() {
    round_trip(&two_bends(), PipeSection::Square, 14.0, Some(1.5));
}

#[test]
fn corners() {
    let path = [line(Vec3::ZERO, v(50.0, 0.0, 0.0)), line(v(50.0, 0.0, 0.0), v(50.0, 60.0, 0.0))];
    round_trip(&path, PipeSection::Round, 10.0, None);
    round_trip(&path, PipeSection::Square, 10.0, None);
    let path = [line(Vec3::ZERO, v(50.0, 0.0, 0.0)), line(v(50.0, 0.0, 0.0), v(80.0, 25.0, 35.0))];
    round_trip(&path, PipeSection::Square, 10.0, Some(1.0));
}

#[test]
fn along_a_spline() {
    let points =
        [v(0.0, 0.0, 0.0), v(40.0, 10.0, 0.0), v(80.0, -10.0, 20.0), v(120.0, 0.0, 30.0), v(160.0, 30.0, 10.0)];
    let spline = Spline::through(&points, None, None).unwrap();
    let (start, end) = spline.domain();
    let path = Segment { curve: Curve::Spline(spline.into()), start, end };
    round_trip(&[path], PipeSection::Round, 12.0, None);
}

#[test]
fn a_cone_and_a_block() {
    let mut shapes = Shapes::default();
    let (low, high) = (v(1.0, 2.0, 3.0), v(31.0, 42.0, 53.0));
    let body = cone(&mut shapes, End { centre: low, radius: 9.0 }, End { centre: high, radius: 3.0 }).unwrap();
    let (pieces, _) = middle(&shapes, &body, [low, high]).unwrap();
    assert_eq!(pieces.iter().map(kind).collect::<Vec<_>>(), ["line"]);
    assert!((pieces[0].length() - (high - low).length()).abs() < 1e-9);
    let body = cuboid(&mut shapes, &Frame::WORLD, v(10.0, 20.0, 50.0)).unwrap();
    let (low, high) = {
        let size = measure(&shapes, &body).unwrap();
        (Vec3::new(size.centre.x, size.centre.y, size.low.z), Vec3::new(size.centre.x, size.centre.y, size.high.z))
    };
    let (pieces, _) = middle(&shapes, &body, [low, high]).unwrap();
    assert_eq!(pieces.iter().map(kind).collect::<Vec<_>>(), ["line"]);
    assert!((pieces[0].length() - 50.0).abs() < 1e-9);
    // From the bottom to a side there is no pipe
    let side = v(5.0, 0.0, 0.0);
    assert_eq!(middle(&shapes, &body, [low, side]).unwrap_err().fault, Fault::Refused);
}

#[test]
fn a_branch_is_no_pipe() {
    let mut shapes = Shapes::default();
    let run =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 5.0 }, End { centre: v(80.0, 0.0, 0.0), radius: 5.0 });
    let branch = cone(
        &mut shapes,
        End { centre: v(40.0, 0.0, 0.0), radius: 4.0 },
        End { centre: v(40.0, 40.0, 0.0), radius: 4.0 },
    );
    let tee = body::join(&shapes, &[&run.unwrap(), &branch.unwrap()]).unwrap();
    let error = middle(&shapes, &tee, [Vec3::ZERO, v(80.0, 0.0, 0.0)]).unwrap_err();
    println!("{error}");
    assert_eq!(error.fault, Fault::Refused);
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let parts = topology(&shapes, &ball).unwrap();
    assert!(middle_line(&shapes, &ball, &parts, [0, 1]).is_err());
}
