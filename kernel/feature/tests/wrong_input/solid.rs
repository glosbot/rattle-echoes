// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `solid`: primitives, extrude, revolve, loft, sweep, pipe, evolved and the room that a solid passes through.

use crate::fix::{BAD, Fix, INF, NAN, Table, sound};
use body::Body;
use feature::{
    Axis, End, Evolved, Extrude, Extrusion, Loft, LoftEnd, LoftWays, PathCorners, Pipe, PipeSection, Revolve,
    RevolveTo, Section, Start, Sweep, SweepSolid, Thin, TurnUntil, Until, Ways, Wedge, cone, cone_slice, cuboid,
    elliptical_cone, evolved, extrude, extrusion, face_section, half_space, loft, loft_with, pipe, projected_axis,
    pyramid, revolve, revolve_aslant, revolve_face, revolve_thin, revolve_thin_to, revolve_to, sphere, sphere_part,
    sweep, sweep_by, sweep_solid, torus, torus_part, torus_slice, twisted_wedge, wedge,
};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// The body that a call gave is sound.
fn made(f: &Fix, body: Result<Body>) -> Result<()> {
    sound(&f.shapes, &body?).map_err(Error::broken)
}

/// Taken with a sound body, or refused; never a fault of the kernel.
fn either(f: &Fix, body: Result<Body>) -> Result<()> {
    match body {
        Err(error) if error.fault != num::Fault::Broken => Ok(()),
        body => made(f, body),
    }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way / way.length() }, start: 0.0, end: way.length() }
}

fn polygon(points: &[(f64, f64)]) -> Border {
    let at = |i: usize| Vec3::new(points[i % points.len()].0, points[i % points.len()].1, 0.0);
    (0..points.len()).map(|i| (i as u32, line(at(i), at(i + 1)))).collect()
}

fn square(x: f64, side: f64) -> Vec<Border> {
    vec![polygon(&[(x, 0.0), (x + side, 0.0), (x + side, side), (x, side)])]
}

fn open_line() -> Vec<Border> {
    vec![vec![(0, line(Vec3::X * 5.0, Vec3::new(10.0, 10.0, 0.0)))]]
}

/// Borders that no step can take.
fn bad_borders() -> Vec<(&'static str, Vec<Border>)> {
    let piece = |start: f64, end: f64, direction: Vec3| {
        vec![(0, Segment { curve: Curve::Line { origin: Vec3::ZERO, direction }, start, end })]
    };
    let circle = |radius: f64| {
        let curve = Curve::Circle { frame: Frame::WORLD, radius };
        vec![(0, Segment { curve, start: 0.0, end: TAU })]
    };
    vec![
        ("nothing", vec![]),
        ("an empty border", vec![vec![]]),
        ("one open line", open_line()),
        ("a line without length", vec![piece(0.0, 0.0, Vec3::X)]),
        ("a NaN line", vec![piece(0.0, NAN, Vec3::X)]),
        ("an endless line", vec![piece(0.0, INF, Vec3::X)]),
        ("a circle of radius 0", vec![circle(0.0)]),
        ("a circle of radius -5", vec![circle(-5.0)]),
        ("a circle of radius NaN", vec![circle(NAN)]),
        ("a circle of radius 1e300", vec![circle(1e300)]),
        ("a circle of radius 1e-300", vec![circle(1e-300)]),
        ("two corners", vec![polygon(&[(0.0, 0.0), (5.0, 0.0)])]),
        ("a bow tie", vec![polygon(&[(0.0, 0.0), (5.0, 5.0), (5.0, 0.0), (0.0, 5.0)])]),
        ("one corner twice", vec![polygon(&[(0.0, 0.0), (5.0, 0.0), (5.0, 0.0), (0.0, 5.0)])]),
        ("corners at 1e300", vec![polygon(&[(0.0, 0.0), (1e300, 0.0), (1e300, 1e300), (0.0, 1e300)])]),
        ("the same square twice", [square(0.0, 5.0), square(0.0, 5.0)].concat()),
    ]
}

fn bad_frames() -> [(&'static str, Frame); 4] {
    [
        ("NaN origin", Frame { origin: Vec3::X * NAN, ..Frame::WORLD }),
        ("NaN axes", Frame { x: Vec3::X * NAN, ..Frame::WORLD }),
        ("no axes", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..Frame::WORLD }),
        ("left-handed", Frame { z: -Vec3::Z, ..Frame::WORLD }),
    ]
}

