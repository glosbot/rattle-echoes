// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A split bearing: a half-round cap on its base, a shaft in the bore and a flat conical cover.

use super::bevel;
use crate::draw::{arc, at, block, border, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    edge::BevelSize,
    hole::{Depth, Hole, Mouth, hole},
    join, measure, moved,
    sketch::Border,
    solid::{Revolve, revolve},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Split bearing with a conical cover",
    about: "A half-round bearing cap over a shaft. All its edges are bevelled: straight ones beside the round wall, the \
            arcs of the ends and of the bore, and the corners where three bevels meet, one face of which is round. The \
            cover in front of it is a very flat cone.",
    look_at: "Look at the small patches in the four lower corners of the cap, where a bevel along an arc and two straight \
              ones meet. Then at the rim of the cover, where the cone rises only a few degrees from the flat.",
    variants: &[
        "beside a face that bends away from the edge, beside a flat cone",
        "corner of three with a round face",
        "chain of edges that go on into each other",
        "circle: rim of a pin or hole",
    ],
    settings: &[
        Setting::length("edge", "Bevel of the cap", 1.5, 1.0, 2.0),
        Setting::angle("cone", "Rise of the conical cover", 5.0, 2.0, 10.0),
        Setting::length("rim", "Bevel of the cover rim", 1.2, 1.0, 1.8),
    ],
    build,
};

