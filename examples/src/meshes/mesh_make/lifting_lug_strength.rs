// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lifting lug in even triangles for the calculation of its strength, finer around the eye.

use super::facets::{faces, measured, pieces};
use crate::draw::{arc, at, border, line, raise, rod, round_hole, rounded_rectangle};
use crate::meshes::mesh_boolean::facet::shifted;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, cut, join,
    surface::Surface,
    topology,
    triangles::{Fineness, Finer, Pattern, Triangles, Where, triangles},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "lifting_lug_strength",
    name: "Lifting lug meshed for a strength calculation",
    about: "A lug that is welded or bolted to a load and carries it on a shackle. The stresses are highest around the eye. \
            For their calculation the triangles have to be even, small there and growing gently away from it.",
    look_at: "Behind the exact lug. In front left the triangles for a printer: long thin slivers. Right those for the \
              calculation: red ones are small, yellow ones medium, blue ones large. Change their sizes and the growth.",
    variants: &["with a chosen distance, angle or longest side, coarser and finer"],
    settings: &[
        Setting::length("size", "Longest side away from the eye", 7.0, 5.0, 10.0),
        Setting::length("fine", "Longest side around the eye", 2.0, 1.2, 3.5),
        Setting::factor("growth", "How much longer a side may be than its neighbour", 1.3, 1.15, 1.8),
        Setting::length("eye", "Diameter of the eye", 24.0, 18.0, 30.0),
    ],
    build,
};

/// Half the width of the plate that stands up, the height of the eye above the foot, the radius of the rounding at its
/// root and the thickness of the plate and of the foot.
const HALF: f64 = 24.0;
const HEIGHT: f64 = 46.0;
const ROOT: f64 = 9.0;
const THICK: f64 = 12.0;
const FOOT: f64 = 9.0;

/// The lug: a plate with a round top and roundings at its root, standing on a bolted foot.
fn lug(shapes: &mut Shapes, eye: f64) -> Result<Body> {
    let low = FOOT - 1.0;
    // The roundings stop 20 degrees short of the foot, as a welded seam does: a rounding that runs out flat would
    // leave a corner of no width, which no even triangle fills.
    let (turn, rise) = (20.0f64.to_radians(), ROOT * 20.0f64.to_radians().cos());
    let (side, end) = (HALF + ROOT, HALF + ROOT * (1.0 - 20.0f64.to_radians().sin()));
    let outline = border([
        line(at(-end, low), at(end, low))?,
        line(at(end, low), at(end, FOOT))?,
        arc(at(side, FOOT + rise), ROOT, -FRAC_PI_2 - turn, -PI),
        line(at(HALF, FOOT + rise), at(HALF, HEIGHT))?,
        arc(at(0.0, HEIGHT), HALF, 0.0, PI),
        line(at(-HALF, HEIGHT), at(-HALF, FOOT + rise))?,
        arc(at(-side, FOOT + rise), ROOT, 0.0, turn - FRAC_PI_2),
        line(at(-end, FOOT), at(-end, low))?,
    ]);
    let upright = Frame { origin: Vec3::Y * (THICK / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let plate = raise(shapes, &upright, &[outline, round_hole(at(0.0, HEIGHT), eye / 2.0)], THICK)?;
    let foot = [rounded_rectangle(at(-52.0, -20.0), at(52.0, 20.0), 8.0)?];
    let holes = [-42.0, 42.0].map(|x| round_hole(at(x, 0.0), 4.5));
    let foot = raise(shapes, &Frame::WORLD, &[foot[0].clone(), holes[0].clone(), holes[1].clone()], FOOT)?;
    let body = join(shapes, &[&foot, &plate])?;
    // A small round boss on each side of the eye stiffens it.
    let mut bosses = Vec::new();
    for side in [-1.0, 1.0] {
        let centre = Vec3::new(0.0, side * (THICK / 2.0 - 1.0), HEIGHT);
        bosses.push(rod(shapes, centre, centre + Vec3::Y * (side * 4.0), eye / 2.0 + 6.0)?);
    }
    let body = join(shapes, &[&body, &bosses[0], &bosses[1]])?;
    let bore = rod(shapes, Vec3::new(0.0, -30.0, HEIGHT), Vec3::new(0.0, 30.0, HEIGHT), eye / 2.0)?;
    cut(shapes, &body, &[&bore])
}

/// The number of the face in the eye: the cylinder of this radius.
fn eye_face(stage: &Stage, body: &Body, radius: f64) -> Result<u32> {
    let faces_of = topology(&stage.shapes, body)?;
    let is_eye = |face: &echoes_kernel::Face| {
        matches!(stage.shapes.surfaces[face.surface as usize], Surface::Cylinder { radius: r, .. }
            if (r - radius).abs() < 1e-6)
    };
    let found = faces_of.faces.iter().position(is_eye);
    found.map(|number| number as u32).ok_or_else(|| Error::broken("the eye of the lug has no face"))
}

/// The pieces whose longest side lies between two lengths.
fn sized(made: &Triangles, above: f64, up_to: f64) -> Vec<Vec<u32>> {
    let longest = |piece: &Vec<u32>| {
        let at = |k: usize| made.points[piece[k % piece.len()] as usize];
        (0..piece.len()).map(|k| (at(k + 1) - at(k)).length()).fold(0.0, f64::max)
    };
    pieces(made).into_iter().filter(|piece| longest(piece) > above && longest(piece) <= up_to).collect()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (size, fine) = (values.number("size")?, values.number("fine")?);
    let (growth, eye) = (values.number("growth")?, values.number("eye")?);

    stage.step("Lug", "A foot with two bolt holes, a plate with a round top and rounded root, bosses and the eye.");
    let body = lug(&mut stage.shapes, eye)?;
    let exact = shifted(&mut stage.shapes, &body, Vec3::new(-20.0, 140.0, 0.0))?;
    stage.show("Exact lug", Look::Steel, exact)?;
    let faces_of = topology(&stage.shapes, &body)?;

    stage.step("For a printer", "Few triangles within 0.05 mm: long ones wherever the lug is flat or straight.");
    let printer = triangles(&stage.shapes, &body, &faces_of, &Fineness::within(0.05))?;
    measured(stage, "For a printer", &body, &printer, 3)?;
    faces(stage, "For a printer", Look::Aluminium, &printer, &pieces(&printer), Vec3::X * -62.0)?;

    stage.step(
        "For strength",
        "Even triangles of about one size, small on the face of the eye and growing away from it.",
    );
    let face = eye_face(stage, &body, eye / 2.0)?;
    let fineness = Fineness {
        distance: 0.1,
        longest: size,
        pattern: Pattern::Even { growth },
        finer: vec![Finer { at: Where::Face(face), longest: fine }],
        ..Fineness::default()
    };
    let even = triangles(&stage.shapes, &body, &faces_of, &fineness)?;
    measured(stage, "For strength", &body, &even, 3)?;
    let middles = even.middles(&stage.shapes, &faces_of)?;
    stage.note("Points in the corners", even.points.len() as f64, "");
    stage.note("Points in the middles of the sides, on the exact shape", middles.points.len() as f64, "");
    let small = (fine * 1.25).min(size * 0.7);
    let classes = [
        ("small", Look::Red, 0.0, small),
        ("medium", Look::Yellow, small, size * 0.7),
        ("large", Look::Blue, size * 0.7, f64::INFINITY),
    ];
    for (name, look, above, up_to) in classes {
        let chosen = sized(&even, above, up_to);
        faces(stage, &format!("For strength, {name}"), look, &even, &chosen, Vec3::X * 62.0)?;
    }
    Ok(())
}
