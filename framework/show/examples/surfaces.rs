// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surfaces from curves and points, with the curves as rods: `cargo run --release -p show --example surfaces FOLDER`.

use body::exact::{self, Edge, Face, Loop, Shell, Side as Way};
use body::{Body, Mesh, Shapes};
use geom::patches::{
    Blend, Filled, Inside, Limits, Neighbour, Pairing, Side, Smooth, coons, filled, near_points, ruled, through_net,
    whole,
};
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use show::Show;
use std::f64::consts::TAU;
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A curve of degree 1, 2 or 3 with these points.
fn curve(points: &[Vec3]) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    whole(Spline { degree, knots, points: points.to_vec(), weights: Vec::new() })
}

/// The curve through points.
fn through(points: &[Vec3]) -> Result<Segment> {
    Ok(whole(Spline::through(points, None, None).map_err(Error::refused)?))
}

fn circle(origin: Vec3, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin, ..Frame::WORLD }, radius }, start: 0.0, end: TAU }
}

/// A part of a surface as a sheet.
fn piece(shapes: &mut Shapes, surface: Surface, u: (f64, f64), v: (f64, f64)) -> Result<Body> {
    let patch = surface.facets(u, v, DISTANCE.max(0.01), (&[], &[]))?;
    let number = shapes.surfaces.len() as u32;
    shapes.surfaces.push(surface);
    let surfaces = vec![number; patch.triangles.len()];
    Ok(Body { mesh: Mesh { points: patch.points, triangles: patch.triangles, surfaces }, solid: false })
}

fn sheet(shapes: &mut Shapes, surface: SplineSurface) -> Result<Body> {
    let (u, v) = (surface.domain_u(), surface.domain_v());
    piece(shapes, Surface::Spline(Arc::new(surface)), u, v)
}

/// A patch, cut off at its border.
fn cut(shapes: &mut Shapes, patch: Filled, border: &[Segment]) -> Result<Body> {
    let count = border.len() as u32;
    let edges = (0..count).map(|i| Edge { curve: border[i as usize].clone(), start: i, end: (i + 1) % count });
    let face = Face {
        name: String::new(),
        color: None,
        surface: Surface::Spline(Arc::new(patch.surface)),
        flipped: false,
        loops: vec![Loop::Edges((0..count).map(|edge| Way { edge, forward: true }).collect())],
    };
    let made = exact::Body {
        name: String::new(),
        color: None,
        solid: false,
        shells: vec![Shell { closed: false, faces: vec![0] }],
        faces: vec![face],
        edges: edges.collect(),
        corners: border.iter().map(Segment::start_point).collect(),
        gap: 1e-3,
    };
    body::faces::body(shapes, &made)
}

/// A thin tube around a curve.
fn rod(shapes: &mut Shapes, curve: &Segment, radius: f64) -> Result<Body> {
    let steps = 24;
    let rings: Vec<Spline> = (0..=steps)
        .filter_map(|k| {
            let t = curve.start + (curve.end - curve.start) * f64::from(k) / f64::from(steps);
            let along = curve.curve.derivatives(t)[1];
            let side = along.cross(v(0.123, 0.0971, 1.0));
            let frame = Frame::new(curve.curve.point(t), along, side)?;
            Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }.to_spline())
        })
        .collect();
    sheet(shapes, SplineSurface::through(&rings, false, None, None).map_err(Error::refused)?)
}

fn add(show: &mut Show, operation: &str, variant: &str, shapes: &Shapes, bodies: &[Body]) -> Result<()> {
    show.add(operation, variant, shapes, &bodies.iter().collect::<Vec<_>>())
}

/// The triangles of several bodies as one, so that they have one colour.
fn together(bodies: Vec<Body>) -> Body {
    let mut mesh = Mesh::default();
    for body in bodies {
        let first = mesh.points.len() as u32;
        mesh.points.extend(body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|k| k + first)));
        mesh.surfaces.extend(body.mesh.surfaces);
    }
    Body { mesh, solid: false }
}