#[test]
fn primitives() {
    let mut table = Table(Vec::new());
    let wall = |f: &mut Fix, size: Vec3| {
        let body = cuboid(&mut f.shapes, &Frame::WORLD, size);
        made(f, body)
    };
    table.each("box side", "", &[1e-2, 1e6], move |f, a| wall(f, Vec3::new(a, a, a)));
    table.each("box side", "box", &BAD, move |f, a| wall(f, Vec3::new(10.0, a, 10.0)));
    table.add("box side 1e-300", "box", move |f| wall(f, Vec3::new(1e-300, 1.0, 1.0)));
    for (name, frame) in bad_frames() {
        let word = if name == "left-handed" { "left-handed" } else { "" };
        table.add(format!("box in a frame: {name}"), word, move |f| {
            let body = cuboid(&mut f.shapes, &frame, Vec3::new(5.0, 6.0, 7.0));
            if word.is_empty() { either_refused(body) } else { body.map(drop) }
        });
        table.add(format!("half_space: {name}"), "", move |f| {
            let body = half_space(&mut f.shapes, &frame, &[&f.block]);
            either_refused(body)
        });
        table.add(format!("wedge: {name}"), "", move |f| {
            let size = Wedge { bottom: [5.0, 5.0], top: [2.0, 2.0], shift: [0.0; 2], height: 3.0 };
            either_refused(wedge(&mut f.shapes, &frame, &size))
        });
        table.add(format!("pyramid: {name}"), "", move |f| {
            either_refused(pyramid(&mut f.shapes, &frame, 4, [5.0, 2.0], 3.0))
        });
        table.add(format!("sphere_part: {name}"), "", move |f| {
            either_refused(sphere_part(&mut f.shapes, &frame, 5.0, [-2.0, 3.0], 1.0))
        });
        table.add(format!("cone_slice: {name}"), "", move |f| {
            either_refused(cone_slice(&mut f.shapes, &frame, [5.0, 2.0], 3.0, 1.0))
        });
        table.add(format!("torus_slice: {name}"), "", move |f| {
            either_refused(torus_slice(&mut f.shapes, &frame, 10.0, 2.0, 1.0))
        });
        table.add(format!("torus_part: {name}"), "", move |f| {
            either_refused(torus_part(&mut f.shapes, &frame, 10.0, 2.0, [0.0, 1.0], 1.0))
        });
        table.add(format!("twisted_wedge: {name}"), "", move |f| {
            let size = Wedge { bottom: [5.0, 5.0], top: [2.0, 2.0], shift: [0.0; 2], height: 3.0 };
            either_refused(twisted_wedge(&mut f.shapes, &frame, &size, 0.5))
        });
    }
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let bar = move |f: &mut Fix, a: End, b: End| {
        let body = cone(&mut f.shapes, a, b);
        made(f, body)
    };
    table.each("cone radius", "cone", &[NAN, INF, -INF, 1e300, -1e300, -1.0, 1e-300], move |f, r| {
        bar(f, end(0.0, r), end(10.0, 5.0))
    });
    table.each("cone height", "cone", &[NAN, INF, 1e300, 0.0, 1e-300], move |f, z| bar(f, end(0.0, 5.0), end(z, 5.0)));
    table.add("cone without radii", "cone", move |f| bar(f, end(0.0, 0.0), end(10.0, 0.0)));
    table.each("ball radius", "sphere", &BAD, |f, r| {
        let body = sphere(&mut f.shapes, Vec3::ZERO, r);
        made(f, body)
    });
    table.each("ball centre", "sphere", &[NAN, INF, 1e300], |f, x| {
        let body = sphere(&mut f.shapes, Vec3::X * x, 2.0);
        made(f, body)
    });
    let ring = |f: &mut Fix, origin: Vec3, direction: Vec3, major: f64, minor: f64| {
        let body = torus(&mut f.shapes, &Axis { origin, direction }, major, minor);
        made(f, body)
    };
    table.each("torus major", "torus", &BAD, move |f, r| ring(f, Vec3::ZERO, Vec3::Z, r, 2.0));
    table.each("torus minor", "torus", &BAD, move |f, r| ring(f, Vec3::ZERO, Vec3::Z, 10.0, r));
    table.add("torus without axis", "torus", move |f| ring(f, Vec3::ZERO, Vec3::ZERO, 10.0, 2.0));
    table.add("torus, NaN axis", "torus", move |f| ring(f, Vec3::ZERO, Vec3::Z * NAN, 10.0, 2.0));
    table.each("elliptical minor", "elliptical", &BAD, move |f, minor| {
        let body = elliptical_cone(&mut f.shapes, end(0.0, 5.0), end(10.0, 5.0), Vec3::X, minor);
        made(f, body)
    });
    table.each("elliptical radius", "elliptical", &[NAN, INF, 1e300, -1.0], move |f, r| {
        let body = elliptical_cone(&mut f.shapes, end(0.0, r), end(10.0, 5.0), Vec3::X, 2.0);
        made(f, body)
    });
    for (name, major) in [("none", Vec3::ZERO), ("NaN", Vec3::X * NAN), ("along", Vec3::Z)] {
        table.add(format!("elliptical major {name}"), "elliptical", move |f| {
            let body = elliptical_cone(&mut f.shapes, end(0.0, 5.0), end(10.0, 5.0), major, 2.0);
            made(f, body)
        });
    }
    table.add("half_space around nothing", "no body", |f| half_space(&mut f.shapes, &Frame::WORLD, &[]).map(drop));
    table.add("half_space around an empty body", "no body", |f| {
        half_space(&mut f.shapes, &Frame::WORLD, &[&f.empty]).map(drop)
    });
    table.each("half_space at", "half space", &[INF, 1e300], |f, x| {
        let plane = Frame { origin: Vec3::Z * x, ..Frame::WORLD };
        half_space(&mut f.shapes, &plane, &[&f.block]).map(drop)
    });
    let size = Wedge { bottom: [5.0, 5.0], top: [2.0, 2.0], shift: [0.0; 2], height: 3.0 };
    table.each("wedge bottom", "wedge", &BAD, move |f, a| {
        let body = wedge(&mut f.shapes, &Frame::WORLD, &Wedge { bottom: [a, 5.0], ..size });
        made(f, body)
    });
    table.each("wedge height", "wedge", &BAD, move |f, a| {
        let body = wedge(&mut f.shapes, &Frame::WORLD, &Wedge { height: a, ..size });
        made(f, body)
    });
    table.each("wedge top", "wedge", &[NAN, INF, 1e300, -1.0, 1e-300], move |f, a| {
        let body = wedge(&mut f.shapes, &Frame::WORLD, &Wedge { top: [a, 2.0], ..size });
        made(f, body)
    });
    table.each("wedge shift", "wedge", &[NAN, INF, 1e300], move |f, a| {
        let body = wedge(&mut f.shapes, &Frame::WORLD, &Wedge { shift: [a, 0.0], ..size });
        made(f, body)
    });
    table.each("twist", "wedge", &[NAN, INF, -INF, 1e300, 4.0, PI], move |f, turn| {
        let body = twisted_wedge(&mut f.shapes, &Frame::WORLD, &size, turn);
        made(f, body)
    });
    table.each("pyramid sides", "pyramid", &[0.0, 1.0, 2.0, 1e9], |f, n| {
        let body = pyramid(&mut f.shapes, &Frame::WORLD, n as u32, [5.0, 2.0], 3.0);
        made(f, body)
    });
    table.each("pyramid radius", "pyramid", &[NAN, INF, 1e300, -1.0, 1e-300], |f, r| {
        let body = pyramid(&mut f.shapes, &Frame::WORLD, 4, [r, 2.0], 3.0);
        made(f, body)
    });
    table.each("pyramid height", "pyramid", &BAD, |f, h| {
        let body = pyramid(&mut f.shapes, &Frame::WORLD, 4, [5.0, 2.0], h);
        made(f, body)
    });
    table.each("sphere_part radius", "part of a sphere", &BAD, |f, r| {
        let body = sphere_part(&mut f.shapes, &Frame::WORLD, r, [-2.0, 3.0], 1.0);
        made(f, body)
    });
    table.each("sphere_part height", "part of a sphere", &[NAN, INF, 1e300, 9.0, 3.0], |f, h| {
        let body = sphere_part(&mut f.shapes, &Frame::WORLD, 5.0, [h, 3.0], 1.0);
        made(f, body)
    });
    table.each("sphere_part angle", "part of a sphere", &[NAN, INF, -1.0, 0.0, 7.0, 1e-300], |f, a| {
        let body = sphere_part(&mut f.shapes, &Frame::WORLD, 5.0, [-2.0, 3.0], a);
        made(f, body)
    });
    table.each("cone_slice angle", "slice of a cone", &[NAN, INF, -1.0, 0.0, 7.0, 1e-300], |f, a| {
        let body = cone_slice(&mut f.shapes, &Frame::WORLD, [5.0, 2.0], 3.0, a);
        made(f, body)
    });
    table.each("cone_slice height", "slice of a cone", &BAD, |f, h| {
        let body = cone_slice(&mut f.shapes, &Frame::WORLD, [5.0, 2.0], h, 1.0);
        made(f, body)
    });
    table.each("torus_slice major", "torus", &BAD, |f, r| {
        let body = torus_slice(&mut f.shapes, &Frame::WORLD, r, 2.0, 1.0);
        made(f, body)
    });
    table.each("torus_slice angle", "torus", &[NAN, INF, -1.0, 0.0, 7.0], |f, a| {
        let body = torus_slice(&mut f.shapes, &Frame::WORLD, 10.0, 2.0, a);
        made(f, body)
    });
    table.each("torus_part tube", "torus", &[NAN, INF, -INF, 1e300, 0.0, 9.0], |f, to| {
        let body = torus_part(&mut f.shapes, &Frame::WORLD, 10.0, 2.0, [0.0, to], 1.0);
        made(f, body)
    });
    table.run();
}

