// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Nobody has to work out how long a column is: everything is pushed up until it meets the roof.

use super::{PLAIN, up};
use crate::draw::{arc, at, border, circle, level, line, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Topology, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join, measure, moved,
    solid::{Extrusion, Start, Thin, Until, extrusion},
    surface::Surface,
    topology,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "pavilion",
    name: "Pavilion with a wavy roof",
    about: "A model of a garden pavilion. The roof is a thin wall along three arcs, pushed to both sides. Columns, \
            slanted struts, the back wall and a curtain are outlines on the floor that go up until they meet the \
            underside of the roof, so each of them ends in its own slanted, bent face.",
    look_at: "The roof floats above the rest, so that you see the ends of the columns. Look from below to see \
              the sockets that they left in it. Change the wave of the roof: all lengths follow. Set the lift to 0 to put \
              the roof on.",
    variants: &[
        "up to a curved face or a chain of faces, with a distance beyond it",
        "up to the next body",
        "along any direction, from a plane beside the outline, one or two sides, symmetric",
        "open or closed outline as a surface, up to a face or a chain of faces",
        "thin walls along an outline, open or closed, to one or both sides",
        "from a plane beside the sketch",
    ],
    settings: &[
        Setting::angle("wave", "Wave of the roof", 38.0, 15.0, 45.0),
        Setting::length("socket", "How deep the columns stand in the roof", 2.5, 1.0, 4.0),
        Setting::factor("slant", "Slant of the outer struts", 0.35, 0.0, 0.4),
        Setting::length("lift", "Lift of the roof", 50.0, 0.0, 90.0),
    ],
    build,
};

