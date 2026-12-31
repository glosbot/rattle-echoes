// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The foam of a tool drawer: the shadows of three tools become their pockets.

use super::{BODY, largest, on_face};
use crate::draw::{at, block, border, level, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join,
    sketch::{Corners, Drawing, Lines, Model, offset_areas, project_body, project_outline, straight},
    solid::{Revolve, revolve, sphere},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tool_drawer",
    name: "Foam insert for a tool drawer",
    about: "A hammer, a screwdriver and a ring spanner float over the foam. Each is projected onto it as a whole body. Round \
            tools have no edge where they end to the side, so their silhouettes are taken as well. The outline of each \
            shadow, a little wider, is cut into the foam as a pocket.",
    look_at: "The yellow lines in the plane of the foam are everything that was projected from the tools: edges and \
              silhouettes. The pockets follow only the outline around them. Turn the view straight down: every tool lies over its pocket.",
    variants: &[BODY],
    settings: &[
        Setting::length("room", "Room around the tools", 1.5, 0.8, 3.0),
        Setting::length("depth", "Depth of the pockets", 14.0, 8.0, 20.0),
        Setting::length("handle", "Length of the hammer", 200.0, 170.0, 220.0),
        Setting::angle("turn", "How the spanner lies", 0.0, -6.0, 6.0),
    ],
    build,
};

const SIZE: Vec3 = Vec3::new(260.0, 200.0, 28.0);
/// How high the axes of the tools float over the foam.
const FLOAT: f64 = 75.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (room, depth) = (values.number("room")?, values.number("depth")?);
    stage.step("Tools", "A hammer with a ball at its back, a screwdriver with a swelling grip, and a ring spanner.");
    let shapes = &mut stage.shapes;
    let hammer = hammer(shapes, values.number("handle")?)?;
    let driver = screwdriver(shapes)?;
    let spanner = spanner(shapes, values.angle("turn")?)?;
    let tools =
        [("Hammer", Look::Steel, hammer), ("Screwdriver", Look::Red, driver), ("Spanner", Look::Aluminium, spanner)];

    stage.step(
        "Project the tools",
        "All edges and silhouettes of each tool fall straight down onto the top of the foam.",
    );
    let place = level(SIZE.z);
    let mut foam = block(&mut stage.shapes, Vec3::ZERO, SIZE)?;
    stage.before("Foam without pockets", foam.clone())?;
    let (mut lines, mut pockets) = (Vec::new(), Vec::new());
    for (name, look, tool) in tools {
        let parts = topology(&stage.shapes, &tool)?;
        let model = Model { shapes: &stage.shapes, body: &tool, topology: &parts };
        let all = project_body(&model, Lines::Sharp, &place, straight(&place))?;
        lines.extend(all.curves.into_iter().map(|piece| piece.shape));
        let mut drawing = Drawing::default();
        project_outline(&[model], &place, straight(&place))?.draw(&mut drawing);
        let shadow = largest(&drawing)?;
        if name == "Screwdriver" {
            stage.proof("Shadow of the screwdriver", shadow.size, "mm²", driver_shadow()?);
        } else {
            stage.note(format!("Shadow of the {}", name.to_lowercase()), shadow.size, "mm²");
        }
        pockets.extend(offset_areas(&[shadow], room, Corners::Round)?);
        stage.show(name, look, tool)?;
    }

    stage.step("Pockets", format!("Each outline, {room} mm wider, is cut {depth} mm deep into the foam."));
    let mut cutters = Vec::new();
    for pocket in &pockets {
        cutters.push(raise(&mut stage.shapes, &level(SIZE.z - depth), &pocket.borders, depth + 5.0)?);
    }
    foam = cut(&stage.shapes, &foam, &cutters.iter().collect::<Vec<_>>())?;
    let away: f64 = pockets.iter().map(|pocket| pocket.size).sum::<f64>() * depth;
    let volume = echoes_kernel::measure(&stage.shapes, &foam)?.volume;
    stage.proof("Volume of the foam", volume, "mm³", SIZE.x * SIZE.y * SIZE.z - away);
    stage.show("Foam", Look::Black, foam)?;
    let drawn = on_face(&mut stage.shapes, &place, &lines, 0.9)?;
    stage.show("Projected edges and silhouettes", Look::Yellow, drawn)
}

