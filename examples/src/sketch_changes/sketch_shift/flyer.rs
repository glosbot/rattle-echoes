// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wooden toy aeroplane of which only one half is drawn.

use super::{copied, raised, sized};
use crate::draw::{at, level, raise, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    measure,
    sketch::{
        Drawing,
        shapes::{arc, line},
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "flyer",
    name: "Toy aeroplane",
    about: "Only the right half of this wooden aeroplane is drawn: half the body, one wing and half the tail plane. \
            A mirrored copy gives the other half, and one propeller blade is copied around the nose.",
    look_at: "The card beside it shows the drawn half in orange and its mirrored copy in black. Change the span and \
              the sweep of the wing: both sides follow.",
    variants: &["copy", "mirror", "turn and shift"],
    settings: &[
        Setting::length("span", "Length of one wing", 34.0, 26.0, 42.0),
        Setting::length("sweep", "How far the wing tips lie back", 6.0, 0.0, 12.0),
        Setting::count("blades", "Blades of the propeller", 3, 2, 4),
        Setting::angle("angle", "Turn of the propeller", 15.0, 0.0, 90.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (span, sweep) = (values.number("span")?, values.number("sweep")?);
    let (blades, angle) = (values.count("blades")?, values.angle("angle")?);

    stage.step("Half a drawing", "Right of the middle line: half the body, one wing and half the tail plane.");
    let mut drawing = Drawing::default();
    let fuselage = half(&mut drawing, &[(-34.0, 0.0), (-28.0, 6.0), (8.0, 6.0), (33.0, 2.0), (33.0, 0.0)])?;
    let mut wing = vec![line(&mut drawing, at(0.0, -20.0), at(span - 4.0, -20.0 + sweep))?];
    let tip = [at(span - 4.0, -20.0 + sweep), at(span, -14.0 + sweep), at(span - 4.0, -8.0 + sweep)];
    wing.push(arc(&mut drawing, tip[0], tip[1], tip[2])?);
    wing.push(line(&mut drawing, tip[2], at(0.0, -6.0))?);
    let tail = half(&mut drawing, &[(22.0, 0.0), (26.0, 15.0), (32.0, 15.0), (33.0, 0.0)])?;

    stage.step("Mirror", "Each half is copied with its width the other way round. The ends on the middle line join.");
    let mirror = sized(Vec3::ZERO, Vec3::ZERO, [-1.0, 1.0]);
    let mut whole = Vec::new();
    let mut halves = Vec::new();
    for curves in [&fuselage, &wing, &tail] {
        let other = copied(&mut drawing, curves, &mirror)?;
        halves.extend(curves.iter().copied());
        whole.push([curves.clone(), other].concat());
    }
    let parts =
        [("Body", Look::Wood, [0.0, 10.0]), ("Wing", Look::Red, [10.0, 13.0]), ("Tail plane", Look::Red, [10.0, 12.5])];
    for ((name, look, heights), curves) in parts.into_iter().zip(&whole) {
        let body = raised(&mut stage.shapes, &drawing, curves, None, heights)?;
        if name == "Wing" {
            // The half alone, closed along the middle line: the whole wing is twice as large.
            let root = line(&mut drawing, at(0.0, -6.0), at(0.0, -20.0))?;
            let one = raised(&mut stage.shapes, &drawing, &[wing.clone(), vec![root]].concat(), None, heights)?;
            let twice = 2.0 * measure(&stage.shapes, &one)?.volume;
            stage.proof("Wood of the whole wing", measure(&stage.shapes, &body)?.volume, "mm³", twice);
        }
        stage.show(name, look, body)?;
    }
    let fin = Frame { origin: Vec3::new(-1.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let shape = crate::draw::polygon(&[at(22.0, 12.5), at(33.0, 12.5), at(34.0, 24.0), at(29.0, 24.0)])?;
    let fin = raise(&mut stage.shapes, &fin, &[shape], 2.0)?;
    stage.show("Tail fin", Look::Red, fin)?;

    stage.step("Propeller", format!("One blade, {blades} copies turned around the nose by equal angles."));
    let front = Frame { origin: Vec3::new(0.0, -35.0, 5.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let blade = half(&mut drawing, &[(1.5, 0.0), (4.0, 1.8), (8.0, 3.2), (12.0, 3.2), (14.5, 2.0), (15.5, 0.0)])?;
    // The blade is a half drawn along y; its mirrored copy at the axis of the blade completes it.
    let turned: Vec<u32> = {
        let up = sized(Vec3::ZERO, Vec3::ZERO, [-1.0, 1.0]);
        [blade.clone(), copied(&mut drawing, &blade, &up)?].concat()
    };
    let mut all = Vec::new();
    for number in 0..blades {
        let turn = angle + std::f64::consts::TAU * f64::from(number) / f64::from(blades);
        let copy = copied(&mut drawing, &turned, &super::carried(Vec3::ZERO, Vec3::ZERO, turn))?;
        all.push(raised(&mut stage.shapes, &drawing, &copy, Some(&front), [0.0, 1.6])?);
    }
    stage.show("Propeller blades", Look::Blue, together(&all)?)?;
    let hub = rod(&mut stage.shapes, Vec3::new(0.0, -34.0, 5.0), Vec3::new(0.0, -38.5, 5.0), 2.0)?;
    stage.show("Hub", Look::Steel, hub)?;

    stage.step("Wheels", "Two wheels on a steel axle under the body.");
    let axle = rod(&mut stage.shapes, Vec3::new(-9.0, -14.0, -3.0), Vec3::new(9.0, -14.0, -3.0), 1.0)?;
    let leg = raise(&mut stage.shapes, &level(-3.0), &[rounded_rectangle(at(-2.0, -16.0), at(2.0, -12.0), 1.0)?], 3.0)?;
    stage.show("Axle", Look::Steel, axle)?;
    stage.show("Axle block", Look::Wood, leg)?;
    let mut wheels = Vec::new();
    for x in [-12.0, 9.0] {
        let (a, b) = (Vec3::new(x, -14.0, -3.0), Vec3::new(x + 3.0, -14.0, -3.0));
        wheels.push(rod(&mut stage.shapes, a, b, 5.0)?);
    }
    stage.show("Wheels", Look::Black, together(&wheels)?)?;

    stage.step("Card", "The drawing on a card beside: the drawn half in orange, the mirrored copies in black.");
    let paper = rounded_rectangle(at(-146.0, -42.0), at(-58.0, 40.0), 5.0)?;
    let paper = raise(&mut stage.shapes, &level(-3.0), &[paper], 2.0)?;
    stage.show("Card", Look::White, paper)?;
    let stand = Matrix { origin: Vec3::new(-102.0, 0.0, -0.5), ..Matrix::IDENTITY };
    let moved = |curves: &[u32]| -> Result<Vec<Segment>> {
        let one =
            |&curve: &u32| drawing.segment(curve)?.moved(&stand).ok_or_else(|| Error::broken("a card without a plane"));
        curves.iter().map(one).collect()
    };
    let red = moved(&halves)?;
    let mirrored: Vec<u32> = whole.iter().flatten().copied().filter(|curve| !halves.contains(curve)).collect();
    let black = moved(&mirrored)?;
    let red = wires(&mut stage.shapes, &red, 1.0)?;
    stage.mark("Drawn half", red)?;
    let black = wires(&mut stage.shapes, &black, 1.0)?;
    stage.show("Mirrored copy", Look::Black, black)
}

/// Lines from place to place, given as (along the body, out from the middle line).
fn half(drawing: &mut Drawing, places: &[(f64, f64)]) -> Result<Vec<u32>> {
    let places: Vec<Vec3> = places.iter().map(|&(along, out)| at(out, along)).collect();
    places.windows(2).map(|pair| line(drawing, pair[0], pair[1])).collect()
}
