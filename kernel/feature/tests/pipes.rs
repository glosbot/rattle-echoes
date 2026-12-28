// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pipes and frames against volumes and areas worked out by hand. Where the centre of a section rides on the path,
//! the volume is the area of the section times the length of the path, in cut corners too.

#[path = "sweeps/shapes.rs"]
mod shapes;

use body::{Body, Shapes, measure, topology};
use feature::{Evolved, PathCorners, Pipe, PipeSection, evolved, pipe};
use geom::{Frame, Segment};
use num::{Fault, Result, Vec3};
use shapes::{arc, curve, line, ring, screw};
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn lines(points: &[Vec3]) -> Vec<Segment> {
    points.windows(2).map(|p| line(p[0], p[1])).collect()
}

fn plain(path: &[Segment], section: PipeSection, size: f64) -> Pipe<'_> {
    Pipe { path, section, size, wall: None, corners: PathCorners::Cut, part: 1.0 }
}

fn made(shapes: &mut Shapes, step: &Pipe) -> Body {
    let body = pipe(shapes, step).expect("a pipe");
    assert_eq!(body.mesh.check(), Ok(()));
    body
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    measure(shapes, body).expect("a size").volume
}

fn near(one: f64, two: f64, by: f64) {
    assert!((one - two).abs() <= by, "{one} is not {two}");
}

/// The area of a section, and the first moment of its half that lies outside a corner whose outer side is along x.
fn area(section: PipeSection, size: f64) -> f64 {
    match section {
        PipeSection::Round => PI * size * size / 4.0,
        PipeSection::Square => size * size,
        PipeSection::Triangle => 3f64.sqrt() / 4.0 * size * size,
    }
}

const ALL: [PipeSection; 3] = [PipeSection::Round, PipeSection::Square, PipeSection::Triangle];

#[test]
fn straight_full_and_hollow() {
    let path = lines(&[Vec3::ZERO, v(0.0, 0.0, 30.0)]);
    for section in ALL {
        let mut shapes = Shapes::default();
        let full = made(&mut shapes, &plain(&path, section, 6.0));
        near(volume(&shapes, &full), 30.0 * area(section, 6.0), 1e-3);
        let hollow = made(&mut shapes, &Pipe { wall: Some(0.5), ..plain(&path, section, 6.0) });
        // The inside of a section is smaller by the wall on each side
        let inside = match section {
            PipeSection::Triangle => 6.0 - 2.0 * 3f64.sqrt() * 0.5,
            _ => 5.0,
        };
        near(volume(&shapes, &hollow), 30.0 * (area(section, 6.0) - area(section, inside)), 1e-3);
        let faces = match section {
            PipeSection::Round => 4,
            PipeSection::Square => 10,
            PipeSection::Triangle => 8,
        };
        assert_eq!(topology(&shapes, &hollow).expect("faces").faces.len(), faces);
    }
}

#[test]
fn a_level_pipe_stands_upright() {
    // On a level path the corner of a triangle and two sides of a square point up and down
    let path = lines(&[Vec3::ZERO, v(20.0, 0.0, 0.0)]);
    let mut shapes = Shapes::default();
    let square = made(&mut shapes, &plain(&path, PipeSection::Square, 4.0));
    let size = measure(&shapes, &square).expect("a size");
    assert!((size.low - v(0.0, -2.0, -2.0)).length() < 1e-9 && (size.high - v(20.0, 2.0, 2.0)).length() < 1e-9);
    let triangle = made(&mut shapes, &plain(&path, PipeSection::Triangle, 6.0));
    let size = measure(&shapes, &triangle).expect("a size");
    let r = 3f64.sqrt();
    assert!((size.low - v(0.0, -3.0, -r)).length() < 1e-9 && (size.high - v(20.0, 3.0, 2.0 * r)).length() < 1e-9);
}