/// The head lies across at the left, the handle runs to the right.
fn hammer(shapes: &mut Shapes, length: f64) -> Result<Body> {
    let p = |x: f64, y: f64| Vec3::new(x, y, FLOAT);
    let neck = rod(shapes, p(40.0, 126.0), p(40.0, 160.0), 9.0)?;
    let face = rod(shapes, p(40.0, 106.0), p(40.0, 127.0), 13.0)?;
    let ball = sphere(shapes, p(40.0, 165.0), 12.0)?;
    let cheek = rod(shapes, p(40.0, 136.0), p(40.0, 152.0), 12.0)?;
    let grip = [at(0.0, 6.5), at(80.0, 7.5), at(length - 40.0, 11.0), at(length, 8.0)];
    let handle = turned(shapes, p(35.0, 144.0), &grip)?;
    join(shapes, &[&neck, &face, &ball, &cheek, &handle])
}

/// The half outline of the screwdriver: along its axis and away from it.
const GRIP: [[f64; 2]; 4] = [[0.0, 10.0], [28.0, 13.5], [66.0, 11.0], [92.0, 7.0]];
const SHAFT: f64 = 3.5;
const BLADE: f64 = 100.0;

fn screwdriver(shapes: &mut Shapes) -> Result<Body> {
    let foot = Vec3::new(30.0, 80.0, FLOAT);
    let grip = turned(shapes, foot, &GRIP.map(|[x, r]| at(x, r)))?;
    let shaft = rod(shapes, foot + Vec3::X * 80.0, foot + Vec3::X * (92.0 + BLADE), SHAFT)?;
    join(shapes, &[&grip, &shaft])
}

/// Twice the area under the outline of the grip, and the shaft: in many small steps along the curve.
fn driver_shadow() -> Result<f64> {
    let curve = free(&GRIP.map(|[x, r]| at(x, r)))?;
    let steps = 4000;
    let point = |i: i32| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(steps));
    let under: f64 = (0..steps).map(|i| (point(i), point(i + 1))).map(|(a, b)| (b.x - a.x) * (a.y + b.y)).sum();
    Ok(under + BLADE * 2.0 * SHAFT)
}

/// Two rings with a bar between them, turned a little around its middle.
fn spanner(shapes: &mut Shapes, turn: f64) -> Result<Body> {
    let way = Vec3::new(turn.cos(), turn.sin(), 0.0);
    let middle = Vec3::new(130.0, 33.0, FLOAT - 5.0);
    let place = |x: f64| Frame { origin: middle + way * x, x: way, y: Vec3::Z.cross(way), z: Vec3::Z };
    let bar = crate::draw::rectangle(at(-62.0, -6.0), at(62.0, 6.0))?;
    let bar = raise(shapes, &Frame { origin: middle + Vec3::Z, ..place(0.0) }, &[bar], 6.0)?;
    let (mut rings, mut holes) = (vec![bar], Vec::new());
    for (x, radius, key) in [(-68.0, 17.0, 10.0), (68.0, 14.0, 8.0)] {
        rings.push(raise(shapes, &place(x), &[crate::draw::circle(Vec3::ZERO, radius)], 9.0)?);
        let corner = |i: i32| direction(f64::from(i) * PI / 3.0) * key;
        let six = crate::draw::polygon(&(0..6).map(corner).collect::<Vec<_>>())?;
        let low = Frame { origin: place(x).origin - Vec3::Z, ..place(x) };
        holes.push(raise(shapes, &low, &[six], 12.0)?);
    }
    let whole = join(shapes, &rings.iter().collect::<Vec<_>>())?;
    cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())
}

fn direction(angle: f64) -> Vec3 {
    Vec3::new(angle.cos(), angle.sin(), 0.0)
}

fn free(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through_with(points, false, &vec![None; points.len()])?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(curve.into()), start, end })
}

/// A round body along x from a point on its axis, by a free half outline.
fn turned(shapes: &mut Shapes, foot: Vec3, outline: &[Vec3]) -> Result<Body> {
    let (first, last) = (outline[0], outline[outline.len() - 1]);
    let back = free(&outline.iter().rev().copied().collect::<Vec<_>>())?;
    let half = border([
        line(at(first.x, 0.0), at(last.x, 0.0))?,
        line(at(last.x, 0.0), last)?,
        back,
        line(first, at(first.x, 0.0))?,
    ]);
    let place = Frame { origin: foot, ..Frame::WORLD };
    let axis = Axis { origin: foot, direction: Vec3::X };
    revolve(shapes, &Revolve { place, borders: &[half], axis, start: 0.0, end: TAU, solid: true })
}
