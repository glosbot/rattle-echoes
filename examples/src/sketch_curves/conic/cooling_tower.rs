// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cooling tower: a shell whose side is a branch of a hyperbola, on slanted legs.

use super::shown;
use crate::draw::{at, border, circle, dots, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Matrix, Result, Vec3,
    curve::{Hyperbola, Segment},
    cut, join,
    solid::{Revolve, revolve},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "cooling_tower",
    name: "Cooling tower",
    about: "Warm water cools in a tall chimney whose side is a hyperbola. The narrow waist speeds up the air, and the \
            wide foot lets it in between the legs. The shell is that one curve, turned about the axis.",
    look_at: "The orange sketch beside the tower is the hyperbola with its asymptotes, the lines that its ends come \
              near to, and its two foci. Open the shell to see inside, and move the waist or make it narrower.",
    variants: &["parabola and hyperbola as curves of their own"],
    settings: &[
        Setting::length("waist", "Radius of the waist", 38.0, 30.0, 46.0),
        Setting::length("height", "Height of the waist", 128.0, 110.0, 150.0),
        Setting::length("foot", "Radius at the foot", 68.0, 60.0, 76.0),
        Setting::angle("open", "Part of the shell left out", 80.0, 0.0, 150.0),
    ],
    build,
};

/// The top of the tower, the height where the shell begins and its thickness.
const TOP: f64 = 185.0;
const EDGE: f64 = 24.0;
const WALL: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (waist, height, foot) = (values.number("waist")?, values.number("height")?, values.number("foot")?);
    let open = values.angle("open")?;

    stage.step(
        "Hyperbola",
        "By its centre on the axis, its tip at the waist and one more point at the foot of the shell.",
    );
    // In the plane of the profile x is the distance from the axis and y the height.
    let curve =
        |shift: f64| Hyperbola::from_centre(at(shift, height), at(waist + shift, height), at(foot + shift, EDGE));
    let outer = curve(0.0)?;
    // The branch runs downwards from its tip: its parameter grows towards the foot.
    let steep = outer.minor;
    let at_height = |z: f64| ((height - z) / steep).asinh();
    let (low, high) = (at_height(EDGE), at_height(TOP));
    let radius = |z: f64| waist * (1.0 + ((z - height) / steep).powi(2)).sqrt();
    stage.proof("Radius at the foot", outer.point(low).x, "mm", foot);
    let inner = curve(-WALL)?;
    let outline = border([
        outer.piece(low, high)?,
        line(at(radius(TOP), TOP), at(radius(TOP) - WALL, TOP))?,
        inner.piece(high, low)?,
        line(at(foot - WALL, EDGE), at(foot, EDGE))?,
    ]);

    stage.step("Shell", "The hyperbola and the same one 4 mm further in, turned about the axis.");
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    // The part that is left out faces the viewer.
    let middle = -0.36 * PI;
    let (start, end) = (middle + open / 2.0, middle + TAU - open / 2.0);
    let borders = [outline];
    let step = Revolve { place, borders: &borders, axis, start, end, solid: true };
    let shell = revolve(&mut stage.shapes, &step)?;
    // What makes it a hyperbola: the distances of every point to the two foci differ by the same length.
    let [near, far] = outer.foci();
    let spot = outer.point(high / 2.0);
    let differ = (spot - far).length() - (spot - near).length();
    stage.proof("Difference of the distances of a point to the foci", differ, "mm", 2.0 * outer.major);
    stage.show("Shell", Look::Grey, shell)?;

    stage.step("Legs and basin", "Slanted legs carry the shell, so that air can stream in. Below is the water basin.");
    let ring = |angle: f64, r: f64, z: f64| Vec3::new(r * angle.cos(), r * angle.sin(), z);
    let mut legs = vec![];
    for number in 0..16 {
        let angle = TAU * f64::from(number) / 16.0;
        for lean in [-1.0, 1.0] {
            // The feet of a pair stand apart, so that no two legs cross.
            let top = ring(angle + lean * 0.14, foot - WALL / 2.0, EDGE - 1.9);
            legs.push(rod(&mut stage.shapes, ring(angle + lean * 0.05, foot + 5.0, 1.9), top, 1.8)?);
        }
    }
    let legs = legs.iter().collect::<Vec<_>>();
    let band = |stage: &mut Stage, z: f64, out: f64, into: f64, tall: f64| {
        let outline = [circle(Vec3::ZERO, out), border([crate::draw::arc(Vec3::ZERO, into, TAU, 0.0)])];
        raise(&mut stage.shapes, &level(z), &outline, tall)
    };
    let lower = band(stage, EDGE - 3.0, foot + 1.0, foot - WALL - 1.0, 3.0)?;
    let mut all = legs.clone();
    all.push(&lower);
    let legs = join(&stage.shapes, &all)?;
    stage.show("Legs and ring", Look::White, legs)?;
    let floor = raise(&mut stage.shapes, &level(-6.0), &[circle(Vec3::ZERO, foot + 14.0)], 8.0)?;
    let pool = rod(&mut stage.shapes, at(0.0, 0.0) - Vec3::Z * 3.0, Vec3::Z * 12.0, foot + 10.0)?;
    let basin = cut(&stage.shapes, &floor, &[&pool])?;
    stage.show("Basin", Look::Aluminium, basin)?;
    let water = raise(&mut stage.shapes, &level(-2.9), &[circle(Vec3::ZERO, foot - 1.0)], 3.0)?;
    stage.show("Water", Look::Blue, water)?;

    stage.step("Sprays", "Pipes inside the shell rain the warm water down.");
    let deck = EDGE + 14.0;
    let reach = radius(deck) - WALL - 2.0;
    // A hub on the riser, and six arms that end inside it without crossing each other.
    let mut pipes = vec![
        rod(&mut stage.shapes, at(0.0, 0.0), Vec3::Z * (deck - 3.0), 4.0)?,
        rod(&mut stage.shapes, Vec3::Z * (deck - 4.0), Vec3::Z * (deck + 4.0), 8.0)?,
    ];
    for turn in 0..6 {
        let angle = PI * f64::from(turn) / 3.0;
        pipes.push(rod(&mut stage.shapes, ring(angle, 6.0, deck), ring(angle, reach, deck), 2.2)?);
    }
    let pipes = join(&stage.shapes, &pipes.iter().collect::<Vec<_>>())?;
    stage.show("Spray pipes", Look::Copper, pipes)?;

    // The sketch stands beside the tower: both branches' one side, the asymptotes, the foci.
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(-2.0 * foot - 55.0, 0.0, 0.0) };
    let drawn = [outer.piece(low, high)?];
    shown(stage, "Hyperbola", &drawn, &upright, 2.4)?;
    let mirrored = Hyperbola { frame: Frame { x: -outer.frame.x, ..outer.frame }, ..outer };
    shown(stage, "Its mirror image", &[mirrored.piece(low, high)?], &upright, 2.4)?;
    let slope = waist / steep;
    let mut lines: Vec<Segment> = [-1.0, 1.0]
        .iter()
        .map(|side| {
            let end = |z: f64| at(side * slope * (z - height), z);
            line(end(EDGE), end(TOP))
        })
        .collect::<Result<_>>()?;
    lines.push(line(at(0.0, 0.0), at(0.0, TOP + 8.0))?);
    shown(stage, "Asymptotes and axis", &lines, &upright, 0.8)?;
    let foci = outer.foci().map(|p| upright.point(p));
    let centre = [upright.point(outer.frame.origin), upright.point(outer.point(0.0))];
    let marks = together(&[dots(&mut stage.shapes, &foci, 6.0)?, dots(&mut stage.shapes, &centre, 4.0)?])?;
    stage.mark("Foci, centre and tip", marks)
}
