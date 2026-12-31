// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Trials by chance, the same in every run: in ordinary places and in the bad ones.

use crate::recipe::{Solid, Trial, turned};
use num::Vec3;
use std::f64::consts::TAU;

/// Numbers that look random (SplitMix64 by Steele, Lea and Flood, 2014).
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// From 0 to `count` - 1.
    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(crate) fn whole(&mut self, low: i64, high: i64) -> f64 {
        (low + self.below((high - low + 1) as usize) as i64) as f64
    }

    pub(crate) fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    /// Of length 1, the same chance for all.
    pub fn way(&mut self) -> Vec3 {
        let (z, angle) = (self.between(-1.0, 1.0), self.between(0.0, TAU));
        let r = (1.0 - z * z).sqrt();
        Vec3::new(r * angle.cos(), r * angle.sin(), z)
    }

    pub(crate) fn axis(&mut self) -> Vec3 {
        self.pick(&[Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z])
    }
}

/// The families. Each number after a name counts how many of 100 trials belong to it.
pub const FAMILIES: [(&str, usize); 11] = [
    ("ordinary", 16),
    ("touching", 14),
    ("equal", 10),
    ("tangent", 12),
    ("almost", 16),
    ("tiny", 7),
    ("far", 6),
    ("crooked", 10),
    ("sliver", 5),
    ("several", 3),
    ("hundreds", 1),
];

/// Trial number `i` of the run with this seed.
pub fn trial(seed: u64, i: usize) -> Trial {
    let mut at = i % 100;
    // The shares are mixed, so that every piece of a run holds all families.
    at = at * 37 % 100;
    let mut family = FAMILIES[0].0;
    for (name, share) in FAMILIES {
        family = name;
        if at < share {
            break;
        }
        at -= share;
    }
    of(family, seed, i)
}

/// A trial of one family.
pub fn of(family: &str, seed: u64, i: usize) -> Trial {
    let mut dice = Dice(seed.wrapping_mul(1_000_003).wrapping_add(i as u64));
    let solids = match family {
        "ordinary" => ordinary(&mut dice),
        "touching" => touching(&mut dice),
        "equal" => equal(&mut dice),
        "tangent" => tangent(&mut dice),
        "almost" => almost(&mut dice),
        "tiny" => tiny(&mut dice),
        "far" => far(&mut dice),
        "crooked" => crooked(&mut dice),
        "sliver" => sliver(&mut dice),
        "several" => several(&mut dice),
        "hundreds" => hundreds(&mut dice),
        other => crate::beyond::of(other, &mut dice),
    };
    Trial { name: format!("{family}_{i}"), solids }
}

/// Any solid between about 4 and 20 mm, standing at the origin.
pub(crate) fn any(dice: &mut Dice) -> Solid {
    let mut size = |low: f64, high: f64| dice.between(low, high);
    let (a, b, c) = (size(4.0, 20.0), size(4.0, 20.0), size(4.0, 20.0));
    match dice.below(9) {
        0 => Solid::new("box", &[a, b, c]),
        1 => Solid::new("rod", &[a / 2.0, c]),
        2 => Solid::new("cone", &[a / 2.0, if dice.below(3) == 0 { 0.0 } else { b / 2.0 }, c]),
        3 => Solid::new("ball", &[a / 2.0]),
        4 => Solid::new("ring", &[a / 2.0 + 1.0, (a / 2.0 + 1.0) * dice.between(0.15, 0.8)]),
        5 => star(dice, "prism", a / 2.0, c),
        6 => letter(dice, a / 5.0, c / 2.0),
        7 => Solid::new("slot", &[c, a / 4.0, b]),
        _ => star(dice, "spline", a / 2.0, c),
    }
}

/// An outline around the origin whose corners, or the points that pull it, are at different distances.
fn star(dice: &mut Dice, kind: &str, r: f64, height: f64) -> Solid {
    let count = if kind == "prism" { 3 + dice.below(8) } else { 6 + dice.below(7) };
    let mut sizes = vec![height];
    for i in 0..count {
        let angle = TAU * (i as f64 + dice.between(-0.2, 0.2)) / count as f64;
        let r = r * dice.between(0.55, 1.2);
        sizes.extend([r * angle.cos(), r * angle.sin()]);
    }
    Solid::new(kind, &sizes)
}

