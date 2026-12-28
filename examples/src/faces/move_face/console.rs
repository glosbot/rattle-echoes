// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A desk instrument whose front wall leans back, with its screen, knobs and buttons.

use super::paint;
use crate::draw::{at, block, circle, level, raise, rod, rounded_rectangle, together};
use crate::faces::history::pick::chosen;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut, face::move_face, join, measure, moved, solid, topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "console",
    name: "Desk instrument with a leaning front",
    about: "An instrument on a desk is easier to read when its front leans back. The front face is turned about its \
            lower edge together with the faces of the screen recess and of all holes, and the back wall is shifted to \
            make the case deeper.",
    look_at: "Left the upright case, right the leaning one, the turned faces in yellow. Sides and top have followed \
              them; screen, knobs and buttons lean with their holes. Change the lean and the depth.",
    variants: &["faces shifted or turned, neighbours follow"],
    settings: &[
        Setting::angle("lean", "Lean of the front", 24.0, 5.0, 32.0),
        Setting::length("depth", "Back wall shifted by", 15.0, -15.0, 40.0),
    ],
    build,
};

const WIDE: f64 = 180.0;
const DEEP: f64 = 90.0;
const HIGH: f64 = 80.0;
/// Where the knobs and the buttons sit on the front: x and height.
const KNOBS: [(f64, f64); 2] = [(40.0, 54.0), (70.0, 54.0)];
const BUTTONS: [(f64, f64); 3] = [(34.0, 24.0), (55.0, 24.0), (76.0, 24.0)];

/// A rod that goes into the front wall: from depth `from` to depth `to`, along y.
fn through(shapes: &mut Shapes, (x, z): (f64, f64), from: f64, to: f64, radius: f64) -> Result<Body> {
    rod(shapes, Vec3::new(x, from, z), Vec3::new(x, to, z), radius)
}

