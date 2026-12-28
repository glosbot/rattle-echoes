// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Thousands of pairs of bodies, most of them with faces, edges and corners in the same places.

use crate::shapes::{Dice, add_ears, area, cube, cut, cylinder, intersect, join, prism, v, volume};
use body::Mesh;
use body::solid::Fault;
use geom::Frame;

/// What must hold for every pair, whatever the bodies are.
fn rules(a: &Mesh, b: &Mesh) -> Result<(), String> {
    let good = |result: Result<Mesh, Fault>| match result {
        Ok(mesh) => mesh.check().map(|()| volume(&mesh)),
        Err(fault) => Err(format!("{fault}\n{}", fault.case())),
    };
    let (own, other) = (volume(a), volume(b));
    let slack = 1e-5 * (area(a) + area(b));
    let both = good(join(a, b))?;
    let common = good(intersect(a, b))?;
    let same = |x: f64, y: f64, rule: &str| {
        if (x - y).abs() <= slack { Ok(()) } else { Err(format!("{rule}: {x} and {y}")) }
    };
    same(own + other, both + common, "a + b = join + common")?;
    same(good(cut(a, &[b]))?, own - common, "cut = a - common")?;
    same(good(cut(b, &[a]))?, other - common, "cut turned around = b - common")?;
    same(good(join(b, a))?, both, "join turned around")?;
    same(good(intersect(b, a))?, common, "common turned around")
}

/// Boxes, prisms and cylinders with their corners on a coarse grid.
fn body(dice: &mut Dice, first: u32) -> Mesh {
    let mut at = |size: u64| dice.below(size) as f64;
    let (x, y, low) = (at(4), at(4), at(4));
    let (dx, dy, high) = (1.0 + at(3), 1.0 + at(3), low + 1.0 + at(3));
    match dice.below(4) {
        0 | 1 => cube([x, y, low], [x + dx, y + dy, high], first),
        2 => prism(&[(x, y), (x + dx, y), (x, y + dy)], low, high, first),
        _ => cylinder(x + 1.0, y + 1.0, 1.0, 4 + 4 * dice.below(4) as u32, low, high, first),
    }
}

/// The same axis in another direction, and a turn that makes every number crooked.
fn turned(mesh: &Mesh, axis: u64, crooked: bool) -> Mesh {
    let (s, c) = 0.3f64.sin_cos();
    let (t, d) = 1.1f64.sin_cos();
    let points = mesh.points.iter().map(|&p| {
        let p = match axis {
            0 => p,
            1 => v(p.y, p.z, p.x),
            _ => v(p.z, p.x, p.y),
        };
        if !crooked {
            return p;
        }
        let p = v(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
        v(p.x, d * p.y - t * p.z, t * p.y + d * p.z)
    });
    Mesh { points: points.collect(), ..mesh.clone() }
}

fn pairs(count: u64, crooked: bool, seed: u64) {
    let mut wrong = Vec::new();
    for i in 0..count {
        let mut dice = Dice(seed + 1000 * i);
        let a = body(&mut dice, 0);
        let a = turned(&a, dice.below(3), crooked);
        let b = body(&mut dice, 100);
        let b = turned(&b, dice.below(3), crooked);
        if let Err(why) = rules(&a, &b) {
            wrong.push(format!("pair {i} ({} and {} points): {why}", a.points.len(), b.points.len()));
        }
    }
    if let Some(first) = wrong.first() {
        let short: Vec<&str> = wrong.iter().filter_map(|why| why.lines().next()).collect();
        panic!("{} of {count} pairs are wrong:\n{}\n{first}", wrong.len(), short.join("\n"));
    }
}

#[test]
fn pairs_on_a_grid() {
    pairs(3000, false, 1);
}

#[test]
fn pairs_on_a_crooked_grid() {
    pairs(3000, true, 2);
}

#[test]
fn triangles_without_height_look_nowhere() {
    // The ears of both bodies lie in the edges of their ends, and rounding alone says which way they look.
    for (round, turn) in [(0, 0.1), (1, 0.7), (2, 1.9), (3, 2.6), (4, 4.4)] {
        let frame =
            Frame::new(v(-61.0 + round as f64, 183.0, 135.0), v(0.7, 0.4 - turn, 0.6), v(1.0, turn, 0.3)).unwrap();
        let mut rod = cylinder(0.0, 0.0, 2.0, 48, 0.0, 0.2, 0);
        for p in &mut rod.points {
            *p = frame.point(*p);
        }
        let exact = volume(&rod);
        let [lower, upper] = [(false, 0.5), (true, 0.4)].map(|(top, along)| {
            let mut mesh = rod.clone();
            add_ears(&mut mesh, 48, top, |a, b| a + (b - a) * along);
            mesh
        });
        for (a, b) in [(&lower, &upper), (&upper, &lower), (&lower, &rod), (&rod, &upper)] {
            rules(a, b).unwrap();
            assert!((volume(&intersect(a, b).unwrap()) - exact).abs() < 1e-9);
            assert_eq!(cut(a, &[b]).unwrap().triangles.len(), 0);
        }
    }
}
