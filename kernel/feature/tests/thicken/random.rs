// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sheets as they come, from fixed seeds: each becomes a solid with the right volume at the right distance, or is refused
//! because it bends more tightly than it is to be thick.

use crate::inputs::{Sheet, at, flat, football, line, sewn, whole};
use crate::measured::{Folded, curvatures, from_areas, near, sides, sum, thick};
use crate::speed::{cushions, joined};
use body::faces::Piece;
use feature::surface::{Cutter, Keep, trim};
use geom::patches::{Pairing, ruled};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{PI, TAU};
use std::time::Duration;

/// Numbers that look like chance and are the same every time (splitmix64).
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn from(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn count(&mut self, low: usize, high: usize) -> usize {
        low + (self.next() * (high - low + 1) as f64) as usize
    }
}

const KINDS: [&str; 10] =
    ["saddle", "wave", "dome", "strip", "oval", "polyhedron", "ruled", "panel", "cushions", "holed"];

/// What is made thick, and what tells whether it is right.
enum Shape {
    /// All of a spline surface.
    Whole(SplineSurface),
    /// What lies inside of an oval in its parameters: the middle and the two half axes.
    Oval(SplineSurface, [f64; 4]),
    /// All but what lies inside of such an oval.
    Holed(SplineSurface, [f64; 4]),
    Folded(Sheet),
    /// Parts of one surface that go on into each other.
    Panel(Vec<SplineSurface>),
    /// Bent faces with sharp grooves between them.
    Cushions(Sheet),
}

/// A place on a sheet over a rectangle, from u and v between -1 and 1.
fn heights(high: &dyn Fn(f64, f64) -> f64, [long, wide]: [f64; 2]) -> SplineSurface {
    let place = |u: f64, v: f64| at(long * u, wide * v, high(u, v));
    SplineSurface::near_function((-1.0, 1.0), (-1.0, 1.0), [4, 4], place).expect("a surface")
}

fn free(chance: &mut Chance, kind: &str) -> SplineSurface {
    let size = [chance.from(6.0, 60.0), chance.from(6.0, 60.0)];
    let small = size[0].min(size[1]);
    match kind {
        "wave" => {
            let (deep, turns) = (small * chance.from(0.02, 0.12), chance.from(1.0, 3.0));
            let (lean, start) = (chance.from(-0.5, 0.5), chance.from(0.0, TAU));
            heights(&|u, v| deep * (PI * turns * (u + lean * v) + start).sin(), size)
        }
        "dome" => {
            let (high, a, b) = (small * chance.from(0.1, 0.6), chance.from(0.3, 1.1), chance.from(0.3, 1.1));
            heights(&|u, v| high * (a * u).cos() * (b * v).cos(), size)
        }
        _ => {
            let (a, b, c) = (chance.from(0.1, 0.5), -chance.from(0.1, 0.5), chance.from(-0.3, 0.3));
            let (d, e) = (chance.from(-0.1, 0.1), chance.from(-0.1, 0.1));
            heights(&|u, v| small * (a * u * u + b * v * v + c * u * v + d * u * u * u + e * v * v * u), size)
        }
    }
}

/// A tub with leaning walls, its floor a polygon with some of the corners of a circle, or a football with openings.
fn folded(chance: &mut Chance) -> Sheet {
    if chance.next() < 0.5 {
        let mut faces = football(chance.from(25.0, 60.0));
        for _ in 0..chance.count(1, 6) {
            faces.swap_remove(chance.count(0, faces.len() - 1));
        }
        return sewn(&faces.iter().map(|corners| flat(corners)).collect::<Vec<_>>());
    }
    let count = chance.count(3, 7);
    let (radius, high) = (chance.from(40.0, 90.0), chance.from(20.0, 60.0));
    let part = TAU / count as f64;
    let angles: Vec<f64> = (0..count).map(|i| part * (i as f64 + chance.from(-0.2, 0.2))).collect();
    let low: Vec<Vec3> = angles.iter().map(|a| at(radius * a.cos(), radius * a.sin(), 0.0)).collect();
    // Each wall leans by itself; the borders at the top are cut by a slanted plane
    let leans: Vec<f64> = (0..count).map(|_| chance.from(-0.2, 0.7)).collect();
    let tilt = [chance.from(-0.2, 0.2), chance.from(-0.2, 0.2)];
    let out = |i: usize| (low[(i + 1) % count] - low[i]).cross(Vec3::Z).unit().expect("a side");
    let up: Vec<Vec3> = (0..count)
        .map(|i| {
            let before = (i + count - 1) % count;
            let (m, n) = (out(before) - Vec3::Z * leans[before], out(i) - Vec3::Z * leans[i]);
            // The line in which both walls meet, up to the plane
            let way = m.cross(n);
            let way = way / way.z;
            let slope = tilt[0] * way.x + tilt[1] * way.y;
            low[i] + way * ((high + tilt[0] * low[i].x + tilt[1] * low[i].y) / (1.0 - slope))
        })
        .collect();
    // Walls that lean inwards may meet below the plane: that is no tub, and another one is drawn
    if (0..count).any(|i| (up[(i + 1) % count] - up[i]).dot(low[(i + 1) % count] - low[i]) <= 0.0) {
        return folded(chance);
    }
    let mut faces = vec![flat(&low)];
    let open = chance.count(0, count);
    for i in (0..count).filter(|i| *i != open) {
        let next = (i + 1) % count;
        faces.push(flat(&[low[next], low[i], up[i], up[next]]));
    }
    sewn(&faces)
}

