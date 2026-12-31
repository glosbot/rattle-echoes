// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball valve: the skin of the ball is one face over almost all of a sphere.

use super::turned::{arc, aside};
use crate::draw::{block, level, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut,
    file::faces::{Piece, sew},
    join, measure, moved,
    solid::sphere,
    surface::{Surface, stitch_pieces},
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "valve",
    name: "Ball valve",
    about: "The ball of a tap, bored through and slotted for its stem. What is left of the sphere is one face with three \
            holes; a cylinder lines the bore and three flat faces the slot.",
    look_at: "The valve is cut open. Turn the handle: the bore of the ball swings out of line with the pipe and shuts it. \
              The single face of the ball stands beside it.",
    variants: &["a face over almost all of a sphere, a face around both tips of a surface"],
    settings: &[
        Setting::length("radius", "Radius of the ball", 12.0, 10.0, 16.0),
        Setting::factor("bore", "Bore, as a share of the ball", 0.55, 0.4, 0.62),
        Setting::length("slot", "Width of the slot", 4.0, 3.0, 5.0),
        Setting::angle("closing", "Turned from open", 35.0, 0.0, 90.0),
    ],
    build,
};

/// The floor of the slot, as a share of the radius.
const FLOOR: f64 = 0.72;

/// The five faces of a ball with a bore along y and a slot across the top, along y too.
fn ball(r: f64, hole: f64, a: f64, floor: f64) -> Result<Vec<Piece>> {
    let end = (r * r - hole * hole).sqrt();
    let c = (r * r - a * a - floor * floor).sqrt();
    // A circle around the y axis, at a distance along it.
    let round = |y: f64, from, to| {
        let frame = Frame { origin: Vec3::Y * y, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
        Segment { curve: Curve::Circle { frame, radius: hole }, start: from, end: to }
    };
    // The arc in a side wall of the slot, over the top, from the side +y to -y or back.
    let rho = (r * r - a * a).sqrt();
    let low = (floor / rho).asin();
    let side = |x: f64, from, to| {
        let frame = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        Segment { curve: Curve::Circle { frame, radius: rho }, start: from, end: to }
    };
    // The arcs of the sphere at the height of the floor.
    let m = (r * r - floor * floor).sqrt();
    let at = |x: f64, y: f64| y.atan2(x);
    let edge = |from, to| arc(floor, m, from, to);
    let sphere_face = Piece {
        surface: Surface::Sphere { frame: Frame::WORLD, radius: r },
        borders: vec![
            vec![round(end, TAU, 0.0)],
            vec![round(-end, 0.0, TAU)],
            vec![
                side(-a, PI - low, low),
                edge(at(-a, c), at(a, c)),
                side(a, low, PI - low),
                edge(at(a, -c), at(-a, -c)),
            ],
        ],
    };
    let bore = Piece {
        surface: Surface::Cylinder {
            frame: Frame { origin: -Vec3::Y * end, x: Vec3::Z, y: Vec3::X, z: Vec3::Y },
            radius: hole,
        },
        borders: vec![vec![round(-end, 0.0, TAU)], vec![round(end, TAU, 0.0)]],
    };
    let corner = |x: f64, y: f64| Vec3::new(x, y, floor);
    let mut all = vec![sphere_face, bore];
    for x in [-a, a] {
        let frame = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let border = vec![line(corner(x, -c), corner(x, c))?, side(x, low, PI - low)];
        all.push(Piece { surface: Surface::Plane { frame }, borders: vec![border] });
    }
    let border = vec![
        edge(at(-a, -c), at(a, -c)),
        line(corner(a, -c), corner(a, c))?,
        edge(at(a, c), at(-a, c)),
        line(corner(-a, c), corner(-a, -c))?,
    ];
    all.push(Piece { surface: Surface::Plane { frame: level(floor) }, borders: vec![border] });
    Ok(all)
}

/// The volume of a ball that lies above the height b, between x = -a and x = a.
fn slot_volume(r: f64, a: f64, b: f64) -> f64 {
    let c = (r * r - a * a - b * b).sqrt();
    let part = (r * r * a - a * a * a / 3.0) * (b / (r * r - a * a).sqrt()).acos()
        - 2.0 / 3.0 * a * b * c
        - b * (3.0 * r * r - b * b) / 3.0 * (a / (r * r - b * b).sqrt()).asin()
        + 2.0 / 3.0 * r * r * r * (a * b / (r * c)).atan();
    2.0 * part
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let r = values.number("radius")?;
    let (hole, a) = (values.number("bore")? * r, values.number("slot")? / 2.0);
    let (closing, floor) = (values.number("closing")?.to_radians(), FLOOR * r);

    stage.step("Blank", "A full ball.");
    let blank = sphere(&mut stage.shapes, Vec3::ZERO, r)?;
    stage.before("Full ball", blank)?;
    stage.step("Faces of the ball", "One face of the sphere with two round holes and the slot, and four faces inside.");
    let pieces = ball(r, hole, a, floor)?;
    let body = sew(&mut stage.shapes, &pieces, 1e-5)?.body;
    stage.proof("Faces", topology(&stage.shapes, &body)?.faces.len() as f64, "", 5.0);
    let volume = 4.0 * PI / 3.0 * (r * r - hole * hole).powf(1.5) - slot_volume(r, a, floor);
    stage.proof("Brass of the ball", measure(&stage.shapes, &body)?.volume, "mm³", volume);

    // The bore of the ball runs along y; open means along the pipe, which runs along x.
    let turn = turned(closing - FRAC_PI_2);
    let ball_now = moved(&mut stage.shapes, &body, &turn)?;
    stage.show("Ball", Look::Brass, ball_now)?;

    stage.step("Stem and handle", "A flat tongue of the stem sits in the slot; the handle lies along the bore.");
    // The other sizes grow with the ball.
    let k = r / 30.0;
    let shaft = a + 4.5 * k;
    let reach = ((shaft - 0.2).powi(2) - a * a).sqrt();
    let tongue = block(&mut stage.shapes, Vec3::new(0.1 - a, -reach, floor), Vec3::new(a - 0.1, reach, r + 3.0 * k))?;
    let stem = rod(&mut stage.shapes, Vec3::Z * (r + 2.0 * k), Vec3::Z * (r + 28.0 * k), shaft)?;
    let stem = join(&stage.shapes, &[&tongue, &stem])?;
    let stem = moved(&mut stage.shapes, &stem, &turn)?;
    stage.show("Stem", Look::Steel, stem)?;
    let grip = block(
        &mut stage.shapes,
        Vec3::new(-6.0 * k, -10.0 * k, r + 28.0 * k),
        Vec3::new(6.0 * k, 2.6 * r, r + 34.0 * k),
    )?;
    let grip = moved(&mut stage.shapes, &grip, &turn)?;
    stage.show("Handle", Look::Red, grip)?;

    stage.step("Seats and housing", "Two rings that the ball turns against, and the housing around all, cut open.");
    let (seat, far) = (hole + 6.0 * k, r + 7.0 * k);
    let (ahead, out) = (Vec3::X * far, Vec3::X * (r + 18.0 * k));
    let round = sphere(&mut stage.shapes, Vec3::ZERO, r + 0.15)?;
    let port = rod(&mut stage.shapes, -out - Vec3::X, out + Vec3::X, hole + 0.6)?;
    let near = (r * r - seat * seat).max(0.0).sqrt() * 0.5;
    let front = block(&mut stage.shapes, -Vec3::new(2.0 * r, 3.0 * r, 2.0 * r), Vec3::new(2.0 * r, 0.0, 2.0 * r))?;
    for (name, side) in [("Seat, left", -1.0), ("Seat, right", 1.0)] {
        let ring = rod(&mut stage.shapes, Vec3::X * (side * near), ahead * side, seat)?;
        let ring = cut(&stage.shapes, &ring, &[&round, &port, &front])?;
        stage.show(name, Look::White, ring)?;
    }
    let shell = rod(&mut stage.shapes, -out, out, r + 9.0 * k)?;
    let mut all = vec![shell];
    for side in [-1.0, 1.0] {
        all.push(rod(&mut stage.shapes, Vec3::X * (side * (r + 11.0 * k)), out * side, r + 16.0 * k)?);
    }
    let shell = join(&stage.shapes, &all.iter().collect::<Vec<_>>())?;
    let room = sphere(&mut stage.shapes, Vec3::ZERO, r + 0.6)?;
    let pockets = rod(&mut stage.shapes, -ahead, ahead, seat + 0.2)?;
    let neck = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (r + 20.0 * k), shaft + 0.4)?;
    let shell = cut(&stage.shapes, &shell, &[&room, &pockets, &port, &neck, &front])?;
    stage.show("Housing, cut open", Look::Blue, shell)?;

    stage.step("The face alone", "The sphere with its three holes: one face over almost all of the ball.");
    let face = face_alone(&mut stage.shapes, &pieces[0])?;
    let way = aside(0.9, Vec3::new(r * 3.6, -r * 0.5, 0.0));
    let face = moved(&mut stage.shapes, &face, &way)?;
    stage.show("Face of the sphere", Look::Aluminium, face)
}

fn face_alone(shapes: &mut Shapes, piece: &Piece) -> Result<Body> {
    let alone = stitch_pieces(shapes, std::slice::from_ref(piece), 1e-5, false)?;
    alone.bodies.into_iter().next().ok_or_else(|| Error::broken("the face makes no body"))
}

/// A turn around the z axis.
fn turned(angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO }
}
