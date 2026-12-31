// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `projection()` of OpenSCAD with `body::outline` (its shadow) and `body::section` (its cut), and the areas pushed up
//! into bodies with `extrude`. Both functions were there before; these cases judge them under the name of OpenSCAD.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::Area;
use body::{Body, Shapes, cut, join, outline, section, topology};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, sphere, torus};
use geom::Frame;
use judged::Case;
use num::{Result, Vec3};

fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn round(shapes: &mut Shapes, at: Vec3, along: Vec3, radii: [f64; 2], h: f64) -> Result<Body> {
    cone(shapes, End { centre: at, radius: radii[0] }, End { centre: at + along * h, radius: radii[1] })
}

fn build(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let up = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
    match case.name.as_str() {
        "box_shadow" => {
            let (at, size) = (case.three("at"), case.three("size"));
            block(shapes, up(at[0], at[1], at[2]), up(size[0], size[1], size[2]))
        }
        "drilled_shadow" => {
            let size = case.three("size");
            let plate = block(shapes, Vec3::ZERO, up(size[0], size[1], size[2]))?;
            let r = case.number("r");
            let drill = round(shapes, up(size[0] / 2.0, size[1] / 2.0, -1.0), Vec3::Z, [r, r], size[2] + 2.0)?;
            cut(shapes, &plate, &[&drill])
        }
        "leaning_shadow" | "leaning_cut" => {
            let (r, lean) = (case.number("r"), case.number("lean").to_radians());
            let at = if case.name == "leaning_cut" { up(0.0, 0.0, -10.0) } else { Vec3::ZERO };
            round(shapes, at, up(lean.sin(), 0.0, lean.cos()), [r, r], case.number("h"))
        }
        "ball_shadow" => {
            let at = case.three("at");
            sphere(shapes, up(at[0], at[1], at[2]), case.number("r"))
        }
        "ball_cut" => sphere(shapes, up(0.0, 0.0, case.number("d")), case.number("r")),
        "ring_shadow" | "ring_cut_across" => {
            let direction = if case.name == "ring_shadow" { Vec3::Z } else { -Vec3::Y };
            torus(shapes, &Axis { origin: Vec3::ZERO, direction }, case.number("ring"), case.number("tube"))
        }
        "step_cut" => {
            let low = block(shapes, up(0.0, 0.0, -6.0), up(20.0, 10.0, 4.0))?;
            let high = block(shapes, up(12.0, 0.0, -6.0), up(8.0, 10.0, 10.0))?;
            join(shapes, &[&low, &high])
        }
        "posts_shadow" => {
            let r = case.number("r");
            let one = round(shapes, Vec3::ZERO, Vec3::Z, [r, r], 4.0)?;
            let two = round(shapes, up(r, 0.0, 20.0), Vec3::Z, [r, r], 3.0)?;
            join(shapes, &[&one, &two])
        }
        "tube_cut" => {
            let (r, inner) = (case.number("r"), case.number("inner"));
            let outer = round(shapes, up(0.0, 0.0, -3.0), Vec3::Z, [r, r], 8.0)?;
            let drill = round(shapes, up(0.0, 0.0, -4.0), Vec3::Z, [inner, inner], 10.0)?;
            cut(shapes, &outer, &[&drill])
        }
        "cone_shadow" => round(shapes, up(0.0, 0.0, 5.0), Vec3::Z, [case.number("r"), 0.0], 12.0),
        "slot_cut_tiny" => {
            let plate = block(shapes, up(0.0, 0.0, -1.0), up(30.0, 10.0, 2.0))?;
            let slot = block(shapes, up(14.975, -1.0, -2.0), up(0.05, 12.0, 4.0))?;
            cut(shapes, &plate, &[&slot])
        }
        other => Err(num::Error::argument(format!("no body for {other}"))),
    }
}

/// The areas, each pushed up by 1 mm, as one body.
fn pushed_up(shapes: &mut Shapes, areas: &[Area]) -> Result<Body> {
    let mut bodies = Vec::new();
    for area in areas {
        let step =
            Extrude { place: Frame::WORLD, borders: &area.borders, start: 0.0, end: 1.0, taper: [0.0; 2], solid: true };
        bodies.push(extrude(shapes, &step)?);
    }
    let all: Vec<&Body> = bodies.iter().collect();
    join(shapes, &all)
}

#[test]
fn openscad_projection() {
    judged::compare("openscad_projection", |case| {
        let mut shapes = Shapes::default();
        let body = build(&mut shapes, case)?;
        let areas = if case.number("cut") > 0.5 {
            section(&shapes, &body, &Frame::WORLD)?
        } else {
            let parts = topology(&shapes, &body)?;
            outline(&shapes, &body, &parts, &Frame::WORLD)?
        };
        let up = pushed_up(&mut shapes, &areas)?;
        ours::body(&shapes, &up)
    });
}
