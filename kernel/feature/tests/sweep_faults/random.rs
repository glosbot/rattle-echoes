// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random paths and outlines from fixed seeds. The expected volume is the area of the outline times the length of the
//! path of its centre (Pappus). Whether a path is wide enough for its outline is decided here, by its bends and by how
//! near it comes to itself: such a path must never be refused.

use super::inputs::*;
use super::shapes::{arc, line, ring};
use feature::{PathCorners, Sweep, Ways, pipe, sweep};
use geom::Segment;
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// Numbers that are the same everywhere (Steele, Lea and Flood, SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn way(&mut self) -> Vec3 {
        let z = self.within(-1.0, 1.0);
        let angle = self.within(0.0, TAU);
        let flat = (1.0 - z * z).sqrt();
        v(flat * angle.cos(), flat * angle.sin(), z)
    }
}

/// How wide an outline can be around a path: the narrowest bend, and half of the way to another part of the path.
fn room(path: &[Segment], closed: bool) -> f64 {
    let mut places: Vec<(Vec3, f64)> = Vec::new();
    let mut narrowest = f64::INFINITY;
    let mut gone = 0.0;
    for piece in path {
        for i in 0..400 {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / 400.0;
            let [p, d, dd] = piece.curve.derivatives(t);
            let bend = d.cross(dd).length() / d.length().powi(3);
            narrowest = narrowest.min(1.0 / bend);
            if let Some((last, _)) = places.last() {
                gone += (p - *last).length();
            }
            places.push((p, gone));
        }
    }
    let mut near = f64::INFINITY;
    for (i, (p, at)) in places.iter().enumerate() {
        for (q, other) in &places[i + 1..] {
            let along = if closed { (other - at).min(gone - (other - at)) } else { other - at };
            // On a bend no narrower than r two places r * PI apart along it are 2 r apart
            let straight = (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z);
            if along > PI * narrowest.min(straight) {
                near = near.min(straight / 2.0);
            }
        }
    }
    narrowest.min(near)
}

/// An outline around the origin whose centre is the origin, its area, and how far it reaches.
fn outline(dice: &mut Dice, reach: f64) -> (Vec<Border>, f64) {
    match (dice.next() * 4.0) as u32 {
        0 => (vec![circle(reach)], PI * reach * reach),
        1 => {
            let hole = reach * dice.within(0.3, 0.8);
            (vec![circle(reach), ring(&[1.0, hole, 0.0, 0.0], true)], PI * (reach * reach - hole * hole))
        }
        2 => (vec![square(reach * 2f64.sqrt())], 2.0 * reach * reach),
        _ => {
            let count = 3 + (dice.next() * 6.0) as usize;
            let (half, corners) = (PI / count as f64, count as f64);
            let points: Vec<Vec3> = (0..count).map(|i| turned(v(reach, 0.0, 0.0), 2.0 * half * i as f64)).collect();
            let border = (0..count).map(|i| (i as u32, line(points[i], points[(i + 1) % count]))).collect();
            (vec![border], corners * reach * reach * half.sin() * half.cos())
        }
    }
}

fn check(name: &str, made: &Made, volume: f64) {
    let off = (made.measure.volume - volume).abs();
    assert!(off <= 1e-6 * volume + 2e-6 * made.measure.area, "{name}: volume {} for {volume}", made.measure.volume);
    assert!(made.seconds[0] + made.seconds[1] < 20.0, "{name}: {:?} seconds", made.seconds);
    let step = made.body.mesh.triangles.len().div_ceil(300);
    for (triangle, surface) in made.body.mesh.triangles.iter().zip(&made.body.mesh.surfaces).step_by(step) {
        let [a, b, c] = triangle.map(|i| made.body.mesh.points[i as usize]);
        for q in [(a + b + c) / 3.0, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0] {
            let off = made.shapes.surfaces[*surface as usize].nearest(q).distance.abs();
            assert!(off <= 0.00205, "{name}: a facet is {off} mm from its surface");
        }
    }
}

/// Sweeps outlines along a path that has enough room for them.
fn along(dice: &mut Dice, name: &str, path: &[Segment], closed: bool) {
    let reach = (room(path, closed) * dice.within(0.2, 0.75)).min(4.0);
    if reach < 0.05 {
        println!("{name}: no room");
        return;
    }
    let (borders, area) = outline(dice, reach);
    let made = swept(name, &plain(across(&path[0]), &borders, path));
    check(name, &made, area * length(path));
}

#[test]
fn open_splines() {
    let mut dice = Dice(1);
    for case in 0..24 {
        let mut points = vec![Vec3::ZERO];
        let mut way = dice.way();
        for _ in 0..3 + (dice.next() * 6.0) as usize {
            way = (way + dice.way() * 0.8).unit().expect("a direction");
            let last = points[points.len() - 1];
            points.push(last + way * dice.within(6.0, 14.0));
        }
        along(&mut dice, &format!("open spline {case}"), &[through(&points, false)], false);
    }
}

