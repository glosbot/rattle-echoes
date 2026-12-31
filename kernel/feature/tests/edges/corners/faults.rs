// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Inputs that once were refused or ended as broken.

use crate::parts::*;
use body::Shapes;
use geom::Surface;
use std::f64::consts::{FRAC_PI_4, PI};

/// The sides of a convex outline and the tangents of half its turns: `turns[k]` belongs to the corner after side `k`.
struct Convex {
    corners: Vec<(f64, f64)>,
    sides: Vec<f64>,
    turns: Vec<f64>,
}

impl Convex {
    fn new(corners: &[(f64, f64)]) -> Convex {
        let count = corners.len();
        let way = |k: usize| {
            let (a, b) = (corners[k % count], corners[(k + 1) % count]);
            (b.0 - a.0, b.1 - a.1)
        };
        let sides = (0..count).map(|k| way(k).0.hypot(way(k).1)).collect();
        let turn = |k: usize| {
            let (a, b) = (way(k), way(k + 1));
            ((a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1) / 2.0).tan()
        };
        Convex { corners: corners.to_vec(), sides, turns: (0..count).map(turn).collect() }
    }

    /// The largest step inwards that leaves something of every side.
    fn most(&self) -> f64 {
        let count = self.sides.len();
        let own = |k: usize| self.sides[k] / (self.turns[k] + self.turns[(k + count - 1) % count]);
        (0..count).map(own).fold(f64::MAX, f64::min)
    }

    /// What a rounded rim loses: at a depth where the ball is d inside, the outline has lost P d - T d², where P is its
    /// length and T the sum of the tangents.
    fn lost(&self, r: f64) -> f64 {
        let (around, turns) = (self.sides.iter().sum::<f64>(), self.turns.iter().sum::<f64>());
        around * r * r * (1.0 - FRAC_PI_4) - turns * r.powi(3) * (5.0 / 3.0 - PI / 2.0)
    }
}

/// The corner at (-9, 10) bends by only 0.8 degrees: there both tools ended in one plane, and a skin stayed between them.
#[test]
fn a_rim_with_a_slight_corner() {
    let corners = [(-1.0, -11.0), (11.0, -10.0), (14.0, 2.0), (1.0, 12.0), (-9.0, 10.0), (-23.0, 7.0), (-7.0, -10.0)];
    let outline = Convex::new(&corners);
    let mut part = Part::prism(&[polygon(&corners)], 0.0, 10.144685735595164);
    let rim = part.edges(|p| p.z > 10.0);
    let whole = part.volume();
    for r in [0.5, 1.0, 1.5, 3.0, 3.5, 3.7707918923700063, 4.0, 5.0] {
        assert!(r < outline.most());
        let done = part.round(rim.clone(), r);
        close(whole - done.volume(), outline.lost(r));
        assert_eq!(done.topology.faces.len(), 9 + 7);
    }
}

/// Rims of convex outlines with random whole corners. It takes minutes, so it runs only when asked for.
#[test]
#[ignore = "2,000 roundings"]
fn rims_of_random_outlines() {
    let mut seed = 20_261_230u64;
    let mut random = |count: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % count
    };
    let (mut made, mut wrong) = (0, 0);
    while made < 2000 {
        let mut points: Vec<(i64, i64)> = (0..12).map(|_| (random(49) as i64 - 24, random(25) as i64 - 12)).collect();
        points.sort_unstable();
        points.dedup();
        // Lower and upper half of the hull, without corners that lie on a side
        let half = |points: &mut dyn Iterator<Item = (i64, i64)>| {
            let mut hull: Vec<(i64, i64)> = Vec::new();
            for p in points {
                while let [.., a, b] = hull[..] {
                    if (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) > 0 {
                        break;
                    }
                    hull.pop();
                }
                hull.push(p);
            }
            hull.pop();
            hull
        };
        let mut hull = half(&mut points.iter().copied());
        hull.extend(half(&mut points.iter().rev().copied()));
        let corners: Vec<(f64, f64)> = hull.iter().map(|p| (p.0 as f64, p.1 as f64)).collect();
        let outline = Convex::new(&corners);
        let high = 8.0 + random(1000) as f64 / 200.0;
        let r = outline.most().min(high).min(6.0) * (0.05 + 0.9 * random(1000) as f64 / 1000.0);
        let mut part = Part::prism(&[polygon(&outline.corners)], 0.0, high);
        let rim = part.edges(|p| p.z > high - 1e-6);
        let whole = part.volume();
        made += 1;
        match part.try_round(rim, r) {
            Ok(done) if (whole - done.volume() - outline.lost(r)).abs() < 1e-4 => {}
            other => {
                wrong += 1;
                let other = other.map(|done| whole - done.volume() - outline.lost(r));
                let other = other.map_err(|error| (error.fault, error.text.chars().take(150).collect::<String>()));
                println!("{corners:?} high {high} r {r}: {other:?}");
            }
        }
    }
    assert_eq!(wrong, 0, "of {made}");
}

