// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies cut and projected from many sides that nobody chose: what the sketch encloses has to agree with `body::section`
//! and with the outline that is found in the second way.

use body::{Body, Look, Shapes, Topology, cut, join, section, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Result, Vec3};
use sketch::{
    Drawing, Lines, Model, Taken, areas, cut_body, project_body, project_outline, project_outline_of_faces, straight,
};

/// Numbers between 0 and 1 that are the same in every run (xorshift).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn direction(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.between(-1.0, 1.0), self.between(-1.0, 1.0), self.between(-1.0, 1.0));
            if (0.1..1.0).contains(&p.length()) {
                return p.unit().unwrap();
            }
        }
    }
}

fn bodies(shapes: &mut Shapes) -> Result<Vec<(&'static str, Body)>> {
    let bar = |shapes: &mut Shapes, from: Vec3, to: Vec3, a: f64, b: f64| {
        cone(shapes, End { centre: from, radius: a }, End { centre: to, radius: b })
    };
    let block = cuboid(shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 16.0))?;
    let pin = bar(shapes, Vec3::new(-8.0, 2.0, -20.0), Vec3::new(-6.0, 0.0, 20.0), 5.0, 5.0)?;
    let boss = bar(shapes, Vec3::new(9.0, 3.0, 0.0), Vec3::new(9.0, 3.0, 22.0), 8.0, 4.0)?;
    let drilled = cut(shapes, &block, &[&pin])?;
    let plate = join(shapes, &[&drilled, &boss])?;
    let long = bar(shapes, Vec3::X * -25.0, Vec3::X * 25.0, 9.0, 9.0)?;
    let side = bar(shapes, Vec3::ZERO, Vec3::new(4.0, 24.0, 6.0), 6.0, 6.0)?;
    let tee = join(shapes, &[&long, &side])?;
    let ring = torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 18.0, 5.0)?;
    let ball = sphere(shapes, Vec3::new(18.0, 0.0, 3.0), 8.0)?;
    let ring = join(shapes, &[&ring, &ball])?;
    Ok(vec![("plate", plate), ("tee", tee), ("ring", ring)])
}

/// What the curves enclose, holes taken off: the areas of a drawing that lie at an odd depth, by Green's formula over
/// closed borders in walking order, or by the areas themselves when each has its holes as borders.
fn size(taken: &Taken) -> f64 {
    let mut drawing = Drawing::default();
    taken.draw(&mut drawing);
    // An area lists its holes, and what lies in a hole is an area of its own that lists nothing outside. Outlines that do
    // not cross are nested, so areas at depth 0, 2, 4 ... belong to the body.
    let found = areas(&drawing).unwrap();
    let is_filled = |at: usize| {
        let place = found[at].borders[0][0].1.start_point();
        let around = |other: &sketch::Area| {
            let turn: f64 = other.borders[0]
                .iter()
                .map(|(_, piece)| {
                    let steps = 2000;
                    let p = |i: i32| {
                        piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / f64::from(steps))
                            - place
                    };
                    (0..steps).map(|i| p(i).cross(p(i + 1)).z.atan2(p(i).dot(p(i + 1)))).sum::<f64>()
                })
                .sum();
            turn.abs() > 5.0
        };
        let outside = (0..found.len()).filter(|&other| other != at && around(&found[other])).count();
        outside % 2 == 0
    };
    (0..found.len()).filter(|&at| is_filled(at)).map(|at| found[at].size).sum()
}

fn each(count: usize, seed: u64, ask: impl Fn(&str, &Shapes, &Body, &Topology, &mut Dice)) {
    let mut shapes = Shapes::default();
    let made = bodies(&mut shapes).unwrap();
    let mut dice = Dice(seed);
    for (name, body) in &made {
        let parts = topology(&shapes, body).unwrap();
        for _ in 0..count {
            ask(name, &shapes, body, &parts, &mut dice);
        }
    }
}

#[test]
fn cuts_enclose_the_section() {
    each(40, 0x5eed_0001, |name, shapes, body, topology, dice| {
        let up = dice.direction();
        let place = Frame::around(up * dice.between(-12.0, 12.0), up).unwrap();
        let taken = cut_body(&Model { shapes, body, topology }, &place).unwrap();
        let other: f64 = section(shapes, body, &place).unwrap().iter().map(|area| area.size).sum();
        let ours = size(&taken);
        assert!((ours - other).abs() < 1e-5 * (1.0 + other), "{name}, {place:?}: {ours}, the section {other}");
        assert!(taken.points.is_empty(), "{name}, {place:?}: {:?}", taken.points);
    });
}

#[test]
fn outlines_agree_in_both_ways() {
    each(12, 0x5eed_0002, |name, shapes, body, topology, dice| {
        let up = dice.direction();
        let place = Frame::around(up * dice.between(-40.0, 40.0), up).unwrap();
        let look = if dice.next() < 0.5 { straight(&place) } else { Look::From(place.origin + up * 160.0) };
        let model = Model { shapes, body, topology };
        let one = size(&project_outline(&[model], &place, look).unwrap());
        let all: Vec<u32> = (0..topology.faces.len() as u32).collect();
        let two = size(&project_outline_of_faces(&model, &all, &place, look).unwrap());
        assert!((one - two).abs() < 1e-5 * one, "{name}, {place:?}, {look:?}: {one} and {two}");
        // Nothing of the lines leaves the outline
        let lines = project_body(&model, Lines::All, &place, look).unwrap();
        let far = |taken: &Taken| {
            let boxes: Vec<_> = taken.curves.iter().map(|piece| piece.shape.bounds()).collect();
            let low = boxes.iter().fold([f64::INFINITY; 2], |low, (p, _)| [low[0].min(p.x), low[1].min(p.y)]);
            boxes.iter().fold([low[0], low[1], -f64::INFINITY, -f64::INFINITY], |all, (_, p)| {
                [all[0], all[1], all[2].max(p.x), all[3].max(p.y)]
            })
        };
        let (a, b) = (far(&lines), far(&project_outline(&[model], &place, look).unwrap()));
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5), "{name}, {place:?}: {a:?} {b:?}");
    });
}