#[test]
fn around_cut_and_rounded_corners() {
    let path = lines(&[Vec3::ZERO, v(0.0, 0.0, 20.0), v(20.0, 0.0, 20.0)]);
    for section in ALL {
        let mut shapes = Shapes::default();
        let cut = made(&mut shapes, &plain(&path, section, 4.0));
        near(volume(&shapes, &cut), 40.0 * area(section, 4.0), 1e-3);
        let rounded = made(&mut shapes, &Pipe { corners: PathCorners::Rounded, ..plain(&path, section, 4.0) });
        // The half outside the corner turns around it instead of reaching out: (2 tan(45°) − 90°) times its moment
        // about the path. The path goes up, so x of the section is world x and the outer side of the corner is -x.
        let moment = match section {
            PipeSection::Round => 2.0 * 8.0 / 3.0,
            PipeSection::Square => 8.0,
            // Half a side of 4: the corner points to +y, so the half x < 0 is a triangle with the centre 2/3 out
            PipeSection::Triangle => area(section, 4.0) / 2.0 * 2.0 / 3.0,
        };
        near(volume(&shapes, &rounded), 40.0 * area(section, 4.0) - (2.0 - PI / 2.0) * moment, 1e-3);
    }
}

#[test]
fn along_arcs_splines_and_closed_paths() {
    let quarter = [arc(Vec3::ZERO, v(10.0 - 50f64.sqrt(), 0.0, 50f64.sqrt()), v(10.0, 0.0, 10.0))];
    let wave = [curve(vec![Vec3::ZERO, v(0.0, 0.0, 10.0), v(12.0, 5.0, 14.0), v(20.0, 0.0, 30.0)])];
    let square = lines(&[Vec3::ZERO, v(30.0, 0.0, 0.0), v(30.0, 20.0, 0.0), v(0.0, 20.0, 0.0), Vec3::ZERO]);
    let circle = [Segment { curve: geom::Curve::Circle { frame: Frame::WORLD, radius: 15.0 }, start: 0.0, end: TAU }];
    for section in ALL {
        let mut shapes = Shapes::default();
        for (path, length) in
            [(&quarter[..], 5.0 * PI), (&wave[..], wave[0].length()), (&square[..], 100.0), (&circle[..], 30.0 * PI)]
        {
            let body = made(&mut shapes, &plain(path, section, 3.0));
            near(volume(&shapes, &body), length * area(section, 3.0), 2e-3 * length);
        }
        let hollow = made(&mut shapes, &Pipe { wall: Some(0.4), ..plain(&circle, section, 3.0) });
        let inside = match section {
            PipeSection::Triangle => 3.0 - 0.8 * 3f64.sqrt(),
            _ => 2.2,
        };
        near(volume(&shapes, &hollow), 30.0 * PI * (area(section, 3.0) - area(section, inside)), 0.1);
    }
}

#[test]
fn a_part_of_the_path_and_far_and_tiny() {
    let path = lines(&[Vec3::ZERO, v(0.0, 0.0, 20.0), v(20.0, 0.0, 20.0)]);
    let mut shapes = Shapes::default();
    let half = made(&mut shapes, &Pipe { part: 0.75, ..plain(&path, PipeSection::Square, 4.0) });
    near(volume(&shapes, &half), 16.0 * 30.0, 1e-9);
    let base = v(1e4, -1e4, 5e3);
    let far = lines(&[base, base + Vec3::Z * 20.0, base + v(20.0, 0.0, 20.0)]);
    let body = made(&mut shapes, &plain(&far, PipeSection::Square, 4.0));
    near(volume(&shapes, &body), 640.0, 1e-5);
    let tiny = lines(&[Vec3::ZERO, v(0.0, 0.01, 0.0)]);
    let body = made(&mut shapes, &plain(&tiny, PipeSection::Square, 0.001));
    near(volume(&shapes, &body), 1e-8, 1e-14);
}

fn refused(result: Result<Body>) -> String {
    let error = result.expect_err("has to be refused");
    assert_ne!(error.fault, Fault::Missing, "{error}");
    error.to_string()
}

