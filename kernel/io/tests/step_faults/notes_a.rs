// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Inputs of the notes about closed curves: ellipses and splines that are cut, pushed up or turned.

use crate::make::{arc, back, ellipse, line, outline, polygon, pushed, v, whole, without};
use body::{Body, Shapes, cut, join};
use feature::{Axis, Extrude, Radius, Revolve, Rounding};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

const FAR: f64 = 90.0;

/// The oval dish with both roundings, without all that lies below y = `from`; None keeps the whole dish.
pub fn dish(shapes: &mut Shapes, from: Option<f64>) -> Body {
    let block = pushed(shapes, &[ellipse(70.0, 52.0)], -30.0, 0.0);
    let pocket = pushed(shapes, &[ellipse(54.0, 36.0)], -25.0, 5.0);
    let dish = cut(shapes, &block, &[&pocket]).unwrap();
    let topology = body::topology(shapes, &dish).unwrap();
    let edge = |z: f64| {
        let is_it = |edge: &body::Edge| {
            let p = edge.curve.start_point();
            (p.z - z).abs() < 1e-6 && p.x.hypot(p.y) < 54.5
        };
        topology.edges.iter().position(is_it).unwrap() as u32
    };
    let round =
        |z: f64, radius: f64| Rounding { edges: vec![edge(z)], radius: Radius::Constant(radius), smooth: false };
    let dish = feature::fillet(shapes, &dish, &topology, &[round(-25.0, 12.0), round(0.0, 2.0)], true).unwrap();
    match from {
        Some(y) => without(shapes, &dish, v(-FAR, -FAR, -FAR), v(FAR, y, FAR)),
        None => dish,
    }
}

/// The common part of a rectangle (x from `low` to `high`) and a closed outline, pushed up by 2 mm.
fn shared(shapes: &mut Shapes, round: Border, low: f64, high: f64) -> Body {
    let rectangle = polygon(&[[low, -30.0], [high, -30.0], [high, 30.0], [low, 30.0]]);
    let areas = area2d::common(&[rectangle], &[round]).unwrap();
    let bodies: Vec<Body> = areas.iter().map(|area| pushed(shapes, &area.borders, 0.0, 2.0)).collect();
    assert_eq!(bodies.len(), 1);
    bodies.into_iter().next().unwrap()
}

fn halves() -> Border {
    let curve = Curve::Ellipse { frame: Frame::WORLD, major: 20.0, minor: 15.0 };
    let half = |start: f64, end: f64| Segment { curve: curve.clone(), start, end };
    outline(vec![half(0.0, PI), half(PI, TAU)])
}

fn closed_spline() -> Border {
    let points: Vec<Vec3> =
        (0..8).map(|i| f64::from(i) * FRAC_PI_4).map(|at| v(20.0 * at.cos(), 15.0 * at.sin(), 0.0)).collect();
    let spline = Spline::through_closed(&points).unwrap();
    let (start, end) = spline.domain();
    vec![(0, Segment { curve: Curve::Spline(spline.into()), start, end })]
}

/// The band on four leaning elliptical legs, joined instead of cut.
pub fn joined_band(shapes: &mut Shapes) -> Body {
    let hole = back(&ellipse(205.8, 154.1));
    let mut parts = vec![pushed(shapes, &[ellipse(221.8, 170.1), hole], 170.0, 186.0)];
    for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let z = v(-59.0 * x, -59.0 * y, 520.0).unit().unwrap();
        let place = Frame::new(v(171.0 * x, 134.0 * y, 0.0), z, v(-y, x, 0.0)).unwrap();
        let foot = [ellipse(30.0, 17.0)];
        let step = Extrude { place, borders: &foot, start: 0.0, end: 530.0, taper: [0.0; 2], solid: true };
        parts.push(feature::extrude(shapes, &step).unwrap());
    }
    join(shapes, &parts.iter().collect::<Vec<_>>()).unwrap()
}

/// A wall of an ellipse 92 x 72, 8 mm high, without all with y below `below`.
pub fn cut_wall(shapes: &mut Shapes, below: f64) -> Body {
    let wall = pushed(shapes, &[ellipse(92.0, 72.0)], 0.0, 8.0);
    without(shapes, &wall, v(-200.0, -200.0, -5.0), v(200.0, below, 20.0))
}

/// Turns an outline drawn in the plane of x and z around the axis through the origin along `direction`.
fn turned(shapes: &mut Shapes, pieces: Vec<Segment>, direction: Vec3) -> Body {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction };
    let borders = [outline(pieces)];
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

/// Two quarters of ellipses turned around the x axis, without a quarter.
pub fn elliptic_head(shapes: &mut Shapes) -> Body {
    // The long axis of both runs along y of the sketch
    let frame = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
    let quarter = |major: f64, minor: f64| {
        let curve = Curve::Ellipse { frame, major, minor };
        Segment { curve, start: -FRAC_PI_2, end: 0.0 }
    };
    let (outer, inner) = (quarter(49.0, 26.5), quarter(45.0, 22.5));
    let pieces = vec![
        outer,
        line(v(0.0, 49.0, 0.0), v(0.0, 45.0, 0.0)),
        inner.reversed(),
        line(v(22.5, 0.0, 0.0), v(26.5, 0.0, 0.0)),
    ];
    let head = turned(shapes, pieces, Vec3::X);
    without(shapes, &head, v(-90.0, -90.0, 0.0), v(90.0, 0.0, 90.0))
}

