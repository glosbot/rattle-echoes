// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A teaching model of the ellipse: a cone cut by a slanted plane, with the two balls that touch both and mark the foci.

use crate::draw::{dots, line, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::{
        Segment,
        crossing::{Area, Borders, curve_and_curve, curve_and_surface, surfaces},
    },
    cut, moved,
    solid::{End, cone, cuboid, sphere},
    surface::Surface,
    view::section,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "conic",
    name: "Why a slanted cut of a cone is an ellipse",
    about: "A clear cone, a cutting plane and two balls that touch both. The plane touches the balls in the two foci of \
            the ellipse. The operation crosses the cone with the plane, a line on the cone with the plane and with the \
            ellipse, and cuts the cone solid for the flat face beside it.",
    look_at: "The orange curve on the clear cone is the ellipse. The two yellow strings from a point on it to the foci \
              are together as long as the green piece of the line between the balls. Move the point, or tilt the \
              plane.",
    variants: &["of two surfaces, a curve and a surface, two curves", "plane through a body, as flat areas with holes"],
    settings: &[
        Setting::angle("tilt", "Tilt of the plane", 28.0, 10.0, 34.0),
        Setting::angle("opening", "Half angle of the cone", 20.0, 16.0, 24.0),
        Setting::angle("around", "Where the line runs down the cone", -55.0, -140.0, -20.0),
    ],
    build,
};

/// Height of the tip and of the point where the plane meets the axis.
const TIP: f64 = 115.0;
const CUT: f64 = 55.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tilt, half) = (values.angle("tilt")?, values.angle("opening")?);
    let around = values.angle("around")?;
    let (apex, middle) = (Vec3::Z * TIP, Vec3::Z * CUT);
    let normal = Vec3::new(tilt.sin(), 0.0, tilt.cos());
    let plane = Frame::around(middle, normal).ok_or_else(|| Error::argument("a plane without a normal"))?;
    // The ball above the plane and the one below it, each touching the wall all around
    let high = (TIP * half.sin() + CUT * tilt.cos()) / (tilt.cos() + half.sin());
    let low = (CUT * tilt.cos() - TIP * half.sin()) / (tilt.cos() - half.sin());
    let balls = [high, low].map(|z| (Vec3::Z * z, (TIP - z) * half.sin()));
    let foot = low - balls[1].1 - 4.0;
    let radius = (TIP - foot) * half.tan();

    stage.step("Cone and balls", "The cone, the two balls that fit into it and the plane that lies between them.");
    let solid = cone(&mut stage.shapes, End { centre: Vec3::Z * foot, radius }, End { centre: apex, radius: 0.0 })?;
    stage.show("Cone", Look::Clear, solid.clone())?;
    for (number, (centre, size)) in balls.iter().enumerate() {
        let ball = sphere(&mut stage.shapes, *centre, *size)?;
        let look = if number == 0 { Look::Brass } else { Look::Copper };
        stage.show(["Small ball", "Large ball"][number], look, ball)?;
    }

    stage.step(
        "The ellipse",
        "The wall of the cone is crossed with the endless plane: the answer is the exact ellipse.",
    );
    let wall = Surface::Cone { frame: Frame { origin: Vec3::Z * foot, ..Frame::WORLD }, radius, half_angle: -half };
    let window = Borders::Window([-PI, PI, 0.0, (TIP - foot) * 0.999]);
    let wall = Area { surface: wall, borders: window };
    let flat = Area::whole(Surface::Plane { frame: plane });
    let found = surfaces(&wall, &flat, 1e-6).map_err(Error::broken)?;
    let ellipse: Vec<Segment> = found.lines.iter().map(|line| line.segment.clone()).collect();
    let drawn = wires(&mut stage.shapes, &ellipse, 2.0)?;
    stage.mark("Ellipse", drawn)?;
    let length: f64 = ellipse.iter().map(Segment::length).sum();
    stage.note("Length of the ellipse", length, "mm");

    stage.step(
        "A line down the cone",
        "It goes through the plane in one point of the ellipse. Both a crossing with the plane and one with the ellipse \
         find it.",
    );
    let down = Vec3::new(radius * around.cos(), radius * around.sin(), foot);
    let string = line(apex, down)?;
    let through = curve_and_surface(&string, &flat).map_err(Error::broken)?;
    let point = through.places.first().ok_or_else(|| Error::broken("the line misses the plane"))?.point;
    let mut again = None;
    for piece in &ellipse {
        let common = curve_and_curve(&string, piece).map_err(Error::broken)?;
        again = again.or_else(|| common.places.first().map(|place| place.point));
    }
    let again = again.ok_or_else(|| Error::broken("the line misses the ellipse"))?;
    stage.proof("From the tip to the point", (point - apex).length(), "mm", (again - apex).length());

    stage.step("Foci and strings", "The balls touch the plane in the foci. The line touches them on two circles.");
    let foci = balls.map(|(centre, _)| centre - normal * normal.dot(centre - middle));
    let mut touches = [apex; 2];
    for (number, (centre, size)) in balls.iter().enumerate() {
        let ball = Surface::Sphere { frame: Frame { origin: *centre, ..Frame::WORLD }, radius: *size };
        let touched = curve_and_surface(&string, &Area::whole(ball)).map_err(Error::broken)?;
        let place = touched.places.first().ok_or_else(|| Error::broken("the line misses a ball"))?;
        touches[number] = place.point;
    }
    let strings = [line(point, foci[0])?, line(point, foci[1])?];
    let drawn = wires(&mut stage.shapes, &strings, 2.0)?;
    stage.show("Strings to the foci", Look::Yellow, drawn)?;
    let piece = line(touches[0], touches[1])?;
    let drawn = wires(&mut stage.shapes, [&piece], 2.0)?;
    stage.show("Line between the balls", Look::Green, drawn)?;
    let marks = dots(&mut stage.shapes, &[foci[0], foci[1], point], 5.0)?;
    stage.show("Foci and point", Look::Black, marks)?;
    let strings = (point - foci[0]).length() + (point - foci[1]).length();
    stage.proof("Both strings together", strings, "mm", (high - low) * half.cos());

    stage.step("Cut face", "Beside it the same cone as a solid, cut along the plane, with the flat face in red.");
    let axis = strings / 2.0;
    let apart = (foci[0] - foci[1]).length() / 2.0;
    let expected = PI * axis * (axis * axis - apart * apart).sqrt();
    cut_open(stage, &solid, &plane, Vec3::new(2.0 * radius + 20.0, 0.0, 0.0), expected)
}

