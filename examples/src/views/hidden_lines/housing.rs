// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A flanged bearing housing that is cut in five ways, with its section on a board.

use super::flanged::{BREAK, JOG, LEAN, LOW, PITCH, THICK, TOP, expected, housing};
use super::{board, dashed, ink, lettering, show};
use crate::draw::{arc, at, border, line, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec2, Vec3,
    curve::Segment,
    drawing::{Along, Cut, Ink, Pen, Section, Shown, View, cut_sign, hidden_lines, section_view},
    measure, moved,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "housing",
    name: "Bearing housing cut in five ways",
    about: "A bearing housing with a flange and five screw holes. Clear planes show where it is cut. Beside it stands \
            what is left of it, and on the board behind that the section as a drawing shows it: cut faces are hatched, \
            holes stay white. The view from above carries the sign of the cut with its arrows.",
    look_at: "Choose the kind of cut. A whole cut meets a screw hole at the left only, as five holes never lie opposite \
              each other. The stepped cut jogs into the hole at the right, the turned one bends towards it. A half cut \
              shows inside and outside at once, and the broken-out one opens nothing but one screw hole.",
    variants: &["sections with hatching: whole, half, stepped, turned, broken out"],
    settings: &[
        Setting::choice("cut", "Kind of cut", &["Whole", "Half", "Stepped", "Turned", "Broken out"]),
        Setting::length("bore", "Diameter of the bore", 26.0, 20.0, 32.0),
        Setting::length("spacing", "Distance of the hatch lines", 5.0, 3.0, 8.0),
        Setting::switch("hidden", "Hidden lines in the section", false),
    ],
    build,
};

/// The planes reach this far, and the two housings stand this far from the middle.
const REACH: f64 = 80.0;
const BESIDE: f64 = 100.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (kind, bore) = (values.choice("cut")?, values.number("bore")? / 2.0);
    stage.step("Housing", "A hub with two seats for bearings on a flange with five screw holes, and an oil hole.");
    let body = housing(&mut stage.shapes, bore)?;
    let left = Matrix { origin: Vec3::X * -BESIDE, ..Matrix::IDENTITY };
    let whole = moved(&mut stage.shapes, &body, &left)?;
    stage.show("Housing", Look::Aluminium, whole)?;

    stage.step("Cut", "Where it is cut. All that lies before the planes, on the side of the arrows, is taken away.");
    let (how, path) = the_cut(kind)?;
    let planes = planes(&mut stage.shapes, &how, &path)?;
    let planes = moved(&mut stage.shapes, &planes, &left)?;
    stage.show("Cutting planes", Look::Clear, planes)?;

    stage.step(
        "View from above",
        "It lies under the housing. The line of the cut has an arrow and a letter at its ends.",
    );
    let view = View::top();
    let lines = hidden_lines(&stage.shapes, &[&body], &view)?;
    let mut above = echoes_kernel::drawing::ink(&lines, Shown { hidden: false, smooth: false });
    if path.len() > 1 {
        // Drawn for a view of half the size, so that arrows and letters are twice as large here.
        let half: Vec<Vec3> = path.iter().map(|&p| p / 2.0).collect();
        above.add(cut_sign(&view, &half, Vec3::Y, "A")?.placed(2.0, 0.0, Vec2::new(0.0, 0.0))?);
    }
    let floor = Frame { origin: Vec3::new(-BESIDE, 0.0, -50.0), ..view.place };
    let low = Vec2::new(-104.0, -92.0);
    draw(stage, "Top", &floor, &above, [low, Vec2::new(104.0, 78.0)])?;

    stage.step(
        "Section",
        "What is left, and behind it its section: thick lines for edges, thin ones for the cut faces.",
    );
    let mut section = Section::new(how);
    section.hatching.spacing = Some(values.number("spacing")?);
    section.shown.hidden = values.is_on("hidden")?;
    if path.len() > 1 {
        section.letter = "A".into();
    }
    let made = section_view(&mut stage.shapes, &[&body], &View::front(), &section)?;
    let right = Matrix { origin: Vec3::X * BESIDE, ..Matrix::IDENTITY };
    let rest = moved(&mut stage.shapes, &made.bodies[0], &right)?;
    stage.show("Housing after the cut", Look::Aluminium, rest)?;
    let wall = Frame { origin: Vec3::new(BESIDE, 105.0, 30.0), ..View::front().place };
    draw(stage, "Section", &wall, &made.ink, [Vec2::new(-92.0, -22.0), Vec2::new(92.0, 96.0)])?;

    let area = made.faces.iter().flat_map(|face| &face.areas).map(|area| area.size).sum();
    stage.proof("Area of the cut faces", area, "mm²", expected(kind, bore));
    let hatch = made.ink.strokes.iter().filter(|stroke| stroke.pen == Pen::Hatch);
    stage.note("Length of all hatch lines", hatch.map(|stroke| stroke.curve.length()).sum(), "mm");
    if kind == "Whole" {
        // The plane goes through the axis of a body that is the same before and behind it, but for the screw holes.
        let full = measure(&stage.shapes, &body)?.volume;
        let rest = measure(&stage.shapes, &made.bodies[0])?.volume;
        stage.proof("Half of the housing", rest, "mm³", full / 2.0);
    }
    Ok(())
}

