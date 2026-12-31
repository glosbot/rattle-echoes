// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random damage, several kinds at once: the repair always answers, and what it calls whole is whole.

use crate::good::{all, limits, size, v};
use crate::harm::{apart, ring, rings, shift, turn, turn_face};
use body::exact::Body;
use body::heal::{Limits, heal};
use body::{Shapes, measure};
use std::time::Instant;

/// Random numbers after Marsaglia (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % count.max(1)
    }

    fn part(&mut self) -> f64 {
        self.below(2001) as f64 / 1000.0 - 1.0
    }
}

/// Damage that leaves enough to know the good body. A side goes only where another face still has it.
fn gently(body: &mut Body, random: &mut Random) -> &'static str {
    let face = random.below(body.faces.len());
    let count = rings(body, face).len();
    match random.below(5) {
        0 => {
            shift(body, face, v(random.part(), random.part(), random.part()) * 0.02);
            "shift"
        }
        1 => {
            turn_face(body, face);
            "turn face"
        }
        2 if count > 0 => {
            let number = random.below(count);
            let sides = ring(body, face, number);
            let (a, b) = (random.below(sides.len()), random.below(sides.len()));
            sides.swap(a, b);
            "swap"
        }
        3 if count > 0 => {
            let number = random.below(count);
            let sides = ring(body, face, number);
            let at = random.below(sides.len());
            sides[at].forward = !sides[at].forward;
            "backwards"
        }
        _ => {
            let copy = body.faces[face].clone();
            body.faces.push(copy);
            "twice"
        }
    }
}

/// Anything, also what nobody can repair.
fn roughly(body: &mut Body, random: &mut Random) -> &'static str {
    let (faces, edges, corners) = (body.faces.len(), body.edges.len(), body.corners.len());
    let face = random.below(faces);
    let count = rings(body, face).len();
    match random.below(8) {
        0 if count > 0 => {
            let sides = ring(body, face, 0);
            sides.remove(random.below(sides.len()));
            "side lost"
        }
        1 if count > 0 => {
            let sides = ring(body, face, 0);
            let at = random.below(sides.len());
            sides[at].edge = random.below(edges) as u32;
            "other edge"
        }
        2 => {
            body.edges[random.below(edges)].start = random.below(corners) as u32;
            "other corner"
        }
        3 => {
            let at = random.below(corners);
            body.corners[at] = body.corners[at] + v(random.part(), random.part(), random.part());
            "corner away"
        }
        4 => {
            let curve = &mut body.edges[random.below(edges)].curve;
            curve.end = curve.start + (curve.end - curve.start) * (1.0 + random.part() * 0.5);
            "edge longer"
        }
        5 if faces > 1 => {
            body.faces.remove(face);
            "face lost"
        }
        6 => {
            body.faces[face].surface = body.faces[random.below(faces)].surface.clone();
            "other surface"
        }
        _ if count > 0 => {
            turn(ring(body, face, 0));
            "turn"
        }
        _ => "nothing",
    }
}

fn number(name: &str, usual: u64) -> u64 {
    std::env::var(name).ok().and_then(|count| count.parse().ok()).unwrap_or(usual)
}

/// Three kinds of damage together, and the good body comes back. `HEAL_CASES=1000` tries more.
#[test]
fn gentle_damage_is_undone() {
    let goods = all().map(|(name, good)| (name, size(&good), good));
    let mut wrong = Vec::new();
    for seed in number("HEAL_FIRST", 0)..number("HEAL_FIRST", 0) + number("HEAL_CASES", 40) {
        let mut random = Random((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (name, (sizes, counts), good) = &goods[seed as usize % goods.len()];
        let mut broken = apart(good);
        let words: Vec<_> = (0..3).map(|_| gently(&mut broken, &mut random)).collect();
        let mut shapes = Shapes::default();
        let healed = match heal(&mut shapes, &broken, &limits(0.15)) {
            Ok(healed) => healed,
            Err(error) => {
                wrong.push(format!("{seed} {name} {words:?}: {error}"));
                continue;
            }
        };
        if !healed.left.is_empty() || healed.parts.len() != 1 {
            wrong.push(format!("{seed} {name} {words:?}: {} parts, {:?}", healed.parts.len(), healed.left));
            continue;
        }
        let own = size(&healed.parts[0].faces);
        let off = (0..2).map(|k| (own.0[k] / sizes[k] - 1.0).abs()).fold(0.0, f64::max);
        if off > 1e-6 || own.1 != *counts {
            wrong.push(format!("{seed} {name} {words:?}: {own:?} for {sizes:?} {counts:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

/// No panic, no search without an end, nothing moved too far, and a body without a fault that is left is a sound one.
#[test]
fn rough_damage_gets_an_answer() {
    let goods = all();
    let mut whole = 0;
    for seed in number("HEAL_FIRST", 0)..number("HEAL_FIRST", 0) + number("HEAL_CASES", 40) {
        let mut random = Random((seed + 1).wrapping_mul(0xD134_2543_DE82_EF95));
        let (name, good) = &goods[seed as usize % goods.len()];
        let mut broken = if random.below(2) == 0 { apart(good) } else { good.clone() };
        let words: Vec<_> = (0..1 + random.below(3)).map(|_| roughly(&mut broken, &mut random)).collect();
        let mut shapes = Shapes::default();
        let reach = [0.01, 0.1, 1.0][random.below(3)];
        let limits = Limits { fill: random.below(2) == 0, ..limits(reach) };
        println!("{seed} {name} {words:?} {reach}");
        let start = Instant::now();
        let Ok(healed) = heal(&mut shapes, &broken, &limits) else { continue };
        assert!(start.elapsed().as_secs() < 60, "{seed} took {:?}", start.elapsed());
        assert!(healed.moved() <= reach * 1.001 + 1e-5, "{seed}: moved by {}", healed.moved());
        for part in healed.parts.iter().filter(|part| part.faces.solid) {
            part.body.mesh.check().unwrap();
            // An edge that is far from its face stays where it is, and is named
            if healed.left.is_empty() {
                assert!(measure(&shapes, &part.body).unwrap().volume > 0.0, "{seed}");
            }
        }
        whole += usize::from(healed.solids().is_ok());
    }
    println!("{whole} are whole again");
}