#[test]
fn pipes_that_cannot_be() {
    let path = lines(&[Vec3::ZERO, v(0.0, 0.0, 30.0)]);
    let mut shapes = Shapes::default();
    for size in [0.0, -1.0, f64::NAN] {
        refused(pipe(&mut shapes, &plain(&path, PipeSection::Round, size)));
    }
    for (section, wall) in [(PipeSection::Round, 3.0), (PipeSection::Square, 3.5), (PipeSection::Triangle, 1.8)] {
        refused(pipe(&mut shapes, &Pipe { wall: Some(wall), ..plain(&path, section, 6.0) }));
    }
    refused(pipe(&mut shapes, &Pipe { wall: Some(0.0), ..plain(&path, PipeSection::Round, 6.0) }));
    refused(pipe(&mut shapes, &plain(&[], PipeSection::Round, 6.0)));
    refused(pipe(&mut shapes, &Pipe { part: 0.0, ..plain(&path, PipeSection::Round, 6.0) }));
    refused(pipe(&mut shapes, &Pipe { corners: PathCorners::Carried, ..plain(&path, PipeSection::Round, 6.0) }));
    // An arc of radius 2 cannot carry a section that reaches 3 towards its centre
    let tight = [arc(Vec3::ZERO, v(2.0 - 2f64.sqrt(), 0.0, 2f64.sqrt()), v(2.0, 0.0, 2.0))];
    refused(pipe(&mut shapes, &plain(&tight, PipeSection::Round, 6.0)));
    // A piece shorter than the corners on both its sides need
    let short = lines(&[Vec3::ZERO, v(0.0, 0.0, 20.0), v(3.0, 0.0, 20.0), v(3.0, 0.0, 0.0)]);
    refused(pipe(&mut shapes, &plain(&short, PipeSection::Square, 4.0)));
}

#[test]
fn a_path_that_meets_itself() {
    let cross = [(20.0, 0.0), (20.0, 20.0), (10.0, 20.0), (10.0, -10.0)];
    let path = |points: &[(f64, f64)]| {
        let mut all = vec![Vec3::ZERO];
        all.extend(points.iter().map(|&(x, y)| v(x, y, 0.0)));
        lines(&all)
    };
    for section in ALL {
        let mut shapes = Shapes::default();
        let message = refused(pipe(&mut shapes, &plain(&path(&cross), section, 2.0)));
        assert!(message.contains("itself"), "{message}");
    }
    // An end that stops against the side of the first leg touches it; 0.1 short of it the pipe is good
    let mut shapes = Shapes::default();
    let touches = [(40.0, 0.0), (40.0, 20.0), (20.0, 20.0), (20.0, 2.0)];
    refused(pipe(&mut shapes, &plain(&path(&touches), PipeSection::Square, 4.0)));
    let short = [(40.0, 0.0), (40.0, 20.0), (20.0, 20.0), (20.0, 2.1)];
    made(&mut shapes, &plain(&path(&short), PipeSection::Square, 4.0));
}

#[test]
fn springs() {
    let mut shapes = Shapes::default();
    let wire = [screw(5.0, 4.0, 2.0)];
    let body = made(&mut shapes, &plain(&wire, PipeSection::Round, 1.0));
    // Turns of length √((2π 5)² + 4²)
    near(volume(&shapes, &body), PI / 4.0 * 2.0 * (10.0 * PI).hypot(4.0), 1e-3);
    // Turns closer together than the wire is thick
    let message = refused(pipe(&mut shapes, &plain(&[screw(5.0, 0.8, 3.0)], PipeSection::Round, 1.0)));
    assert!(message.contains("itself"), "{message}");
}

/// A closed or open outline through corners in its plane.
fn outline(points: &[(f64, f64)], closed: bool) -> Border {
    let mut all: Vec<Vec3> = points.iter().map(|&(x, y)| v(x, y, 0.0)).collect();
    if closed {
        all.push(all[0]);
    }
    lines(&all).into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()
}

