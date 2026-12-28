// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A slide that winds down a round tower, with a flag on top.

use crate::draw::{at, border, level, line, polygon, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Helix, Segment, Spline},
    measure,
    solid::{End, Stand, Sweep, Ways, cone, sweep_by},
    surface::Surface,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "slide",
    name: "Slide around a tower",
    about: "A tower on a playground with a slide that winds down around it. The trough of the slide is carried along a \
            helix and keeps its angle to the wall of the tower all the way. The flag is a single line carried along a \
            wavy path: that gives a sheet without thickness.",
    look_at: "Look along the trough: its floor stays level across and its wall stands upright at every place. Build \
              only a part of the slide, or make it steeper and wider.",
    variants: &[
        "along a helix (needs the helix)",
        "guided by a face (keeps its angle to it)",
        "only a part of the path",
        "open outline, gives a surface",
        "outline that keeps its direction",
        "any outline along a smooth path",
        "path with corners and an outline that turns or grows",
    ],
    settings: &[
        Setting::length("width", "Width of the trough", 7.0, 5.0, 9.0),
        Setting::length("fall", "Way down in one turn", 14.0, 11.0, 18.0),
        Setting::factor("built", "Share of the slide that is built", 1.0, 0.3, 1.0),
    ],
    build,
};

/// The radius of the tower, the turns of the slide, and how high its lower end is.
const TOWER: f64 = 10.0;
const TURNS: f64 = 2.0;
const FOOT: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, fall, built) = (values.number("width")?, values.number("fall")?, values.number("built")?);
    let top = FOOT + TURNS * fall;

    stage.step("Tower", format!("A round tower of {} mm with a pointed roof, on a round lawn.", 2.0 * TOWER));
    let lawn = rod(&mut stage.shapes, Vec3::Z * -1.5, Vec3::ZERO, TOWER + width + 5.0)?;
    stage.show("Lawn", Look::Green, lawn)?;
    let wall = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (top + 7.0), TOWER)?;
    stage.show("Tower", Look::White, wall)?;
    let roof = cone(
        &mut stage.shapes,
        End { centre: Vec3::Z * (top + 7.0), radius: TOWER + 2.5 },
        End { centre: Vec3::Z * (top + 17.0), radius: 0.0 },
    )?;
    stage.show("Roof", Look::Red, roof)?;

    stage.step(
        "Slide",
        format!("The outline of a trough, {width} mm wide, carried along a helix of {TURNS} turns beside the wall."),
    );
    // It begins at the lower end, in front.
    let start = Frame { origin: Vec3::Z * FOOT, x: -Vec3::Y, y: Vec3::X, z: Vec3::Z };
    let helix = Helix::cylinder(start, TOWER, fall, TURNS)?;
    let path = helix.segment(1e-8)?;
    let Curve::Spline(curve) = &path.curve else { return Err(Error::broken("a helix that is no spline")) };
    let way = curve.derivatives(path.start)[1].unit().ok_or_else(|| Error::broken("a helix without a start"))?;
    let place = Frame::new(path.start_point(), way, start.x).ok_or_else(plane)?;
    // In the plane of the outline x points away from the tower and y points down.
    let corners = [(0.0, 0.0), (0.0, -0.7), (width - 0.7, -0.7), (width - 0.7, -3.5), (width, -3.5), (width, 0.0)];
    let outline = [polygon(&corners.map(|(x, y)| at(x, y)))?];
    let step = Sweep {
        place,
        borders: &outline,
        path: std::slice::from_ref(&path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let face = Surface::Cylinder { frame: level(0.0), radius: TOWER };
    let ways = Ways { stand: Stand::Face(&face), ahead: built, ..Ways::default() };
    let slide = sweep_by(&mut stage.shapes, &step, &ways)?;
    // Screwed around the axis, a flat outline fills its area times the way that its middle point goes across it.
    let wide = width * 0.7;
    let lip = 0.7 * 2.8;
    let out = (wide * width / 2.0 + lip * (width - 0.35)) / (wide + lip);
    let climb = fall / TAU;
    let way = (TOWER * TOWER + climb * climb + TOWER * out) / TOWER.hypot(climb);
    let expected = (wide + lip) * TAU * TURNS * built * way;
    stage.proof("Volume of the slide", measure(&stage.shapes, &slide)?.volume, "mm³", expected);
    stage.show("Slide", Look::Yellow, slide)?;

    stage.step(
        "Struts",
        "Two square bars that go up beside the slide, turn a corner and reach under it to the wall. They get thinner \
         on the way.",
    );
    for (name, turns) in [("Strut on the right", 1.25), ("Strut on the left", 1.75)] {
        // Only where the slide is built already.
        if turns <= TURNS * built {
            let body = strut(stage, turns, width, fall)?;
            stage.show(name, Look::Steel, body)?;
        }
    }

    stage.step(
        "Flag",
        "An upright line carried along a wavy path without turning: the outline is open, so it gives a surface.",
    );
    let pole = Vec3::Z * (top + 17.0);
    let mast = rod(&mut stage.shapes, pole - Vec3::Z * 2.0, pole + Vec3::Z * 9.0, 0.4)?;
    stage.show("Mast", Look::Black, mast)?;
    let foot = pole + Vec3::Z * 4.0;
    let points = [(0.0, 0.0), (5.0, -0.7), (10.0, 0.5), (15.0, -0.3)].map(|(x, y)| foot + Vec3::new(x, y, 0.0));
    let wave = Spline::through_with(&points, false, &[None; 4])?;
    let (low, high) = wave.domain();
    let ahead = wave.derivatives(low)[1].unit().ok_or_else(plane)?;
    let wave = [Segment { curve: Curve::Spline(wave.into()), start: low, end: high }];
    let place = Frame::new(foot, ahead, Vec3::Z.cross(ahead)).ok_or_else(plane)?;
    let edge = [border([line(Vec3::ZERO, at(0.0, 4.0))?])];
    let step =
        Sweep { place, borders: &edge, path: &wave, keeps_direction: true, twist: 0.0, scale: 1.0, solid: false };
    let flag = sweep_by(&mut stage.shapes, &step, &Ways::default())?;
    stage.show("Flag", Look::Blue, flag)
}

/// A square of 1.6 mm that shrinks to 1 mm on its way up and in, under the place that the slide reaches after so many
/// turns.
fn strut(stage: &mut Stage, turns: f64, width: f64, fall: f64) -> Result<echoes_kernel::Body> {
    // The helix begins in front and turns to the right.
    let angle = TAU * turns;
    let out = Vec3::new(angle.sin(), -angle.cos(), 0.0);
    let height = FOOT + fall * turns - 2.6;
    let foot = out * (TOWER + width + 1.2);
    let elbow = foot + Vec3::Z * height;
    let path = [line(foot, elbow)?, line(elbow, out * TOWER + Vec3::Z * (height + 1.0))?];
    let square = [polygon(&[at(-0.8, -0.8), at(0.8, -0.8), at(0.8, 0.8), at(-0.8, 0.8)])?];
    let place = Frame { origin: foot, ..Frame::WORLD };
    let step =
        Sweep { place, borders: &square, path: &path, keeps_direction: false, twist: 0.0, scale: 0.625, solid: true };
    sweep_by(&mut stage.shapes, &step, &Ways::default())
}

fn plane() -> Error {
    Error::broken("a plane without a direction")
}
