// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Twisted extrusion against OpenCascade and OpenSCAD: the cases of `ops/openscad_twisted.py` and
//! `ops/openscad_twist_layers.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Twisted, twisted};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn line(a: Vec3, b: Vec3) -> (u32, Segment) {
    let direction = (b - a).unit().expect("two points");
    (0, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> (u32, Segment) {
    let frame = Frame { origin: centre, ..Frame::WORLD };
    (0, Segment { curve: Curve::Circle { frame, radius }, start, end })
}

fn has(case: &Case, name: &str) -> bool {
    case.word("parts").split('+').any(|part| part == name)
}

/// The borders that the parameters name: polygons, circles and a slot of two half circles.
fn borders(case: &Case) -> Vec<Border> {
    let mut borders = Vec::new();
    for name in ["outline", "hole"] {
        if has(case, name) {
            let points: Vec<Vec3> = case.rows(name).iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let next = points.iter().cycle().skip(1);
            borders.push(points.iter().zip(next).map(|(&a, &b)| line(a, b)).collect());
        }
    }
    for name in ["circle", "inner"] {
        if has(case, name) {
            let [x, y, r] = case.three(name);
            borders.push(vec![arc(Vec3::new(x, y, 0.0), r, 0.0, TAU)]);
        }
    }
    if has(case, "slot") {
        let [length, r] = case.two("slot");
        let h = length / 2.0;
        let p = |x: f64, y: f64| Vec3::new(x, y, 0.0);
        borders.push(vec![
            line(p(-h, -r), p(h, -r)),
            arc(p(h, 0.0), r, -FRAC_PI_2, FRAC_PI_2),
            line(p(h, r), p(-h, r)),
            arc(p(-h, 0.0), r, FRAC_PI_2, FRAC_PI_2 + PI),
        ]);
    }
    borders
}

fn run(case: &Case, layered: bool) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let borders = borders(case);
    let step = Twisted {
        place: Frame::WORLD,
        borders: &borders,
        height: case.number("height"),
        twist: case.number("twist").to_radians(),
        scale: case.two("scale"),
        steps: layered.then(|| case.number("steps") as u32),
    };
    let body = twisted(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

#[test]
fn openscad_twisted() {
    compare("openscad_twisted", |case| run(case, false));
}

#[test]
fn openscad_twist_layers() {
    compare("openscad_twist_layers", |case| run(case, true));
}
