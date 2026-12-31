// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies of the notes, as small as they show the fault.

use super::shapes::{arc, line, ring};
use body::{Body, Measure, Shapes, measure};
use feature::thread::{Finish, Side, Size, Thread, cut, find};
use feature::{Axis, End, PathCorners, Pipe, PipeSection, Revolve, Sweep, Ways, cone, pipe, revolve, sweep, sweep_by};
use geom::{Conic, Curve, Frame, Helix, Hyperbola, Segment, Spline};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use std::time::Instant;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The whole of a spline.
pub fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

pub fn through(points: &[Vec3], closed: bool) -> Segment {
    whole(Spline::through_with(points, closed, &vec![None; points.len()]).expect("a curve"))
}

/// A body, how long it took, and its measure.
pub struct Made {
    pub shapes: Shapes,
    pub body: Body,
    pub measure: Measure,
    pub seconds: [f64; 2],
}

/// Makes a body, checks its mesh, measures it and prints what both took.
pub fn made(name: &str, build: impl FnOnce(&mut Shapes) -> Result<Body>) -> Made {
    let mut shapes = Shapes::default();
    let start = Instant::now();
    let body = build(&mut shapes).unwrap_or_else(|why| panic!("{name}: {why}"));
    let first = start.elapsed().as_secs_f64();
    if body.solid {
        assert_eq!(body.mesh.check(), Ok(()), "{name}");
    }
    let start = Instant::now();
    let size = measure(&shapes, &body).unwrap_or_else(|why| panic!("{name}: {why}"));
    let seconds = [first, start.elapsed().as_secs_f64()];
    println!(
        "TIME {name}: made in {:.2} s, measured in {:.2} s, {} triangles, volume {:.6}, area {:.6}",
        seconds[0],
        seconds[1],
        body.mesh.triangles.len(),
        size.volume,
        size.area
    );
    Made { shapes, body, measure: size, seconds }
}

/// A round section around the start of a path.
pub fn tube(path: &[Segment], size: f64, wall: Option<f64>) -> Pipe<'_> {
    Pipe { path, section: PipeSection::Round, size, wall, corners: PathCorners::Cut, part: 1.0 }
}

/// The plane across the start of a path, with y up as far as it goes.
pub fn across(path: &Segment) -> Frame {
    let way = path.curve.tangent(path.start).expect("a direction") * (path.end - path.start).signum();
    let side = Vec3::Z.cross(way);
    Frame::new(path.start_point(), way, if side.length() > 1e-6 { side } else { Vec3::X }).expect("a plane")
}

pub fn plain<'a>(place: Frame, borders: &'a [Border], path: &'a [Segment]) -> Sweep<'a> {
    Sweep { place, borders, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true }
}

pub fn turned(point: Vec3, angle: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    v(point.x * cos - point.y * sin, point.x * sin + point.y * cos, point.z)
}

/// The curl of a handrail: an arc of 270 degrees with the radius 140, then a line that rises by `lean` degrees.
pub fn curl(scale: f64, lean: f64) -> Vec<Segment> {
    let at = |angle: f64| turned(v(140.0 * scale, 0.0, 0.0), angle.to_radians());
    let end = at(270.0);
    let (sin, cos) = lean.to_radians().sin_cos();
    vec![arc(at(0.0), at(135.0), end), line(end, end + v(cos, 0.0, sin) * (300.0 * scale))]
}

/// A mast: a line of 90, a kink of 45 degrees and an arc of 117 degrees with the radius 22.
pub fn mast() -> Vec<Segment> {
    let top = v(0.0, 0.0, 90.0);
    let way = v(1.0, 0.0, 1.0) / 2f64.sqrt();
    let to = v(1.0, 0.0, -1.0) / 2f64.sqrt();
    let centre = top + to * 22.0;
    let at = |angle: f64| centre - to * (22.0 * angle.to_radians().cos()) + way * (22.0 * angle.to_radians().sin());
    vec![line(Vec3::ZERO, top), arc(at(0.0), at(58.5), at(117.0))]
}

/// A regular polygon with this distance between opposite sides.
pub fn polygon(count: usize, wide: f64) -> Border {
    let radius = wide / 2.0 / (PI / count as f64).cos();
    let mut row = vec![0.0];
    for i in 0..count {
        let angle = (i as f64 + 0.5) * TAU / count as f64;
        row.extend([radius * angle.cos(), radius * angle.sin()]);
    }
    ring(&row, false)
}