/// The cut as the view from the front has it, and its way over the housing. A broken-out place has no way.
fn the_cut(kind: &str) -> Result<(Cut, Vec<Vec3>)> {
    let (sin, cos) = LEAN.sin_cos();
    let (start, axis) = (at(-REACH, 0.0), Vec3::ZERO);
    Ok(match kind {
        "Whole" => (Cut::Whole { depth: 0.0 }, vec![start, at(REACH, 0.0)]),
        "Half" => {
            let how = Cut::Half { along: Along::X, middle: 0.0, depth: 0.0, upper: true };
            (how, vec![at(0.0, -REACH), axis, at(REACH, 0.0)])
        }
        "Stepped" => {
            let near = PITCH * sin;
            let how = Cut::Stepped { along: Along::X, jogs: vec![JOG], depths: vec![0.0, near] };
            (how, vec![start, at(JOG, 0.0), at(JOG, -near), at(REACH, -near)])
        }
        "Turned" => {
            let how = Cut::Turned { axis: 0.0, depth: 0.0, angle: LEAN };
            (how, vec![start, axis, at(REACH * cos, -REACH * sin)])
        }
        "Broken out" => (Cut::BrokenOut { outline: broken()?, depth: 0.0 }, Vec::new()),
        _ => return Err(Error::argument("there is no such cut")),
    })
}

/// The border of the broken-out place around the screw hole at the left. Through the flange it runs as an S, which is
/// the same above and below the middle: it takes as much area as a straight line at `BREAK`.
fn broken() -> Result<Vec<Segment>> {
    let (middle, high) = (THICK / 2.0, 12.0);
    let (low, up) = (at(-BREAK, middle - high), at(-BREAK, middle + high));
    let (half, side) = (high / 2.0, 9.0_f64);
    let (radius, turn) = (half.hypot(side), half.atan2(side));
    let (far, far_up) = (at(-REACH, low.y), at(-REACH, up.y));
    Ok(vec![
        arc(at(-BREAK - side, middle - half), radius, -turn, turn),
        arc(at(-BREAK + side, middle + half), radius, PI + turn, PI - turn),
        line(up, far_up)?,
        line(far_up, far)?,
        line(far, low)?,
    ])
}

/// Upright clear plates along the way of the cut; for a broken-out place all that is taken away.
fn planes(shapes: &mut Shapes, how: &Cut, path: &[Vec3]) -> Result<Body> {
    if let Cut::BrokenOut { outline, .. } = how {
        return raise(shapes, &View::front().place, &[border(outline.iter().cloned())], REACH);
    }
    let ways: Vec<Vec3> = path.windows(2).filter_map(|two| (two[1] - two[0]).unit()).collect();
    let side = |i: usize| {
        let (a, b) = (ways[i.saturating_sub(1)], ways[i.min(ways.len() - 1)]);
        let square = |way: Vec3| Vec3::new(-way.y, way.x, 0.0);
        (square(a) + square(b)) * (0.5 / (1.0 + a.dot(b)))
    };
    let mut corners: Vec<Vec3> = (0..path.len()).map(|i| path[i] - side(i)).collect();
    corners.extend((0..path.len()).rev().map(|i| path[i] + side(i)));
    raise(shapes, &crate::draw::level(LOW - 8.0), &[polygon(&corners)?], TOP - LOW + 22.0)
}

/// Puts ink on a board: thick lines black, thin ones blue, dashes where the pen has them.
fn draw(stage: &mut Stage, name: &str, frame: &Frame, drawing: &Ink, [low, high]: [Vec2; 2]) -> Result<()> {
    let plate = board(&mut stage.shapes, frame, low, high)?;
    stage.show(format!("{name}, board"), Look::White, plate)?;
    let of = |pens: &[Pen]| -> Vec<Segment> {
        drawing.strokes.iter().filter(|s| pens.contains(&s.pen)).map(|s| s.curve.clone()).collect()
    };
    let edges = ink(&mut stage.shapes, frame, &of(&[Pen::Visible]), 1.8)?;
    show(stage, &format!("{name}, edges"), Look::Black, edges)?;
    let hatch = ink(&mut stage.shapes, frame, &of(&[Pen::Hatch]), 0.8)?;
    show(stage, &format!("{name}, hatching"), Look::Blue, hatch)?;
    let dashes = [dashed(&of(&[Pen::Hidden]), 5.0, 2.5)?, dashed(&of(&[Pen::Cut, Pen::Centre]), 9.0, 3.0)?].concat();
    let thin = ink(&mut stage.shapes, frame, &[of(&[Pen::Break, Pen::Thin]), dashes].concat(), 1.0)?;
    show(stage, &format!("{name}, thin lines"), Look::Red, thin)?;
    for (number, fill) in drawing.fills.iter().enumerate() {
        let borders: Vec<_> = fill.borders.iter().map(|b| border(b.iter().cloned())).collect();
        let arrow = raise(&mut stage.shapes, frame, &borders, 0.8)?;
        stage.show(format!("{name}, arrow {}", number + 1), Look::Black, arrow)?;
    }
    for (number, words) in drawing.words.iter().enumerate() {
        let letters = lettering(&mut stage.shapes, frame, &words.text, words.at, words.height.max(9.0))?;
        stage.show(format!("{name}, letter {}", number + 1), Look::Black, letters)?;
    }
    Ok(())
}
