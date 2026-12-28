// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pair of spectacles: one half is drawn, the other is its mirror image and follows every change.

use super::{MIRROR, dashes, on_face, pieces, upright};
use crate::draw::{at, line, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    sketch::{self, Curve, CurveKind, Drawing, edit::mirror, solver::Entity},
    solid::{PathCorners, Pipe, PipeSection, pipe},
};

pub(super) const EXAMPLE: Example = Example {
    key: "spectacles",
    name: "Spectacles drawn once for both eyes",
    about: "A spectacle frame. Only the half for one eye was drawn: the edge of the lens and the outline of the rim. \
            Both were mirrored at the middle line. The first draft had round lenses; then only the drawn half was \
            changed, and its mirror image followed, because the two are linked.",
    look_at: "The orange lines are the round first draft, on both sides. The yellow lines are the only curves that \
              were changed; the other side followed by itself. Change the shape of the lens and watch both eyes.",
    variants: &[MIRROR],
    settings: &[
        Setting::length("wide", "Half width of a lens", 25.0, 21.0, 27.0),
        Setting::length("high", "Half height of a lens", 16.0, 13.0, 21.0),
        Setting::factor("square", "How square the lenses are", 0.6, 0.0, 1.0),
        Setting::length("brow", "How far the outer brow is pulled up", 4.0, 0.0, 6.0),
    ],
    build,
};

/// The middle of the drawn lens, the width of the rim, its thickness, and the bridge on the middle line.
const EYE: f64 = 36.0;
const RIM: f64 = 4.0;
const THICK: f64 = 4.0;
const BRIDGE: (f64, f64) = (10.0, 3.0);
/// The angles of the places through which the rim runs, from above the nose around the outside to below the nose.
const ROUND: [f64; 11] = [140.0, 110.0, 80.0, 55.0, 30.0, 0.0, -30.0, -60.0, -90.0, -120.0, -150.0];

#[derive(Clone, Copy)]
struct Shape {
    wide: f64,
    high: f64,
    square: f64,
    brow: f64,
}

/// A place around the middle of the lens, so far outside of its edge.
fn place(shape: Shape, angle: f64, outside: f64) -> Vec3 {
    let (sin, cos) = angle.to_radians().sin_cos();
    let power = 1.0 - 0.4 * shape.square;
    let bent = |v: f64| v.signum() * v.abs().powf(power);
    let lift = if sin > 0.0 && cos > 0.0 { shape.brow * (2.0 * sin * cos) } else { 0.0 };
    at(EYE + (shape.wide + outside) * bent(cos), (shape.high + outside) * bent(sin) + lift)
}