pub fn square(side: f64) -> Border {
    let h = side / 2.0;
    ring(&[0.0, -h, -h, h, -h, h, h, -h, h], false)
}

pub fn circle(radius: f64) -> Border {
    ring(&[1.0, radius, 0.0, 0.0], false)
}

/// A closed track through 48 points.
pub fn track() -> Segment {
    const POINTS: [[f64; 3]; 48] = [
        [-178.0, -0.21, 50.0],
        [-176.35, -21.49, 44.82],
        [-171.97, -42.81, 40.08],
        [-163.4, -63.89, 37.67],
        [-148.88, -82.29, 40.58],
        [-130.5, -93.9, 49.11],
        [-110.81, -99.73, 59.06],
        [-89.75, -101.05, 67.34],
        [-67.43, -97.59, 69.95],
        [-47.49, -90.16, 63.57],
        [-30.88, -82.24, 52.9],
        [-15.27, -75.68, 41.7],
        [1.24, -73.05, 34.87],
        [18.81, -77.24, 39.17],
        [36.1, -84.59, 47.75],
        [54.52, -92.37, 55.95],
        [75.9, -98.28, 60.09],
        [98.56, -99.23, 57.1],
        [119.88, -95.38, 50.3],
        [139.91, -87.03, 43.25],
        [158.25, -73.14, 39.96],
        [171.64, -54.62, 44.25],
        [179.18, -35.14, 53.16],
        [182.63, -15.76, 63.65],
        [183.08, 3.71, 74.12],
        [180.82, 23.62, 83.47],
        [175.5, 43.58, 91.94],
        [166.54, 62.57, 100.29],
        [153.52, 79.11, 109.38],
        [136.92, 91.29, 119.76],
        [118.39, 98.57, 130.68],
        [98.49, 101.87, 140.62],
        [77.27, 101.44, 147.9],
        [55.31, 96.97, 149.84],
        [35.35, 89.39, 144.63],
        [18.2, 81.64, 134.95],
        [2.74, 75.56, 123.1],
        [-11.95, 72.67, 110.63],
        [-26.99, 74.76, 99.7],
        [-44.09, 81.79, 91.83],
        [-62.87, 90.42, 86.01],
        [-83.97, 97.12, 81.06],
        [-106.8, 98.14, 76.23],
        [-128.85, 92.9, 71.42],
        [-148.84, 81.73, 66.76],
        [-164.49, 64.31, 62.43],
        [-173.54, 43.22, 58.48],
        [-177.4, 21.36, 54.5],
    ];
    through(&POINTS.map(|[x, y, z]| v(x, y, z)), true)
}

/// A wave in space, and the curves beside it.
pub fn wave(beside: f64) -> Segment {
    let points: Vec<Vec3> =
        (0..9).map(|i| f64::from(i)).map(|i| v(10.0 * i, 9.0 * (1.1 * i).sin(), 4.0 * (0.7 * i).cos())).collect();
    let wave = through(&points, false);
    if beside == 0.0 { wave } else { wave.offset(Vec3::Z, beside, 1e-4).expect("a curve beside it") }
}

/// Half an arch between two uprights and the top, drawn as a conic and stood upright.
pub fn arch(fullness: f64) -> Segment {
    let up = |x: f64, y: f64| v(x, 0.0, y);
    Conic::new(up(-38.0, 16.0), up(-38.0, 68.0), up(0.0, 68.0), fullness).expect("a conic").segment()
}

pub fn helix(radius: f64, pitch: f64, turns: f64) -> Segment {
    Helix::cylinder(Frame::WORLD, radius, pitch, turns).and_then(|helix| helix.segment(1e-5)).expect("a helix")
}

/// A heating coil: level runs of `long`, joined by quarter circles and short pieces that lead back and up.
pub fn coil_of_runs(runs: usize, long: f64, radius: f64) -> Vec<Segment> {
    let mut path: Vec<Segment> = Vec::new();
    let mut corners = Vec::new();
    for run in 0..runs {
        let (y, z) = (run as f64 * (2.0 * radius + 10.0), 12.0 * run as f64);
        let ends = if run % 2 == 0 { [0.0, long] } else { [long, 0.0] };
        corners.extend(ends.map(|x| v(x, y, z)));
    }
    // Every corner is rounded with the radius
    let mut from = corners[0];
    for three in corners.windows(3) {
        let [a, b, c] = [three[0], three[1], three[2]];
        let (one, two) = ((b - a).unit().expect("a way"), (c - b).unit().expect("a way"));
        let half = one.cross(two).length().atan2(one.dot(two)) / 2.0;
        let cut = radius * half.tan();
        let (start, end) = (b - one * cut, b + two * cut);
        let inwards = (two - one).unit().expect("a corner");
        let middle = b + inwards * (radius / half.cos() - radius);
        path.push(line(from, start));
        path.push(arc(start, middle, end));
        from = end;
    }
    path.push(line(from, corners[corners.len() - 1]));
    path
}

