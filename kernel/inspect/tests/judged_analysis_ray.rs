// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `ray` and `curve` against OpenCascade, OpenSCAD and formulas: places and the way inside the material.

#[path = "../../cases/judged.rs"]
mod judged;

use body::{Body, Shapes, cut, join, topology};
use feature::{Axis, End, Extrude, Radius, Rounding, cone, cuboid, extrude, fillet, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use inspect::{Meet, Passes, Subject};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low)
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

fn hollow(shapes: &mut Shapes) -> Result<Body> {
    let whole = block(shapes, Vec3::ZERO, v(30.0, 20.0, 20.0))?;
    let inner = block(shapes, v(3.0, 3.0, 3.0), v(27.0, 17.0, 17.0))?;
    cut(shapes, &whole, &[&inner])
}

fn slit(shapes: &mut Shapes) -> Result<Body> {
    let whole = block(shapes, Vec3::ZERO, v(20.0, 10.0, 10.0))?;
    let gap = block(shapes, v(10.0, -1.0, 2.0), v(10.001, 11.0, 11.0))?;
    cut(shapes, &whole, &[&gap])
}

fn lumps(shapes: &mut Shapes) -> Result<Body> {
    let one = block(shapes, Vec3::ZERO, v(5.0, 10.0, 10.0))?;
    let two = block(shapes, v(10.0, 0.0, 0.0), v(15.0, 10.0, 10.0))?;
    let three = sphere(shapes, v(25.0, 5.0, 5.0), 3.0)?;
    join(shapes, &[&one, &two, &three])
}

fn rounded(shapes: &mut Shapes) -> Result<Body> {
    let plain = block(shapes, Vec3::ZERO, v(40.0, 30.0, 20.0))?;
    let edges = topology(shapes, &plain)?;
    let all = Rounding { edges: (0..edges.edges.len() as u32).collect(), radius: Radius::Constant(3.0), smooth: false };
    let round = fillet(shapes, &plain, &edges, &[all], true)?;
    let bar = rod(shapes, v(20.0, 15.0, -5.0), v(20.0, 15.0, 25.0), 6.0)?;
    cut(shapes, &round, &[&bar])
}

fn bent(shapes: &mut Shapes) -> Result<Body> {
    let top = Spline::through(&[v(20.0, 10.0, 0.0), v(10.0, 13.0, 0.0), v(0.0, 10.0, 0.0)], None, None)
        .map_err(Error::limit)?;
    let (start, end) = top.domain();
    let line = |a: Vec3, b: Vec3| {
        let way = (b - a).unit().expect("a side");
        Segment { curve: Curve::Line { origin: a, direction: way }, start: 0.0, end: (b - a).length() }
    };
    let border = vec![
        (0, line(Vec3::ZERO, v(20.0, 0.0, 0.0))),
        (1, line(v(20.0, 0.0, 0.0), v(20.0, 10.0, 0.0))),
        (2, Segment { curve: Curve::Spline(Arc::new(top)), start, end }),
        (3, line(v(0.0, 10.0, 0.0), Vec3::ZERO)),
    ];
    let step = Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: 8.0, taper: [0.0; 2], solid: true };
    extrude(shapes, &step)
}

fn plate(shapes: &mut Shapes) -> Result<Body> {
    let whole = block(shapes, v(-20.0, -20.0, -3.0), v(20.0, 20.0, 3.0))?;
    let mut bars = vec![rod(shapes, v(0.0, 0.0, -5.0), v(0.0, 0.0, 5.0), 4.0)?];
    for x in [-12.0, 12.0] {
        for y in [-12.0, 12.0] {
            bars.push(rod(shapes, v(x, y, -5.0), v(x, y, 5.0), 2.0)?);
        }
    }
    cut(shapes, &whole, &bars.iter().collect::<Vec<_>>())
}

fn body(shapes: &mut Shapes, case: &str) -> Result<Body> {
    let size = v(40.0, 30.0, 10.0);
    match case {
        "block_straight" | "block_slanted" | "from_inside" => block(shapes, Vec3::ZERO, size),
        "l_shape_two_runs" => {
            let one = block(shapes, Vec3::ZERO, v(30.0, 10.0, 10.0))?;
            let two = block(shapes, Vec3::ZERO, v(10.0, 30.0, 10.0))?;
            join(shapes, &[&one, &two])
        }
        "hollow_box" => hollow(shapes),
        "slit_of_a_thousandth" => slit(shapes),
        "through_a_rod" | "grazing_a_rod" => rod(shapes, Vec3::ZERO, v(0.0, 0.0, 12.0), 5.0),
        "ball_off_middle" => sphere(shapes, v(1.0, 2.0, 3.0), 7.0),
        "cone_across" => {
            cone(shapes, End { centre: Vec3::ZERO, radius: 10.0 }, End { centre: v(0.0, 0.0, 20.0), radius: 0.0 })
        }
        "ring_four_places" | "ring_slanted" => {
            torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)
        }
        "drilled_and_rounded" => rounded(shapes),
        "several_lumps" => lumps(shapes),
        "through_an_edge" => block(shapes, Vec3::ZERO, v(10.0, 10.0, 10.0)),
        "curved_top" => bent(shapes),
        "circle_through_a_plate" => plate(shapes),
        _ => Err(Error::argument(format!("no body for the case {case}"))),
    }
}

/// The count, the places and the length of the ways from going in to coming out, as the judges count them.
fn numbers(meets: &[Meet]) -> judged::Ours {
    let mut inside = 0.0;
    let mut from = None;
    for meet in meets {
        match meet.passes {
            Passes::In => from = Some(meet.t),
            Passes::Out => inside += from.take().map_or(0.0, |from| meet.t - from),
            _ => {}
        }
    }
    let mut values = vec![("count".to_string(), meets.len() as f64), ("inside".to_string(), inside)];
    values.extend(meets.iter().enumerate().map(|(i, meet)| (format!("t{i}"), meet.t)));
    let values: Vec<(&str, f64)> = values.iter().map(|(name, x)| (name.as_str(), *x)).collect();
    judged::Ours::numbers(&values)
}

#[test]
fn analysis_ray() {
    judged::compare("analysis_ray", |case| {
        let mut shapes = Shapes::default();
        let body = body(&mut shapes, &case.name)?;
        let faces = topology(&shapes, &body)?;
        let subject = Subject::new(&shapes, &body, &faces)?;
        if case.name == "circle_through_a_plate" {
            let radius = case.number("radius");
            let frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let circle = Curve::Ellipse { frame, major: radius, minor: radius };
            let meets = subject.curve(&Segment { curve: circle, start: 0.0, end: TAU })?;
            return Ok::<_, Error>(numbers(&meets));
        }
        let origin = case.three("origin");
        let way = case.three("way");
        let origin = v(origin[0], origin[1], origin[2]);
        let way = v(way[0], way[1], way[2]);
        let meets = subject.ray(origin, way)?;
        Ok(numbers(&meets))
    });
}