/// An error that is no fault of the kernel counts as taken.
fn either_refused(body: Result<Body>) -> Result<()> {
    match body {
        Err(error) if error.fault == num::Fault::Broken => Err(error),
        _ => Ok(()),
    }
}

/// An extrusion of 5 mm with one thing changed.
fn plain<'a>(areas: &'a [Vec<Border>], change: impl FnOnce(&mut Extrusion<'a>), f: &mut Fix) -> Result<Body> {
    let mut step = Extrusion {
        place: Frame::WORLD,
        areas,
        direction: None,
        start: Start::At(0.0),
        ends: [None, Some(Until::At(5.0))],
        taper: [0.0; 2],
        single: &[],
        thin: None,
        solid: true,
        closes: false,
    };
    change(&mut step);
    extrusion(&mut f.shapes, &step)
}

#[test]
fn extrude_and_extrusion() {
    let mut table = Table(Vec::new());
    let step = |borders: &[Border], start: f64, end: f64, taper: f64, solid: bool, f: &mut Fix| {
        let step = Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0, taper], solid };
        extrude(&mut f.shapes, &step)
    };
    for (name, borders) in bad_borders() {
        let b = borders.clone();
        table.add(format!("extrude {name}"), "", move |f| {
            let body = step(&b, 0.0, 5.0, 0.0, true, f);
            either(f, body)
        });
        table.add(format!("surface of {name}"), "", move |f| {
            let body = step(&borders, 0.0, 5.0, 0.0, false, f);
            either(f, body)
        });
    }
    for number in BAD {
        table.add(format!("extrude end {number}"), "", move |f| {
            let body = step(&square(0.0, 5.0), 0.0, number, 0.0, true, f);
            either(f, body)
        });
        table.add(format!("extrude start {number}"), "", move |f| {
            let body = step(&square(0.0, 5.0), number, 5.0, 0.0, true, f);
            either(f, body)
        });
        table.add(format!("extrude taper {number}"), "", move |f| {
            let body = step(&square(0.0, 5.0), 0.0, 5.0, number, true, f);
            either(f, body)
        });
    }
    for (name, borders) in bad_borders() {
        for thin in [false, true] {
            let areas = vec![borders.clone()];
            table.add(format!("extrusion of {name}, thin {thin}"), "", move |f| {
                let wall = thin.then_some(Thin { inwards: 1.0, outwards: 1.0 });
                let body = plain(&areas, |step| step.thin = wall, f);
                either(f, body)
            });
        }
    }
    table.add("extrusion without areas", "outline", move |f| plain(&[], |_| (), f).map(drop));
    for number in BAD {
        table.add(format!("extrusion end {number}"), "", move |f| {
            let body = plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(Until::At(number)), f);
            either(f, body)
        });
        table.add(format!("extrusion start {number}"), "", move |f| {
            let body = plain(&[square(0.0, 5.0)], |s| s.start = Start::At(number), f);
            either(f, body)
        });
        table.add(format!("extrusion taper {number}"), "", move |f| {
            let body = plain(&[square(0.0, 5.0)], |s| s.taper = [0.0, number], f);
            either(f, body)
        });
        table.add(format!("extrusion direction {number}"), "", move |f| {
            let body = plain(&[square(0.0, 5.0)], |s| s.direction = Some(Vec3::new(0.0, number, 1.0)), f);
            either(f, body)
        });
        table.add(format!("thin wall {number}"), "", move |f| {
            let wall = Some(Thin { inwards: number, outwards: 1.0 });
            let body = plain(&[square(0.0, 5.0)], |s| s.thin = wall, f);
            either(f, body)
        });
        table.add(format!("through, start {number}"), "", move |f| {
            let block = f.block.clone();
            let bodies = [&block];
            let body = plain(
                &[square(0.0, 5.0)],
                |s| {
                    s.start = Start::At(number);
                    s.ends[1] = Some(Until::Through { bodies: &bodies });
                },
                f,
            );
            either(f, body)
        });
    }
    table.add("direction in the plane", "direction", move |f| {
        plain(&[square(0.0, 5.0)], |s| s.direction = Some(Vec3::X), f).map(drop)
    });
    table.add("no direction", "direction", move |f| {
        plain(&[square(0.0, 5.0)], |s| s.direction = Some(Vec3::ZERO), f).map(drop)
    });
    table.add("no end", "end", move |f| plain(&[square(0.0, 5.0)], |s| s.ends = [None, None], f).map(drop));
    table.add("taper of side 99", "99", move |f| {
        plain(&[square(0.0, 5.0)], |s| s.single = &[(99, [0.1, 0.1])], f).map(drop)
    });
    table.add("start at face 99", "", move |f| {
        let (block, parts) = (f.block.clone(), f.parts.clone());
        let start = Start::Faces { body: &block, topology: &parts, faces: &[99] };
        either_refused(plain(&[square(0.0, 5.0)], |s| s.start = start, f))
    });
    table.add("start at no face", "", move |f| {
        let (block, parts) = (f.block.clone(), f.parts.clone());
        let start = Start::Faces { body: &block, topology: &parts, faces: &[] };
        either_refused(plain(&[square(0.0, 5.0)], |s| s.start = start, f))
    });
    table.add("end at face 99", "", move |f| {
        let (block, parts) = (f.block.clone(), f.parts.clone());
        let end = Until::Faces { body: &block, topology: &parts, faces: &[99], beyond: 0.0 };
        either_refused(plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(end), f))
    });
    table.add("end at no face", "", move |f| {
        let (block, parts) = (f.block.clone(), f.parts.clone());
        let end = Until::Faces { body: &block, topology: &parts, faces: &[], beyond: 0.0 };
        either_refused(plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(end), f))
    });
    table.add("end at faces of another table", "", move |f| {
        let (other, parts) = (f.other.clone(), f.other_parts.clone());
        let end = Until::Faces { body: &other, topology: &parts, faces: &[0], beyond: 0.0 };
        either_refused(plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(end), f))
    });
    table.add("end at no body", "", move |f| {
        either_refused(plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(Until::Bodies { bodies: &[], beyond: 0.0 }), f))
    });
    table.add("through no body", "", move |f| {
        either_refused(plain(&[square(0.0, 5.0)], |s| s.ends[1] = Some(Until::Through { bodies: &[] }), f))
    });
    for number in [NAN, INF, -INF, 1e300, -1e300] {
        table.add(format!("beyond {number}"), "", move |f| {
            let block = f.block.clone();
            let bodies = [&block];
            let end = Until::Bodies { bodies: &bodies, beyond: number };
            let body = plain(
                &[square(0.0, 5.0)],
                |s| {
                    s.start = Start::At(30.0);
                    s.direction = Some(-Vec3::Z);
                    s.ends[1] = Some(end);
                },
                f,
            );
            either(f, body)
        });
    }
    table.run();
}

