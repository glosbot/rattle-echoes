// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A vase and a ball before a wall, lit by one lamp.

use super::{faces, touched};
use crate::draw::{arc, arrow, at, block, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join,
    solid::{PathCorners, Pipe, PipeSection, Revolve, pipe, revolve, sphere},
    topology,
    view::{Look as Seen, shadow},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "vase",
    name: "Vase and ball before a wall, lit by a lamp",
    about: "A lamp far in front on the left, where the orange arrow comes from, throws the shadows of a vase and a \
            brass ball onto the wall. The operation gives both shadows as flat areas with their exact borders. It also \
            gives the lines on the round faces where the light only just touches them: they part the lit side from the \
            dark one.",
    look_at: "The orange lines run down the vase, around its handles and around the ball. They are what throws the rim of \
              the black shadow. The handles leave holes in the shadow. Move the lamp: lines and shadows follow.",
    variants: &[
        "the curves on round and free faces where the look only touches them",
        "the shadow of a body as a flat area",
    ],
    settings: &[
        Setting::length("side", "Lamp to the left of the vase", 140.0, 90.0, 180.0),
        Setting::length("far", "Lamp in front of the vase", 200.0, 160.0, 320.0),
        Setting::switch("handles", "Vase with handles", true),
    ],
    build,
};

/// Where the face of the wall is, and the ball with its radius.
const WALL: f64 = 60.0;
const BALL: Vec3 = Vec3::new(68.0, -8.0, 17.0);
const RADIUS: f64 = 17.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (side, far) = (values.number("side")?, values.number("far")?);
    stage.step("Table and wall", "A table top and a wall 60 mm behind the middle of the vase, to catch the shadows.");
    let table = block(&mut stage.shapes, Vec3::new(-55.0, -38.0, -6.0), Vec3::new(105.0, WALL, 0.0))?;
    stage.show("Table", Look::Wood, table)?;
    let wall = block(&mut stage.shapes, Vec3::new(-55.0, WALL, -6.0), Vec3::new(195.0, WALL + 5.0, 150.0))?;
    stage.show("Wall", Look::White, wall)?;

    stage.step("Vase and ball", "A vase 100 mm high, turned from two arcs, and a ball of 34 mm.");
    let vase = vase(&mut stage.shapes, values.is_on("handles")?)?;
    stage.show("Vase", Look::Blue, vase.clone())?;
    let ball = sphere(&mut stage.shapes, BALL, RADIUS)?;
    stage.show("Ball", Look::Brass, ball.clone())?;

    stage.step(
        "Lines where the light touches",
        "Seen from the lamp, these lines are where the round faces turn away. Beyond them it is dark.",
    );
    let eye = Vec3::new(-side, -far, 0.0);
    let (lines, _) = touched(&mut stage.shapes, &vase, Seen::From(eye), 1.6)?;
    stage.mark("Lines on the vase", lines)?;
    let (lines, length) = touched(&mut stage.shapes, &ball, Seen::From(eye), 1.6)?;
    stage.mark("Line on the ball", lines)?;
    let way = (Vec3::new(0.0, 0.0, 45.0) - eye).unit().ok_or_else(|| Error::argument("no lamp"))?;
    let tip = Vec3::new(-44.0, -30.0, 30.0);
    let light = arrow(&mut stage.shapes, tip - way * 22.0, tip, 2.5)?;
    stage.mark("Way of the light", light)?;
    // A circle around the ball, as large as the lamp sees it.
    let distance = (BALL - eye).length();
    let small = (1.0 - (RADIUS / distance).powi(2)).sqrt();
    stage.proof("Length of the line on the ball", length, "mm", TAU * RADIUS * small);

    stage.step("Shadows on the wall", "What the vase and the ball keep from the wall, as two flat areas.");
    let wall = Frame { origin: Vec3::Y * WALL, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let parts = topology(&stage.shapes, &vase)?;
    let areas = shadow(&stage.shapes, &vase, &parts, Seen::From(eye), &wall)?;
    let size: f64 = areas.iter().map(|area| area.size).sum();
    let (flat, drawn) = faces(&mut stage.shapes, &wall, &areas, 0.6)?;
    stage.proof("Area of the flat faces of the shadow of the vase", drawn, "mm²", size);
    stage.note("Holes in the shadow of the vase", areas.iter().map(|a| a.borders.len() - 1).sum::<usize>() as f64, "");
    stage.show("Shadow of the vase", Look::Black, flat)?;
    let parts = topology(&stage.shapes, &ball)?;
    let areas = shadow(&stage.shapes, &ball, &parts, Seen::From(eye), &wall)?;
    let size: f64 = areas.iter().map(|area| area.size).sum();
    let (flat, _) = faces(&mut stage.shapes, &wall, &areas, 0.6)?;
    // The cone of light around a ball cuts the wall in an ellipse.
    let open = (RADIUS / distance).asin();
    let lean = (BALL.y - eye.y) / distance;
    let across = WALL - eye.y;
    let ellipse = PI * across * across * open.sin().powi(2) * open.cos() / (lean * lean - open.sin().powi(2)).powf(1.5);
    stage.proof("Area of the shadow of the ball", size, "mm²", ellipse);
    stage.show("Shadow of the ball", Look::Black, flat)
}