/// A rectangle from x0 to x1 and y0 to y1 as a section.
fn strip(x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<Border> {
    vec![ring(&[0.0, x0, y0, x1, y0, x1, y1, x0, y1], false)]
}

fn frame(shapes: &mut Shapes, border: &Border, section: &[Border], corners: PathCorners) -> Result<Body> {
    let body = evolved(shapes, &Evolved { place: Frame::WORLD, outline: border, section, corners })?;
    assert_eq!(body.mesh.check(), Ok(()));
    Ok(body)
}

fn framed(border: &Border, section: &[Border], corners: PathCorners) -> f64 {
    let mut shapes = Shapes::default();
    let body = frame(&mut shapes, border, section, corners).expect("a frame");
    volume(&shapes, &body)
}

const RECTANGLE: [(f64, f64); 4] = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];

#[test]
fn frames_around_a_rectangle() {
    let border = outline(&RECTANGLE, true);
    // Outwards, inwards and on both sides, 2 mm thick upwards
    near(framed(&border, &strip(0.0, 3.0, 0.0, 2.0), PathCorners::Cut), 2.0 * (36.0 * 26.0 - 600.0), 1e-9);
    near(framed(&border, &strip(-3.0, 0.0, 0.0, 2.0), PathCorners::Cut), 2.0 * (600.0 - 24.0 * 14.0), 1e-9);
    near(framed(&border, &strip(-1.0, 3.0, 0.0, 2.0), PathCorners::Cut), 2.0 * (36.0 * 26.0 - 28.0 * 18.0), 1e-9);
    near(framed(&border, &strip(0.0, 3.0, 0.0, 2.0), PathCorners::Rounded), 2.0 * (6.0 * 50.0 + 9.0 * PI), 1e-4);
    // Given clockwise it is the same frame
    let reversed: Vec<(f64, f64)> = RECTANGLE.iter().rev().copied().collect();
    let other = outline(&reversed, true);
    near(framed(&other, &strip(0.0, 3.0, 0.0, 2.0), PathCorners::Cut), 2.0 * (36.0 * 26.0 - 600.0), 1e-9);
    let mut shapes = Shapes::default();
    let body = frame(&mut shapes, &border, &strip(0.0, 3.0, 0.0, 2.0), PathCorners::Cut).expect("a frame");
    let size = measure(&shapes, &body).expect("a size");
    assert!((size.low - v(-3.0, -3.0, 0.0)).length() < 1e-9 && (size.high - v(33.0, 23.0, 2.0)).length() < 1e-9);
    assert_eq!(topology(&shapes, &body).expect("faces").faces.len(), 10);
}

#[test]
fn an_inner_corner_and_a_triangle() {
    // An L of 30 x 30 with a notch of 15 x 15: five corners turn out and one in
    let l = outline(&[(0.0, 0.0), (30.0, 0.0), (30.0, 15.0), (15.0, 15.0), (15.0, 30.0), (0.0, 30.0)], true);
    let section = strip(0.0, 2.0, 0.0, 1.0);
    near(framed(&l, &section, PathCorners::Cut), 120.0 * 2.0 + 4.0 * 4.0, 1e-9);
    near(framed(&l, &section, PathCorners::Rounded), 120.0 * 2.0 + 4.0 * (5.0 * PI / 4.0 - 1.0), 1e-4);
    near(framed(&l, &strip(-2.0, 0.0, 0.0, 1.0), PathCorners::Cut), 120.0 * 2.0 - 4.0 * 4.0, 1e-9);
    // A right triangle 30, 40, 50: the offset by d adds P d + d² Σ tan(turn / 2)
    let t = outline(&[(0.0, 0.0), (40.0, 0.0), (0.0, 30.0)], true);
    let tans: f64 = [90.0f64, 180.0 - (0.75f64).atan().to_degrees(), 180.0 - (4.0f64 / 3.0).atan().to_degrees()]
        .iter()
        .map(|turn| (turn.to_radians() / 2.0).tan())
        .sum();
    near(framed(&t, &section, PathCorners::Cut), 120.0 * 2.0 + 4.0 * tans, 1e-9);
}