#[test]
fn revolve_and_its_kin() {
    let mut table = Table(Vec::new());
    const Y: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let turned = |f: &mut Fix, borders: &[Border], axis: Axis, start: f64, end: f64, solid: bool| {
        revolve(&mut f.shapes, &Revolve { place: Frame::WORLD, borders, axis, start, end, solid })
    };
    for (name, borders) in bad_borders() {
        let b = borders.clone();
        table.add(format!("revolve {name}"), "", move |f| {
            let body = turned(f, &b, Y, 0.0, 1.0, true);
            either(f, body)
        });
        let b = borders.clone();
        table.add(format!("revolve_aslant {name}"), "", move |f| {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::new(0.0, 0.8, 0.6) };
            let step = Revolve { place: Frame::WORLD, borders: &b, axis, start: 0.0, end: 1.0, solid: true };
            let body = revolve_aslant(&mut f.shapes, &step);
            either(f, body)
        });
        table.add(format!("revolve_thin {name}"), "", move |f| {
            let step = Revolve { place: Frame::WORLD, borders: &borders, axis: Y, start: 0.0, end: 1.0, solid: true };
            let body = revolve_thin(&mut f.shapes, &step, [0.5, 0.5]);
            either(f, body)
        });
    }
    let axes = [
        ("no direction", Vec3::ZERO, Vec3::ZERO),
        ("long direction", Vec3::ZERO, Vec3::Y * 2.0),
        ("NaN direction", Vec3::ZERO, Vec3::Y * NAN),
        ("NaN origin", Vec3::X * NAN, Vec3::Y),
        ("1e300 away", Vec3::X * 1e300, Vec3::Y),
        ("across the outline", Vec3::X * 7.0, Vec3::Y),
        ("out of the plane", Vec3::ZERO, Vec3::Z),
    ];
    for (name, origin, direction) in axes {
        table.add(format!("revolve, axis {name}"), "", move |f| {
            let body = turned(f, &square(5.0, 5.0), Axis { origin, direction }, 0.0, 1.0, true);
            either(f, body)
        });
        table.add(format!("projected_axis {name}"), "", move |_| {
            match projected_axis(&Frame::WORLD, &Axis { origin, direction }) {
                Ok(axis) if !(axis.direction.length() - 1.0).abs().lt(&1e-9) => Err(Error::broken("no direction")),
                Err(error) if error.fault == num::Fault::Broken => Err(error),
                _ => Ok(()),
            }
        });
    }
    for number in BAD {
        table.add(format!("revolve end {number}"), "", move |f| {
            let body = turned(f, &square(5.0, 5.0), Y, 0.0, number, true);
            either(f, body)
        });
        table.add(format!("revolve start {number}"), "", move |f| {
            let body = turned(f, &square(5.0, 5.0), Y, number, 1.0, true);
            either(f, body)
        });
        table.add(format!("revolve_thin side {number}"), "", move |f| {
            let borders = square(5.0, 5.0);
            let step = Revolve { place: Frame::WORLD, borders: &borders, axis: Y, start: 0.0, end: 1.0, solid: true };
            let body = revolve_thin(&mut f.shapes, &step, [number, 0.5]);
            either(f, body)
        });
        table.add(format!("revolve_face angle {number}"), "", move |f| {
            let body = revolve_face(&mut f.shapes, &f.parts, 0, f.parts.faces[0].loops[0].edges[0].0, [0.0, number]);
            either(f, body)
        });
    }
    for (face, edge) in [(99, 0), (u32::MAX, 0), (0, 99), (0, u32::MAX)] {
        table.add(format!("revolve_face {face} edge {edge}"), "", move |f| {
            either_refused(revolve_face(&mut f.shapes, &f.parts, face, edge, [0.0, 1.0]))
        });
    }
    table.add("revolve_face of another table", "", |f| {
        let edge = f.other_parts.faces[0].loops[0].edges[0].0;
        either_refused(revolve_face(&mut f.shapes, &f.other_parts, 0, edge, [0.0, 1.0]))
    });
    let limits: [(&str, TurnUntil<'static>); 6] = [
        ("angle NaN", TurnUntil::Angle(NAN)),
        ("angle endless", TurnUntil::Angle(INF)),
        ("angle 1e300", TurnUntil::Angle(1e300)),
        ("angle 0", TurnUntil::Angle(0.0)),
        ("NaN point", TurnUntil::Point(Vec3::new(NAN, 0.0, 0.0))),
        ("point on the axis", TurnUntil::Point(Vec3::ZERO)),
    ];
    for (name, end) in limits {
        table.add(format!("revolve_to {name}"), "", move |f| {
            let borders = square(5.0, 5.0);
            let step = RevolveTo {
                place: Frame::WORLD,
                borders: &borders,
                axis: Y,
                start: TurnUntil::Angle(0.0),
                end,
                ahead: true,
                solid: true,
            };
            let body = revolve_to(&mut f.shapes, &step);
            either(f, body)
        });
        table.add(format!("revolve_thin_to {name}"), "", move |f| {
            let borders = square(5.0, 5.0);
            let step = RevolveTo {
                place: Frame::WORLD,
                borders: &borders,
                axis: Y,
                start: TurnUntil::Angle(0.0),
                end,
                ahead: true,
                solid: true,
            };
            let body = revolve_thin_to(&mut f.shapes, &step, [0.5, 0.5]);
            either(f, body)
        });
    }
    table.add("revolve_to face 99", "", |f| {
        let (block, parts) = (f.block.clone(), f.parts.clone());
        let borders = square(25.0, 5.0);
        let step = RevolveTo {
            place: Frame::WORLD,
            borders: &borders,
            axis: Y,
            start: TurnUntil::Angle(0.0),
            end: TurnUntil::Face { body: &block, topology: &parts, face: 99 },
            ahead: true,
            solid: true,
        };
        either_refused(revolve_to(&mut f.shapes, &step))
    });
    table.add("revolve_to an empty body", "", |f| {
        let empty = f.empty.clone();
        let borders = square(25.0, 5.0);
        let step = RevolveTo {
            place: Frame::WORLD,
            borders: &borders,
            axis: Y,
            start: TurnUntil::Angle(0.0),
            end: TurnUntil::Body(&empty),
            ahead: true,
            solid: true,
        };
        either_refused(revolve_to(&mut f.shapes, &step))
    });
    table.run();
}