fn made(chance: &mut Chance, kind: &str) -> Shape {
    match kind {
        "strip" => {
            let net = free(chance, "saddle");
            let from = chance.from(-0.9, 0.8);
            Shape::Whole(net.piece((-1.0, 1.0), (from, from + chance.from(0.02, 0.1))))
        }
        "oval" | "holed" => {
            let is_hole = kind == "holed";
            let kind = KINDS[chance.count(0, 2)];
            let half = [chance.from(0.2, 0.6), chance.from(0.2, 0.6)];
            let middle = [chance.from(-0.3, 0.3), chance.from(-0.3, 0.3)];
            let (net, oval) = (free(chance, kind), [middle[0], middle[1], half[0], half[1]]);
            if is_hole { Shape::Holed(net, oval) } else { Shape::Oval(net, oval) }
        }
        "polyhedron" => Shape::Folded(folded(chance)),
        "panel" => {
            let kind = KINDS[chance.count(0, 2)];
            let net = free(chance, kind);
            let mut stops = |count: usize| -> Vec<f64> {
                let step = 2.0 / count as f64;
                let inner =
                    |i: usize| -1.0 + step * (i as f64 + if i % count == 0 { 0.0 } else { 0.3 * chance.next() });
                (0..=count).map(inner).collect()
            };
            let (u, v) = (stops(3), stops(2));
            let row = |v: &[f64]| u.windows(2).map(|u| net.piece((u[0], u[1]), (v[0], v[1]))).collect::<Vec<_>>();
            Shape::Panel(v.windows(2).flat_map(row).collect())
        }
        "cushions" => {
            let (count, wide, high) = (chance.count(2, 4), chance.from(40.0, 90.0), chance.from(0.15, 0.3));
            let share = chance.from(0.2, 0.8);
            let bumps: Vec<f64> = (0..64).map(|_| chance.from(-0.05, 0.05) * wide).collect();
            Shape::Cushions(joined(&cushions(count, wide, high * wide, share, &|i, j| bumps[4 * i + j])))
        }
        "ruled" => {
            let mut row = |y: f64| {
                let high = chance.from(5.0, 25.0);
                let wide = chance.from(20.0, 50.0);
                let bow = |s: f64| at(wide * s, y, high * (1.0 - s * s) + chance.from(-1.0, 1.0));
                let places: Vec<Vec3> = [-1.0, -0.6, 0.0, 0.6, 1.0].map(bow).to_vec();
                let curve = Spline::through(&places, None, None).expect("a border");
                let (start, end) = curve.domain();
                Segment { curve: Curve::Spline(curve.into()), start, end }
            };
            let (one, two) = (row(0.0), row(60.0));
            Shape::Whole(ruled(&one, &two, Pairing::Parameter).expect("a ruled surface"))
        }
        kind => Shape::Whole(free(chance, kind)),
    }
}

/// The surface and the places over which its layer is added up: u and v with the size of their piece.
fn places(shape: &Shape, each: &mut dyn FnMut(&SplineSurface, f64, f64, f64)) {
    let steps = |knots: &[f64]| {
        let mut stops = knots.to_vec();
        stops.dedup();
        stops
    };
    match shape {
        Shape::Whole(net) => {
            for u in steps(&net.knots_u).windows(2) {
                for v in steps(&net.knots_v).windows(2) {
                    for k in 0..4 {
                        let part = |step: &[f64], i: usize| step[0] + (step[1] - step[0]) * i as f64 / 2.0;
                        let (i, j) = (k % 2, k / 2);
                        gauss([part(u, i), part(u, i + 1)], &mut |u, wide| {
                            gauss([part(v, j), part(v, j + 1)], &mut |v, high| each(net, u, v, wide * high));
                        });
                    }
                }
            }
        }
        Shape::Oval(net, [x, y, a, b]) => {
            // Around the middle a sum over equal steps is as good as any
            for i in 0..400 {
                let angle = TAU * f64::from(i) / 400.0;
                for ring in 0..16 {
                    let ring = f64::from(ring) / 16.0;
                    gauss([ring, ring + 1.0 / 16.0], &mut |r, size| {
                        let (sin, cos) = angle.sin_cos();
                        each(net, x + a * r * cos, y + b * r * sin, a * b * r * size * TAU / 400.0);
                    });
                }
            }
        }
        Shape::Holed(net, oval) => {
            places(&Shape::Whole(net.clone()), each);
            places(&Shape::Oval(net.clone(), *oval), &mut |net, u, v, size| each(net, u, v, -size));
        }
        Shape::Panel(nets) => nets.iter().for_each(|net| places(&Shape::Whole(net.clone()), each)),
        Shape::Cushions(_) | Shape::Folded(_) => {}
    }
}

