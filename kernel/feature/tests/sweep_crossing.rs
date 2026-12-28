// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A sweep whose path leads the body through itself, or makes it touch itself, is refused; a near miss is not.

#[path = "sweeps/shapes.rs"]
mod shapes;

use body::{Body, Shapes, measure};
use feature::{Stand, Sweep, Ways, sweep, sweep_by};
use geom::{Frame, Segment};
use num::{Fault, Result, Vec3};
use shapes::{arc, line, ring, screw};
use sketch::Border;
use std::f64::consts::{PI, TAU};

const SQUARE: [f64; 9] = [0.0, -2.0, -2.0, 2.0, -2.0, 2.0, 2.0, -2.0, 2.0];
const ROUND: [f64; 4] = [1.0, 2.0, 0.0, 0.0];
const CROSSES: &str = "leads the body through itself";
const TOUCHES: &str = "makes the body touch itself";

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn lines(points: &[Vec3]) -> Vec<Segment> {
    points.windows(2).map(|ends| line(ends[0], ends[1])).collect()
}

fn step<'a>(place: Frame, borders: &'a [Border], path: &'a [Segment]) -> Sweep<'a> {
    Sweep { place, borders, path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true }
}

fn made(rows: &[&[f64]], path: &[Segment]) -> Result<Body> {
    let borders: Vec<Border> = rows.iter().enumerate().map(|(k, row)| ring(row, k > 0)).collect();
    let place = Frame { origin: path[0].start_point(), ..Frame::WORLD };
    sweep(&mut Shapes::default(), &step(place, &borders, path))
}

#[track_caller]
fn refused(result: Result<Body>, words: &str) {
    match result {
        Ok(_) => panic!("made, though it {words}"),
        Err(error) => assert!(error.fault == Fault::Refused && error.to_string().contains(words), "{error}"),
    }
}

#[track_caller]
fn sound(result: Result<Body>) -> Body {
    let body = result.unwrap_or_else(|error| panic!("{error}"));
    body.mesh.check().unwrap();
    body
}

/// Up, to the side, down and back to the first leg, where it ends `end` millimetres from its middle.
fn hook(end: f64) -> Vec<Segment> {
    lines(&[v(0.0, 0.0, 0.0), v(0.0, 0.0, 20.0), v(10.0, 0.0, 20.0), v(10.0, 0.0, 10.0), v(end, 0.0, 10.0)])
}

#[test]
fn a_loop_of_lines_through_its_first_leg() {
    refused(made(&[&SQUARE], &hook(-10.0)), CROSSES);
    refused(made(&[&ROUND], &hook(-10.0)), CROSSES);
}

#[test]
fn an_end_on_a_wall() {
    for outline in [&SQUARE[..], &ROUND[..]] {
        refused(made(&[outline], &hook(2.0)), TOUCHES);
        refused(made(&[outline], &hook(1.99)), CROSSES);
        sound(made(&[outline], &hook(2.01)));
    }
    refused(made(&[&SQUARE], &hook(2.0 - 1e-5)), CROSSES);
    sound(made(&[&SQUARE], &hook(2.0 + 1e-4)));
    let hole = [0.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0];
    refused(made(&[&SQUARE, &hole], &hook(2.0)), TOUCHES);
    refused(made(&[&SQUARE, &hole], &hook(1.99)), CROSSES);
    sound(made(&[&SQUARE, &hole], &hook(2.01)));
}

/// The legs of a U with corners that are `apart` from each other.
fn legs(apart: f64) -> Vec<Segment> {
    let corners = [(0.0, 0.0), (0.0, 20.0), (-5.0, 30.0), (apart + 5.0, 30.0), (apart, 20.0), (apart, 0.0)];
    lines(&corners.map(|(x, z)| v(x, 0.0, z)))
}

#[test]
fn the_legs_of_a_u_turn() {
    refused(made(&[&SQUARE], &legs(4.0)), TOUCHES);
    refused(made(&[&SQUARE], &legs(3.99)), CROSSES);
    sound(made(&[&SQUARE], &legs(4.01)));
}