#[test]
fn loft_and_sections() {
    let mut table = Table(Vec::new());
    let skin = |f: &mut Fix, sections: &[Section], rails: &[Vec<Segment>], closed: bool| {
        loft(&mut f.shapes, &Loft { sections, rails, centre_line: None, closed, solid: true })
    };
    let at = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    table.add("no section", "section", move |f| skin(f, &[], &[], false).map(drop));
    table.add("one section", "section", move |f| {
        let a = square(0.0, 5.0);
        skin(f, &[Section { place: at(0.0), borders: &a }], &[], false).map(drop)
    });
    table.add("the same section twice", "", move |f| {
        let a = square(0.0, 5.0);
        let s = || Section { place: at(0.0), borders: &a };
        let body = skin(f, &[s(), s()], &[], false);
        either(f, body)
    });
    for z in [NAN, INF, 1e300, 1e-300] {
        table.add(format!("section at {z}"), "", move |f| {
            let a = square(0.0, 5.0);
            let body =
                skin(f, &[Section { place: at(0.0), borders: &a }, Section { place: at(z), borders: &a }], &[], false);
            either(f, body)
        });
    }
    for (name, borders) in bad_borders() {
        table.add(format!("loft to {name}"), "", move |f| {
            let a = square(0.0, 5.0);
            let body = skin(
                f,
                &[Section { place: at(0.0), borders: &a }, Section { place: at(9.0), borders: &borders }],
                &[],
                false,
            );
            either(f, body)
        });
    }
    let rails = [
        ("an empty rail", vec![]),
        ("a rail far off", vec![line(Vec3::X * 50.0, Vec3::new(50.0, 0.0, 9.0))]),
        ("a NaN rail", vec![line(Vec3::X * NAN, Vec3::new(0.0, 0.0, 9.0))]),
    ];
    for (name, rail) in rails {
        table.add(name, "", move |f| {
            let a = square(0.0, 5.0);
            let sections = [Section { place: at(0.0), borders: &a }, Section { place: at(9.0), borders: &a }];
            let body = skin(f, &sections, std::slice::from_ref(&rail), false);
            either(f, body)
        });
    }
    table.add("closed loft of two", "", move |f| {
        let a = square(0.0, 5.0);
        let sections = [Section { place: at(0.0), borders: &a }, Section { place: at(9.0), borders: &a }];
        let body = skin(f, &sections, &[], true);
        either(f, body)
    });
    for number in BAD {
        for kind in 0..4 {
            table.add(format!("loft end {kind} with {number}"), "", move |f| {
                let a = square(0.0, 5.0);
                let sections = [Section { place: at(0.0), borders: &a }, Section { place: at(9.0), borders: &a }];
                let end = match kind {
                    0 => LoftEnd::Along { direction: Vec3::Z, weight: number },
                    1 => LoftEnd::Along { direction: Vec3::new(number, 0.0, 1.0), weight: 1.0 },
                    2 => LoftEnd::Leaning { angle: number, weight: 1.0 },
                    _ => LoftEnd::Round { weight: number },
                };
                let ways = LoftWays { ends: [end, LoftEnd::Free], ruled: false, joined: &[], divided: false };
                let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
                let body = loft_with(&mut f.shapes, &step, &ways);
                either(f, body)
            });
        }
    }
    for (name, joined) in [
        ("an empty line", vec![vec![]]),
        ("one point", vec![vec![Vec3::ZERO]]),
        ("NaN points", vec![vec![Vec3::X * NAN, Vec3::X * NAN]]),
        ("points far off", vec![vec![Vec3::X * 90.0, Vec3::X * 90.0]]),
    ] {
        table.add(format!("loft joined by {name}"), "", move |f| {
            let a = square(0.0, 5.0);
            let sections = [Section { place: at(0.0), borders: &a }, Section { place: at(9.0), borders: &a }];
            let ways = LoftWays { ends: [LoftEnd::Free, LoftEnd::Free], ruled: false, joined: &joined, divided: false };
            let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
            let body = loft_with(&mut f.shapes, &step, &ways);
            either(f, body)
        });
    }
    table.add("face_section 99", "99", |f| face_section(&f.shapes, &f.block, 99).map(drop));
    table.add("face_section of an empty body", "", |f| match face_section(&f.shapes, &f.empty, 0) {
        Err(error) if error.fault != num::Fault::Broken => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(Error::broken("a face of an empty body")),
    });
    table.add("face_section of another table", "table", |f| face_section(&f.shapes, &f.other, 0).map(drop));
    table.run();
}