/// One of the letters A, D, P and R, made of straight lines; `scale` is about a fifth of its height.
fn letter(dice: &mut Dice, scale: f64, height: f64) -> Solid {
    let (outer, hole): (&[[f64; 2]], &[[f64; 2]]) = match dice.below(4) {
        0 => (
            &[[0.0, 0.0], [1.0, 0.0], [1.5, 1.5], [2.5, 1.5], [3.0, 0.0], [4.0, 0.0], [2.5, 5.0], [1.5, 5.0]],
            &[[1.75, 2.25], [2.25, 2.25], [2.0, 3.5]],
        ),
        1 => (
            &[[0.0, 0.0], [2.5, 0.0], [3.5, 1.0], [3.5, 4.0], [2.5, 5.0], [0.0, 5.0]],
            &[[1.0, 1.0], [2.0, 1.0], [2.5, 1.5], [2.5, 3.5], [2.0, 4.0], [1.0, 4.0]],
        ),
        2 => (
            &[[0.0, 0.0], [1.0, 0.0], [1.0, 2.0], [3.0, 2.0], [3.5, 2.5], [3.5, 4.5], [3.0, 5.0], [0.0, 5.0]],
            &[[1.0, 3.0], [2.5, 3.0], [2.5, 4.0], [1.0, 4.0]],
        ),
        _ => (
            &[
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 2.0],
                [2.5, 0.0],
                [3.5, 0.0],
                [2.0, 2.0],
                [3.5, 3.0],
                [3.0, 5.0],
                [0.0, 5.0],
            ],
            &[[1.0, 3.0], [2.5, 3.5], [2.25, 4.0], [1.0, 4.0]],
        ),
    };
    let mut sizes = vec![height, outer.len() as f64];
    sizes.extend(outer.iter().chain(hole).flatten().map(|x| x * scale));
    Solid::new("letter", &sizes)
}

fn ordinary(dice: &mut Dice) -> Vec<Solid> {
    let first = any(dice);
    let (axis, angle) = (dice.way(), dice.between(0.0, 360.0));
    let first = if dice.below(2) == 0 { first } else { first.around(axis, angle) };
    let (axis, angle, far) = (dice.way(), dice.between(0.0, 360.0), dice.between(0.0, 9.0));
    let second = any(dice).around(axis, angle).at(dice.way() * far);
    vec![first, second]
}

/// A solid with whole numbers in whole places, turned by quarters.
fn on_grid(dice: &mut Dice) -> Solid {
    let (a, b, c) = (dice.whole(1, 4), dice.whole(1, 4), dice.whole(1, 4));
    let solid = match dice.below(11) {
        0..=2 => Solid::new("box", &[a, b, c]),
        3 | 4 => Solid::new("rod", &[a.min(3.0), c]),
        5 => Solid::new("cone", &[a.min(3.0), (b - 1.0).min(3.0), c]),
        6 => Solid::new("ball", &[a.min(3.0)]),
        7 => Solid::new("ring", &[a.max(2.0), 1.0]),
        8 => Solid::new("prism", &[c, 0.0, 0.0, a, 0.0, 0.0, b]),
        9 => Solid::new("prism", &[c, 0.0, 0.0, 4.0, 0.0, 4.0, 1.0, 1.0, 1.0, 1.0, 3.0, 4.0, 3.0, 4.0, 4.0, 0.0, 4.0]),
        _ => Solid::new("slot", &[c, 1.0, b]),
    };
    let (axis, quarters) = (dice.axis(), dice.below(4) as f64);
    let place = Vec3::new(dice.whole(-2, 3), dice.whole(-2, 3), dice.whole(-2, 3));
    solid.around(axis, 90.0 * quarters).at(place)
}

fn touching(dice: &mut Dice) -> Vec<Solid> {
    vec![on_grid(dice), on_grid(dice)]
}