#[test]
fn circles_slots_and_splines() {
    let circle: Border = ring(&[1.0, 10.0, 0.0, 0.0], false);
    // Pappus: a triangle of area 2 whose centre is 1 outside
    let triangle = vec![ring(&[0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 4.0 / 3.0], false)];
    near(framed(&circle, &triangle, PathCorners::Cut), TAU * 11.0 * 2.0, 1e-4);
    // A slot 20 long and 10 wide: a circle's worth of turning
    let slot: Border = ring(&[2.0, 30.0, 10.0, 5.0 - 1e-9], false);
    near(framed(&slot, &strip(0.0, 2.0, 0.0, 1.0), PathCorners::Cut), 2.0 * (40.0 + TAU * 5.0) + TAU * 2.0, 1e-3);
    // Arcs and lines: a rectangle with round corners, inwards
    let soft: Border = ring(&[2.0, 30.0, 20.0, 4.0], false);
    let long = 2.0 * (22.0 + 12.0) + TAU * 4.0;
    near(framed(&soft, &strip(-2.0, 0.0, 0.0, 1.0), PathCorners::Cut), 2.0 * long - TAU * 2.0, 1e-3);
    // The centre of the section on an open spline: the area times its length
    let wave = curve(vec![Vec3::ZERO, v(10.0, 0.0, 0.0), v(10.0, 12.0, 0.0), v(25.0, 12.0, 0.0)]);
    let length = wave.length();
    near(framed(&vec![(0, wave)], &strip(-1.0, 1.0, 0.0, 1.0), PathCorners::Cut), 2.0 * length, 1e-3 * length);
}

#[test]
fn corners_beside_a_spline() {
    // A dome: a line and a curve that leaves it at a right angle. Outwards, the area that a convex outline gains by a
    // rounded offset is P d + π d² (Steiner), whatever its curves are.
    let dome = curve(vec![v(20.0, 0.0, 0.0), v(20.0, 16.0, 0.0), v(0.0, 16.0, 0.0), Vec3::ZERO]);
    let long = 20.0 + dome.length();
    let border: Border = vec![(0, line(Vec3::ZERO, v(20.0, 0.0, 0.0))), (1, dome)];
    near(framed(&border, &strip(0.0, 2.0, 0.0, 1.0), PathCorners::Rounded), 2.0 * long + 4.0 * PI, 1e-3);
}

#[test]
fn open_outlines() {
    // Turns left: the right side is the outer one. A L + 2 tan(45°) A xc
    let corner = outline(&[(0.0, 0.0), (20.0, 0.0), (20.0, 15.0)], false);
    near(framed(&corner, &strip(0.0, 2.0, 0.0, 1.0), PathCorners::Cut), 2.0 * 35.0 + 2.0 * 2.0, 1e-9);
    near(framed(&corner, &strip(-2.0, 0.0, 0.0, 1.0), PathCorners::Cut), 2.0 * 35.0 - 2.0 * 2.0, 1e-9);
    // Rounded: a quarter of a disc instead of a square of 2 x 2 outside
    near(framed(&corner, &strip(0.0, 2.0, 0.0, 1.0), PathCorners::Rounded), 2.0 * 35.0 + PI, 1e-4);
    let straight = outline(&[(0.0, 0.0), (20.0, 0.0)], false);
    let mut shapes = Shapes::default();
    let body = frame(&mut shapes, &straight, &strip(1.0, 3.0, 0.0, 1.0), PathCorners::Cut).expect("a bar");
    let size = measure(&shapes, &body).expect("a size");
    // To the right of +x is -y
    assert!((size.low - v(0.0, -3.0, 0.0)).length() < 1e-9 && (size.high - v(20.0, -1.0, 1.0)).length() < 1e-9);
}