fn paths() -> Vec<(&'static str, Vec<Segment>)> {
    let up = |a: f64, b: f64| line(Vec3::Z * a, Vec3::Z * b);
    let raw = |end: f64, direction: Vec3, origin: Vec3| {
        vec![Segment { curve: Curve::Line { origin, direction }, start: 0.0, end }]
    };
    vec![
        ("no path", vec![]),
        ("no length", raw(0.0, Vec3::Z, Vec3::ZERO)),
        ("NaN length", raw(NAN, Vec3::Z, Vec3::ZERO)),
        ("endless", raw(INF, Vec3::Z, Vec3::ZERO)),
        ("1e300 long", raw(1e300, Vec3::Z, Vec3::ZERO)),
        ("1e-300 long", raw(1e-300, Vec3::Z, Vec3::ZERO)),
        ("no direction", raw(10.0, Vec3::ZERO, Vec3::ZERO)),
        ("NaN origin", raw(10.0, Vec3::Z, Vec3::X * NAN)),
        ("a gap", vec![up(0.0, 5.0), up(7.0, 12.0)]),
        ("back the way it came", vec![up(0.0, 5.0), up(5.0, 0.0)]),
        ("the same piece twice", vec![up(0.0, 5.0), up(0.0, 5.0)]),
        ("in the plane of the outline", vec![line(Vec3::ZERO, Vec3::X * 30.0)]),
    ]
}