fn rods(shapes: &mut Shapes, curves: &[Segment], radius: f64) -> Result<Body> {
    Ok(together(curves.iter().map(|curve| rod(shapes, curve, radius)).collect::<Result<_>>()?))
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    show.from(v(0.6, -1.5, 1.2));

    // Four curves, and three beside them
    let mut shapes = Shapes::default();
    let four = [
        curve(&[v(0., 0., 0.), v(20., -8., 25.), v(40., -8., 25.), v(60., 0., 0.)]),
        curve(&[v(60., 0., 0.), v(68., 20., -12.), v(68., 40., 12.), v(60., 60., 5.)]),
        curve(&[v(60., 60., 5.), v(40., 66., 30.), v(20., 60., -15.), v(0., 60., 10.)]),
        curve(&[v(0., 60., 10.), v(-6., 40., 20.), v(-6., 20., 20.), v(0., 0., 0.)]),
    ];
    let three = [
        curve(&[v(85., 0., 0.), v(105., -12., 22.), v(125., -12., 22.), v(145., 0., 0.)]),
        curve(&[v(145., 0., 0.), v(145., 30., 25.), v(115., 60., 15.)]),
        curve(&[v(115., 60., 15.), v(85., 30., 25.), v(85., 0., 0.)]),
    ];
    let sheets = [coons(&four, Blend::Even)?, coons(&three, Blend::Even)?].map(|patch| sheet(&mut shapes, patch));
    let sheets = together(sheets.into_iter().collect::<Result<_>>()?);
    let border = rods(&mut shapes, &[&four[..], &three[..]].concat(), 0.7)?;
    add(&mut show, "patch", "three or four bent sides", &shapes, &[sheets, border])?;

    // Lids on tubes: only touching, tangent, with the same curvature; and five sides
    let mut shapes = Shapes::default();
    let (mut lids, mut tubes, mut borders) = (Vec::new(), Vec::new(), Vec::new());
    for (number, smooth) in [None, Some(Smooth::Tangent), Some(Smooth::Curved)].into_iter().enumerate() {
        let origin = v(50.0 * number as f64, 0.0, 0.0);
        let tube = Surface::Cylinder { frame: Frame { origin, ..Frame::WORLD }, radius: 20.0 };
        let border = circle(origin, 20.0);
        let beside = smooth.map(|smooth| Neighbour { surface: tube.clone(), smooth, towards: Some(Vec3::Z) });
        let side = Side { curve: border.clone(), beside };
        let patch = filled(&[side], &Inside::default(), None, &Limits::USUAL)?;
        lids.push(cut(&mut shapes, patch, std::slice::from_ref(&border))?);
        tubes.push(piece(&mut shapes, tube, (0.0, TAU), (-25.0, 0.0))?);
    }
    let corner = |k: usize| {
        let (sin, cos) = (TAU * (k % 5) as f64 / 5.0 + 0.3).sin_cos();
        v(155.0 + 25.0 * cos, 25.0 * sin, if k % 5 % 2 == 0 { -8.0 } else { 6.0 })
    };
    let sides: Vec<Segment> = (0..5).map(|k| curve(&[corner(k), corner(k + 1)])).collect();
    let free: Vec<Side> = sides.iter().cloned().map(Side::free).collect();
    let patch = filled(&free, &Inside::default(), None, &Limits::USUAL)?;
    lids.push(cut(&mut shapes, patch, &sides)?);
    borders.push(rods(&mut shapes, &sides, 0.7)?);
    let bodies = [together(lids), together(borders), together(tubes)];
    add(&mut show, "patch", "any number of sides, smooth, touching the neighbours (G0, G1, G2)", &shapes, &bodies)?;

    // Six sides, a point and a curve inside
    let mut shapes = Shapes::default();
    let corner = |k: usize| {
        let (sin, cos) = (TAU * (k % 6) as f64 / 6.0).sin_cos();
        v(40.0 * cos, 40.0 * sin, 0.0)
    };
    let sides: Vec<Segment> = (0..6).map(|k| curve(&[corner(k), corner(k + 1)])).collect();
    let free: Vec<Side> = sides.iter().cloned().map(Side::free).collect();
    let ridge = curve(&[v(-18.0, -10.0, 8.0), v(-22.0, 5.0, 16.0), v(-10.0, 20.0, 8.0)]);
    let top = v(16.0, -8.0, 18.0);
    let inside = Inside { points: vec![top], curves: vec![ridge.clone()] };
    let patch = filled(&free, &inside, None, &Limits { gap: 1e-3, ..Limits::USUAL })?;
    let patch = cut(&mut shapes, patch, &sides)?;
    let ball = piece(
        &mut shapes,
        Surface::Sphere { frame: Frame { origin: top, ..Frame::WORLD }, radius: 1.6 },
        (0.0, TAU),
        BALL,
    )?;
    let border = rods(&mut shapes, &[&sides[..], &[ridge]].concat(), 0.6)?;
    show.from(v(0.5, -1.5, 0.7));
    add(
        &mut show,
        "patch",
        "also through given points and curves inside",
        &shapes,
        &[patch, together(vec![border, ball])],
    )?;
    show.from(v(0.6, -1.5, 1.2));

    // A line and an arc, a circle and one that is turned
    let mut shapes = Shapes::default();
    let low = curve(&[v(0., 0., 0.), v(20., 30., 0.), v(40., -30., 0.), v(60., 0., 0.)]);
    let high = curve(&[v(0., 10., 40.), v(30., -10., 60.), v(60., 10., 40.)]);
    let (ring, turned) = (circle(v(100., 0., 0.), 22.0), circle(v(100., 0., 50.), 22.0));
    let turned = Segment { start: 1.9, end: 1.9 + TAU, ..turned };
    let mut lines = vec![low.clone(), high.clone(), ring.clone(), turned.clone()];
    let mut sheets = Vec::new();
    for (one, two) in [(&low, &high), (&ring, &turned)] {
        let surface = ruled(one, two, Pairing::Parameter)?;
        lines.extend(
            (0..12).map(|k| f64::from(k) / 12.0).map(|u| curve(&[surface.point(u, 0.0), surface.point(u, 1.0)])),
        );
        sheets.push(sheet(&mut shapes, surface)?);
    }
    let lines = rods(&mut shapes, &lines, 0.4)?;
    add(&mut show, "ruled", "between two curves", &shapes, &[together(sheets), lines])?;

    // A net of five by four curves
    let mut shapes = Shapes::default();
    let height = |x: f64, y: f64| 9.0 * (x / 16.0).sin() + 7.0 * (y / 14.0 + x / 60.0).cos();
    let line = |along_x: bool, still: f64| {
        let place = |k: i32| if along_x { (2.0 * f64::from(k), still) } else { (still, 1.6 * f64::from(k)) };
        through(&(0..=40).map(place).map(|(x, y)| v(x, y, height(x, y))).collect::<Vec<_>>())
    };
    let us = [0.0, 20.0, 40.0, 64.0].map(|y| line(true, y)).into_iter().collect::<Result<Vec<_>>>()?;
    let vs = [0.0, 16.0, 35.0, 60.0, 80.0].map(|x| line(false, x)).into_iter().collect::<Result<Vec<_>>>()?;
    let net = sheet(&mut shapes, through_net(&us, &vs, 1e-3)?.surface)?;
    let lines = rods(&mut shapes, &[us, vs].concat(), 0.6)?;
    add(&mut show, "surface_through", "through a net of curves (Gordon)", &shapes, &[net, lines])?;

    // Points without an order, each up to 0.2 mm beside a smooth surface
    let mut shapes = Shapes::default();
    let points: Vec<Vec3> = (0..160)
        .map(|k| {
            (
                f64::from(k) * 0.754_877_666 % 1.0 * 80.0,
                f64::from(k) * 0.569_840_291 % 1.0 * 60.0,
                f64::from(k * 37 % 41),
            )
        })
        .map(|(x, y, off)| v(x, y, height(x, y) + off / 100.0 - 0.2))
        .collect();
    let near = sheet(&mut shapes, near_points(&points, None, 0.25)?.surface)?;
    let ball = |&origin: &Vec3| Surface::Sphere { frame: Frame { origin, ..Frame::WORLD }, radius: 0.9 };
    let balls: Vec<Body> =
        points.iter().map(|p| piece(&mut shapes, ball(p), (0.0, TAU), BALL)).collect::<Result<_>>()?;
    add(
        &mut show,
        "surface_through",
        "near points without an order, within a tolerance",
        &shapes,
        &[near, together(balls)],
    )?;
    Ok(())
}

/// From pole to pole.
const BALL: (f64, f64) = (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
