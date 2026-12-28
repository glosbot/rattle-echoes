// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp: foot and shade are turned from profiles that are splines through a few points.

use super::{along, miss, placed, put, wire};
use crate::draw::{arrow, at, circle, dots, level, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    join, measure,
    sketch::{self, CurveKind, Drawing, areas},
    solid::{Revolve, revolve, sphere},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lamp",
    name: "Table lamp",
    about: "A lamp whose foot and shade are turned from two profiles. Each profile is a spline that goes through a few \
            points. The foot is free at its ends; at the lower rim of the shade a direction says how the curve sets off.",
    look_at: "The orange curves on the left are the two profiles, with the points they run through and, as an arrow, the \
              direction at the rim. Change the arrow and the belly and watch the curves follow.",
    variants: &["open, ends free", "with a given direction at an end"],
    settings: &[
        Setting::length("belly", "Radius of the belly of the foot", 34.0, 26.0, 42.0),
        Setting::angle("rim", "Direction at the rim of the shade", -20.0, -35.0, 55.0),
        Setting::length("wide", "Radius of the shade at the rim", 56.0, 50.0, 62.0),
    ],
    build,
};

/// The wall of the shade, and the height at which the shade begins.
const WALL: f64 = 1.5;
const RIM: f64 = 66.0;
/// The turn stops short of a whole one, so that the quarter at the front stays open.
const START: f64 = -20.0;
const SWEPT: f64 = 270.0;

/// The profile of the foot: x is the radius, y the height.
fn foot_points(belly: f64) -> [Vec3; 6] {
    [at(30.0, 0.0), at(belly, 16.0), at(belly - 9.0, 36.0), at(10.0, 52.0), at(8.0, 66.0), at(11.0, 76.0)]
}