#[test]
fn sweeps_and_pipes() {
    let mut table = Table(Vec::new());
    let straight = vec![line(Vec3::ZERO, Vec3::Z * 20.0)];
    let carried = |f: &mut Fix, borders: &[Border], path: &[Segment], twist: f64, scale: f64, solid: bool| {
        let step = Sweep { place: Frame::WORLD, borders, path, keeps_direction: false, twist, scale, solid };
        sweep(&mut f.shapes, &step)
    };
    for (name, path) in paths() {
        let p = path.clone();
        table.add(format!("sweep along {name}"), "", move |f| {
            let body = carried(f, &square(0.0, 3.0), &p, 0.0, 1.0, true);
            either(f, body)
        });
        let p = path.clone();
        table.add(format!("pipe along {name}"), "", move |f| {
            let step = Pipe {
                path: &p,
                section: PipeSection::Round,
                size: 3.0,
                wall: None,
                corners: PathCorners::Cut,
                part: 1.0,
            };
            let body = pipe(&mut f.shapes, &step);
            either(f, body)
        });
        let p = path.clone();
        table.add(format!("sweep_solid along {name}"), "", move |f| {
            let block = f.bar.clone();
            let body = sweep_solid(&mut f.shapes, &SweepSolid { body: &block, path: &p, keeps_direction: true });
            either(f, body)
        });
        table.add(format!("evolved around {name}"), "", move |f| {
            let section = square(0.0, 2.0);
            let outline: Vec<(u32, Segment)> = (0..).zip(path.iter().cloned()).collect();
            let step =
                Evolved { place: Frame::WORLD, outline: &outline, section: &section, corners: PathCorners::Rounded };
            let body = evolved(&mut f.shapes, &step);
            either(f, body)
        });
    }
    for (name, borders) in bad_borders() {
        let path = straight.clone();
        let b = borders.clone();
        table.add(format!("sweep of {name}"), "", move |f| {
            let body = carried(f, &b, &path, 0.0, 1.0, true);
            either(f, body)
        });
        table.add(format!("evolved with the section {name}"), "", move |f| {
            let outline: Vec<(u32, Segment)> = square(0.0, 30.0).remove(0);
            let step =
                Evolved { place: Frame::WORLD, outline: &outline, section: &borders, corners: PathCorners::Rounded };
            let body = evolved(&mut f.shapes, &step);
            either(f, body)
        });
    }
    for number in BAD {
        let p = straight.clone();
        table.add(format!("sweep twist {number}"), "", move |f| {
            let body = carried(f, &square(0.0, 3.0), &p, number, 1.0, true);
            either(f, body)
        });
        let p = straight.clone();
        table.add(format!("sweep scale {number}"), "", move |f| {
            let body = carried(f, &square(0.0, 3.0), &p, 0.0, number, true);
            either(f, body)
        });
        for which in 0..3 {
            let p = straight.clone();
            table.add(format!("sweep_by {which} {number}"), "", move |f| {
                let borders = square(0.0, 3.0);
                let step = Sweep {
                    place: Frame::WORLD,
                    borders: &borders,
                    path: &p,
                    keeps_direction: false,
                    twist: 0.0,
                    scale: 1.0,
                    solid: true,
                };
                let mut ways = Ways::default();
                match which {
                    0 => ways.taper = number,
                    1 => ways.ahead = number,
                    _ => ways.behind = number,
                }
                let body = sweep_by(&mut f.shapes, &step, &ways);
                either(f, body)
            });
        }
        for which in 0..3 {
            let p = straight.clone();
            table.add(format!("pipe {which} {number}"), "", move |f| {
                let mut step = Pipe {
                    path: &p,
                    section: PipeSection::Square,
                    size: 3.0,
                    wall: None,
                    corners: PathCorners::Cut,
                    part: 1.0,
                };
                match which {
                    0 => step.size = number,
                    1 => step.wall = Some(number),
                    _ => step.part = number,
                }
                let body = pipe(&mut f.shapes, &step);
                either(f, body)
            });
        }
    }
    table.add("sweep_solid of an empty body", "", move |f| {
        let path = vec![line(Vec3::ZERO, Vec3::Z * 20.0)];
        let empty = f.empty.clone();
        let body = sweep_solid(&mut f.shapes, &SweepSolid { body: &empty, path: &path, keeps_direction: true });
        either_refused(body)
    });
    table.add("sweep_solid of a sheet", "", move |f| {
        let path = vec![line(Vec3::ZERO, Vec3::Z * 20.0)];
        let sheet = f.sheet.clone();
        let body = sweep_solid(&mut f.shapes, &SweepSolid { body: &sheet, path: &path, keeps_direction: true });
        either_refused(body)
    });
    table.add("sweep_solid of another table", "", move |f| {
        let path = vec![line(Vec3::ZERO, Vec3::Z * 20.0)];
        let other = f.other.clone();
        let body = sweep_solid(&mut f.shapes, &SweepSolid { body: &other, path: &path, keeps_direction: true });
        either_refused(body)
    });
    table.run();
}
