// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The second list of families. The first list and its shares stay as they are, so that a trial keeps its name and
//! numbers; these are asked for by name (`TRIALS_FAMILY`) or by their own tests.

use crate::chance::{Dice, any};
use crate::recipe::{Solid, open};
use num::Vec3;
use std::f64::consts::TAU;

/// The names, in the order of the report.
pub const NEW: [&str; 6] = ["beside", "graze", "rims", "strips", "frame", "leaning"];

/// The solids of one trial of a family of the second list.
pub fn of(family: &str, dice: &mut Dice) -> Vec<Solid> {
    match family {
        "beside" => beside(dice),
        "graze" => graze(dice),
        "rims" => rims(dice),
        "strips" => strips(dice),
        "frame" => frame(dice),
        "leaning" => leaning(dice),
        other => panic!("there is no family {other}"),
    }
}

/// Zero, or between 1e-9 and 1e-3 either way, often a round number.
fn miss(dice: &mut Dice) -> f64 {
    if dice.below(8) == 0 {
        return 0.0;
    }
    let size = if dice.below(2) == 0 {
        10f64.powf(dice.between(-9.0, -3.0))
    } else {
        dice.pick(&[1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9])
    };
    if dice.below(2) == 0 { size } else { -size }
}

/// The whole trial turned about a slanting axis in one of three cases.
fn sometimes_turned(dice: &mut Dice, solids: Vec<Solid>) -> Vec<Solid> {
    if dice.below(3) != 0 {
        return solids;
    }
    let (axis, angle) = (dice.way(), dice.between(1.0, 359.0));
    solids.iter().map(|solid| solid.carried(axis, angle)).collect()
}

/// A rod from `a` to `b`.
fn strut(a: Vec3, b: Vec3, r: f64) -> Solid {
    let way = b - a;
    let long = way.length();
    let up = way * (1.0 / long);
    let axis = Vec3::Z.cross(up).unit().unwrap_or(Vec3::X);
    let angle = up.z.clamp(-1.0, 1.0).acos().to_degrees();
    Solid::new("rod", &[r, long]).around(axis, angle).at(a)
}

/// The height of the top of a solid that stands at the origin, and its half width.
fn top(solid: &Solid) -> (f64, f64) {
    let n = solid.sizes();
    match solid.kind.as_str() {
        "box" => (n[2], n[0]),
        "rod" => (n[1], n[0]),
        "cone" => (n[2], n[1]),
        "ball" => (n[0], n[0]),
        "ring" => (n[1], n[0] + n[1]),
        "letter" => (n[0], 1.0),
        "slot" => (n[0], n[1] + n[2]),
        _ => (n[0], 4.0),
    }
}

/// Something that stands on the plane z = `z`, or touches it from above, around the point x, y.
fn on_top(dice: &mut Dice, x: f64, y: f64, z: f64) -> Solid {
    let (a, b) = (dice.between(1.0, 5.0), dice.between(1.0, 5.0));
    let here = |dz: f64| Vec3::new(x, y, z + dz);
    match dice.below(5) {
        0 => Solid::new("box", &[a, b, 3.0]).at(here(0.0)),
        1 => Solid::new("rod", &[a, b]).at(here(0.0)),
        2 => Solid::new("cone", &[a, 0.4 * a, b]).at(here(0.0)),
        3 => Solid::new("ball", &[a]).at(here(a)),
        _ => Solid::new("ring", &[a + 1.0, 0.3 * a]).at(here(0.3 * a)),
    }
}