/// The outer profile of the shade, from the lower rim up.
fn shade_points(wide: f64) -> [Vec3; 4] {
    [at(wide, RIM), at(wide - 10.0, RIM + 28.0), at(34.0, RIM + 52.0), at(24.0, RIM + 68.0)]
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (belly, rim, wide) = (values.number("belly")?, values.angle("rim")?, values.number("wide")?);
    let foot = foot_points(belly);
    let shade = shade_points(wide);
    // The direction at the rim, measured from straight up, inwards.
    let heading = Vec3::new(-rim.sin(), rim.cos(), 0.0);

    stage.step("Foot profile", "A spline through six points with free ends, closed by lines along the axis.");
    let mut base = Drawing::default();
    let foot_numbers: Vec<u32> = foot.iter().map(|p| base.point(*p)).collect();
    let (low, high) = (foot_numbers[0], foot_numbers[5]);
    let free = CurveKind::Fitted { points: foot_numbers, closed: false, directions: [None, None] };
    let foot_curve = put(&mut base, free);
    let (top, middle) = (base.point(at(0.0, foot[5].y)), base.point(Vec3::ZERO));
    for (start, end) in [(high, top), (top, middle), (middle, low)] {
        put(&mut base, CurveKind::Line { start, end });
    }
    let foot_curve = base.segment(foot_curve)?;
    stage.proof("1 mm and the largest miss of a point of the foot", 1.0 + miss(&foot_curve, &foot), "mm", 1.0);

    stage.step(
        "Shade profile",
        "The outer curve sets off at the rim in the given direction; the inner one is the same, 1.5 mm further in.",
    );
    let mut wall = Drawing::default();
    let mut curves = Vec::new();
    let mut ends = Vec::new();
    for inwards in [0.0, WALL] {
        let numbers: Vec<u32> = shade.iter().map(|p| wall.point(*p - Vec3::X * inwards)).collect();
        ends.push([numbers[0], numbers[3]]);
        let kind = CurveKind::Fitted { points: numbers, closed: false, directions: [Some(heading), None] };
        curves.push(put(&mut wall, kind));
    }
    for end in [0, 1] {
        put(&mut wall, CurveKind::Line { start: ends[0][end], end: ends[1][end] });
    }
    let outer = wall.segment(curves[0])?;
    stage.proof("1 mm and the largest miss of a point of the shade", 1.0 + miss(&outer, &shade), "mm", 1.0);

    // The bare profiles beside the lamp, seen from the front.
    let aside = |p: Vec3| Vec3::new(p.x - 150.0, 0.0, p.y);
    let shown = [placed(&foot_curve, &aside)?, placed(&outer, &aside)?];
    let mut wires = Vec::new();
    for curve in &shown {
        wires.push(wire(&mut stage.shapes, curve, 1.6)?);
    }
    stage.mark("Profiles", together(&wires)?)?;
    let points: Vec<Vec3> = foot.iter().chain(&shade).map(|p| aside(*p)).collect();
    let balls = dots(&mut stage.shapes, &points, 5.0)?;
    stage.mark("Points the curves run through", balls)?;
    let tip = aside(shade[0] + heading * 36.0);
    let pointer = arrow(&mut stage.shapes, aside(shade[0]), tip, 2.6)?;
    stage.mark("Direction at the rim", pointer)?;
    let axis = rod(&mut stage.shapes, aside(at(0.0, -4.0)), aside(at(0.0, 140.0)), 0.3)?;
    stage.mark("Axis of the turn", axis)?;

    stage.step("Turn", "Both outlines are turned about the axis; a quarter at the front stays open.");
    let area = areas(&base)?.into_iter().next().ok_or_else(|| Error::broken("the foot is not closed"))?;
    let body = turned(&mut stage.shapes, &area.borders)?;
    // Discs stacked up: pi r² for every bit of height along the curve.
    let volume = |curve: &Segment, inwards: f64| {
        SWEPT / 360.0 * PI * along(curve, &|p, way| (p.x * p.x - (p.x - inwards).powi(2)) * way.y).abs()
    };
    let discs = SWEPT / 360.0 * PI * along(&foot_curve, &|p, way| p.x * p.x * way.y);
    stage.proof("Volume of the foot", measure(&stage.shapes, &body)?.volume, "mm³", discs);
    stage.show("Foot", Look::Blue, body)?;
    let area = areas(&wall)?.into_iter().next().ok_or_else(|| Error::broken("the shade is not closed"))?;
    let cone = turned(&mut stage.shapes, &area.borders)?;
    stage.proof("Volume of the shade", measure(&stage.shapes, &cone)?.volume, "mm³", volume(&outer, WALL));

    stage.step("Fittings", "A socket and a bulb on the foot, and three struts from a ring to the shade.");
    let socket = raise(&mut stage.shapes, &level(foot[5].y), &[circle(Vec3::ZERO, 7.0)], 12.0)?;
    stage.show("Socket", Look::Brass, socket)?;
    let bulb = sphere(&mut stage.shapes, Vec3::Z * (foot[5].y + 12.0 + 13.0), 13.0)?;
    stage.show("Bulb", Look::White, bulb)?;
    let ring = [circle(Vec3::ZERO, 9.0), round_hole(Vec3::ZERO, 7.0)];
    let mut held = raise(&mut stage.shapes, &level(foot[5].y + 2.0), &ring, 3.0)?;
    let height = foot[5].y + 3.5;
    // Where the inner side of the shade is at the height of the struts.
    let reach = (0..=4000)
        .map(|i| outer.curve.point(outer.start + (outer.end - outer.start) * f64::from(i) / 4000.0))
        .min_by(|a, b| (a.y - height).abs().total_cmp(&(b.y - height).abs()))
        .map_or(wide, |p| p.x - WALL);
    for number in 0..3 {
        let angle = (f64::from(number) * 120.0).to_radians();
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let strut = rod(&mut stage.shapes, way * 8.0 + Vec3::Z * height, way * (reach + 0.7) + Vec3::Z * height, 0.8)?;
        held = join(&stage.shapes, &[&held, &strut])?;
    }
    let lampshade = join(&stage.shapes, &[&cone, &held])?;
    stage.show("Shade and struts", Look::Yellow, lampshade)?;
    Ok(())
}

/// The outline turned about the upright axis, three quarters of the way around.
fn turned(shapes: &mut Shapes, borders: &[sketch::Border]) -> Result<Body> {
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Revolve {
        place: upright,
        borders,
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
        start: START.to_radians(),
        end: (START + SWEPT).to_radians().min(TAU),
        solid: true,
    };
    revolve(shapes, &step)
}