/// Outer and bore radius of the cap and its length along the shaft.
const OUTER: f64 = 22.0;
const BORE: f64 = 11.0;
const LENGTH: f64 = 24.0;
/// How far the cap is lifted above its place.
const LIFT: f64 = 9.0;
/// Where the screws stand, and the height of the seat of their heads above the parting face.
const SCREW: f64 = 15.5;
const SEAT: f64 = 10.0;
/// Radius and thickness at the rim of the cover.
const COVER: f64 = 18.0;
const THICK_COVER: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (edge, rise, rim) = (values.number("edge")?, values.angle("cone")?, values.number("rim")?);

    stage
        .step("Half ring", format!("A half ring of {} mm outer and {} mm bore radius, {LENGTH} mm long.", OUTER, BORE));
    let shapes = &mut stage.shapes;
    let across = Frame { origin: Vec3::Y * (LENGTH / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let half = border([
        arc(at(0.0, 0.0), OUTER, 0.0, PI),
        line(at(-OUTER, 0.0), at(-BORE, 0.0))?,
        arc(at(0.0, 0.0), BORE, PI, 0.0),
        line(at(BORE, 0.0), at(OUTER, 0.0))?,
    ]);
    let ring = raise(shapes, &across, &[half], LENGTH)?;
    let sharp = moved(shapes, &ring, &up(LIFT))?;
    stage.before("Cap with sharp edges", sharp)?;

    stage.step("All edges", format!("Every edge of the cap gets a bevel of {edge} mm."));
    let shapes = &mut stage.shapes;
    let all = |_: Vec3| true;
    let cap = bevel(shapes, &ring, &all, &[(&all, BevelSize::Equal(edge))])?;
    let taken = measure(shapes, &ring)?.volume - measure(shapes, &cap)?.volume;
    stage.note("Material that the bevels take from the cap", taken, "mm³");

    stage.step(
        "Screw holes",
        "Two holes through the cap for the screws that hold it, with a flat seat for their heads.",
    );
    let shapes = &mut stage.shapes;
    let top = OUTER + 2.0;
    let places = [-SCREW, SCREW].map(|x| Axis { origin: Vec3::new(x, 0.0, top), direction: -Vec3::Z });
    let drill = Hole { mouth: Mouth::Bore { diameter: 7.0, depth: top - SEAT }, ..Hole::new(4.5, Depth::Through) };
    let faces = topology(shapes, &cap)?;
    let cap = hole(shapes, &cap, &faces, &places, &drill)?;
    let cap = moved(shapes, &cap, &up(LIFT))?;
    stage.show("Cap", Look::Aluminium, cap)?;

    stage.step("Base", "The lower half with the same bore, its top edges and ends bevelled too.");
    let shapes = &mut stage.shapes;
    let base = block(shapes, Vec3::new(-OUTER, -LENGTH / 2.0, -18.0), Vec3::new(OUTER, LENGTH / 2.0, 0.0))?;
    let drill = rod(shapes, Vec3::new(0.0, -LENGTH, 0.0), Vec3::new(0.0, LENGTH, 0.0), BORE)?;
    let base = cut(shapes, &base, &[&drill])?;
    let base = bevel(shapes, &base, &all, &[(&all, BevelSize::Equal(edge))])?;
    let taps = [-SCREW, SCREW].map(|x| Axis { origin: Vec3::new(x, 0.0, 0.0), direction: -Vec3::Z });
    let faces = topology(shapes, &base)?;
    let base = hole(shapes, &base, &faces, &taps, &Hole::new(3.6, Depth::Shoulder(10.0)))?;
    stage.show("Base", Look::Grey, base)?;

    stage.step("Shaft", "The shaft runs in the bore; its two ends have a bevel of 1 mm.");
    let shapes = &mut stage.shapes;
    let shaft =
        rod(shapes, Vec3::new(0.0, -LENGTH / 2.0 - 24.0, 0.0), Vec3::new(0.0, LENGTH / 2.0 + 10.0, 0.0), BORE - 0.2)?;
    let shaft = bevel(shapes, &shaft, &all, &[(&all, BevelSize::Equal(1.0))])?;
    stage.show("Shaft", Look::Steel, shaft)?;

    stage.step("Screws", "Two screws with a bevelled rim on their heads, above their holes.");
    for (name, x) in [("Screw 1", -SCREW), ("Screw 2", SCREW)] {
        let shapes = &mut stage.shapes;
        let seat = Vec3::new(x, 0.0, SEAT + LIFT + 16.0);
        let head = rod(shapes, seat, seat + Vec3::Z * 4.0, 3.2)?;
        let shank = rod(shapes, seat - Vec3::Z * 18.0, seat + Vec3::Z * 0.5, 2.0)?;
        let screw = join(shapes, &[&head, &shank])?;
        let crown = move |p: Vec3| p.z > seat.z + 3.9;
        let screw = bevel(shapes, &screw, &all, &[(&crown, BevelSize::Equal(0.8))])?;
        stage.show(name, Look::Black, screw)?;
    }

    stage.step(
        "Cover",
        format!(
            "A thrust cover whose face is a cone of only {:.0} degrees; both of its rims on that face get {rim} mm.",
            rise.to_degrees()
        ),
    );
    let shapes = &mut stage.shapes;
    let sharp = cover(shapes, rise)?;
    let outer = THICK_COVER + 0.01;
    // Both rims of the conical face lie above the flat back.
    let rims = |p: Vec3| p.z > THICK_COVER - 0.01;
    let cone = |centre: Vec3| centre.z > outer - 0.02;
    let done = bevel(shapes, &sharp, &cone, &[(&rims, BevelSize::Equal(rim))])?;
    // Each rim loses a ring whose cross-section is a triangle of the area d² cos(rise) / 2.
    let area = rim * rim * rise.cos() / 2.0;
    let third = rim * rise.cos() / 3.0;
    let expected = TAU * (COVER - third + BORE + third) * area;
    let lost = measure(shapes, &sharp)?.volume - measure(shapes, &done)?.volume;
    stage.proof("Material that the bevels take beside the flat cone", lost, "mm³", expected);
    // Turned so that the cone looks to the front, and put on the shaft in front of the cap.
    let front = Matrix { origin: Vec3::Y * -(LENGTH / 2.0 + 20.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let cover = moved(&mut stage.shapes, &done, &front)?;
    stage.show("Cover", Look::Brass, cover)
}

fn up(height: f64) -> Matrix {
    Matrix { origin: Vec3::Z * height, ..Matrix::IDENTITY }
}

/// A disc with a bore on the z axis and a conical face, turned from its cross-section.
fn cover(shapes: &mut Shapes, rise: f64) -> Result<Body> {
    let top = THICK_COVER + (COVER - BORE) * rise.tan();
    let corners = [at(BORE, 0.0), at(COVER, 0.0), at(COVER, THICK_COVER), at(BORE, top)];
    let outline: Border = border((0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect::<Result<Vec<_>>>()?);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}