/// The same solid twice, or two that share their round face or their axis.
fn equal(dice: &mut Dice) -> Vec<Solid> {
    let first = any(dice);
    let (axis, angle) = (dice.way(), dice.between(0.0, 360.0));
    let first = if dice.below(2) == 0 { first } else { first.around(axis, angle) };
    let place = first.frame();
    let mut second = first.clone();
    let n = first.sizes().to_vec();
    let height = match first.kind.as_str() {
        "box" | "cone" => n[2],
        "rod" => n[1],
        _ => n[0],
    };
    match (dice.below(4), first.kind.as_str()) {
        (0, _) => {}
        (1, "box" | "rod" | "prism" | "letter" | "slot" | "spline") => {
            // Along its own axis: the sides lie in each other, the ends or not.
            let by = height * dice.pick(&[1.0, 0.5, 0.25, -0.5, dice_free(place.origin)]);
            second = second.shifted(place.z * by);
        }
        (2, "rod" | "cone") => {
            let r = n[0].min(if first.kind == "cone" && n[1] > 0.0 { n[1] } else { n[0] });
            second = Solid::new("rod", &[r, height * dice.pick(&[0.5, 1.0, 2.0])]);
            second.numbers[..7].copy_from_slice(&first.numbers[..7]);
        }
        (2, "ball") => second = Solid::new("rod", &[n[0], 2.0 * n[0]]).at(place.origin - Vec3::Z * n[0]),
        (2, "ring") => {
            // A rod through the middle of the tube, or as wide as the ring is outside.
            second = Solid::new("rod", &[n[0] + dice.pick(&[0.0, 1.0, -1.0]) * n[1], n[1]]);
            second.numbers[..7].copy_from_slice(&first.numbers[..7]);
        }
        (3, "ball") => second = Solid::new("ball", &[n[0]]).at(place.origin + dice.way() * n[0] * 0.3),
        (3, "rod" | "cone" | "ring") => {
            // The same turned around its own axis: other facets, the same body.
            let by = dice.between(1.0, 359.0);
            let back = first.numbers[..3].to_vec();
            second = second.at(Vec3::ZERO).carried(place.z, by).at(Vec3::new(back[0], back[1], back[2]));
        }
        _ => second = second.shifted(place.x * (0.5 * n[n.len().min(2) - 1].abs())),
    }
    vec![first, second]
}

/// A share that differs from trial to trial and has nothing round about it.
fn dice_free(p: Vec3) -> f64 {
    0.37 + 0.1 * (p.x + p.y).sin()
}

/// Round solids that touch a face or each other along a line or in a point, from outside or inside.
fn tangent(dice: &mut Dice) -> Vec<Solid> {
    let r = dice.pick(&[1.0, 2.0, 3.0, 5.0, 4.5, 2.7182]);
    let s = dice.pick(&[1.0, 1.5, 2.0, 0.7071]);
    let turn = dice.between(0.0, 360.0);
    let side = turned(Vec3::X, Vec3::Z, dice.pick(&[0.0, 90.0, 45.0, turn]));
    let long = dice.whole(4, 12);
    let block = |low: Vec3, size: Vec3| Solid::new("box", &[size.x, size.y, size.z]).at(low);
    let rod = |r: f64, h: f64| Solid::new("rod", &[r, h]);
    match dice.below(12) {
        // A rod beside a wall, or in it so deep that it touches the back.
        0 => vec![block(Vec3::new(r, -8.0, -1.0), Vec3::new(6.0, 16.0, long + 2.0)), rod(r, long)],
        1 => vec![block(Vec3::new(-r, -8.0, 1.0), Vec3::new(3.0 * r, 16.0, long)), rod(r, long)],
        // Two rods beside each other, and one inside.
        2 => vec![rod(r, long), rod(s, long + dice.whole(-2, 2)).at(side * (r + s) + Vec3::Z * dice.whole(-1, 1))],
        3 => vec![rod(r + s, long), rod(r, long + 2.0).at(side * s - Vec3::Z * dice.whole(0, 1))],
        // Balls.
        4 => vec![Solid::new("ball", &[r]), Solid::new("ball", &[s]).at(dice.way() * (r + s))],
        5 => vec![Solid::new("ball", &[r + s]), Solid::new("ball", &[r]).at(dice.way() * s)],
        6 => vec![block(Vec3::new(-6.0, -6.0, r), Vec3::new(12.0, 12.0, 3.0)), Solid::new("ball", &[r])],
        7 => vec![rod(r, 2.0 * long), Solid::new("ball", &[r]).at(Vec3::Z * long)],
        // Rings: on a table, with a rod in their hole, with one around them.
        8 => vec![
            block(Vec3::new(-9.0, -9.0, dice.pick(&[-s - 2.0, -s, -2.0])), Vec3::new(18.0, 18.0, 2.0)),
            Solid::new("ring", &[r + s, s]),
        ],
        9 => vec![Solid::new("ring", &[r + s, s]), rod(dice.pick(&[r, r + 2.0 * s]), long).at(Vec3::Z * (-long / 2.0))],
        // Two rods that cross and touch in one point, or have the same width.
        10 => vec![
            rod(r, 2.0 * long).at(Vec3::Z * -long),
            rod(s, 2.0 * long).around(Vec3::Y, 90.0).at(Vec3::new(-long, r + s, 0.0)),
        ],
        _ => {
            let other = dice.pick(&[r, r, s]);
            let tilt = dice.pick(&[90.0, 45.0, 60.0]);
            let second = rod(other, 4.0 * r + 8.0).at(Vec3::Z * (-2.0 * r - 4.0)).carried(Vec3::Y, tilt);
            vec![rod(r, 4.0 * r + 8.0).at(Vec3::Z * (-2.0 * r - 4.0)), second]
        }
    }
}