/// A pair whose faces lie in each other or touch, or miss that by a hair.
fn beside(dice: &mut Dice) -> Vec<Solid> {
    let first = any(dice);
    let by = miss(dice);
    let n = first.sizes().to_vec();
    let (height, wide) = top(&first);
    let z = Vec3::Z;
    let second = match first.kind.as_str() {
        "ball" => {
            let r = n[0];
            let s = dice.between(1.0, 6.0);
            let way = dice.way();
            match dice.below(4) {
                0 => Solid::new("ball", &[s]).at(way * (r + s + by)),
                1 => Solid::new("ball", &[r * 0.6]).at(way * (r * 0.4 + by)),
                2 => Solid::new("box", &[3.0 * r, 3.0 * r, 2.0]).at(Vec3::new(-1.5 * r, -1.5 * r, r + by)),
                _ => Solid::new("rod", &[r + by, 3.0 * r]).at(z * (-1.5 * r)),
            }
        }
        "ring" => {
            let (major, minor) = (n[0], n[1]);
            let turn = dice.between(0.0, 360.0);
            let out = crate::recipe::turned(Vec3::X, z, turn);
            match dice.below(6) {
                0 => Solid::new("rod", &[major - minor + by, 4.0 * minor]).at(z * (-2.0 * minor)),
                1 => Solid::new("rod", &[major + minor + by, 4.0 * minor]).at(z * (-2.0 * minor)),
                2 => Solid::new("box", &[3.0 * major, 3.0 * major, 2.0]).at(Vec3::new(
                    -1.5 * major,
                    -1.5 * major,
                    minor + by,
                )),
                3 => Solid::new("ball", &[major - minor + by]),
                4 => Solid::new("ball", &[minor]).at(out * (major + 2.0 * minor + by)),
                _ => Solid::new("ring", &[major + dice.pick(&[0.0, 1.0]) * minor, minor]).at(z * (2.0 * minor + by)),
            }
        }
        _ => match dice.below(5) {
            // End to end with itself.
            0 => first.shifted(z * (height + by)),
            // Sides that lie in each other, a part of the height.
            1 => {
                let side = dice.pick(&[Vec3::X, Vec3::Y]);
                first.shifted(z * (height * dice.pick(&[0.5, 0.25, -0.5])) + side * by)
            }
            // The same but for a hair in one size.
            2 => {
                let mut other = first.clone();
                // The counts of a letter are no sizes.
                let at = if first.kind == "letter" { 7 } else { 7 + dice.below(n.len().min(3)) };
                if other.numbers[at].abs() > 0.1 {
                    other.numbers[at] += by;
                }
                other
            }
            // Something on the top face, or on the cone going on.
            3 if first.kind == "cone" && n[1] > 0.1 => {
                let more = dice.between(2.0, 8.0);
                let slope = (n[1] - n[0]) / n[2];
                let end = if dice.below(2) == 0 { n[1] + slope * more } else { n[1] * 0.5 };
                if end > 0.0 {
                    Solid::new("cone", &[n[1] + by, end, more]).at(z * (height + by * dice.pick(&[0.0, 1.0])))
                } else {
                    Solid::new("rod", &[n[1] + by, more]).at(z * height)
                }
            }
            3 => {
                let (x, y) = (dice.between(-2.0, 2.0), dice.between(-2.0, 2.0));
                on_top(dice, x, y, height + by)
            }
            // Beside a wall.
            _ => {
                let a = dice.between(1.0, 5.0);
                match first.kind.as_str() {
                    "box" => {
                        let y = dice.between(-1.0, 1.0);
                        match dice.below(3) {
                            0 => Solid::new("box", &[a, n[1], n[2]]).at(Vec3::new(n[0] + by, y * by.signum(), 0.0)),
                            1 => Solid::new("rod", &[a, n[2]]).at(Vec3::new(n[0] + a + by, n[1] / 2.0, 0.0)),
                            _ => Solid::new("ball", &[a]).at(Vec3::new(n[0] + a + by, n[1] / 2.0, n[2] / 2.0)),
                        }
                    }
                    "rod" => {
                        let r = n[0];
                        let turn = dice.between(0.0, 360.0);
                        let out = crate::recipe::turned(Vec3::X, z, turn);
                        match dice.below(3) {
                            0 => Solid::new("rod", &[a, n[1]]).at(out * (r + a + by)),
                            1 => Solid::new("rod", &[r * 0.4, n[1]]).at(out * (r * 0.6 + by)),
                            _ => Solid::new("ball", &[a]).at(out * (r + a + by) + z * (n[1] / 2.0)),
                        }
                    }
                    // A ball on the slant face.
                    "cone" => {
                        let slope = (n[1] - n[0]) / height;
                        let (x, r) = (0.5 * height, 0.5 * (n[0] + n[1]));
                        let normal = Vec3::new(1.0, 0.0, -slope) * (1.0 / (1.0 + slope * slope).sqrt());
                        Solid::new("ball", &[a]).at(Vec3::new(r, 0.0, x) + normal * (a + by))
                    }
                    _ => on_top(dice, wide * 0.3, 0.0, height + by),
                }
            }
        },
    };
    let pair = vec![first, second];
    sometimes_turned(dice, pair)
}

/// How far two round solids reach into each other.
fn depth_of(dice: &mut Dice) -> f64 {
    if dice.below(3) == 0 {
        dice.pick(&[1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 0.05])
    } else {
        10f64.powf(dice.between(-7.0, 0.05f64.log10()))
    }
}