/// The vase: a free curve turned around its axis, with a shallow mouth, and two handles.
fn vase(shapes: &mut Shapes, handles: bool) -> Result<Body> {
    // A round belly, and a hollow neck that leads from it to the lip.
    let radius = 26.0;
    let round = at(4.0, radius - 2.0);
    let on_round = |a: f64| round + at(a.cos(), a.sin()) * radius;
    let foot = at(4.0 + (radius * radius - round.y * round.y).sqrt(), 0.0);
    let (shoulder, lip) = (on_round(55.0_f64.to_radians()), at(19.0, 100.0));
    let neck = centre(shoulder, at(12.0, 80.0), lip)?;
    let angle = |middle: Vec3, p: Vec3| (p.y - middle.y).atan2(p.x - middle.x);
    let hollow = angle(neck, shoulder);
    let mut up = angle(neck, lip);
    if up > hollow {
        up -= TAU;
    }
    let outline = border([
        line(at(0.0, 0.0), foot)?,
        arc(round, radius, angle(round, foot), angle(round, shoulder)),
        arc(neck, (shoulder - neck).length(), hollow, up),
        line(lip, at(0.0, 100.0))?,
        line(at(0.0, 100.0), at(0.0, 0.0))?,
    ]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    let body = revolve(shapes, &turn)?;
    let mouth = rod(shapes, Vec3::new(0.0, 0.0, 86.0), Vec3::new(0.0, 0.0, 110.0), 11.0)?;
    let body = cut(shapes, &body, &[&mouth])?;
    if !handles {
        return Ok(body);
    }
    let mut all = vec![body];
    for side in [-1.0, 1.0] {
        // A part of a circle from the neck to the shoulder, in the upright plane through the axis.
        let frame = Frame {
            origin: Vec3::new(side * 18.0, 0.0, 67.0),
            x: Vec3::X * side,
            y: Vec3::Z,
            z: Vec3::X.cross(Vec3::Z) * side,
        };
        let curve = Curve::Circle { frame, radius: 16.0 };
        let way = Segment { curve, start: -118.0_f64.to_radians(), end: 125.0_f64.to_radians() };
        let handle = Pipe {
            path: std::slice::from_ref(&way),
            section: PipeSection::Round,
            size: 6.0,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        all.push(pipe(shapes, &handle)?);
    }
    join(shapes, &all.iter().collect::<Vec<_>>())
}

/// The centre of the circle through three points of the sketch.
fn centre(a: Vec3, b: Vec3, c: Vec3) -> Result<Vec3> {
    let (u, v) = (b - a, c - a);
    let twice = 2.0 * (u.x * v.y - u.y * v.x);
    if twice.abs() < 1e-9 {
        return Err(Error::argument("three points on a line have no circle"));
    }
    let (uu, vv) = (u.dot(u), v.dot(v));
    Ok(a + Vec3::new((v.y * uu - u.y * vv) / twice, (u.x * vv - v.x * uu) / twice, 0.0))
}
