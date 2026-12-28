// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A butterfly brooch: one wing is designed, and the mirror gives the other wing and all that was cut into it.

use crate::draw::{arc, at, border, circle, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, mirror,
    pattern::{copies, mirrored, repeated_faces},
    sketch::Border,
    solid::{self, End, cone},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "butterfly",
    name: "Butterfly brooch",
    about: "Only the right wing is designed. The mirror joins it to the left one into a single plate. Then round seats \
            for coloured stones are sunk into the right wing alone, and the mirror repeats those faces on the left: \
            nothing has to be remembered about how they were made.",
    look_at: "Switch on the plate with seats on one side only. Add stones and make them larger: the left wing always \
              follows. The stones and the feelers are whole bodies, mirrored.",
    variants: &["features and faces", "joined to the original in one step", "bodies at a plane"],
    settings: &[
        Setting::count("stones", "Stones on each wing", 5, 1, 5),
        Setting::length("size", "Radius of the largest stone", 10.0, 7.0, 11.0),
        Setting::length("thick", "Thickness of the wings", 5.0, 4.0, 8.0),
    ],
    build,
};

/// Where the stones sit on the right wing, and how large they are beside the largest one.
const STONES: [(f64, f64, f64); 5] =
    [(30.0, 34.0, 1.0), (30.0, -30.0, 0.85), (60.0, 36.0, 0.7), (45.0, 12.0, 0.6), (45.0, -16.0, 0.5)];
/// How deep a seat goes.
const SEAT: f64 = 2.0;

/// The plane that faces the front; bodies grow towards the viewer.
const UPRIGHT: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };
/// The mirror from left to right.
const MIDDLE: Frame = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };

/// The right wing: the lower one is part of a small circle, the upper one of a large circle.
fn wing() -> Result<Border> {
    let (upper, lower) = (at(44.0, 30.0), at(30.0, -30.0));
    let (big, small) = (44.0, 30.0);
    // Where the two circles meet on the right.
    let way = upper - lower;
    let far = way.length();
    let along = (far * far + small * small - big * big) / (2.0 * far);
    let out = (small * small - along * along).sqrt();
    let unit = way * (1.0 / far);
    let meet = lower + unit * along + at(unit.y, -unit.x) * out;
    let angle = |from: Vec3| (meet.y - from.y).atan2(meet.x - from.x);
    let (start, end) = (PI * 1.2, PI * 0.78);
    let low = arc(lower, small, start, angle(lower) + TAU);
    let high = arc(upper, big, angle(upper), end);
    let foot = at(0.0, -16.0);
    Ok(border([
        line(foot, low.start_point())?,
        low,
        high.clone(),
        line(high.end_point(), at(0.0, 16.0))?,
        line(at(0.0, 16.0), foot)?,
    ]))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("stones")? as usize;
    let (size, thick) = (values.number("size")?, values.number("thick")?);

    stage.step("Right wing", "Two arcs and three lines, pushed out into a plate.");
    let right = raise(&mut stage.shapes, &UPRIGHT, &[wing()?], thick)?;
    stage.before("The wing that is designed", right.clone())?;

    stage.step("Both wings", "The mirror at the middle joins the wing to its image in one step.");
    let plate = mirrored(&mut stage.shapes, &right, &MIDDLE)?;
    let (one, both) = (measure(&stage.shapes, &right)?, measure(&stage.shapes, &plate)?);
    stage.proof("Volume of both wings", both.volume, "mm³", 2.0 * one.volume);

    stage.step("Seats on the right", format!("{count} flat round seats, {SEAT} mm deep, in the right wing only."));
    let mut cutters = Vec::new();
    let mut taken = 0.0;
    for (x, z, share) in &STONES[..count] {
        let radius = size * share;
        let from = Vec3::new(*x, -thick - 1.0, *z);
        cutters.push(rod(&mut stage.shapes, from, Vec3::new(*x, -thick + SEAT, *z), radius)?);
        taken += PI * radius * radius * SEAT;
    }
    let seated = cut(&stage.shapes, &plate, &cutters.iter().collect::<Vec<_>>())?;
    stage.before("Seats on one side only", seated.clone())?;

    stage.step("Mirror the faces", "The faces of the seats are mirrored to the left wing.");
    let parts = topology(&stage.shapes, &seated)?;
    let new: Vec<u32> = (0..parts.faces.len() as u32)
        .filter(|face| !plate.mesh.surfaces.contains(&parts.faces[*face as usize].surface))
        .collect();
    let places = [Matrix::IDENTITY, mirror(&MIDDLE)?];
    let wings = repeated_faces(&mut stage.shapes, &seated, &parts, &new, &places)?;
    let removed = both.volume - measure(&stage.shapes, &wings)?.volume;
    stage.proof("Volume of all seats", removed, "mm³", 2.0 * taken);
    stage.show("Wings", Look::Blue, wings)?;

    stage.step("Stones", "A flat cut stone in every right seat, and its mirror image in the left one.");
    let mut colours: [Vec<Body>; 2] = Default::default();
    for (number, (x, z, share)) in STONES[..count].iter().enumerate() {
        let radius = size * share;
        let base = End { centre: Vec3::new(*x, -thick + SEAT, *z), radius: radius - 0.2 };
        let top = End { centre: Vec3::new(*x, -thick - 1.8, *z), radius: radius * 0.55 };
        let stone = cone(&mut stage.shapes, base, top)?;
        colours[number % 2].extend(copies(&mut stage.shapes, &stone, &places)?);
    }
    stage.show("Red stones", Look::Red, together(&colours[0])?)?;
    if !colours[1].is_empty() {
        stage.show("Yellow stones", Look::Yellow, together(&colours[1])?)?;
    }

    stage.step("Body and feelers", "A round body over the joint, a head, and one feeler with its mirror image.");
    trunk(stage, thick, &places)
}

fn trunk(stage: &mut Stage, thick: f64, places: &[Matrix]) -> Result<()> {
    let shapes: &mut Shapes = &mut stage.shapes;
    let y = -thick;
    let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, y, z), radius };
    let tail = cone(shapes, end(-44.0, 1.5), end(-8.0, 6.0))?;
    let chest = cone(shapes, end(-8.0, 6.0), end(20.0, 5.0))?;
    let neck = circle(Vec3::ZERO, 3.5);
    let level = Frame { origin: Vec3::new(0.0, y, 19.0), ..Frame::WORLD };
    let neck = raise(shapes, &level, &[neck], 8.0)?;
    let head = solid::sphere(shapes, Vec3::new(0.0, y, 30.0), 6.5)?;
    let body = join(shapes, &[&tail, &chest, &neck])?;
    let from = Vec3::new(2.5, y, 33.0);
    let to = Vec3::new(22.0, y, 66.0);
    let stalk = rod(shapes, from, to, 1.2)?;
    let tip = solid::sphere(shapes, to, 3.0)?;
    let feeler = together(&[stalk, tip])?;
    let feelers = copies(shapes, &feeler, places)?;
    stage.show("Body", Look::Black, body)?;
    stage.show("Head", Look::Black, head)?;
    stage.show("Feelers", Look::Brass, together(&feelers)?)
}