/// A unit way across `n`.
fn across(dice: &mut Dice, n: Vec3) -> Vec3 {
    loop {
        if let Some(way) = n.cross(dice.way()).unit() {
            return way;
        }
    }
}

/// A point of the tube of a ring around z, with the normal there.
fn tube(dice: &mut Dice, major: f64, minor: f64, outside: bool) -> (Vec3, Vec3) {
    let around = dice.between(0.0, TAU);
    let in_tube = if outside { dice.between(-1.4, 1.4) } else { dice.between(0.0, TAU) };
    let radial = Vec3::new(around.cos(), around.sin(), 0.0);
    let normal = radial * in_tube.cos() + Vec3::Z * in_tube.sin();
    (radial * major + normal * minor, normal)
}

/// Round solids that hardly reach into each other, in general directions.
fn graze(dice: &mut Dice) -> Vec<Solid> {
    let deep = depth_of(dice);
    let (r, s) = (dice.between(1.0, 8.0), dice.between(1.0, 6.0));
    let major = dice.between(4.0, 9.0);
    let minor = dice.between(0.6, 2.0);
    let pair = match dice.below(8) {
        // Ball and ball, outside, or one poking out of the other.
        0 => {
            let way = dice.way();
            let (big, small) = (r.max(s) + 1.0, r.min(s));
            if dice.below(3) == 0 {
                vec![Solid::new("ball", &[big]), Solid::new("ball", &[small]).at(way * (big - small + deep))]
            } else {
                vec![Solid::new("ball", &[r]), Solid::new("ball", &[s]).at(way * (r + s - deep))]
            }
        }
        // Ball at the side of a rod.
        1 => {
            let out = across(dice, Vec3::Z);
            let high = dice.between(0.2, 0.8) * 12.0;
            let at = Vec3::Z * high + out * (r + s - deep);
            vec![Solid::new("rod", &[r, 12.0]), Solid::new("ball", &[s]).at(at)]
        }
        // Two rods aslant.
        2 => {
            let normal = Vec3::X;
            let angle = dice.between(0.05, 3.09);
            let way = Vec3::new(0.0, angle.sin(), angle.cos());
            let middle = Vec3::Z * 6.0 + normal * (r + s - deep);
            vec![Solid::new("rod", &[r, 12.0]), strut(middle - way * 8.0, middle + way * 8.0, s)]
        }
        // Ring and ball, outside of the tube or in the hole.
        3 => {
            let small = dice.between(0.3, (major - minor - 0.2).max(0.4).min(3.0));
            let (at, normal) = tube(dice, major, minor, false);
            let outer = normal.x * at.x + normal.y * at.y > 0.0;
            let size = if outer { s } else { small };
            vec![Solid::new("ring", &[major, minor]), Solid::new("ball", &[size]).at(at + normal * (size - deep))]
        }
        // Ring and rod beside the tube.
        4 => {
            let (at, normal) = tube(dice, major, minor, true);
            let way = across(dice, normal);
            let size = dice.between(0.3, 2.5);
            let middle = at + normal * (size - deep);
            vec![Solid::new("ring", &[major, minor]), strut(middle - way * 3.0, middle + way * 3.0, size)]
        }
        // Cone and ball at the slant face.
        5 => {
            let (low, high) = (dice.between(1.0, 6.0), if dice.below(3) == 0 { 0.0 } else { dice.between(1.0, 6.0) });
            let tall = dice.between(4.0, 12.0);
            let slope = (high - low) / tall;
            let out = across(dice, Vec3::Z);
            let up = dice.between(0.2, 0.7) * tall;
            let normal = (out - Vec3::Z * slope) * (1.0 / (1.0 + slope * slope).sqrt());
            let at = out * (low + slope * up) + Vec3::Z * up;
            let size = dice.between(0.5, 3.0);
            vec![Solid::new("cone", &[low, high, tall]), Solid::new("ball", &[size]).at(at + normal * (size - deep))]
        }
        // A rod that leans into the top face of a plate with its end circle, or along its side.
        6 => {
            let angle = if dice.below(5) == 0 { 90.0 } else { dice.between(1.0, 89.0f64) };
            let low = s * angle.to_radians().sin();
            let base = Vec3::Z * (low - deep);
            let rod = Solid::new("rod", &[s, 8.0]).around(Vec3::Y, angle).at(base);
            vec![Solid::new("box", &[30.0, 30.0, 5.0]).at(Vec3::new(-15.0, -15.0, -5.0)), rod]
        }
        // A ring aslant that hardly reaches into a plate.
        _ => {
            let angle = dice.between(0.5, 89.5f64);
            let low = major * angle.to_radians().sin() + minor;
            let ring = Solid::new("ring", &[major, minor]).around(Vec3::X, angle).at(Vec3::Z * (low - deep));
            vec![Solid::new("box", &[30.0, 30.0, 5.0]).at(Vec3::new(-15.0, -15.0, -5.0)), ring]
        }
    };
    let (axis, angle) = (dice.way(), dice.between(1.0, 359.0));
    pair.iter().map(|solid| solid.carried(axis, angle)).collect()
}

