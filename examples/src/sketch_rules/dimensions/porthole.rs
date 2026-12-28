// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ship's porthole: a few circles and a hinge edge, sized by gaps, diameters and the way to the far side of the rim.

use super::{dimension_line, drawing, flat, standing, upright};
use crate::draw::{circle, raise, rectangle, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec2, Vec3,
    sketch::{
        self,
        solver::{Constraint, Entity, Size, Sketch},
    },
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "porthole",
    name: "Porthole with hinge",
    about: "A porthole for a boat: a brass ring with a glass in it, eight bolts and a hinge. The circles are drawn \
            apart and crooked; the dimensions give the window, the width of the ring, the seat of the glass and how \
            far the hinge edge lies from the far side of the rim.",
    look_at: "The card beside it shows the rough circles. Widen the ring and the bolt circle stays in its middle; \
              lengthen the hinge and only the straight edge moves.",
    variants: &[
        "radius, diameter",
        "gap between circles, distance to a tangent, diameter across an axis, distance of an offset",
    ],
    settings: &[
        Setting::length("window", "Diameter of the window", 62.0, 50.0, 80.0),
        Setting::length("width", "Width of the brass ring", 18.0, 16.0, 22.0),
        Setting::length("seat", "How far the glass reaches under the ring", 4.0, 2.0, 5.0),
        Setting::length("tail", "Length of the hinge lug", 12.0, 8.0, 20.0),
        Setting::length("spread", "Distance between the hinge screws", 26.0, 20.0, 36.0),
    ],
    build,
};

/// The radius of a bolt hole and of its head.
const HOLE: f64 = 2.2;
const HEAD: f64 = 3.4;
const BOLTS: u32 = 8;

struct Port {
    sketch: Sketch,
    /// The opening, the glass, the rim, the bolt circle and one bolt hole.
    round: [usize; 5],
    /// The hinge edge and its two ends.
    edge: (usize, usize, usize),
    axis: usize,
}