/// An arc around (`centre`, 0) from `from` to `to` degrees, closed along the axis.
fn fruit(shapes: &mut Shapes, centre: f64, radius: f64, from: f64, to: f64, parts: u32) -> Body {
    let (from, to) = (from.to_radians(), to.to_radians());
    let step = (to - from) / f64::from(parts);
    let mut pieces: Vec<Segment> = (0..parts)
        .map(|i| arc(centre, 0.0, radius, from + step * f64::from(i), from + step * f64::from(i + 1)))
        .collect();
    let (start, end) = (pieces[0].start_point(), pieces[pieces.len() - 1].end_point());
    pieces.push(line(end, start));
    turned(shapes, pieces, Vec3::Z)
}

/// The lower half of a lemon, closed by a level disk: a piece of the arc only.
pub fn lemon_piece(shapes: &mut Shapes) -> Body {
    let curve = arc(-5.0, 0.0, 10.0, -FRAC_PI_2 * 2.0 / 3.0, 0.0);
    let start = curve.start_point();
    let pieces = vec![curve, line(v(5.0, 0.0, 0.0), Vec3::ZERO), line(Vec3::ZERO, start)];
    turned(shapes, pieces, Vec3::Z)
}

/// A piece of a lemon without its tips, from -30 to 0 degrees, closed by two level disks.
pub fn lemon_band(shapes: &mut Shapes) -> Body {
    let curve = arc(-5.0, 0.0, 10.0, -FRAC_PI_2 / 3.0, 0.0);
    let start = curve.start_point();
    let low = v(0.0, start.y, 0.0);
    let pieces = vec![curve, line(v(5.0, 0.0, 0.0), Vec3::ZERO), line(Vec3::ZERO, low), line(low, start)];
    turned(shapes, pieces, Vec3::Z)
}

/// An apple in two halves, a lower one, closed by a level disk.
pub fn apple_piece(shapes: &mut Shapes) -> Body {
    let low = -(-10.0f64 / 24.0).acos();
    let curve = arc(10.0, 0.0, 24.0, low, 0.0);
    let start = curve.start_point();
    let pieces = vec![curve, line(v(34.0, 0.0, 0.0), Vec3::ZERO), line(Vec3::ZERO, start)];
    turned(shapes, pieces, Vec3::Z)
}

/// A rod of radius 0.5 along the curve `far` beside a spline through nine points.
pub fn beside_rod(shapes: &mut Shapes, far: f64) -> Body {
    let points: Vec<Vec3> =
        (0..9).map(f64::from).map(|i| v(10.0 * i, 9.0 * (1.1 * i).sin(), 4.0 * (0.7 * i).cos())).collect();
    let spline = Spline::through_with(&points, false, &[None; 9]).unwrap();
    let (start, end) = spline.domain();
    let middle = Segment { curve: Curve::Spline(spline.into()), start, end };
    let beside = middle.offset(Vec3::Z, far, 1e-4).unwrap();
    let [_, along, _] = beside.curve.derivatives(beside.start);
    let place = Frame::around(beside.start_point(), along.unit().unwrap()).unwrap();
    let circle = [whole(Curve::Circle { frame: Frame::WORLD, radius: 0.5 })];
    let step = feature::Sweep {
        place,
        borders: &circle,
        path: &[beside],
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    feature::sweep(shapes, &step).unwrap()
}

type Make = fn(&mut Shapes) -> Body;

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("dish whole", |shapes| dish(shapes, None)),
        ("dish cut at 0", |shapes| dish(shapes, Some(0.0))),
        ("dish cut at -6", |shapes| dish(shapes, Some(-6.0))),
        ("common whole keeps start", |shapes| shared(shapes, ellipse(20.0, 15.0), 0.0, 40.0)),
        ("common halves keep start", |shapes| shared(shapes, halves(), 0.0, 40.0)),
        ("common spline keeps start", |shapes| shared(shapes, closed_spline(), 0.0, 40.0)),
        ("common whole without start", |shapes| shared(shapes, ellipse(20.0, 15.0), -40.0, 0.0)),
        ("common spline without start", |shapes| shared(shapes, closed_spline(), -40.0, 0.0)),
        ("joined band", joined_band),
        ("wall cut at -35", |shapes| cut_wall(shapes, -35.0)),
        ("wall cut at 2", |shapes| cut_wall(shapes, 2.0)),
        ("elliptic head", elliptic_head),
        ("lemon", |shapes| fruit(shapes, -5.0, 10.0, -60.0, 60.0, 1)),
        ("lemon of 2 arcs", |shapes| fruit(shapes, -5.0, 10.0, -60.0, 60.0, 2)),
        ("lemon from the other side", |shapes| fruit(shapes, 5.0, 10.0, 120.0, 240.0, 1)),
        ("lemon piece", lemon_piece),
        ("lemon band", lemon_band),
        ("apple", |shapes| {
            let end = (-10.0f64 / 24.0).acos().to_degrees();
            fruit(shapes, 10.0, 24.0, -end, end, 1)
        }),
        ("apple piece", apple_piece),
        ("beside rod", |shapes| beside_rod(shapes, 3.0)),
        ("beside rod 6", |shapes| beside_rod(shapes, 6.0)),
        ("beside rod -6", |shapes| beside_rod(shapes, -6.0)),
    ]
}
