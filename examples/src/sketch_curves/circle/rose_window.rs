// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rose window in a stone wall: every light is a circle that touches three curves.

use crate::draw::{at, block, border, line, raise, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join, moved,
    sketch::{
        Border, Drawing,
        shapes::{
            self,
            touch::{Demand, circles},
        },
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "rose_window",
    name: "Rose window",
    about: "An old kind of stone window is a flat slab with round holes of many sizes. The petals touch the rim and two \
            bars that run out from the middle. The small lights between them touch three circles, so that they sit \
            snugly. Coloured glass fills every hole.",
    look_at: "The orange lines on the left are the sketch. Change the number of petals and see how every small circle \
              moves to fit again. Thicker bars shrink the glass but not the circles of the sketch.",
    variants: &[
        "by centre and radius",
        "through two points, through three points",
        "touching three curves (lines, circles, splines)",
    ],
    settings: &[
        Setting::count("petals", "Number of petals", 8, 6, 12),
        Setting::length("bar", "Width of the stone bars", 3.5, 3.0, 6.0),
        Setting::factor("hub", "Size of the middle light", 0.65, 0.5, 0.8),
    ],
    build,
};

/// The radius of the rose.
const ROSE: f64 = 72.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, bar) = (values.count("petals")?, values.number("bar")?);
    let step = TAU / f64::from(count);
    let way = |angle: f64| at(angle.cos(), angle.sin());
    // A petal is the circle that fits into its wedge: its radius and the distance of its centre.
    let sine = (step / 2.0).sin();
    let petal = ROSE * sine / (1.0 + sine);
    let out = ROSE - petal;
    let hub = values.number("hub")? * (ROSE - 2.0 * petal);
    let mut sketch = Drawing::default();

    stage.step(
        "Rim and bars",
        "The rim and the middle light by centre and radius, and one line for every bar between two petals.",
    );
    let rim = shapes::circle(&mut sketch, Vec3::ZERO, ROSE)?;
    let middle = shapes::circle(&mut sketch, Vec3::ZERO, hub)?;
    let lines: Result<Vec<u32>> = (0..count)
        .map(|k| (f64::from(k) + 0.5) * step)
        .map(|a| shapes::line(&mut sketch, way(a) * hub, way(a) * ROSE))
        .collect();
    let rim = sketch.segment(rim)?;
    let middle = sketch.segment(middle)?;
    let lines = lines?.into_iter().map(|n| sketch.segment(n)).collect::<Result<Vec<_>>>()?;

    stage.step("Petals", "Each petal touches the rim and the two lines beside it.");
    let mut petals = vec![];
    for k in 0..count {
        let centre = way(f64::from(k) * step) * out;
        let beside = [&lines[((k + count - 1) % count) as usize], &lines[k as usize]];
        let found = touching(&mut sketch, [&rim, beside[0], beside[1]], centre, petal)?;
        petals.push(found);
    }

    stage.step(
        "Small lights",
        "Between two petals one circle touches the rim and both petals, and one the middle light and both petals.",
    );
    let turned = (step / 2.0).cos();
    // Where these circles lie on the line between two petals: the distance from the middle.
    let far = ((petal + ROSE).powi(2) - out * out) / (2.0 * (petal + ROSE - out * turned));
    let near = (out * out - (petal - hub).powi(2)) / (2.0 * (out * turned + petal - hub));
    let (mut outer, mut inner) = (vec![], vec![]);
    for k in 0..count {
        let line = way((f64::from(k) + 0.5) * step);
        let pair = [sketch.segment(petals[k as usize])?, sketch.segment(petals[((k + 1) % count) as usize])?];
        outer.push(touching(&mut sketch, [&rim, &pair[0], &pair[1]], line * far, ROSE - far)?);
        inner.push(touching(&mut sketch, [&middle, &pair[0], &pair[1]], line * near, near - hub)?);
    }
    stage.proof("Radius of a small light at the rim", radius_of(&sketch, outer[0])?, "mm", ROSE - far);
    stage.proof("Radius of a small light in the middle", radius_of(&sketch, inner[0])?, "mm", near - hub);

    stage.step("Moulding", "A ring around the rose, its outside through three points.");
    let three = [90.0_f64, 210.0, 330.0].map(|a| way(a.to_radians()) * (ROSE + 9.0));
    let frame = shapes::circle_through(&mut sketch, three)?;
    let frame = sketch.segment(frame)?;

    // The sketch floats to the left, upright like the wall.
    let height = ROSE + 24.0;
    let stand = |x: f64, y: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(x, y, height) };
    let drawn: Result<Vec<Segment>> = (0..sketch.curves.len()).map(|n| sketch.segment(n as u32)).collect();
    let flat = wires(&mut stage.shapes, &drawn?, 0.9)?;
    let flat = moved(&mut stage.shapes, &flat, &stand(-2.0 * ROSE - 50.0, 0.0))?;
    stage.mark("Sketch of the rose", flat)?;

    stage.step("Wall", "A slab with a round gable, pierced by every light. The bars are what stone is left between.");
    let front = Frame { origin: Vec3::Y * 12.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let wall = raise(&mut stage.shapes, &front, &[gable(&mut sketch)?], 12.0)?;
    let mut all: Vec<(&str, Look, Vec<u32>)> = vec![
        ("Red glass", Look::Red, petals.iter().step_by(2).copied().collect()),
        ("Blue glass", Look::Blue, petals.iter().skip(1).step_by(2).copied().collect()),
        ("Yellow glass", Look::Yellow, outer),
        ("Green glass", Look::Green, inner),
    ];
    all.push(("Middle glass", Look::Brass, vec![sketch.curves.len() as u32]));
    shapes::circle(&mut sketch, Vec3::ZERO, hub)?;
    let mut cutters = vec![];
    let mut panes = vec![];
    for (name, look, numbers) in all {
        let mut glass = vec![];
        for number in numbers {
            let Segment { curve: Curve::Circle { frame, radius }, .. } = sketch.segment(number)? else {
                return Err(Error::broken("a light is a circle"));
            };
            let hole = shapes::circle(&mut sketch, frame.origin, radius - bar / 2.0)?;
            let hole = [border([sketch.segment(hole)?])];
            cutters.push(raise(&mut stage.shapes, &front, &hole, 30.0)?);
            let behind = Frame { origin: Vec3::Y * 8.0, ..front };
            glass.push(raise(&mut stage.shapes, &behind, &hole, 2.0)?);
        }
        panes.push((name, look, together(&glass)?));
    }
    let back = Matrix { origin: Vec3::Y * 9.0, ..Matrix::IDENTITY };
    let cutters = cutters.iter().map(|c| moved(&mut stage.shapes, c, &back)).collect::<Result<Vec<_>>>()?;
    let wall = cut(&stage.shapes, &wall, &cutters.iter().collect::<Vec<_>>())?;
    let lift = Matrix { origin: Vec3::Z * height, ..Matrix::IDENTITY };
    let ring = moulding(&mut stage.shapes, &front, &frame)?;
    let sill =
        block(&mut stage.shapes, Vec3::new(-ROSE - 24.0, -8.0, -height - 10.0), Vec3::new(ROSE + 24.0, 14.0, -height))?;
    let stone = join(&stage.shapes, &[&wall, &sill])?;
    let stone = moved(&mut stage.shapes, &stone, &lift)?;
    stage.show("Wall with sill", Look::Grey, stone)?;
    let ring = moved(&mut stage.shapes, &ring, &lift)?;
    stage.show("Moulding", Look::White, ring)?;
    for (name, look, body) in panes {
        let body = moved(&mut stage.shapes, &body, &lift)?;
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// Draws the circle that touches the three curves and lies where it is expected. All circles that touch them are found.
fn touching(sketch: &mut Drawing, curves: [&Segment; 3], near: Vec3, radius: f64) -> Result<u32> {
    let demands = curves.map(Demand::Touches);
    let found =
        circles(&demands)?.into_iter().find(|c| (c.centre - near).length() < 1e-6 && (c.radius - radius).abs() < 1e-6);
    let found = found.ok_or_else(|| Error::refused("the circle does not fit where it is expected"))?;
    shapes::circle(sketch, found.centre, found.radius)
}

fn radius_of(sketch: &Drawing, number: u32) -> Result<f64> {
    match sketch.segment(number)?.curve {
        Curve::Circle { radius, .. } => Ok(radius),
        _ => Err(Error::broken("not a circle")),
    }
}

/// The outline of the wall: a rectangle with an arc through three points on top.
fn gable(sketch: &mut Drawing) -> Result<Border> {
    let (side, foot, shoulder, top) = (ROSE + 18.0, -ROSE - 24.0, ROSE * 0.55, ROSE + 42.0);
    let crown = shapes::arc(sketch, at(side, shoulder), at(0.0, top), at(-side, shoulder))?;
    Ok(border([
        line(at(-side, shoulder), at(-side, foot))?,
        line(at(-side, foot), at(side, foot))?,
        line(at(side, foot), at(side, shoulder))?,
        sketch.segment(crown)?,
    ]))
}

/// A ring in front of the wall between the rose and the circle through the three points.
fn moulding(shapes: &mut Shapes, front: &Frame, outside: &Segment) -> Result<Body> {
    let ahead = Frame { origin: Vec3::ZERO, ..*front };
    let disc = raise(shapes, &ahead, &[border([outside.clone()])], 5.0)?;
    let through =
        raise(shapes, &Frame { origin: Vec3::Y * 2.0, ..*front }, &[crate::draw::circle(Vec3::ZERO, ROSE)], 12.0)?;
    cut(shapes, &disc, &[&through])
}
