// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lighthouse too tall for the printer: cut in two, with pins and holes to put it together again.

use crate::meshes::mesh_boolean::facet::{block, halves, ngon, prism, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, common, cut, join, measure, moved, turn};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "print",
    name: "Lighthouse split for a small printer",
    about: "A model of a lighthouse is taller than the printer can build. A plane cuts its mesh into a lower and an upper \
            piece; pins are joined to the lower one and holes cut into the upper one, so they fit together again.",
    look_at: "The lower piece stands on the bed with its pins, the upper piece lies beside it and shows its cut face with \
              the holes. Move the cut up or down and change the play of the pins.",
    variants: &["into two closed meshes"],
    settings: &[
        Setting::length("height", "Height of the cut", 46.0, 30.0, 54.0),
        Setting::length("pin", "Diameter of the pins", 4.0, 3.0, 5.0),
        Setting::length("play", "Play between pin and hole", 0.5, 0.0, 1.0),
    ],
    build,
};

/// Height and radius of the tower's rings: rock, plinth, shaft, gallery, lantern, roof.
const PROFILE: [(f64, f64); 12] = [
    (0.0, 22.0),
    (6.0, 20.0),
    (8.0, 15.0),
    (58.0, 10.0),
    (60.0, 15.0),
    (64.0, 15.0),
    (64.0001, 8.5),
    (76.0, 8.5),
    (76.0001, 11.5),
    (78.0, 11.5),
    (88.0, 2.0),
    (91.0, 1.0),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Tower", "Twelve-sided rings from the rock to the roof, and a door and windows cut in.");
    let tower = tower(&mut stage.shapes)?;
    stage.before("Lighthouse in one piece", tower.clone())?;

    stage.step("Cut for the printer", "A level plane makes two closed meshes, each low enough for the printer.");
    let height = values.number("height")?;
    let plane = Frame { origin: Vec3::Z * height, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    let sheet = block(&mut stage.shapes, Vec3::new(-24.0, -24.0, height - 0.2), Vec3::new(24.0, 24.0, height + 0.2))?;
    stage.tool("Cutting plane", sheet)?;
    let [lower, upper] = halves(&mut stage.shapes, &tower, &plane)?;
    for half in [&lower, &upper] {
        half.mesh.check().map_err(Error::broken)?;
    }
    let [whole, low, high] = [&tower, &lower, &upper].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    let (low, high) = (low?, high?);
    stage.proof("Both pieces together", low + high, "mm³", whole?);

    stage.step(
        "Pins and holes",
        "Two pins are joined on the lower cut face; holes with a little play go into the upper.",
    );
    let (radius, play) = (values.number("pin")? / 2.0, values.number("play")? / 2.0);
    let shapes = &mut stage.shapes;
    let at = |x: f64, from: f64, r: f64| ngon(Vec3::new(x, 0.0, from), r, 8, PI / 8.0);
    let mut pins = Vec::new();
    let mut holes = Vec::new();
    for x in [-5.0, 5.0] {
        pins.push(rings(
            shapes,
            &[at(x, height - 1.0, radius), at(x, height + 4.0, radius), at(x, height + 5.0, radius * 0.7)],
        )?);
        holes.push(prism(shapes, &at(x, height - 1.0, radius + play), Vec3::Z * 7.0)?);
    }
    let pinned = join(shapes, &[&lower, &pins[0], &pins[1]])?;
    let drilled = cut(shapes, &upper, &[&holes[0], &holes[1]])?;
    let both = join(shapes, &[&holes[0], &holes[1]])?;
    let taken = common(shapes, &[&upper, &both])?;
    let [after, gone] = [&drilled, &taken].map(|body| measure(shapes, body).map(|s| s.volume));
    stage.proof("Upper piece with its holes", after?, "mm³", high - gone?);
    stage.note("Height of the lower piece with pins", height + 5.0, "mm");

    stage.step(
        "On the printer bed",
        "The lower piece stands, the upper one lies beside it with its cut face to the front.",
    );
    let bed = block(&mut stage.shapes, Vec3::new(-55.0, -34.0, -4.0), Vec3::new(68.0, 40.0, 0.0))?;
    stage.show("Printer bed", Look::Black, bed)?;
    let stand = moved(&mut stage.shapes, &pinned, &Matrix { origin: Vec3::X * -27.0, ..Matrix::IDENTITY })?;
    stage.show("Lower piece", Look::White, stand)?;
    // Down onto the cut face, tipped onto its side and turned, so that one sees the holes and the whole upper part.
    let down = Matrix { origin: Vec3::Z * -height, ..Matrix::IDENTITY };
    let upper = moved(&mut stage.shapes, &drilled, &down)?;
    let tipped = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, -FRAC_PI_2)?;
    let upper = moved(&mut stage.shapes, &upper, &tipped)?;
    let away = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 0.2)?;
    let upper = moved(&mut stage.shapes, &upper, &away)?;
    let lift = upper.mesh.points.iter().fold(f64::INFINITY, |low, p| low.min(p.z));
    let lie = Matrix { origin: Vec3::new(26.0, -20.0, -lift), ..Matrix::IDENTITY };
    let upper = moved(&mut stage.shapes, &upper, &lie)?;
    let top = upper.mesh.points.iter().fold(0.0, |top: f64, p| top.max(p.z));
    stage.note("Height of the upper piece, lying", top, "mm");
    stage.show("Upper piece", Look::Red, upper)
}

fn tower(shapes: &mut Shapes) -> Result<Body> {
    let ring = |&(z, r): &(f64, f64)| ngon(Vec3::Z * z, r, 12, PI / 12.0);
    let body = rings(shapes, &PROFILE.iter().map(ring).collect::<Vec<_>>())?;
    let mut openings = Vec::new();
    // The door, three windows up the shaft, and the panes of the lantern.
    openings.push(block(shapes, Vec3::new(-3.5, -30.0, 6.0), Vec3::new(3.5, -12.0, 17.0))?);
    for z in [24.0, 36.0, 49.0] {
        openings.push(block(shapes, Vec3::new(-2.0, -30.0, z), Vec3::new(2.0, -9.0, z + 5.0))?);
    }
    openings.push(block(shapes, Vec3::new(-2.5, -20.0, 66.0), Vec3::new(2.5, -6.5, 74.0))?);
    openings.push(block(shapes, Vec3::new(6.5, -2.5, 66.0), Vec3::new(20.0, 2.5, 74.0))?);
    let all: Vec<&Body> = openings.iter().collect();
    cut(shapes, &body, &all)
}