/// Two round pipes at right angles whose axes are `apart`.
fn askew(apart: f64) -> Vec<Segment> {
    let corners = [(0.0, 0.0, 0.0), (0.0, 0.0, 20.0), (10.0, 0.0, 20.0), (10.0, apart, 10.0), (-10.0, apart, 10.0)];
    lines(&corners.map(|(x, y, z)| v(x, y, z)))
}

#[test]
fn round_walls_that_meet_at_a_hair() {
    refused(made(&[&ROUND], &askew(3.999)), CROSSES);
    refused(made(&[&ROUND], &askew(3.99999)), "itself");
    refused(made(&[&ROUND], &askew(4.0)), "itself");
    sound(made(&[&ROUND], &askew(4.0001)));
    sound(made(&[&ROUND], &askew(4.001)));
    sound(made(&[&ROUND], &askew(4.01)));
    sound(made(&[&ROUND], &askew(5.0)));
}

/// Two turns of a screw of radius 10 with a round section of radius 1 that stands in a plane through the axis.
fn coil(pitch: f64) -> Result<Body> {
    let borders = [ring(&[1.0, 1.0, 0.0, 0.0], false)];
    let path = [screw(10.0, pitch, 2.0)];
    let place = Frame::new(v(10.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0)).unwrap();
    let ways = Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() };
    sweep_by(&mut Shapes::default(), &step(place, &borders, &path), &ways)
}

#[test]
fn a_coil_that_is_wound_too_tight() {
    refused(coil(1.9), CROSSES);
    refused(coil(1.999), CROSSES);
    refused(coil(2.0), "itself");
    sound(coil(2.001));
    sound(coil(2.01));
    sound(coil(3.0));
}

/// A part of a circle of radius 10 in the plane of x and z, from (0, 0, 0) upwards, by `angle`.
fn bend(angle: f64) -> Segment {
    let at = |a: f64| v(10.0 - 10.0 * a.cos(), 0.0, 10.0 * a.sin());
    arc(at(0.0), at(angle / 2.0), at(angle))
}

#[test]
fn a_circle_that_almost_comes_back() {
    for degrees in [350.0f64, 359.9, 359.999] {
        sound(made(&[&SQUARE], &[bend(degrees.to_radians())]));
        sound(made(&[&ROUND], &[bend(degrees.to_radians())]));
    }
    // Straight on from the end it runs into its own start
    let angle = 350.0f64.to_radians();
    let first = bend(angle);
    let from = first.end_point();
    let path = [first, line(from, from + v(angle.sin(), 0.0, angle.cos()) * 6.0)];
    refused(made(&[&SQUARE], &path), CROSSES);
    refused(made(&[&ROUND], &path), CROSSES);
}

#[test]
fn a_circle_walked_one_and_a_half_times() {
    let path = [bend(PI), Segment { curve: bend(PI).curve, start: PI, end: TAU }, bend(PI)];
    refused(made(&[&SQUARE], &path), CROSSES);
    refused(made(&[&ROUND], &path), CROSSES);
    sound(made(&[&ROUND], &path[..2]));
}

#[test]
fn far_away_and_tiny_on_huge() {
    let by = v(1e4, -1e4, 5e3);
    let moved = |path: Vec<Segment>| -> Vec<Segment> {
        path.iter().map(|s| line(s.start_point() + by, s.end_point() + by)).collect()
    };
    refused(made(&[&SQUARE], &moved(hook(2.0))), TOUCHES);
    refused(made(&[&SQUARE], &moved(hook(1.99))), CROSSES);
    sound(made(&[&SQUARE], &moved(hook(2.01))));
    let thin = [0.0, -0.01, -0.01, 0.01, -0.01, 0.01, 0.01, -0.01, 0.01];
    let large = |end: f64| {
        let corners = [(0.0, 0.0), (0.0, 2000.0), (1000.0, 2000.0), (1000.0, 1000.0), (end, 1000.0)];
        lines(&corners.map(|(x, z)| v(x, 0.0, z)))
    };
    sound(made(&[&thin], &large(0.02)));
    refused(made(&[&thin], &large(0.01)), TOUCHES);
    refused(made(&[&thin], &large(0.009)), CROSSES);
}

