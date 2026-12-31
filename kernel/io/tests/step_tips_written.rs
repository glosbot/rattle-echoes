// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces with the tips of a surface in them, written by us: a lemon with a window, pieces of a lemon and an apple whose
//! borders meet in the tips, and a ball with holes alone. Each has to have a seam from tip to tip, or a surface that begins
//! beside it, and then other programs read it as it is: the notes of the writer say so where they do not.

mod placed;

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::faces::Piece;
use body::{Shapes, faces, measure};
use feature::surface::stitch_pieces;
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use io::step;
use io::{Item, Part, Scene};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

#[test]
fn faces_around_tips_are_written_for_every_reader() {
    const CASES: [&str; 14] = [
        "lemon",
        "apple",
        "pear",
        "lemon_window",
        "apple_window",
        "lemon_drilled",
        "lemon_quarter",
        "apple_quarter",
        "lemon_upper_eighth",
        "lemon_nurbs",
        "lemon_mirrored",
        "lemon_hollow",
        "ball_window",
        "ball_slots",
    ];
    let mut wrong = Vec::new();
    for case in CASES {
        let file = format!("tips_{case}");
        for exact in &placed::bodies(&placed::read(&file, false).unwrap()).unwrap() {
            let mut shapes = Shapes::default();
            let body = faces::body(&mut shapes, exact).unwrap();
            let items = vec![Item { name: case, part: 0, place: None }];
            let parts = vec![Part { name: case, body: &body, look: None, faces: Vec::new() }];
            let scene = Scene { name: case, program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
            let made = step::model(&scene).unwrap();
            if !made.notes.is_empty() {
                wrong.push(format!("{case}: {:?}", made.notes));
            }
            let bytes = step::write(&made.model, &step::Header::default()).unwrap();
            // For OpenCascade, see `cases/judged/step.md`
            if let Ok(folder) = std::env::var("STEP_WRITTEN") {
                std::fs::write(format!("{folder}/{case}.step"), &bytes).unwrap();
            }
            let back = step::read(&bytes).unwrap();
            let mut again = Shapes::default();
            match faces::body(&mut again, &back.model.products[0].bodies[0]) {
                Ok(read) => {
                    let (one, two) = (measure(&shapes, &body).unwrap(), measure(&again, &read).unwrap());
                    let off = |a: f64, b: f64| (a / b - 1.0).abs();
                    if off(one.volume, two.volume) > 1e-6 || off(one.area, two.area) > 1e-6 {
                        wrong.push(format!("{case}: {one:?} is read as {two:?}"));
                    }
                }
                Err(error) => wrong.push(format!("{case}: {error}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A turned arc with windows: from u to u around the axis and from angle to angle of the arc. `out` is how far its middle
/// lies from the axis: behind it a lemon, before it an apple, on it a ball.
struct Turned {
    out: f64,
    windows: &'static [[f64; 4]],
}

const RADIUS: f64 = 17.8;

impl Turned {
    fn tip(&self) -> f64 {
        (-self.out / RADIUS).acos()
    }

    fn surface(&self) -> Surface {
        if self.out == 0.0 {
            return Surface::Sphere { frame: Frame::WORLD, radius: RADIUS };
        }
        let mut curve = self.meridian(0.0, -self.tip(), self.tip()).to_spline();
        let last = curve.points.len() - 1;
        curve.points[0].x = 0.0;
        curve.points[last].x = 0.0;
        Surface::Spline(Arc::new(SplineSurface::revolved(&curve, &Frame::WORLD, 0.0, TAU)))
    }

    fn meridian(&self, u: f64, from: f64, to: f64) -> Segment {
        let x = Vec3::new(u.cos(), u.sin(), 0.0);
        let frame = Frame { origin: x * self.out, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        Segment { curve: Curve::Circle { frame, radius: RADIUS }, start: from, end: to }
    }

    fn parallel(&self, a: f64, from: f64, to: f64) -> Segment {
        let frame = Frame { origin: Vec3::Z * (RADIUS * a.sin()), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius: self.out + RADIUS * a.cos() }, start: from, end: to }
    }

    /// The skin with its windows as holes.
    fn skin(&self) -> Piece {
        let hole = |&[u0, u1, a0, a1]: &[f64; 4]| {
            vec![
                self.meridian(u0, a0, a1),
                self.parallel(a1, u0, u1),
                self.meridian(u1, a1, a0),
                self.parallel(a0, u1, u0),
            ]
        };
        Piece { surface: self.surface(), borders: self.windows.iter().map(hole).collect() }
    }

    fn area(&self) -> f64 {
        let part = |u: f64, a: f64, b: f64| u * RADIUS * (self.out * (b - a) + RADIUS * (b.sin() - a.sin()));
        let gone: f64 = self.windows.iter().map(|&[u0, u1, a0, a1]| part(u1 - u0, a0, a1)).sum();
        part(TAU, -self.tip(), self.tip()) - gone
    }
}

/// Two windows that together reach all around: every line from tip to tip crosses one.
const ACROSS: &[[f64; 4]] = &[[0.0, 4.0, -0.5, -0.1], [3.5, 6.8, 0.1, 0.5]];
/// Three rows of windows, each turned against the one below.
const ROWS: &[[f64; 4]] = &[
    [0.2, 1.6, -0.6, -0.25],
    [2.3, 3.7, -0.6, -0.25],
    [4.4, 5.8, -0.6, -0.25],
    [1.25, 2.65, -0.15, 0.2],
    [3.35, 4.75, -0.15, 0.2],
    [5.45, 6.85, -0.15, 0.2],
    [0.2, 1.6, 0.3, 0.65],
    [2.3, 3.7, 0.3, 0.65],
    [4.4, 5.8, 0.3, 0.65],
];

/// Faces that hold both tips and have no line from tip to tip beside their holes: the seam goes through a window.
#[test]
fn a_seam_through_windows() {
    let cases = [
        ("lemon_across", -7.8, ACROSS),
        ("apple_across", 7.8, ACROSS),
        ("ball_across", 0.0, ACROSS),
        ("lemon_rows", -7.8, ROWS),
        ("apple_rows", 7.8, ROWS),
        ("ball_rows", 0.0, ROWS),
    ];
    let mut wrong = Vec::new();
    for (case, out, windows) in cases {
        let shape = Turned { out, windows };
        let mut shapes = Shapes::default();
        let sewn = stitch_pieces(&mut shapes, &[shape.skin()], 1e-5, false).unwrap();
        let body = &sewn.bodies[0];
        let items = vec![Item { name: case, part: 0, place: None }];
        let parts = vec![Part { name: case, body, look: None, faces: Vec::new() }];
        let scene = Scene { name: case, program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
        let made = step::model(&scene).unwrap();
        if !made.notes.is_empty() {
            wrong.push(format!("{case}: {:?}", made.notes));
        }
        let bytes = step::write(&made.model, &step::Header::default()).unwrap();
        if let Ok(folder) = std::env::var("STEP_WRITTEN") {
            std::fs::write(format!("{folder}/{case}.step"), &bytes).unwrap();
        }
        println!("{case}: area {:.6}", shape.area());
        let back = step::read(&bytes).unwrap();
        let mut again = Shapes::default();
        match faces::body(&mut again, &back.model.products[0].bodies[0]) {
            Ok(read) => {
                let area = measure(&again, &read).unwrap().area;
                if (area / shape.area() - 1.0).abs() > 1e-5 {
                    wrong.push(format!("{case}: the area {area} for {}", shape.area()));
                }
            }
            Err(error) => wrong.push(format!("{case}: {error}")),
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}