/// A pin of 20 with the thread of a press spindle: Tr 20x8 P4, two starts.
pub fn spindle(shapes: &mut Shapes, long: f64, flat: bool) -> Result<(Body, Thread)> {
    let size: Size = find("Tr 20x8 P4")?;
    let end = |z: f64| End { centre: Vec3::Z * z, radius: size.diameter / 2.0 };
    let pin = cone(shapes, end(0.0), end(long + 12.0))?;
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, long)?;
    thread.air = 0.1;
    if flat {
        (thread.shape.at_major, thread.shape.at_minor) = (feature::thread::Tip::Flat, feature::thread::Tip::Flat);
    }
    thread.finish = [Finish::Through, Finish::RunOut(4.0)];
    Ok((cut(shapes, &pin, &thread)?, thread))
}

/// A pin with a thread that ends at a wall: with flat crests and roots every cut across it has the same area.
pub fn walled(shapes: &mut Shapes, long: f64) -> Result<(Body, Thread)> {
    let mut thread = Thread::new(Frame::WORLD, find("Tr 20x8 P4")?, Side::Outside, long)?;
    thread.air = 0.1;
    (thread.shape.at_major, thread.shape.at_minor) = (feature::thread::Tip::Flat, feature::thread::Tip::Flat);
    thread.finish = [Finish::Through, Finish::Wall];
    let end = |z: f64| End { centre: Vec3::Z * z, radius: thread.size.diameter / 2.0 };
    let pin = cone(shapes, end(0.0), end(long + thread.size.pitch))?;
    Ok((cut(shapes, &pin, &thread)?, thread))
}

/// The shell of a cooling tower: a hyperbola and the same one 4 mm further in, turned by 280 degrees. And its volume,
/// from the distance of the hyperbola to the axis by Simpson's rule.
pub fn tower(shapes: &mut Shapes) -> Result<(Body, f64)> {
    let (waist, high, foot, low, top, wall) = (38.0, 128.0, 68.0, 24.0, 185.0, 4.0);
    let curve = |shift: f64| {
        Hyperbola::from_centre(v(shift, high, 0.0), v(waist + shift, high, 0.0), v(foot + shift, low, 0.0))
    };
    let (outer, inner) = (curve(0.0)?, curve(-wall)?);
    let at = |z: f64| ((high - z) / outer.minor).asinh();
    let radius = |z: f64| waist * ((z - high) / outer.minor).hypot(1.0);
    let border: Border = [
        outer.piece(at(low), at(top))?,
        line(v(radius(top), top, 0.0), v(radius(top) - wall, top, 0.0)),
        inner.piece(at(top), at(low))?,
        line(v(foot - wall, low, 0.0), v(foot, low, 0.0)),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, piece)| (i as u32, piece))
    .collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = 280f64.to_radians();
    let body = revolve(shapes, &Revolve { place, borders: &[border], axis, start: 0.0, end: turn, solid: true })?;
    let (steps, mut sum) = (2000, 0.0);
    for i in 0..=steps {
        let weight = if i == 0 || i == steps { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
        sum += weight * wall * (2.0 * radius(low + (top - low) * f64::from(i) / f64::from(steps)) - wall);
    }
    Ok((body, turn / 2.0 * sum * (top - low) / f64::from(steps) / 3.0))
}

pub fn length(path: &[Segment]) -> f64 {
    path.iter().map(Segment::length).sum()
}

/// The round section of a pipe.
pub fn section(size: f64, wall: Option<f64>) -> f64 {
    let inside = wall.map_or(0.0, |wall| size - 2.0 * wall);
    PI / 4.0 * (size * size - inside * inside)
}

pub fn piped(name: &str, path: &[Segment], size: f64, wall: Option<f64>) -> Made {
    made(name, |shapes| pipe(shapes, &tube(path, size, wall)))
}

pub fn swept(name: &str, step: &Sweep) -> Made {
    made(name, |shapes| sweep(shapes, step))
}

pub fn swept_by(name: &str, step: &Sweep, ways: &Ways) -> Made {
    made(name, |shapes| sweep_by(shapes, step, ways))
}