#[test]
fn closed_splines() {
    let mut dice = Dice(2);
    for case in 0..24 {
        let count = 5 + (dice.next() * 8.0) as usize;
        let (wide, high) = (dice.within(15.0, 40.0), dice.within(0.0, 8.0));
        let points: Vec<Vec3> = (0..count)
            .map(|i| {
                let out = wide * dice.within(0.85, 1.15);
                turned(v(out, 0.0, high * dice.within(-1.0, 1.0)), TAU * i as f64 / count as f64)
            })
            .collect();
        along(&mut dice, &format!("closed spline {case}"), &[through(&points, true)], true);
    }
}

#[test]
fn helices() {
    let mut dice = Dice(3);
    for case in 0..16 {
        let (radius, turns) = (dice.within(4.0, 30.0), dice.within(0.4, 4.0));
        let path = [helix(radius, radius * dice.within(0.3, 2.0), turns)];
        along(&mut dice, &format!("helix {case}"), &path, false);
    }
}

/// Lines and arcs without corners, all bends in planes of their own.
#[test]
fn lines_and_arcs() {
    let mut dice = Dice(4);
    for case in 0..24 {
        let (mut here, mut way) = (Vec3::ZERO, dice.way());
        let mut path = Vec::new();
        for _ in 0..1 + (dice.next() * 4.0) as usize {
            let end = here + way * dice.within(8.0, 25.0);
            path.push(line(here, end));
            here = end;
            let side = way.cross(dice.way()).unit().expect("a direction");
            let (radius, angle) = (dice.within(6.0, 15.0), dice.within(0.3, 2.2));
            let at = |angle: f64| here + way * (radius * angle.sin()) + side * (radius * (1.0 - angle.cos()));
            path.push(arc(here, at(angle / 2.0), at(angle)));
            here = at(angle);
            way = way * angle.cos() + side * angle.sin();
        }
        path.push(line(here, here + way * dice.within(5.0, 20.0)));
        along(&mut dice, &format!("lines and arcs {case}"), &path, false);
    }
}

/// Straight pieces with corners. A centre that lies on the path makes the volume exact in every corner that is cut half
/// way.
#[test]
fn corners() {
    let mut dice = Dice(5);
    for case in 0..20 {
        let (mut points, mut way) = (vec![Vec3::ZERO], dice.way());
        for _ in 0..3 + (dice.next() * 3.0) as usize {
            let last = points[points.len() - 1];
            points.push(last + way * dice.within(15.0, 30.0));
            let side = way.cross(dice.way()).unit().expect("a direction");
            let angle = dice.within(0.1, 1.4);
            way = way * angle.cos() + side * angle.sin();
        }
        let path: Vec<Segment> = points.windows(2).map(|ends| line(ends[0], ends[1])).collect();
        let reach = dice.within(0.5, 3.0);
        let (borders, area) = outline(&mut dice, reach);
        let made = swept(&format!("corners {case}"), &plain(across(&path[0]), &borders, &path));
        check(&format!("corners {case}"), &made, area * length(&path));
    }
}

/// An arc that ends in a corner from which a line leaves out of its plane.
#[test]
fn a_corner_behind_an_arc() {
    let mut dice = Dice(6);
    for case in 0..12 {
        corner_case(&mut dice, case);
    }
}

/// More of them, each from a seed of its own. The wedge in the corner of round rods made one in three of them fail.
#[test]
fn many_corners_behind_arcs() {
    let count = std::env::var("CASES").map_or(120, |count| count.parse().expect("a number"));
    let fails = |seed: &u64| std::panic::catch_unwind(|| corner_case(&mut Dice(1000 + seed), *seed as usize)).is_err();
    let failed: Vec<u64> = (0..count).filter(fails).collect();
    assert!(failed.is_empty(), "seeds {failed:?} of {count}");
}

fn corner_case(dice: &mut Dice, case: usize) {
    let (radius, turn) = (dice.within(12.0, 30.0), dice.within(0.8, 4.0));
    let (reach, lean, aside) = (dice.within(0.5, 2.5), dice.within(0.1, 0.9), dice.within(0.0, 0.7));
    let at = |angle: f64| turned(v(radius, 0.0, 0.0), angle);
    let end = at(turn);
    let ways = [turned(Vec3::Y, turn), end / radius];
    let up = Vec3::Z * lean.sin() + (ways[0] * aside.cos() - ways[1] * aside.sin()) * lean.cos();
    let long = dice.within(12.0, 25.0);
    let path = [arc(at(0.0), at(turn / 2.0), end), line(end, end + up * long)];
    let name = format!("arc and corner {case}");
    let rounded = case % 3 == 2;
    let corners = if rounded { PathCorners::Rounded } else { PathCorners::Cut };
    let borders = [circle(reach)];
    let made = swept_by(&name, &plain(across(&path[0]), &borders, &path), &Ways { corners, ..Ways::default() });
    assert!(made.seconds[0] < 5.0, "{name}: {:?}", made.seconds);
    if !rounded {
        check(&name, &made, cornered(radius, turn, reach, end, up, long));
    }
}