#[test]
fn thin_walls_tips_and_sharp_corners_are_good() {
    let leaf = [0.0, -5.0, 0.0, 5.0, 0.0, 0.0, 0.01];
    let path = [bend(2.0)];
    sound(made(&[&leaf], &path));
    let pipe = [[1.0, 2.0, 0.0, 0.0], [1.0, 1.999, 0.0, 0.0]];
    sound(made(&[&pipe[0], &pipe[1]], &path));
    sound(made(&[&pipe[0], &pipe[1]], &legs(5.0)));
    let borders = [ring(&ROUND, false)];
    for path in [vec![bend(2.0)], vec![line(Vec3::ZERO, v(0.0, 0.0, 20.0))]] {
        let step = Sweep { scale: 1e-4, ..step(Frame::WORLD, &borders, &path) };
        sound(sweep(&mut Shapes::default(), &step));
    }
    // A corner of 170 degrees
    let turn = 170.0f64.to_radians();
    let small = [0.0, -0.2, -0.2, 0.2, -0.2, 0.2, 0.2, -0.2, 0.2];
    let back = v(0.0, 0.0, 20.0) + v(turn.sin(), 0.0, turn.cos()) * 20.0;
    sound(made(&[&small], &lines(&[Vec3::ZERO, v(0.0, 0.0, 20.0), back])));
}

#[test]
fn the_same_place_each_time() {
    let one = made(&[&ROUND], &hook(-10.0)).unwrap_err().to_string();
    assert_eq!(one, made(&[&ROUND], &hook(-10.0)).unwrap_err().to_string());
    let touch = made(&[&SQUARE], &hook(2.0)).unwrap_err().to_string();
    assert!(touch.contains("near (2, "), "{touch}");
}

/// Some 100 000 triangles: the time of the whole sweep is printed.
#[test]
fn a_large_body_is_searched_quickly() {
    let borders = [ring(&ROUND, false)];
    let path = [screw(20.0, 6.0, 0.7)];
    let place = Frame::new(v(20.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0)).unwrap();
    let ways = Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() };
    let mut shapes = Shapes::default();
    let start = std::time::Instant::now();
    let body = sweep_by(&mut shapes, &step(place, &borders, &path), &ways).unwrap();
    let time = start.elapsed();
    println!("{} triangles in {time:?}", body.mesh.triangles.len());
    assert!(body.mesh.triangles.len() > 50_000);
    let start = std::time::Instant::now();
    let size = measure(&shapes, &body).unwrap();
    println!("measured in {:?}", start.elapsed());
    // Pappus: the area of the section times the way of its middle around the axis
    let volume = PI * 4.0 * TAU * 20.0 * 0.7;
    assert!((size.volume - volume).abs() < 1e-4 * volume, "{} {volume}", size.volume);
}

#[test]
fn surface_bodies_and_outlines_that_touch_themselves() {
    let open: Border = ring(&SQUARE, false).into_iter().take(3).collect();
    let borders = [open];
    let sheet = |path: &[Segment]| {
        let step = Sweep { solid: false, ..step(Frame::WORLD, &borders, path) };
        sweep(&mut Shapes::default(), &step)
    };
    refused(sheet(&hook(-10.0)), CROSSES);
    assert!(sheet(&hook(3.0)).is_ok());
    // Two corners in one point make walls that touch all along the way; a path through itself is still refused
    let bow = [0.0, -2.0, -2.0, 0.0, 0.0, 2.0, -2.0, 2.0, 2.0, 0.0, 0.0, -2.0, 2.0];
    sound(made(&[&bow], &hook(3.0)));
    refused(made(&[&bow], &hook(-10.0)), CROSSES);
}
