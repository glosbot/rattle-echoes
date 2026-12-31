// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values with fixed random numbers: whatever comes back as a result is sound.

use crate::fix::{Fix, Random, sound};
use body::Body;
use feature::hole::{Depth, Hole, Mouth};
use feature::plastic::{Boss, Step, boss};
use feature::surface::{patch, ruled_between};
use feature::{
    Axis, Bevel, BevelSize, Corners, End, Extrude, Knife, Pipe, PipeSection, Radius, Revolve, Rounding, Shell, Wedge,
    chamfer, cone, cone_slice, cuboid, elliptical_cone, extrude, fillet, half_space, moved, pipe, pyramid, revolve,
    scale, sew, shell, sphere, sphere_part, split, thicken, torus, torus_part, torus_slice, turn, twisted_wedge, wedge,
};
use geom::{Curve, Frame, Segment};
use num::{Fault, Result, Vec3};

const ROUNDS: usize = 4000;

fn frame(r: &mut Random) -> Frame {
    if r.next(4) == 0 { Frame { origin: r.vector(), ..Frame::WORLD } } else { Frame::WORLD }
}

fn axis(r: &mut Random) -> Axis {
    let origin = if r.next(3) == 0 { r.vector() } else { Vec3::ZERO };
    let direction = if r.next(3) == 0 { r.vector() } else { Vec3::Y };
    Axis { origin, direction }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    let length = way.length();
    Segment { curve: Curve::Line { origin: a, direction: way / length }, start: 0.0, end: length }
}

/// Three to five corners, mostly in the plane.
fn corners(r: &mut Random) -> Vec<Vec3> {
    let mut at = vec![Vec3::new(5.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 0.0), Vec3::new(12.0, 10.0, 0.0)];
    for _ in 0..r.next(3) {
        at.push(Vec3::new(5.0, 10.0 - at.len() as f64, 0.0));
    }
    for _ in 0..r.next(3) {
        let i = r.next(at.len());
        at[i] = Vec3::new(r.number(), r.number(), 0.0);
    }
    at
}