/// A rod or cone of the given base radius that stands on, ends at or passes a circle in the plane z = `z`.
fn at_circle(dice: &mut Dice, radius: f64, z: f64) -> Solid {
    let long = dice.between(2.0, 8.0);
    let other = dice.pick(&[0.0, 0.5, 1.0, 1.6]) * radius;
    match dice.below(4) {
        0 => Solid::new("rod", &[radius, long]).at(Vec3::Z * z),
        1 => Solid::new("rod", &[radius, long]).at(Vec3::Z * (z - long)),
        2 => Solid::new("cone", &[radius, other, long]).at(Vec3::Z * z),
        _ => Solid::new("cone", &[other, radius, long]).at(Vec3::Z * (z - long)),
    }
}

/// End circles that lie exactly on a ball, a ring or another cone.
fn rims(dice: &mut Dice) -> Vec<Solid> {
    let solids = match dice.below(5) {
        // On a ball.
        0 => {
            let (big, radius) = if dice.below(2) == 0 {
                (5.0, dice.pick(&[3.0, 4.0]))
            } else {
                let big = dice.between(2.0, 9.0);
                (big, big * dice.between(0.1, 0.98))
            };
            let z = (big * big - radius * radius).sqrt() * dice.pick(&[1.0, -1.0]);
            vec![Solid::new("ball", &[big]), at_circle(dice, radius, z)]
        }
        // On a ring.
        1 => {
            let major = dice.between(4.0, 9.0);
            let minor = dice.between(0.5, 2.5);
            let angle = match dice.below(3) {
                0 => dice.pick(&[0.0, 90.0, 180.0, 270.0f64]).to_radians(),
                _ => dice.between(0.0, TAU),
            };
            let (radius, z) = (major + minor * angle.cos(), minor * angle.sin());
            vec![Solid::new("ring", &[major, minor]), at_circle(dice, radius, z)]
        }
        // On another cone.
        2 => {
            let (low, high) = (dice.between(2.0, 8.0), dice.pick(&[0.0, 1.0, 2.5, 9.0]));
            let tall = dice.between(4.0, 12.0);
            let z = tall * dice.pick(&[0.25, 0.5, 0.75, 1.0]);
            let radius = low + (high - low) * z / tall;
            let second = if radius > 0.05 { at_circle(dice, radius, z) } else { at_circle(dice, low, 0.0) };
            vec![Solid::new("cone", &[low, high, tall]), second]
        }
        // A joined pawn: foot, a cone on it, one that goes on, and a ball whose skin holds the last circle.
        _ => {
            let base = dice.between(3.0, 8.0);
            let foot = dice.between(1.0, 4.0);
            let (mid, neck) = (base * dice.between(0.35, 0.8), base * dice.between(0.15, 0.34));
            let (one, two) = (dice.between(2.0, 6.0), dice.between(2.0, 6.0));
            let next = if dice.below(2) == 0 { mid - (base - mid) / one * two } else { neck };
            let next = if next > 0.2 { next } else { neck };
            let head = next * dice.between(1.1, 2.2);
            let top = foot + one + two;
            let z = top + (head * head - next * next).sqrt() * dice.pick(&[1.0, -1.0]);
            let mut all = vec![
                Solid::new("rod", &[base, foot]),
                Solid::new("cone", &[base, mid, one]).at(Vec3::Z * foot),
                Solid::new("cone", &[mid, next, two]).at(Vec3::Z * (foot + one)),
                Solid::new("ball", &[head]).at(Vec3::Z * z),
            ];
            if dice.below(3) == 0 {
                all.remove(0);
            }
            all
        }
    };
    sometimes_turned(dice, solids)
}