/// Between 1e-3 and 1e-7 mm, and either way.
pub(crate) fn hair(dice: &mut Dice) -> f64 {
    let size = 10f64.powf(dice.between(-7.0, -3.0));
    let size = if dice.below(2) == 0 { size } else { dice.pick(&[1e-3, 1e-4, 1e-5, 1e-6, 1e-7]) };
    if dice.below(2) == 0 { size } else { -size }
}

/// A pair that touches or is equal, and then a hair beside.
fn almost(dice: &mut Dice) -> Vec<Solid> {
    let mut pair = match dice.below(3) {
        0 => touching(dice),
        1 => equal(dice),
        _ => tangent(dice),
    };
    let by = hair(dice);
    match dice.below(4) {
        0 => pair[1] = pair[1].shifted(dice.axis() * by),
        1 => pair[1] = pair[1].shifted(dice.way() * by),
        2 => {
            // Another size; the counts of a letter are no sizes.
            let at = if pair[1].kind == "letter" { 7 } else { 7 + dice.below(pair[1].sizes().len().min(3)) };
            if pair[1].numbers[at].abs() > 0.1 {
                pair[1].numbers[at] += by;
            }
        }
        _ => {
            // Turned so that its far end moves by about that.
            let (axis, angle) = (dice.way(), (by / 5.0).to_degrees());
            pair[1] = pair[1].carried(axis, angle);
        }
    }
    pair
}

/// Something small on, in or at the edge of something large.
fn tiny(dice: &mut Dice) -> Vec<Solid> {
    let large = 10f64.powf(dice.between(2.0, 3.3)).round();
    let small = 10f64.powf(dice.between(-2.0, 0.0));
    let mut half = large / 2.0;
    let first = match dice.below(4) {
        0 | 1 => Solid::new("box", &[large, large, 0.1 * large]).at(Vec3::new(-half, -half, -0.1 * large)),
        2 => Solid::new("rod", &[half, 0.1 * large]).at(Vec3::Z * (-0.1 * large)),
        // A larger ring has millions of facets.
        _ => {
            half = 50.0;
            Solid::new("ring", &[half, 10.0]).at(Vec3::Z * -10.0)
        }
    };
    let mut second = any(dice);
    let share = small / 20.0;
    let (kind, count) = (second.kind.clone(), second.numbers.len());
    for i in 7..count {
        if !(kind == "letter" && i == 8) {
            second.numbers[i] *= share;
        }
    }
    let place = match dice.below(4) {
        // On the face, at its edge, somewhere in it, a hair in it.
        0 => Vec3::new(half, dice.between(-0.3, 0.3) * large, 0.0),
        1 => Vec3::new(half, 0.0, -small / 40.0),
        2 => Vec3::new(dice.between(-0.6, 0.6) * half, dice.between(-0.6, 0.6) * half, -small / 3.0),
        _ => Vec3::new(half / 2.0, half / 3.0, 0.0),
    };
    let quarter = 90.0 * dice.below(3) as f64;
    vec![first, second.around(Vec3::X, quarter).at(place)]
}