/// Where the points of the half belong: first those of the lens, then those of the rim.
fn places(shape: Shape) -> (Vec<Vec3>, Vec<Vec3>) {
    let lens = (0..12).map(|k| place(shape, 30.0 * f64::from(k), 0.0)).collect();
    let mut rim = vec![at(0.0, BRIDGE.0)];
    rim.extend(ROUND.iter().map(|&angle| place(shape, angle, RIM)));
    rim.push(at(0.0, BRIDGE.1));
    (lens, rim)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let shape = Shape {
        wide: values.number("wide")?,
        high: values.number("high")?,
        square: values.number("square")?,
        brow: values.number("brow")?,
    };
    let draft = Shape { wide: 20.0, high: 20.0, square: 0.0, brow: 0.0 };

    stage.step("Draw one half", "The edge of one lens as a closed curve, the rim around it, and the middle line.");
    let mut drawing = Drawing::default();
    let (lens, rim) = places(draft);
    let lens_points: Vec<u32> = lens.iter().map(|&p| drawing.point(p)).collect();
    let rim_points: Vec<u32> = rim.iter().map(|&p| drawing.point(p)).collect();
    let edge = CurveKind::Fitted { points: lens_points.clone(), closed: true, directions: [None, None] };
    let outline =
        CurveKind::Fitted { points: rim_points.clone(), closed: false, directions: [Some(Vec3::X), Some(-Vec3::X)] };
    for kind in [edge, outline] {
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }
    let (from, to) = (drawing.point(at(0.0, -28.0)), drawing.point(at(0.0, 28.0)));
    drawing.curves.push(Curve { kind: CurveKind::Line { start: from, end: to }, construction: true, reference: false });

    stage.step("Mirror", "Both curves are mirrored at the middle line. The rim ends on the line, so the halves join.");
    let linked = mirror(&mut drawing, &[Entity::Curve(0), Entity::Curve(1)], 2)?;
    let both: Vec<u32> = [0, 1].into_iter().chain(linked.curves()).collect();
    let first = pieces(&drawing, &both)?;

    stage.step("Change the original", "Only the drawn half gets its new shape; then the copies are told to follow.");
    let (lens, rim) = places(shape);
    for (number, p) in lens_points.iter().zip(lens).chain(rim_points.iter().zip(rim)) {
        drawing.points[*number as usize] = p;
    }
    linked.follow(&mut drawing)?;

    stage.step("Frame", format!("The closed rim with its two openings, {THICK} mm thick."));
    let found = sketch::areas(&drawing)?;
    let frame = found.iter().find(|area| area.borders.len() == 3);
    let frame = frame.ok_or_else(|| Error::broken("the two halves do not close to a frame with two openings"))?;
    let front = raise(&mut stage.shapes, &upright(0.0)?, &frame.borders, THICK)?;
    stage.show("Frame", Look::Black, front)?;

    stage.step("Lenses", "Each opening is filled with a thin clear lens.");
    let mirrored = linked.curves();
    let copy = mirrored.first().copied().ok_or_else(|| Error::broken("nothing was mirrored"))?;
    let mut sizes = Vec::new();
    for (name, curve) in [("Lens on the drawn side", 0), ("Lens on the mirrored side", copy)] {
        let alone = Drawing { curves: vec![drawing.curves[curve as usize].clone()], ..drawing.clone() };
        let area = sketch::areas(&alone)?.into_iter().next().ok_or_else(|| Error::broken("an open lens"))?;
        sizes.push(area.size);
        let shrunk = sketch::offset_areas(&[area], -0.1, sketch::Corners::Sharp)?;
        let borders = shrunk.first().map(|a| a.borders.clone()).unwrap_or_default();
        let glass = raise(&mut stage.shapes, &upright(1.0)?, &borders, 1.6)?;
        stage.show(name, Look::Clear, glass)?;
    }
    let [drawn, copied] = [sizes.first().copied().unwrap_or(0.0), sizes.get(1).copied().unwrap_or(0.0)];
    stage.proof("Area of the mirrored lens, as the drawn one", copied, "mm²", drawn);

    stage.step("Temples", "Two arms go back from the outer corners and bend down behind the ears.");
    let hinge = place(shape, 30.0, RIM / 2.0);
    for (name, side) in [("Right temple", 1.0), ("Left temple", -1.0)] {
        let start = Vec3::new(side * hinge.x, 0.05, hinge.y);
        let elbow = Vec3::new(side * (hinge.x + 3.0), 92.0, hinge.y);
        let tip = Vec3::new(side * (hinge.x + 2.0), 116.0, hinge.y - 24.0);
        // One wire with a sharp bend.
        let path = [line(start, elbow)?, line(elbow, tip)?];
        let wire = Pipe {
            path: &path,
            section: PipeSection::Round,
            size: 3.2,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        let arm = pipe(&mut stage.shapes, &wire)?;
        stage.show(name, Look::Black, arm)?;
    }

    let wall = upright(THICK)?;
    let old = on_face(&mut stage.shapes, &wall, 0.05, &dashes(&first, 5.0)?, 0.7)?;
    stage.mark("Round first draft, both sides", old)?;
    let new = on_face(&mut stage.shapes, &wall, 0.7, &pieces(&drawing, &[0, 1])?, 1.0)?;
    stage.show("The drawn half after the change", Look::Yellow, new)?;
    let middle = on_face(&mut stage.shapes, &wall, 0.05, &[line(at(0.0, -28.0), at(0.0, 28.0))?], 0.6)?;
    stage.mark("Middle line", middle)
}