#[test]
fn holes_planes_and_distances() {
    let border = outline(&RECTANGLE, true);
    let tube = vec![
        ring(&[0.0, 0.0, 0.0, 4.0, 0.0, 4.0, 4.0, 0.0, 4.0], false),
        ring(&[0.0, 1.0, 1.0, 3.0, 1.0, 3.0, 3.0, 1.0, 3.0], true),
    ];
    near(framed(&border, &tube, PathCorners::Cut), 12.0 * (100.0 + 8.0 * 2.0), 1e-9);
    // The same on a slanted plane far away
    let place = Frame::new(v(1e4, 2e3, -3e3), v(1.0, 2.0, 2.0), v(2.0, -2.0, 1.0)).expect("a frame");
    let mut shapes = Shapes::default();
    let step = Evolved { place, outline: &border, section: &strip(0.0, 3.0, 0.0, 2.0), corners: PathCorners::Cut };
    let body = evolved(&mut shapes, &step).expect("a frame");
    near(volume(&shapes, &body), 672.0, 1e-6);
    // Tiny
    let small = outline(&[(0.0, 0.0), (0.03, 0.0), (0.03, 0.02), (0.0, 0.02)], true);
    near(framed(&small, &strip(0.0, 0.003, 0.0, 0.002), PathCorners::Cut), 0.002 * (0.036 * 0.026 - 0.0006), 1e-13);
}

#[test]
fn frames_that_cannot_be() {
    let section = strip(-3.0, 0.0, 0.0, 1.0);
    let mut shapes = Shapes::default();
    let mut no = |border: &Border, section: &[Border], corners: PathCorners| {
        let step = Evolved { place: Frame::WORLD, outline: border, section, corners };
        refused(evolved(&mut shapes, &step))
    };
    // Narrower than twice the reach inwards
    no(&outline(&[(0.0, 0.0), (30.0, 0.0), (30.0, 5.0), (0.0, 5.0)], true), &section, PathCorners::Cut);
    // Exactly twice: the two walls would lie on each other
    no(&outline(&[(0.0, 0.0), (30.0, 0.0), (30.0, 6.0), (0.0, 6.0)], true), &section, PathCorners::Cut);
    // Two rooms with a neck of 4 between them: the sides of the neck lie far apart along the outline
    let neck = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 8.0),
        (30.0, 8.0),
        (30.0, 0.0),
        (50.0, 0.0),
        (50.0, 20.0),
        (30.0, 20.0),
        (30.0, 12.0),
        (20.0, 12.0),
        (20.0, 20.0),
        (0.0, 20.0),
    ];
    let message = no(&outline(&neck, true), &section, PathCorners::Cut);
    assert!(message.contains("itself"), "{message}");
    // A slot of 4 that opens outwards, and a section that reaches 3 into it from both sides
    let slot =
        [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (22.0, 30.0), (22.0, 10.0), (18.0, 10.0), (18.0, 30.0), (0.0, 30.0)];
    no(&outline(&slot, true), &strip(0.0, 3.0, 0.0, 1.0), PathCorners::Cut);
    no(&outline(&slot, true), &strip(0.0, 3.0, 0.0, 1.0), PathCorners::Rounded);
    // An outline that crosses itself, one that leaves its plane, no section, a section that crosses itself
    no(&outline(&[(0.0, 0.0), (20.0, 20.0), (20.0, 0.0), (0.0, 20.0)], true), &section, PathCorners::Cut);
    let steep: Border = vec![(0, line(Vec3::ZERO, v(10.0, 0.0, 1.0)))];
    no(&steep, &section, PathCorners::Cut);
    let good = outline(&RECTANGLE, true);
    no(&good, &[], PathCorners::Cut);
    no(&good, &[ring(&[0.0, 0.0, 0.0, 2.0, 2.0, 2.0, 0.0, 0.0, 2.0], false)], PathCorners::Cut);
    no(&good, &section, PathCorners::Carried);
    no(&Vec::new(), &section, PathCorners::Cut);
    // An arc of radius 2 cannot carry a section that reaches 3 inwards
    let round: Border = ring(&[1.0, 2.0, 0.0, 0.0], false);
    no(&round, &section, PathCorners::Cut);
}