/// The drawing by eye, roughly to scale: circles with centres here and there, and a slanting edge.
fn rough(inner: f64) -> Port {
    let mut sketch = Sketch::default();
    let origin = sketch.fixed_point(0.0, 0.0);
    let right = sketch.fixed_point(60.0, 0.0);
    let axis = sketch.line(origin, right);
    let opening = sketch.circle(origin, 0.9 * inner);
    let mut others =
        [(3.0, 2.0, inner + 7.0), (-4.0, -1.0, inner + 23.0), (2.0, -4.0, inner + 14.0)].map(|(x, y, radius)| {
            let centre = sketch.point(x, y);
            sketch.circle(centre, radius)
        });
    let top = sketch.point(4.0, inner + 16.0);
    let hole = sketch.circle(top, 4.0);
    let (low, high) = (sketch.point(-inner - 33.0, -16.0), sketch.point(-inner - 26.0, 14.0));
    let edge = sketch.line(low, high);
    others.sort();
    let [glass, rim, bolts] = others;
    Port { sketch, round: [opening, glass, rim, bolts, hole], edge: (edge, low, high), axis }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (window, width, seat) = (values.number("window")?, values.number("width")?, values.number("seat")?);
    let (tail, spread) = (values.number("tail")?, values.number("spread")?);
    let inner = window / 2.0;
    let outer = inner + width;

    stage.step("Rough drawing", "Four circles that do not share a centre, one bolt hole and a slanting hinge edge.");
    let drawn = rough(inner);
    let shift = 2.0 * outer + 52.0;
    let shown = drawing(stage, &drawn.sketch, &standing(Vec3::new(shift, 8.3, 0.0)), 1.1)?;
    let card = crate::draw::rounded_rectangle(
        flat(Vec2::new(-inner - 40.0, -outer - 12.0)),
        flat(Vec2::new(outer + 12.0, outer + 12.0)),
        5.0,
    )?;
    let place = echoes_kernel::Frame { origin: Vec3::new(shift, 10.5, 0.0), ..upright(0.0) };
    let card = raise(&mut stage.shapes, &place, &[card], 1.2)?;
    stage.show("Card with the rough drawing", Look::White, card)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn.sketch, &standing(Vec3::new(0.0, 8.0, 0.0)), 0.8)?;
    stage.before("Rough drawing behind the porthole", before)?;

    stage.step("Sizes", format!("A window of {window} mm, a ring {width} mm wide, the glass {seat} mm under it."));
    let mut port = rough(inner);
    let sketch = &mut port.sketch;
    let [opening, glass, rim, bolts, hole] = port.round;
    let (edge, low, high) = port.edge;
    for other in [glass, rim, bolts] {
        sketch.constrain(Constraint::Concentric(opening, other));
    }
    let offset = sketch.constrain(Constraint::Offset(vec![(opening, glass)]));
    let hole_at = match sketch.curves[hole].shape {
        sketch::solver::Shape::Circle { centre, .. } => centre,
        _ => return Err(Error::broken("a hole that is not a circle")),
    };
    sketch.constrain(Constraint::Coincident(hole_at, Entity::Curve(bolts)));
    sketch.constrain(Constraint::VerticalPoints(hole_at, 0));
    sketch.constrain(Constraint::Vertical(edge));
    sketch.dimension(Size::Diameter(opening), window);
    sketch.dimension(Size::OffsetOf(offset), seat);
    sketch.dimension(Size::Gap(opening, rim), width);
    sketch.dimension(Size::Gap(bolts, rim), width / 2.0);
    sketch.dimension(Size::Radius(hole), HOLE);
    let across = 2.0 * outer + tail;
    sketch.dimension(Size::Reach { from: Entity::Curve(edge), from_far: false, to: rim, far: true }, across);
    for end in [low, high] {
        sketch.dimension(Size::AcrossAxis { axis: port.axis, to: Entity::Point(end) }, spread);
    }
    let state = sketch.solve().map_err(Error::from)?;
    let radius = |curve: usize| sketch.measure(&Size::Radius(curve)).map_err(Error::refused);
    let [glass_r, rim_r, bolt_r] = [radius(glass)?, radius(rim)?, radius(bolts)?];
    let at = |point: usize| sketch.points[point].at;
    stage.proof("Radius of the glass", glass_r, "mm", inner + seat);
    stage.proof("Radius of the rim", rim_r, "mm", outer);
    stage.proof("Radius of the bolt circle", bolt_r, "mm", inner + width / 2.0);
    stage.proof("Hinge edge left of the centre", -at(low).x, "mm", outer + tail);
    stage.proof("Height of the upper hinge end", at(high).y, "mm", spread / 2.0);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);
    let edge_x = at(low).x;

    stage.step("Ring", "The brass ring with the seat for the glass, the bolt holes and the hinge lug.");
    let front = [circle(Vec3::ZERO, rim_r), round_hole(Vec3::ZERO, inner)];
    let back = [circle(Vec3::ZERO, rim_r), round_hole(Vec3::ZERO, glass_r)];
    let front = raise(&mut stage.shapes, &upright(-3.0), &front, 4.0)?;
    let back = raise(&mut stage.shapes, &upright(0.0), &back, 3.0)?;
    // The lug starts inside the rim so that the two become one piece.
    let start = -(rim_r * rim_r - (spread / 2.0 + 3.0).powi(2)).sqrt() + 1.5;
    let lug = rectangle(flat(Vec2::new(edge_x, -spread / 2.0 - 3.0)), flat(Vec2::new(start, spread / 2.0 + 3.0)))?;
    let lug = raise(&mut stage.shapes, &upright(0.0), &[lug], 4.0)?;
    let ring = echoes_kernel::join(&stage.shapes, &[&front, &back, &lug])?;
    let mut tools = Vec::new();
    let turn = |k: u32| TAU * (0.25 + f64::from(k) / f64::from(BOLTS));
    let places: Vec<Vec3> =
        (0..BOLTS).map(|k| Vec3::new(turn(k).cos() * bolt_r, 0.0, turn(k).sin() * bolt_r)).collect();
    let screws = [Vec3::new(edge_x + 3.6, 0.0, spread / 2.0), Vec3::new(edge_x + 3.6, 0.0, -spread / 2.0)];
    for place in places.iter().chain(&screws) {
        tools.push(rod(&mut stage.shapes, *place + Vec3::Y * 2.0, *place - Vec3::Y * 12.0, HOLE)?);
    }
    let ring = echoes_kernel::cut(&stage.shapes, &ring, &tools.iter().collect::<Vec<_>>())?;
    stage.show("Brass ring", Look::Brass, ring)?;

    stage.step("Glass and bolts", "The glass lies in its seat; round bolt heads close the holes.");
    let glass = raise(&mut stage.shapes, &upright(-0.1), &[circle(Vec3::ZERO, glass_r - 0.2)], 2.6)?;
    stage.show("Glass", Look::Clear, glass)?;
    let mut heads = Vec::new();
    for (place, front) in places.iter().map(|p| (p, -7.1)).chain(screws.iter().map(|p| (p, -4.1))) {
        heads.push(rod(&mut stage.shapes, *place + Vec3::Y * front, *place + Vec3::Y * (front - 2.2), HEAD)?);
    }
    stage.show("Bolt heads", Look::Steel, together(&heads)?)?;
    let mut plate = vec![rectangle(
        flat(Vec2::new(-rim_r - tail - 8.0, -rim_r - 10.0)),
        flat(Vec2::new(rim_r + 10.0, rim_r + 10.0)),
    )?];
    plate.push(round_hole(Vec3::ZERO, glass_r + 0.3));
    let plate = raise(&mut stage.shapes, &upright(4.0), &plate, 3.9)?;
    stage.show("Hull plate", Look::Blue, plate)?;

    stage.step("Sizes on the drawing", "Lines with tips show the window and the way from the hinge edge to the rim.");
    let below = -rim_r - 6.0;
    let lines = [
        dimension_line(stage, Vec3::new(-inner, -9.0, 0.0), Vec3::new(inner, -9.0, 0.0))?,
        dimension_line(stage, Vec3::new(edge_x, -5.0, below), Vec3::new(rim_r, -5.0, below))?,
    ];
    stage.mark("Dimension lines", together(&lines)?)
}