/// Half the width of the roof, half its depth and its thickness.
const WIDE: f64 = 110.0;
const DEEP: f64 = 66.0;
const THICK: f64 = 6.0;
/// The height of the floor, and that of the lowest line of the roof.
const FLOOR: f64 = 10.0;
const LOW: f64 = 88.0;
/// How far the arcs at both ends of the roof rise again, as an angle.
const LIP: f64 = 0.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Floor", "Two steps, each a rectangle with round corners. The upper one begins 5 mm beside the sketch.");
    let step = |edge: f64| rounded_rectangle(at(-WIDE - edge, -DEEP - edge), at(WIDE + edge, DEEP + edge), 10.0);
    let lower = extrusion(&mut stage.shapes, &Extrusion { areas: &[vec![step(8.0)?]], ends: up(5.0), ..PLAIN })?;
    let start = Start::At(5.0);
    let upper = extrusion(&mut stage.shapes, &Extrusion { areas: &[vec![step(0.0)?]], start, ends: up(5.0), ..PLAIN })?;
    let floor = join(&stage.shapes, &[&lower, &upper])?;
    stage.show("Floor", Look::White, floor)?;

    let wave = values.angle("wave")?;
    stage.step(
        "Roof",
        "Three arcs that pass smoothly into each other, with a wall of 6 mm above them, 66 mm to both sides.",
    );
    let radius = WIDE / (2.0 * wave.sin() + LIP.sin());
    let roof = roof(&mut stage.shapes, radius, wave)?;
    let ring = |inner: f64| (inner + THICK).powi(2) - inner.powi(2);
    let section = wave * ring(radius) + (wave + LIP) * ring(radius - THICK);
    stage.proof("Volume of the roof", measure(&stage.shapes, &roof)?.volume, "mm³", section * 2.0 * DEEP);
    let faces = topology(&stage.shapes, &roof)?;
    let under = underside(&stage.shapes, &faces, radius);

    let place = level(FLOOR);
    let socket = values.number("socket")?;
    stage.step(
        "Columns",
        format!("Four circles, up to the chain of three bent faces and {socket} mm beyond them, into the roof."),
    );
    let into = Until::Faces { body: &roof, topology: &faces, faces: &under, beyond: socket };
    let feet = [(-36.0, -48.0), (36.0, -48.0), (-36.0, 48.0), (36.0, 48.0)].map(|(x, y)| vec![circle(at(x, y), 6.0)]);
    let columns = extrusion(&mut stage.shapes, &Extrusion { place, areas: &feet, ends: [None, Some(into)], ..PLAIN })?;
    stage.show("Columns", Look::Steel, columns.clone())?;

    let slant = values.number("slant")?;
    stage.step("Struts", "The same end, but pushed along a slanted direction. The circles stay level, so the struts are flat ovals across.");
    let mut struts = Vec::new();
    for side in [-1.0, 1.0] {
        let feet = [-48.0, 0.0, 48.0].map(|y| vec![circle(at(66.0 * side, y), 4.5)]);
        let direction = Some(Vec3::new(slant * side, 0.0, 1.0));
        let step = Extrusion { place, areas: &feet, direction, ends: [None, Some(into)], ..PLAIN };
        struts.push(extrusion(&mut stage.shapes, &step)?);
    }
    let struts = join(&stage.shapes, &[&struts[0], &struts[1]])?;
    stage.show("Struts", Look::Brass, struts.clone())?;

    stage.step(
        "Back wall",
        "A wall of 4 mm along a line, an arc and a line. It goes up to the next body, which is the roof.",
    );
    let (left, right) = (at(-22.0, 40.0), at(22.0, 40.0));
    let bow = arc(at(0.0, 40.0), 22.0, 2.0 * FRAC_PI_2, 0.0);
    let path = border([line(at(-52.0, 40.0), left)?, bow, line(right, at(52.0, 40.0))?]);
    let next = [None, Some(Until::Bodies { bodies: &[&roof], beyond: 0.0 })];
    let thin = Some(Thin { inwards: 2.0, outwards: 2.0 });
    let wall = extrusion(&mut stage.shapes, &Extrusion { place, areas: &[vec![path]], ends: next, thin, ..PLAIN })?;
    stage.show("Back wall", Look::Wood, wall)?;

    stage.step("Curtain", "A wavy open curve without any thickness gives a surface. It ends at the same three faces.");
    let folds: Vec<Vec3> =
        (0..=16).map(|i| at(-54.0 + f64::from(i) * 2.4, if i % 2 == 0 { -50.0 } else { -45.0 })).collect();
    let folds = Spline::through_with(&folds, false, &[None; 17])?;
    let (first, last) = folds.domain();
    let folds = vec![border([Segment { curve: Curve::Spline(folds.into()), start: first, end: last }])];
    let moved_in = Frame { origin: Vec3::new(35.0, 4.0, FLOOR + 1.0), ..place };
    let end = Until::Faces { body: &roof, topology: &faces, faces: &under, beyond: 0.0 };
    let step = Extrusion { place: moved_in, areas: &[folds], ends: [None, Some(end)], solid: false, ..PLAIN };
    let curtain = extrusion(&mut stage.shapes, &step)?;
    stage.show("Curtain", Look::Red, curtain)?;

    stage.step("Lift the roof", "The columns and struts are cut out of the roof, which leaves their sockets.");
    stage.before("Roof without sockets", roof.clone())?;
    let roof = cut(&stage.shapes, &roof, &[&columns, &struts])?;
    let lift = Matrix { origin: Vec3::Z * values.number("lift")?, ..Matrix::IDENTITY };
    let roof = moved(&mut stage.shapes, &roof, &lift)?;
    stage.show("Roof", Look::Blue, roof)
}

/// A wall above three arcs: one that bends down between two that bend up. `wave` is the angle where they meet.
fn roof(shapes: &mut Shapes, radius: f64, wave: f64) -> Result<Body> {
    let across = radius * wave.sin();
    // The middles of the outer arcs lie above the roof, that of the inner one below.
    let above = LOW + radius;
    let below = above - 2.0 * radius * wave.cos();
    let quarter = FRAC_PI_2;
    let path = border([
        arc(at(-2.0 * across, above), radius, -quarter - LIP, wave - quarter),
        arc(at(0.0, below), radius, quarter + wave, quarter - wave),
        arc(at(2.0 * across, above), radius, -quarter - wave, LIP - quarter),
    ]);
    let front = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("the plane of the arcs"))?;
    let ends = [Some(Until::At(DEEP)), Some(Until::At(DEEP))];
    let thin = Some(Thin { inwards: THICK, outwards: 0.0 });
    extrusion(shapes, &Extrusion { place: front, areas: &[vec![path]], ends, thin, ..PLAIN })
}

/// The three bent faces below. Those above have another radius.
fn underside(shapes: &Shapes, faces: &Topology, radius: f64) -> Vec<u32> {
    let is_below = |number: &u32| match &shapes.surfaces[faces.faces[*number as usize].surface as usize] {
        Surface::Cylinder { radius: own, .. } => (own - radius).abs() < 1e-6,
        _ => false,
    };
    (0..faces.faces.len() as u32).filter(is_below).collect()
}