/// Another trial, up to 100 m away.
fn far(dice: &mut Dice) -> Vec<Solid> {
    let pair = match dice.below(3) {
        0 => ordinary(dice),
        1 => touching(dice),
        _ => tangent(dice),
    };
    let size = 10f64.powf(dice.between(3.0, 5.0)).round();
    let by = if dice.below(2) == 0 { dice.axis() * size } else { dice.way() * size };
    pair.iter().map(|solid| solid.shifted(by)).collect()
}

/// Another trial, turned as a whole so that every number is crooked.
fn crooked(dice: &mut Dice) -> Vec<Solid> {
    let pair = match dice.below(4) {
        0 | 1 => touching(dice),
        2 => tangent(dice),
        _ => almost(dice),
    };
    let (axis, angle) = (dice.way(), dice.between(1.0, 359.0));
    pair.iter().map(|solid| solid.carried(axis, angle)).collect()
}

/// Wedges, balls and rods that leave something thinner than 0.00001 mm in single places.
fn sliver(dice: &mut Dice) -> Vec<Solid> {
    let by = hair(dice);
    let long = dice.whole(5, 30);
    let base = Solid::new("box", &[long, 10.0, 5.0]);
    match dice.below(5) {
        // The face of the second leaves that of the first under an endlessly small angle.
        0 => {
            let angle = (by / long).to_degrees();
            vec![base, Solid::new("box", &[long + 2.0, 6.0, 5.0]).around(Vec3::Y, angle).at(Vec3::new(0.0, 2.0, 5.0))]
        }
        1 => {
            let angle = (by / long).to_degrees();
            vec![base, Solid::new("box", &[long, 10.0, 5.0]).around(Vec3::Y, angle)]
        }
        // A wedge whose edge ends in the face.
        2 => {
            let edge = Solid::new("prism", &[6.0, 0.0, 0.0, 4.0, 0.001 * dice.whole(1, 9), 4.0, 3.0]);
            vec![base, edge.around(Vec3::X, 90.0).at(Vec3::new(0.0, 8.0, 5.0 + by))]
        }
        // A rod that sinks in along its length.
        3 => {
            let rod = Solid::new("rod", &[3.0, long + 2.0]).around(Vec3::Y, 90.0 + (by / long).to_degrees());
            vec![base, rod.at(Vec3::new(-1.0, 5.0, 8.0))]
        }
        // Two rods, one a hair wider and a hair aslant.
        _ => {
            let axis = dice.way();
            let first = Solid::new("rod", &[4.0, long]);
            let second = Solid::new("rod", &[4.0 + hair(dice), long]).around(axis, (by / long).to_degrees());
            vec![first, second]
        }
    }
}

/// Three to six solids at once.
fn several(dice: &mut Dice) -> Vec<Solid> {
    let count = 3 + dice.below(4);
    if dice.below(2) == 0 {
        return (0..count).map(|_| on_grid(dice)).collect();
    }
    let mut all = Vec::new();
    for _ in 0..count {
        let (axis, angle, far) = (dice.way(), dice.between(0.0, 360.0), dice.between(0.0, 8.0));
        all.push(any(dice).around(axis, angle).at(dice.way() * far));
    }
    all
}

/// A plate and up to 400 tools in rows, which may touch each other and the border.
fn hundreds(dice: &mut Dice) -> Vec<Solid> {
    let (nx, ny) = (8 + dice.below(13), 8 + dice.below(13));
    let step = 4.0;
    let mut all = vec![Solid::new("box", &[step * nx as f64, step * ny as f64, 3.0])];
    let wide = dice.pick(&[2.0, 1.5, 1.0, 2.1]);
    let kind = dice.below(3);
    let low = dice.pick(&[-1.0, 0.0, 1.0]);
    for i in 0..nx {
        for j in 0..ny {
            let middle = Vec3::new((i as f64 + 0.5) * step, (j as f64 + 0.5) * step, low);
            all.push(match kind {
                0 => Solid::new("rod", &[wide, 5.0]).at(middle),
                1 => Solid::new("box", &[2.0 * wide, 2.0 * wide, 5.0]).at(middle - Vec3::new(wide, wide, 0.0)),
                _ => Solid::new("cone", &[wide, wide / 2.0, 5.0]).at(middle),
            });
        }
    }
    all
}