/// Pull points of an open curve that runs along x with waves of up to 2 mm.
fn waves(dice: &mut Dice) -> Vec<[f64; 2]> {
    let count = 4 + dice.below(5);
    (0..count).map(|i| [2.0 * i as f64, dice.between(-2.0, 2.0)]).collect()
}

/// A strip between the curve from `from` to `to` and the line y = `side`.
fn strip(pull: &[[f64; 2]], from: f64, to: f64, side: f64, height: f64) -> Solid {
    let curve = open(pull);
    let mut sizes = vec![height, pull.len() as f64, from, to];
    sizes.extend(pull.iter().flatten());
    sizes.extend([curve.point(to).x, side, curve.point(from).x, side]);
    Solid::new("strip", &sizes)
}

/// Neighbours whose sides lie along the same spline or arc.
fn strips(dice: &mut Dice) -> Vec<Solid> {
    let by = if dice.below(4) == 0 { miss(dice) } else { 0.0 };
    let tall = dice.between(2.0, 6.0);
    let other = if dice.below(2) == 0 { tall } else { tall * dice.pick(&[0.5, 2.0]) };
    let lift = if dice.below(3) == 0 { Vec3::Z * (tall * dice.pick(&[0.5, -0.5, 1.0])) } else { Vec3::ZERO };
    let solids = if dice.below(2) == 0 {
        let pull = waves(dice);
        let spans = (pull.len() - 3) as f64;
        let low = -dice.between(3.0, 6.0);
        let high = -low;
        let some = |dice: &mut Dice| {
            if dice.below(2) == 0 { dice.between(0.15, 0.85) * spans } else { (spans / 2.0).floor().max(0.5) }
        };
        match dice.below(4) {
            // Side by side.
            0 => vec![
                strip(&pull, 0.0, spans, low, tall),
                strip(&pull, 0.0, spans, high, other).shifted(lift + Vec3::Y * by),
            ],
            // Overlapping along the curve.
            1 => {
                let (a, b) = (some(dice), some(dice));
                let (from, to) = (a.min(b) * 0.7, a.max(b).max(0.4 * spans));
                vec![
                    strip(&pull, 0.0, to, low, tall),
                    strip(&pull, from, spans, low * dice.pick(&[1.0, 0.7]), other).shifted(lift + Vec3::Y * by),
                ]
            }
            // End to end.
            2 => {
                let mid = some(dice);
                vec![
                    strip(&pull, 0.0, mid, low, tall),
                    strip(&pull, mid, spans, low, other).shifted(lift + Vec3::X * by),
                ]
            }
            // All three.
            _ => {
                let mid = some(dice);
                vec![
                    strip(&pull, 0.0, mid, low, tall),
                    strip(&pull, mid, spans, low, tall).shifted(Vec3::X * by),
                    strip(&pull, 0.0, spans, high, other).shifted(lift),
                ]
            }
        }
    } else {
        let r = dice.between(2.0, 6.0);
        let mid = r + dice.between(1.0, 4.0);
        let outer = mid + dice.between(1.0, 4.0);
        let a = dice.pick(&[0.0, 30.0, 17.0, -45.0]);
        let b = a + dice.between(30.0, 110.0);
        let c = b + dice.between(20.0, 110.0);
        let sector = |r: f64, outer: f64, from: f64, to: f64, h: f64| Solid::new("sector", &[h, r, outer, from, to]);
        match dice.below(4) {
            // Side by side along the arc.
            0 => vec![sector(r, mid, a, c, tall), sector(mid + by, outer, a, b, other).shifted(lift)],
            // Overlapping.
            1 => vec![sector(r, mid, a, b + 15.0, tall), sector(r, mid, a + 15.0, c, other).shifted(lift)],
            // End to end.
            2 => vec![sector(r, mid, a, b, tall), sector(r, mid, b + by.to_degrees(), c, other).shifted(lift)],
            // Overlapping radii, with the same outer or inner arc.
            _ => vec![
                sector(r, outer, a, b, tall),
                sector(mid, outer + by, a, c, other).shifted(lift),
                sector(r, mid, b, c, tall),
            ],
        }
    };
    sometimes_turned(dice, solids)
}