fn gauss([from, to]: [f64; 2], each: &mut dyn FnMut(f64, f64)) {
    let middle = (from + to) / 2.0;
    // `sum` asks for the function at its places; the weights are what it makes of functions that are 1 at one of them
    let mut all = Vec::new();
    sum(from, to, &mut |t| {
        all.push(t);
        0.0
    });
    for (i, t) in all.iter().enumerate() {
        let mut k = 0;
        let weight = sum(from, to, &mut |_| {
            k += 1;
            if k == i + 1 { 1.0 } else { 0.0 }
        });
        each(*t, weight);
    }
    debug_assert!(all.iter().all(|t| (t - middle).abs() < (to - from).abs()));
}

fn sheet(shape: &Shape) -> Sheet {
    match shape {
        Shape::Whole(net) => whole(net),
        Shape::Oval(net, [x, y, a, b]) | Shape::Holed(net, [x, y, a, b]) => {
            let (major, minor, x_axis) = if a >= b { (*a, *b, Vec3::X) } else { (*b, *a, Vec3::Y) };
            let frame = Frame::new(at(*x, *y, 0.0), Vec3::Z, x_axis).expect("a frame");
            let side = Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU };
            let side = vec![side];
            let corners = [at(-1.0, -1.0, 0.0), at(1.0, -1.0, 0.0), at(1.0, 1.0, 0.0), at(-1.0, 1.0, 0.0)];
            let all: Vec<Segment> = (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect();
            let is_oval = matches!(shape, Shape::Oval(..));
            let (outline, holes) = if is_oval { (side, Vec::new()) } else { (all, vec![side]) };
            sewn(&[Piece::outlined(Surface::Spline(net.clone().into()), &outline, &holes).expect("a piece")])
        }
        Shape::Panel(nets) => joined(nets),
        Shape::Folded(sheet) | Shape::Cushions(sheet) => sheet.clone(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Made and right.
    Made,
    /// It bends more tightly than it is to be thick.
    Refused,
    /// Four faces met in one corner. Moved they need two with a new edge between them, which is not written yet.
    Apart,
}

/// One of them, with the time that it took. Otherwise what is wrong.
fn trial(kind: &str, seed: u64) -> Result<(End, Duration), String> {
    let mut chance = Chance(seed);
    let shape = made(&mut chance, kind);
    let thickness = chance.from(0.3, 5.0) * if chance.next() < 0.5 { 1.0 } else { -1.0 };
    let symmetric = chance.next() < 0.3;
    let [low, high] = sides(thickness, symmetric);
    // The volume after Steiner, and by how much the tightest bend is used up
    let (mut volume, mut used) = (0.0, f64::NEG_INFINITY);
    let layer = |s: f64, [mean, product]: [f64; 2]| s - mean * s * s + product * s * s * s / 3.0;
    places(&shape, &mut |net, u, v, piece| {
        let [size, mean, product] = curvatures(&net.derivatives(u, v));
        volume += piece * size * (layer(high, [mean, product]) - layer(low, [mean, product]));
        let root = (mean * mean - product).max(0.0).sqrt();
        used = used.max(high * (mean + root)).max(low * (mean - root));
    });
    if let Shape::Folded((shapes, body)) = &shape {
        volume = Folded::new(shapes, body).between([low, high]);
    }
    let (shapes, body) = sheet(&shape);
    let start = std::time::Instant::now();
    let solid = match thick(&shapes, &body, thickness, symmetric) {
        Err(error) if used > 0.98 => {
            let told = error.fault == Fault::Refused && error.text.contains("radius") && error.text.contains("near");
            return if told {
                Ok((End::Refused, start.elapsed()))
            } else {
                Err(format!("refused, but why? {}", error.text))
            };
        }
        Err(error) if matches!(shape, Shape::Cushions(_)) && error.text.contains("at a corner") => {
            let told = error.fault == Fault::Missing && error.text.contains("falls apart");
            return if told { Ok((End::Apart, start.elapsed())) } else { Err(error.text) };
        }
        Err(error) => return Err(format!("refused at {used:.2} of the bend: {}", error.text)),
        Ok(_) if used > 1.0 => return Err(format!("made at {used:.2} of the bend")),
        Ok(solid) => solid,
    };
    let mut limit = 2e-6;
    if let Shape::Cushions((shapes, body)) = &shape {
        // The rims are straight from skin to skin, but the borders of the copies between them bow aside. What is
        // between both grows with the third power of the thickness: 0.0016, 0.013, 0.10 and 0.93 mm³ of the largest
        // panel at 0.5, 1, 2 and 4 mm
        limit += 0.02 * low.abs().max(high).powi(3) / volume;
        volume = from_areas(shapes, body, [low, high]);
    }
    if (solid.volume / volume - 1.0).abs() > limit {
        return Err(format!("{} mm³ instead of {volume}", solid.volume));
    }
    if let Shape::Whole(net) | Shape::Oval(net, _) | Shape::Holed(net, _) = &shape {
        let finder = net.finder();
        let points = &solid.body.mesh.points;
        for p in points.iter().step_by(points.len() / 300 + 1) {
            let away = finder.nearest(*p).distance;
            if away < low - 3e-6 || away > high + 3e-6 {
                return Err(format!("{away} mm away at {p:?}, between {low} and {high}"));
            }
        }
    }
    Ok((End::Made, solid.took))
}

/// So many of each kind, or of the one in the variable `TRIALS_KIND`, each in a program part of its own, so that one that panics is counted, too.
fn trials(count: u64) {
    let (mut ends, mut wrong, mut slowest) = ([0; 3], Vec::new(), Duration::ZERO);
    let told = |[made, refused, apart]: [usize; 3], wrong: usize| {
        format!(
            "{made} made and right, {refused} rightly refused, {apart} with a corner that falls apart, {wrong} wrong"
        )
    };
    let chosen = std::env::var("TRIALS_KIND").unwrap_or_default();
    for kind in KINDS.into_iter().filter(|kind| chosen.is_empty() || *kind == chosen) {
        let before = (ends, wrong.len());
        for seed in 0..count {
            println!("{kind} {seed}");
            let (tell, hear) = std::sync::mpsc::channel();
            std::thread::spawn(move || tell.send(trial(kind, seed)));
            match hear.recv_timeout(Duration::from_secs(60)) {
                Ok(Ok((end, took))) => {
                    ends[end as usize] += 1;
                    slowest = slowest.max(took);
                }
                Ok(Err(why)) => wrong.push(format!("{kind} {seed}: {why}")),
                Err(why) => wrong.push(format!("{kind} {seed}: no answer within a minute, or a panic ({why})")),
            }
        }
        let new = [0, 1, 2].map(|i| ends[i] - before.0[i]);
        eprintln!("SHEETS {kind}: {}", told(new, wrong.len() - before.1));
    }
    for line in &wrong {
        eprintln!("WRONG {line}");
    }
    eprintln!("SHEETS all: {}, slowest {slowest:.1?}", told(ends, wrong.len()));
    assert!(wrong.is_empty(), "{} sheets are wrong", wrong.len());
}

#[test]
fn a_dozen_of_each_kind() {
    trials(12);
}

#[test]
#[ignore = "takes about seven minutes"]
fn a_hundred_of_each_kind() {
    trials(100);
}

/// A bowl over a square, through which an oval was cut from above: over the plane it is known where the hole lies.
#[test]
fn a_bowl_with_a_hole_cut_into_it() {
    let net = heights(&|u, v| -4.0 * (u * u + v * v), [20.0, 20.0]);
    let (mut shapes, body) = whole(&net);
    let frame = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X).expect("a frame");
    let side = Segment { curve: Curve::Ellipse { frame, major: 8.0, minor: 4.0 }, start: 0.0, end: TAU };
    let chains = [vec![(0, side)]];
    let cutter = Cutter::Sketch { place: &Frame::WORLD, chains: &chains };
    let holed = trim(&mut shapes, &body, &[cutter], &Keep::Front).expect("a sheet with a hole");
    for t in [1.0f64, -1.0] {
        let mut volume = 0.0;
        places(&Shape::Holed(net.clone(), [0.0, 0.0, 0.4, 0.2]), &mut |net, u, v, piece| {
            let [size, mean, product] = curvatures(&net.derivatives(u, v));
            volume += piece * size * (t.abs() - mean * t * t.abs() + product * t.abs().powi(3) / 3.0);
        });
        near(thick(&shapes, &holed, t, false).expect("a thick bowl").volume, volume, 1e-6);
    }
}