/// A round bar with two flat sides whose upright edges are rounded with g, and then the whole rim with t. The end of the
/// first rounding lay 0.000004 mm beside its contact, and for most g the chain of the rim did not go on there.
#[test]
fn the_rim_of_a_bar_with_two_flats() {
    for g in [0.5, 0.7, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0] {
        let mut shapes = Shapes::default();
        let bar = prism(&mut shapes, &[circle(0.0, 0.0, 15.0)], 0.0, 30.0);
        let slab = prism(&mut shapes, &[rectangle(18.0, 60.0)], -1.0, 31.0);
        let body = body::intersect(&shapes, &bar, &slab).expect("a bar");
        let mut part = Part::new(shapes, body);
        let upright = part.edges(|p| (p.z - 15.0).abs() < 1.0 && (p.x.abs() - 9.0).abs() < 1e-6 && p.y.abs() > 5.0);
        assert_eq!(upright.len(), 4);
        let mut part = part.round(upright, g);
        let rim = part.edges(|p| p.z > 29.9);
        assert_eq!(rim.len(), 8);
        // The centre of the small arcs, and what the outline loses in a step d inwards: P d - π d², all around smooth
        let across = ((15.0 - g) * (15.0 - g) - (9.0 - g) * (9.0 - g)).sqrt();
        let turn = ((9.0 - g) / (15.0 - g)).acos();
        let around = 4.0 * across + 4.0 * g * turn + 4.0 * 15.0 * (PI / 2.0 - turn);
        let whole = part.volume();
        for t in [0.3, 2.0] {
            // Where the small arcs are smaller than t the walls beside them meet in a mitre
            let done = part.round(rim.clone(), t);
            if t <= g {
                let lost = around * t * t * (1.0 - FRAC_PI_4) - PI * t.powi(3) * (5.0 / 3.0 - PI / 2.0);
                close(whole - done.volume(), lost);
            }
            assert!(done.volume() < whole);
        }
    }
}

/// A wedge of 28 degrees whose nine edges are all rounded. The two balls at its tip had so many facets, and with them
/// all roundings around, that it took 7 seconds: 16,000 on each,
/// and 28,000 on those beside the round face.
#[test]
fn a_sharp_wedge_has_few_facets() {
    let (big, r, high, angle) = (80.0f64, 5.0f64, 34.0f64, 28f64.to_radians());
    let end = v(big * angle.cos(), big * angle.sin(), 0.0);
    let tip = v(0.0, 0.0, 0.0);
    let wedge = outline(vec![line(tip, v(big, 0.0, 0.0)), arc(0.0, 0.0, big, 0.0, angle), line(end, tip)]);
    let mut part = Part::prism(&[wedge], 0.0, high);
    let all = part.edges(|_| true);
    let done = part.round(all, r);
    // Steiner's formula for the prism that is left when the wedge moves inwards by r
    let back = big - r;
    let side = (back * back - r * r).sqrt() - r / (angle / 2.0).tan();
    let open = angle - 2.0 * (r / back).asin();
    let (area, around) = (back * back * open / 2.0 - side * r, 2.0 * side + back * open);
    let low = high - 2.0 * r;
    let bend = PI * low + PI / 2.0 * around;
    close(done.volume(), area * low + (2.0 * area + around * low) * r + bend * r * r + 4.0 / 3.0 * PI * r.powi(3));
    let balls = done
        .topology
        .faces
        .iter()
        .filter(|face| matches!(done.shapes.surfaces[face.surface as usize], Surface::Sphere { .. }));
    let counts: Vec<usize> = balls.map(|face| face.triangles.len()).collect();
    assert_eq!(counts.len(), 6);
    assert!(counts.iter().all(|count| *count < 14_000), "{counts:?}");
}

/// Wedges of a disc with all edges rounded. Beside a ball at rest a corner came out twice, 0.000002 mm apart, or a crumb
/// of the old wall stayed there as a face of its own, for one in seven of them.
#[test]
fn wedges_have_no_crumbs() {
    let sizes = [
        (20.0f64, 1.5, 24.0),
        (15.0, 2.3, 34.0),
        (15.0, 3.0, 34.0),
        (35.0, 1.5, 24.0),
        (170.0, 1.5, 24.0),
        (90.0, 0.7, 24.0),
    ];
    for (degrees, r, high) in sizes {
        let (big, angle, tip) = (80.0f64, degrees.to_radians(), v(0.0, 0.0, 0.0));
        let end = v(big * angle.cos(), big * angle.sin(), 0.0);
        let wedge = outline(vec![line(tip, v(big, 0.0, 0.0)), arc(0.0, 0.0, big, 0.0, angle), line(end, tip)]);
        let mut part = Part::prism(&[wedge], 0.0, high);
        let all = part.edges(|_| true);
        let done = part.round(all, r);
        assert_eq!((done.topology.faces.len(), done.topology.edges.len()), (20, 36), "{degrees} {r}");
        let least = done.topology.edges.iter().map(|edge| edge.length).fold(f64::MAX, f64::min);
        assert!(least > 0.99 * r * (PI - angle).min(PI / 2.0), "{degrees} {r}: {least}");
    }
}