/// Struts and balls of one radius that meet in points, as in a cell of a lattice.
fn frame(dice: &mut Dice) -> Vec<Solid> {
    let long = dice.pick(&[6.0, 8.0, 10.0]);
    let r = dice.pick(&[0.5, 1.0, 1.5]);
    let half = long / 2.0;
    let mut nodes: Vec<Vec3> = Vec::new();
    for i in 0..8 {
        let at = |bit: usize| if i >> bit & 1 == 1 { long } else { 0.0 };
        nodes.push(Vec3::new(at(0), at(1), at(2)));
    }
    nodes.push(Vec3::new(half, half, half));
    for axis in 0..3 {
        for end in [0.0, long] {
            let mut at = [half; 3];
            at[axis] = end;
            nodes.push(Vec3::new(at[0], at[1], at[2]));
        }
    }
    let count = 3 + dice.below(8);
    let mut used = vec![dice.below(nodes.len())];
    let mut struts: Vec<(usize, usize)> = Vec::new();
    let mut balls: Vec<usize> = Vec::new();
    let mut all = Vec::new();
    while all.len() < count {
        if dice.below(5) == 0 {
            let at = used[dice.below(used.len())];
            if !balls.contains(&at) {
                balls.push(at);
                all.push(Solid::new("ball", &[r]).at(nodes[at]));
                continue;
            }
        }
        let from = used[dice.below(used.len())];
        let to = dice.below(nodes.len());
        let pair = (from.min(to), from.max(to));
        if from == to || struts.contains(&pair) || (nodes[from] - nodes[to]).length() > 1.01 * long * 2f64.sqrt() {
            continue;
        }
        struts.push(pair);
        if !used.contains(&to) {
            used.push(to);
        }
        all.push(strut(nodes[from], nodes[to], r));
    }
    sometimes_turned(dice, all)
}

/// Planes that differ by an angle between 1e-9 and 1e-3 rad.
fn leaning(dice: &mut Dice) -> Vec<Solid> {
    let angle: f64 = if dice.below(2) == 0 {
        10f64.powf(dice.between(-9.0, -3.0))
    } else {
        dice.pick(&[1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9])
    };
    let degrees = angle.to_degrees() * dice.pick(&[1.0, -1.0]);
    let base = Solid::new("box", &[10.0, 8.0, 5.0]);
    let solids = match dice.below(5) {
        // A box on the top face, leaning about its edge.
        0 => {
            let axis = dice.pick(&[Vec3::X, Vec3::Y]);
            vec![base, Solid::new("box", &[6.0, 4.0, 3.0]).around(axis, degrees).at(Vec3::new(2.0, 2.0, 5.0))]
        }
        // Side by side, the sides aslant to each other.
        1 => {
            let axis = dice.pick(&[Vec3::Z, Vec3::Y]);
            vec![base, Solid::new("box", &[6.0, 8.0, 5.0]).around(axis, degrees).at(Vec3::new(10.0, 0.0, 0.0))]
        }
        // Overlapping, the top faces nearly in one plane.
        2 => {
            let at = Vec3::new(dice.pick(&[3.0, 5.0]), dice.pick(&[0.0, 2.0]), dice.pick(&[0.0, 1.0]));
            let high = 5.0 - at.z;
            let axis = dice.pick(&[Vec3::X, Vec3::Y, Vec3::Z]);
            vec![base, Solid::new("box", &[10.0, 8.0, high]).around(axis, degrees).at(at)]
        }
        // A prism whose two neighbouring sides are nearly one plane, against a box on that side.
        3 => {
            let out = 5.0 * angle * dice.pick(&[1.0, -1.0]);
            let sizes = [4.0, 0.0, 0.0, 5.0, -out, 10.0, 0.0, 10.0, 8.0, 0.0, 8.0];
            let prism = Solid::new("prism", &sizes);
            let other = dice.pick(&[0.0, 1.0]);
            let below = Solid::new("box", &[10.0, 3.0, 4.0]).at(Vec3::new(other, -3.0, dice.pick(&[0.0, 2.0])));
            vec![prism, below]
        }
        // Two of those prisms, one mirrored.
        _ => {
            let out = 5.0 * angle;
            let first = Solid::new("prism", &[4.0, 0.0, 0.0, 5.0, -out, 10.0, 0.0, 10.0, 8.0, 0.0, 8.0]);
            let turn = dice.pick(&[1.0, -1.0]);
            let second = Solid::new("prism", &[4.0, 0.0, -8.0, 10.0, -8.0, 10.0, 0.0, 5.0, turn * out, 0.0, 0.0]);
            vec![first, second.at(Vec3::Z * dice.pick(&[0.0, 2.0, -1.0]))]
        }
    };
    sometimes_turned(dice, solids)
}