/// One call, with the bodies that it gives.
fn call(f: &mut Fix, r: &mut Random, which: usize) -> Result<Vec<Body>> {
    let one = |body: Result<Body>| body.map(|body| vec![body]);
    let shapes = &mut f.shapes;
    let end = |r: &mut Random| End { centre: r.vector(), radius: r.number() };
    match which {
        0 => one(cuboid(shapes, &frame(r), r.vector())),
        1 => one(cone(shapes, end(r), end(r))),
        2 => one(sphere(shapes, r.vector(), r.number())),
        3 => one(torus(shapes, &axis(r), r.number(), r.number())),
        4 => one(elliptical_cone(shapes, end(r), end(r), r.vector(), r.number())),
        5 => {
            let pair = |r: &mut Random| [r.number(), r.number()];
            let size = Wedge { bottom: pair(r), top: pair(r), shift: pair(r), height: r.number() };
            if r.next(2) == 0 {
                one(wedge(shapes, &frame(r), &size))
            } else {
                one(twisted_wedge(shapes, &frame(r), &size, r.number()))
            }
        }
        6 => one(pyramid(shapes, &frame(r), r.index().min(200), [r.number(), r.number()], r.number())),
        7 => one(sphere_part(shapes, &frame(r), r.number(), [r.number(), r.number()], r.number())),
        8 => one(cone_slice(shapes, &frame(r), [r.number(), r.number()], r.number(), r.number())),
        9 => {
            if r.next(2) == 0 {
                one(torus_slice(shapes, &frame(r), r.number(), r.number(), r.number()))
            } else {
                one(torus_part(shapes, &frame(r), r.number(), r.number(), [r.number(), r.number()], r.number()))
            }
        }
        10 => one(half_space(shapes, &Frame { origin: r.vector(), ..Frame::WORLD }, &[&f.block])),
        11 => {
            let matrix = if r.next(2) == 0 { scale(r.vector(), r.number())? } else { turn(&axis(r), r.number())? };
            one(moved(shapes, &f.block, &matrix))
        }
        12 => {
            let at = corners(r);
            let border = (0..at.len()).map(|i| (i as u32, line(at[i], at[(i + 1) % at.len()]))).collect::<Vec<_>>();
            let borders = [border];
            if r.next(2) == 0 {
                let (start, end, taper) = (r.number(), r.number(), [0.0, r.number()]);
                let place = frame(r);
                one(extrude(shapes, &Extrude { place, borders: &borders, start, end, taper, solid: true }))
            } else {
                let (place, axis) = (frame(r), axis(r));
                let (start, end) = (r.number(), r.number());
                one(revolve(shapes, &Revolve { place, borders: &borders, axis, start, end, solid: true }))
            }
        }
        13 => {
            let path = [line(Vec3::ZERO, r.vector())];
            let wall = (r.next(2) == 0).then(|| r.number());
            let step = Pipe {
                path: &path,
                section: PipeSection::Round,
                size: r.number(),
                wall,
                corners: Default::default(),
                part: r.number(),
            };
            one(pipe(shapes, &step))
        }
        14 => {
            let depth = if r.next(2) == 0 { Depth::Shoulder(r.number()) } else { Depth::Face(r.index()) };
            let mouth = match r.next(3) {
                0 => Mouth::Plain,
                1 => Mouth::Bore { diameter: r.number(), depth: r.number() },
                _ => Mouth::Sink { diameter: r.number(), angle: r.number(), recess: r.number() },
            };
            let place = Axis { origin: Vec3::new(3.0, 2.0, 10.0), direction: -Vec3::Z };
            let what = Hole { diameter: r.number(), taper: 0.0, depth, tip: None, mouth };
            one(feature::hole::hole(shapes, &f.block, &f.parts, &[place], &what))
        }
        15 => split(shapes, &f.block, Knife::Plane(&Frame { origin: r.vector(), ..Frame::WORLD })),
        16 => {
            let edges = vec![r.index()];
            if r.next(2) == 0 {
                let roundings = [Rounding { edges, radius: Radius::Constant(r.number()), smooth: false }];
                one(fillet(shapes, &f.block, &f.parts, &roundings, false))
            } else {
                one(chamfer(shapes, &f.block, &f.parts, &[Bevel { edges, size: BevelSize::Equal(r.number()) }]))
            }
        }
        17 => {
            let open = [r.index()];
            let step =
                Shell { open: &open, inside: r.number(), outside: r.number(), others: &[], corners: Corners::Sharp };
            one(shell(shapes, &f.block, &f.parts, &step))
        }
        18 => {
            let what = Boss {
                diameter: r.number(),
                draft: r.number(),
                foot: r.number(),
                ribs: None,
                step: Step::None,
                hole: None,
                back: None,
            };
            let place = Frame { origin: Vec3::new(0.0, 0.0, 20.0), ..Frame::WORLD };
            one(boss(shapes, &f.block, &place, &what))
        }
        19 => {
            let at = corners(r);
            let outline: Vec<Segment> = (0..at.len()).map(|i| line(at[i], at[(i + 1) % at.len()])).collect();
            one(patch(shapes, &outline, &[]))
        }
        20 => one(ruled_between(shapes, &line(Vec3::ZERO, r.vector()), &line(r.vector(), r.vector()))),
        21 => one(sew(shapes, &[vec![corners(r)]])),
        _ => one(thicken(shapes, &f.sheet, r.number(), r.next(2) == 0)),
    }
}

#[test]
fn mixtures_of_ordinary_and_wrong_values() {
    let mut random = Random(20_261_230);
    let mut made = 0;
    let mut fix = Fix::new();
    for round in 0..ROUNDS {
        // A table of surfaces that does not grow without end
        if round % 100 == 0 {
            fix = Fix::new();
        }
        let which = random.next(23);
        match call(&mut fix, &mut random, which) {
            Ok(bodies) => {
                made += 1;
                for body in &bodies {
                    sound(&fix.shapes, body).unwrap_or_else(|why| panic!("round {round}, call {which}: {why}"));
                }
            }
            Err(error) => assert!(error.fault != Fault::Broken, "round {round}, call {which}: {error}"),
        }
    }
    assert!(made > ROUNDS / 20, "only {made} calls gave a body, so that little is tried");
}
