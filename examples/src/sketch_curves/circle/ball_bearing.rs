// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball bearing full of balls: each ball is the circle that touches both races and the ball before it.

use crate::draw::{at, block, border, level, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{self, Segment},
    cut, join, moved,
    sketch::{
        Drawing, areas,
        shapes::{
            self,
            touch::{Demand, circles},
        },
    },
    solid::{Revolve, revolve, sphere},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "ball_bearing",
    name: "Ball bearing in its housing",
    about: "A bearing lets a shaft turn with little friction. This one has no cage and holds as many balls as fit. The \
            first ball touches both races and a line, every next one touches both races and its neighbour. The races \
            and the housing are circles too.",
    look_at: "Follow the orange circles on the left: they are the balls before they became spheres. Change their size \
              or the shaft, and the number of balls that fit changes. The quarter cut away shows the grooves.",
    variants: &[
        "by centre and radius",
        "through two points, through three points",
        "touching three curves (lines, circles, splines)",
    ],
    settings: &[
        Setting::length("ball", "Diameter of the balls", 13.0, 10.0, 16.0),
        Setting::length("shaft", "Diameter of the shaft", 40.0, 30.0, 50.0),
        Setting::switch("open", "Cut a quarter away", true),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (ball, shaft) = (values.number("ball")?, values.number("shaft")?);
    let (rb, bore) = (ball / 2.0, shaft / 2.0);
    // The inner and outer race, the outside of the outer ring and of the housing, and the width.
    let (inner, outer) = (bore + 8.0, bore + 8.0 + ball);
    let (ring, house, width) = (outer + 7.0, outer + 17.0, ball + 8.0);
    let turned = |angle: f64| at(angle.cos(), angle.sin());
    let mut sketch = Drawing::default();

    stage.step(
        "Races and housing",
        "The bore is a circle through two opposite points, the races by centre and radius, the housing through three \
         points.",
    );
    let two = [at(-bore, 0.0), at(bore, 0.0)];
    shapes::circle_across(&mut sketch, two[0], two[1])?;
    let race_in = shapes::circle(&mut sketch, Vec3::ZERO, inner)?;
    let race_out = shapes::circle(&mut sketch, Vec3::ZERO, outer)?;
    shapes::circle(&mut sketch, Vec3::ZERO, ring)?;
    let three = [90.0_f64, 215.0, 325.0].map(|a| turned(a.to_radians()) * house);
    let around = shapes::circle_through(&mut sketch, three)?;
    let start = shapes::line(&mut sketch, turned(0.0) * inner, turned(0.0) * outer)?;
    let (race_in, race_out) = (sketch.segment(race_in)?, sketch.segment(race_out)?);
    let around = sketch.segment(around)?;

    stage.step(
        "Balls",
        "The first circle touches both races and the line. Each next one touches both races and the circle before it, \
         until no more fits.",
    );
    let half = (rb / (inner + rb)).asin();
    let count = (PI / half).floor() as u32;
    let mut before = sketch.segment(start)?;
    let mut centres: Vec<Vec3> = vec![];
    let angle = |p: Vec3| p.y.atan2(p.x).rem_euclid(TAU);
    for number in 0..count {
        let demands = [Demand::Touches(&race_in), Demand::Touches(&race_out), Demand::Touches(&before)];
        let last = centres.last().map_or(0.0, |c| angle(*c));
        let next = circles(&demands)?.into_iter().find(|c| {
            (c.radius - rb).abs() < 1e-6 && angle(c.centre) > last + 1e-3 && angle(c.centre) < last + 2.5 * half
        });
        let next = next.ok_or_else(|| Error::refused(format!("ball {number} does not fit")))?;
        let drawn = shapes::circle(&mut sketch, next.centre, next.radius)?;
        before = sketch.segment(drawn)?;
        centres.push(next.centre);
    }
    stage.note("Balls that fit", f64::from(count), "");
    stage.proof("Radius of a ball", before_radius(&before), "mm", (outer - inner) / 2.0);
    let reached = angle(centres[centres.len() - 1]);
    stage.proof("Angle of the last ball", reached, "", (2.0 * f64::from(count) - 1.0) * half);

    // The sketch floats to the left, upright like the bearing.
    let height = house + 14.0;
    let stand = |x: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(x, 0.0, height) };
    let drawn: Result<Vec<Segment>> = (0..sketch.curves.len()).map(|n| sketch.segment(n as u32)).collect();
    let flat = wires(&mut stage.shapes, &drawn?, 0.9)?;
    let flat = moved(&mut stage.shapes, &flat, &stand(-2.0 * house - 36.0))?;
    stage.mark("Circles of the sketch", flat)?;
    let points: Vec<Vec3> = two.iter().chain(&three).map(|p| stand(-2.0 * house - 36.0).point(*p)).collect();
    let balls = crate::draw::dots(&mut stage.shapes, &points, 4.0)?;
    stage.mark("Points of two of the circles", balls)?;

    stage.step("Rings", "Each ring is a rectangle turned about the axis, with a groove of the radius of a ball.");
    let inner_ring = race(&mut stage.shapes, [bore, inner + 0.45 * rb], inner + rb, rb, width)?;
    let inner_ring = moved(&mut stage.shapes, &inner_ring, &stand(0.0))?;
    stage.show("Inner ring", Look::Steel, inner_ring)?;
    let outer_ring = race(&mut stage.shapes, [outer - 0.45 * rb, ring], inner + rb, rb, width)?;

    stage.step("Housing and shaft", "The outer ring sits in the housing, which has a foot with two screw holes.");
    let face = level(-width / 2.0);
    let disc = raise(&mut stage.shapes, &face, &[border([around])], width)?;
    let foot = block(
        &mut stage.shapes,
        Vec3::new(-house - 16.0, -height, -width / 2.0),
        Vec3::new(house + 16.0, -house + 10.0, width / 2.0),
    )?;
    let body = join(&stage.shapes, &[&disc, &foot])?;
    let mut holes = vec![rod(&mut stage.shapes, at(0.0, 0.0) - Vec3::Z * width, Vec3::Z * width, ring)?];
    for side in [-1.0, 1.0] {
        let x = side * (house + 7.0);
        holes.push(rod(&mut stage.shapes, at(x, -height - 5.0), at(x, -house + 20.0), 4.5)?);
    }
    let body = cut(&stage.shapes, &body, &holes.iter().collect::<Vec<_>>())?;
    let (mut body, mut outer_ring) = (body, outer_ring);
    if values.is_on("open")? {
        let quarter = block(&mut stage.shapes, at(0.0, 0.0) - Vec3::Z * width, Vec3::new(200.0, 200.0, width))?;
        body = cut(&stage.shapes, &body, &[&quarter])?;
        outer_ring = cut(&stage.shapes, &outer_ring, &[&quarter])?;
    }
    let body = moved(&mut stage.shapes, &body, &stand(0.0))?;
    stage.show("Housing", Look::Blue, body)?;
    let outer_ring = moved(&mut stage.shapes, &outer_ring, &stand(0.0))?;
    stage.show("Outer ring", Look::Aluminium, outer_ring)?;
    let spheres: Result<Vec<Body>> =
        centres.iter().map(|c| sphere(&mut stage.shapes, stand(0.0).point(*c), rb - 0.03)).collect();
    stage.show("Balls", Look::Brass, together(&spheres?)?)?;
    let end = Vec3::new(0.0, width / 2.0 + 12.0, height);
    let pin = rod(&mut stage.shapes, end, end - Vec3::Y * (width + 24.0), bore - 0.02)?;
    stage.show("Shaft", Look::Grey, pin)
}

fn before_radius(circle: &Segment) -> f64 {
    match circle.curve {
        curve::Curve::Circle { radius, .. } => radius,
        _ => 0.0,
    }
}

/// A ring between two radii, with the groove for balls whose centres turn at `track`.
fn race(shapes: &mut Shapes, radii: [f64; 2], track: f64, ball: f64, width: f64) -> Result<Body> {
    let mut section = Drawing::default();
    shapes::rectangle(&mut section, at(radii[0], -width / 2.0), at(radii[1], width / 2.0))?;
    shapes::circle(&mut section, at(track, 0.0), ball)?;
    let middle = (radii[0] + radii[1]) / 2.0;
    let found = areas(&section)?;
    let ring = found.into_iter().find(|a| a.borders.len() == 1 && (a.centre.x - middle) * (middle - track) > 0.0);
    let ring = ring.ok_or_else(|| Error::refused("the groove leaves no ring"))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    revolve(shapes, &Revolve { place, borders: &ring.borders, axis, start: 0.0, end: TAU, solid: true })
}