/// The two parts of the cone beside it, the upper one lifted, and the flat face between them.
fn cut_open(stage: &mut Stage, solid: &Body, plane: &Frame, aside: Vec3, expected: f64) -> Result<()> {
    let size = Vec3::new(400.0, 400.0, 200.0);
    let mut halves = Vec::new();
    for side in [1.0, -1.0] {
        let place = Frame { origin: plane.origin + plane.z * (side * size.z / 2.0), ..*plane };
        let away = cuboid(&mut stage.shapes, &place, size)?;
        halves.push(cut(&stage.shapes, solid, &[&away])?);
    }
    let to = |way: Vec3| Matrix { origin: way, ..Matrix::IDENTITY };
    let areas = section(&stage.shapes, solid, plane)?;
    let [area] = &areas[..] else { return Err(Error::broken("the plane cuts one area")) };
    stage.proof("Area of the cut face", area.size, "mm²", expected);
    let face = raise(&mut stage.shapes, plane, &area.borders, 1.0)?;
    let lower = moved(&mut stage.shapes, &halves[0], &to(aside))?;
    stage.show("Lower part", Look::Wood, lower)?;
    let face = moved(&mut stage.shapes, &face, &to(aside))?;
    stage.show("Flat face of the cut", Look::Red, face)?;
    let tip = moved(&mut stage.shapes, &halves[1], &to(aside + Vec3::Z * 34.0))?;
    stage.show("Tip, lifted", Look::Wood, tip)
}