/// An upright plane to draw on at this depth, whose z comes out of the front.
fn front(depth: f64) -> Frame {
    Frame { origin: Vec3::Y * depth, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn case(shapes: &mut Shapes) -> Result<Body> {
    let case = block(shapes, Vec3::new(-WIDE / 2.0, 0.0, 0.0), Vec3::new(WIDE / 2.0, DEEP, HIGH))?;
    let window = rounded_rectangle(at(-78.0, 18.0), at(12.0, 66.0), 5.0)?;
    let mut tools = vec![raise(shapes, &front(4.0), &[window], 6.0)?];
    for place in KNOBS {
        tools.push(through(shapes, place, -2.0, 7.0, 4.0)?);
    }
    for place in BUTTONS {
        tools.push(through(shapes, place, -2.0, 4.0, 7.0)?);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    cut(shapes, &case, &tools)
}

/// Screen, knobs with their marks and buttons, as they sit in the upright front.
fn fittings(shapes: &mut Shapes) -> Result<Vec<(&'static str, Look, Body)>> {
    let glass = rounded_rectangle(at(-77.0, 19.0), at(11.0, 65.0), 4.5)?;
    let glass = raise(shapes, &front(4.0), &[glass], 2.0)?;
    // A trace on the screen, as thin bars in front of the glass
    let heights = [34.0, 37.0, 52.0, 56.0, 40.0, 30.0, 45.0, 42.0, 38.0];
    let points: Vec<Vec3> = (0..).zip(heights).map(|(i, z)| Vec3::new(-70.0 + 9.0 * f64::from(i), 1.2, z)).collect();
    let way = points.windows(2).map(|pair| crate::draw::line(pair[0], pair[1])).collect::<Result<Vec<_>>>()?;
    let trace = solid::Pipe {
        path: &way,
        section: solid::PipeSection::Round,
        size: 1.6,
        wall: None,
        corners: solid::PathCorners::Cut,
        part: 1.0,
    };
    let trace = solid::pipe(shapes, &trace)?;
    let mut knobs = Vec::new();
    let mut marks = Vec::new();
    for (x, z) in KNOBS {
        let stem = through(shapes, (x, z), -1.0, 7.0, 3.9)?;
        let grip = through(shapes, (x, z), -13.0, -1.0, 10.0)?;
        knobs.push(join(shapes, &[&stem, &grip])?);
        marks.push(block(shapes, Vec3::new(x - 1.0, -14.0, z + 2.0), Vec3::new(x + 1.0, -13.0, z + 9.0))?);
    }
    let buttons = BUTTONS.map(|place| through(shapes, place, -3.0, 4.0, 6.0));
    let [one, two, three] = buttons;
    Ok(vec![
        ("Screen", Look::Black, glass),
        ("Trace", Look::Green, trace),
        ("Knobs", Look::Black, together(&knobs)?),
        ("Marks", Look::White, together(&marks)?),
        ("Buttons", Look::Red, together(&[one?, two?, three?])?),
    ])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, deeper) = (values.angle("lean")?, values.number("depth")?);

    stage.step("Upright case", "A case 180 x 90 x 80 mm with a screen recess, two knob holes and three button seats.");
    let old = case(&mut stage.shapes)?;
    let fittings = fittings(&mut stage.shapes)?;
    let left = Matrix { origin: Vec3::X * -120.0, ..Matrix::IDENTITY };
    let own = topology(&stage.shapes, &old)?;
    // The front itself and everything that is sunk into it: in yellow on both cases
    let faces = chosen(&stage.shapes, &own, |face| face.centre.y < 8.0)?;
    let looks = [Look::Yellow, Look::Grey];
    paint(stage, "Upright case", &old, &faces, looks, left.origin)?;
    for (name, look, body) in &fittings {
        let body = moved(&mut stage.shapes, body, &left)?;
        stage.show(format!("{name} upright"), *look, body)?;
    }

    stage.step(
        "Lean the front",
        format!(
            "The front face and all faces in it turn back by {} degrees about its lower edge.",
            values.number("lean")?
        ),
    );
    let tilt = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, -lean)?;
    let leaning = move_face(&mut stage.shapes, &old, &own, &faces, &tilt)?;

    stage.step("Shift the back wall", format!("The back face goes {deeper} mm, and sides, top and bottom follow."));
    let own = topology(&stage.shapes, &leaning)?;
    let back = chosen(&stage.shapes, &own, |face| face.looks(Vec3::Y) && (face.centre.y - DEEP).abs() < 1e-6)?;
    let shift = Matrix { origin: Vec3::Y * deeper, ..Matrix::IDENTITY };
    let new = move_face(&mut stage.shapes, &leaning, &own, &back, &shift)?;

    let right = Matrix { origin: tilt.origin + Vec3::X * 120.0, ..tilt };
    // Turned back by the same angle, the faces that were turned lie at the front again.
    let back = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, lean)?;
    let own = topology(&stage.shapes, &new)?;
    let turned = chosen(&stage.shapes, &own, |face| back.point(face.centre).y < 8.0)?;
    paint(stage, "Leaning case", &new, &turned, [Look::Yellow, Look::Aluminium], Vec3::X * 120.0)?;
    for (name, look, body) in &fittings {
        let body = moved(&mut stage.shapes, body, &right)?;
        stage.show(format!("{name} leaning"), *look, body)?;
    }
    let feet = [-75.0, 75.0].map(|x| raise(&mut stage.shapes, &level(-6.0), &[circle(at(x + 120.0, 45.0), 9.0)], 6.0));
    let [one, two] = feet;
    stage.show("Feet", Look::Black, together(&[one?, two?])?)?;

    let [was, is] = [&old, &new].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    let (was, is) = (was?, is?);
    // The turn takes a wedge off the front; the shift adds a slab at the back. The sunk shapes keep their size.
    let wedge = WIDE * HIGH * HIGH * lean.tan() / 2.0;
    stage.proof("Volume of the leaning case", is, "mm³", was - wedge + WIDE * HIGH * deeper);
    stage.note("Length of the leaning front from foot to top", HIGH / lean.cos(), "mm");
    Ok(())
}