/// The volume of a round rod along an arc around z and a line of the length `long` in the direction `up`. Both runs end
/// flat in the corner. On the outer side stands what their straight continuations have in common, twice a wedge of the
/// rod: 2 tan(half the angle) 2/3 r³. On the inner side they overlap: summed up over the lines of the straight run, each
/// from the corner to where it leaves the ring or passes the end of the arc.
pub fn cornered(radius: f64, turn: f64, reach: f64, end: Vec3, up: Vec3, long: f64) -> f64 {
    let way = Vec3::Z.cross(v(end.x, end.y, 0.0) / radius);
    let half = (way.cross(up).length().atan2(way.dot(up)) / 2.0).tan();
    let tip = 4.0 / 3.0 * half * reach.powi(3);
    let side = up.cross(way).unit().expect("a corner");
    let across = side.cross(up);
    let in_ring = |p: Vec3| (p.x.hypot(p.y) - radius).hypot(p.z - end.z) <= reach;
    let (rings, angles) = (400, 720);
    let mut overlap = 0.0;
    for i in 0..rings {
        // Even shares of the square of the radius, each in its middle
        let r = reach * ((f64::from(i) + 0.5) / f64::from(rings)).sqrt();
        for k in 0..angles {
            let angle = TAU * (f64::from(k) + 0.5) / f64::from(angles);
            let q = side * (r * angle.cos()) + across * (r * angle.sin());
            let most = -q.dot(way) / up.dot(way);
            if most > 0.0 {
                let (mut low, mut high) = (0.0, most);
                if !in_ring(end + q + up * high) {
                    for _ in 0..40 {
                        let middle = (low + high) / 2.0;
                        if in_ring(end + q + up * middle) { low = middle } else { high = middle }
                    }
                }
                overlap += if in_ring(end + q + up * most) { most } else { low };
            }
        }
    }
    let area = PI * reach * reach;
    area * (radius * turn + long) + tip - overlap * area / f64::from(rings * angles)
}

/// What is refused has to be refused for a reason that is true: a bend narrower than half of the outline.
#[test]
fn too_narrow() {
    let mut dice = Dice(7);
    for case in 0..8 {
        let radius = dice.within(3.0, 8.0);
        let path = [helix(radius, radius * dice.within(0.2, 0.6), 1.5)];
        let borders = [circle(radius * dice.within(1.2, 1.8))];
        let mut shapes = body::Shapes::default();
        let Err(why) = sweep(&mut shapes, &plain(across(&path[0]), &borders, &path)) else {
            panic!("case {case} was made");
        };
        let why = why.to_string();
        assert!(why.contains("tightly") || why.contains("itself"), "case {case}: {why}");
    }
}

/// An outline of any kind that turns or grows evenly: the volume by the mean square of its size.
#[test]
fn turning_and_growing() {
    let mut dice = Dice(8);
    for case in 0..12 {
        let (radius, turns) = (dice.within(15.0, 30.0), dice.within(0.3, 0.9));
        let path = match case % 3 {
            0 => vec![helix(radius, 10.0, turns)],
            1 => vec![arc(
                v(radius, 0.0, 0.0),
                turned(v(radius, 0.0, 0.0), PI * turns),
                turned(v(radius, 0.0, 0.0), TAU * turns),
            )],
            _ => vec![through(&[Vec3::ZERO, v(20.0, 4.0, 3.0), v(40.0, -3.0, 6.0), v(60.0, 2.0, -2.0)], false)],
        };
        let size = dice.within(1.0, 3.0);
        let (borders, area) = outline(&mut dice, size);
        let (twist, scale) = (dice.within(-3.0, 3.0), dice.within(0.5, 1.6));
        let name = format!("turning and growing {case}");
        let made = swept(&name, &Sweep { twist, scale, ..plain(across(&path[0]), &borders, &path) });
        check(&name, &made, area * length(&path) * (1.0 + scale + scale * scale) / 3.0);
    }
}

/// Pipes and sweeps are the same body.
#[test]
fn pipes() {
    let mut dice = Dice(9);
    for case in 0..8 {
        let points: Vec<Vec3> =
            (0..6).map(|i| v(12.0 * f64::from(i), dice.within(-5.0, 5.0), dice.within(-5.0, 5.0))).collect();
        let path = [through(&points, false)];
        let size = room(&path, false).min(3.0) * dice.within(0.4, 1.4);
        let wall = (case % 2 == 0).then_some(size * dice.within(0.1, 0.4));
        let name = format!("pipe {case}");
        let made = made(&name, |shapes| pipe(shapes, &tube(&path, size, wall)));
        check(&name, &made, section(size, wall) * length(&path));
    }
}
