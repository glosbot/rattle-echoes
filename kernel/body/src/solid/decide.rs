// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which point is right of, behind or above what? Every crossing of two bodies follows from these answers.
//!
//! The method is Julian Smith's ("Towards robust inexact geometric computation", 2009): look along z, then along y, then
//! along x, and build the answer for a triangle from those for its edges, and those from the answers for their ends.
//! Each question is asked in one way only. So an edge that enters a triangle's shadow also leaves it or ends in it,
//! whatever the rounding does, and the surfaces that are put together from the answers are always closed.
//!
//! What is closer together than the tolerance counts as touching. Then the motion of the first body decides, as if it
//! had grown (to join) or shrunk (to cut and to intersect) by an infinitely small amount. So all points of a face that
//! two bodies share give the same answer, also where rounding has moved them by a little.

use super::shape::Corner;
use num::Vec3;

/// A place on an edge: `t` is 0 at its first end and 1 at its second.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub point: Vec3,
    motion: Vec3,
    pub t: f64,
}

fn at_end(corner: &Corner, t: f64) -> Place {
    Place { point: corner.point, motion: corner.motion, t }
}

fn mix(a: &Place, b: &Place, s: f64) -> Place {
    let mix = |a: Vec3, b: Vec3| {
        if s <= 0.5 { a + (b - a) * s } else { b - (b - a) * (1.0 - s) }
    };
    let t = if s <= 0.5 { a.t + (b.t - a.t) * s } else { b.t - (b.t - a.t) * (1.0 - s) };
    Place { point: mix(a.point, b.point), motion: mix(a.motion, b.motion), t }
}

/// A difference of two heights, and how the motion changes it when it counts as nothing.
#[derive(Clone, Copy, Debug)]
struct Gap {
    value: f64,
    drift: f64,
    touching: bool,
    positive: bool,
}

impl Gap {
    fn new(value: f64, drift: f64, touching: bool) -> Gap {
        Gap { value, drift, touching, positive: if touching { drift > 0.0 } else { value > 0.0 } }
    }

    fn turned(self) -> Gap {
        Gap { value: -self.value, drift: -self.drift, touching: self.touching, positive: !self.positive }
    }
}

/// Where between two places with gaps of different signs is the gap 0? From 0 to 1.
fn zero_between(a: &Gap, b: &Gap) -> f64 {
    let (from, to) = match (a.touching, b.touching) {
        (false, false) => (a.value, b.value),
        (true, true) => (a.drift, b.drift),
        (true, false) => return 0.0,
        (false, true) => return 1.0,
    };
    let s = from / (from - to);
    if s.is_finite() { s.clamp(0.0, 1.0) } else { 0.5 }
}

/// A point and an edge, seen along z: does the line through the point along y hit the edge, and where?
#[derive(Clone, Copy, Debug)]
struct Level {
    /// 1 if the edge runs to the right there, -1 if it runs to the left, 0 if the line misses it.
    turn: i32,
    /// How far the point is above the edge, along y.
    gap: Gap,
    on: Place,
}

fn level(v: &Corner, e: &[Corner; 2], tolerance: f64) -> Level {
    let turn = (v.key > e[0].key) as i32 - (v.key > e[1].key) as i32;
    if turn == 0 {
        return Level { turn, gap: Gap::new(0.0, 0.0, false), on: at_end(&e[0], 0.0) };
    }
    let (first, second) = (at_end(&e[0], 0.0), at_end(&e[1], 1.0));
    let upright = e[0].key / 3 == e[1].key / 3;
    let t = if upright {
        // Only the motion pulls its ends apart, so the motion says where the point is between them.
        let (a, b) = (e[0].motion.x - v.motion.x, e[1].motion.x - v.motion.x);
        a / (a - b)
    } else if v.key / 3 == e[0].key / 3 {
        0.0
    } else if v.key / 3 == e[1].key / 3 {
        1.0
    } else {
        (v.point.x - e[0].point.x) / (e[1].point.x - e[0].point.x)
    };
    let mut on = mix(&first, &second, if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.5 });
    let along = e[1].point - e[0].point;
    let value = v.point.y - on.point.y;
    let motion = v.motion - on.motion;
    let mut drift = if upright { motion.y } else { motion.y - motion.x * along.y / along.x };
    let mut touching = value.abs() < tolerance;
    if !touching && (value * along.x).abs() < tolerance * along.x.hypot(along.y) {
        // The edge is steep, so the line may hit it far away from the place where it is close to the point.
        let flat = |p: Vec3| Vec3::new(p.x, p.y, 0.0);
        let (distance, t) = to_segment(flat(v.point), flat(e[0].point), flat(e[1].point));
        if distance < tolerance {
            touching = true;
            on = mix(&first, &second, t);
            // Then the motion has already told where the line hits the edge, and with that on which side it is.
            drift = if upright { value } else { drift };
        }
    }
    Level { turn, gap: Gap::new(value, drift, touching), on }
}

/// A triangle as the decisions see it. Edge k runs from corner k to corner k + 1; `forward` says if that is the
/// direction in which the edge is stored.
pub struct Face {
    pub corners: [Corner; 3],
    pub forward: [bool; 3],
    pub normal: Vec3,
}

impl Face {
    fn edge(&self, k: usize) -> [Corner; 2] {
        let (a, b) = (self.corners[k], self.corners[(k + 1) % 3]);
        if self.forward[k] { [a, b] } else { [b, a] }
    }
}

/// How often the shadow of the triangle covers a point (1 when the triangle looks up, -1 when it looks down), and how
/// far the triangle is above it. `levels` are the point's to the three edges.
fn shade(v: &Corner, face: &Face, levels: &[Level; 3], tolerance: f64) -> (i32, Gap) {
    let mut depth = 0;
    let mut hit = [0; 2];
    let mut hits = 0;
    for (k, level) in levels.iter().enumerate() {
        if level.turn != 0 {
            let turn = if face.forward[k] { level.turn } else { -level.turn };
            depth += turn * level.gap.positive as i32;
            hit[hits] = k;
            hits += 1;
            if hits == 2 {
                break;
            }
        }
    }
    if depth == 0 {
        return (0, Gap::new(0.0, 0.0, false));
    }
    let (a, b) = (&levels[hit[0]], &levels[hit[1]]);
    let on = mix(&a.on, &b.on, zero_between(&a.gap, &b.gap));
    let value = on.point.z - v.point.z;
    let corners = face.corners.map(|c| c.point);
    let touching = value.abs() < tolerance
        || face.normal.dot(v.point - corners[0]).abs() < tolerance
            && distance_to_triangle(v.point, &corners) < tolerance;
    let motion = on.motion - v.motion;
    let n = face.normal;
    let drift = if n.z.abs() > 1e-9 {
        n.dot(motion) / n.z
    } else if value.abs() < tolerance {
        motion.z
    } else {
        value
    };
    (depth, Gap::new(value, drift, touching))
}

/// Two edges that cross, seen along z.
struct Crossing {
    /// 1 if a comes from below b and goes above it when b runs to the right; 0 if they do not cross.
    count: i32,
    /// How far b is above a, along z.
    gap: Gap,
    on_a: f64,
    on_b: f64,
}

/// Edge a belongs to the first body and b to the second, so that each pair is always asked in the same way.
/// The levels are those of the ends of a to b, and of the ends of b to a.
fn crossing(a: &[Corner; 2], b: &[Corner; 2], a_to_b: [&Level; 2], b_to_a: [&Level; 2], tolerance: f64) -> Crossing {
    let above = |level: &Level| level.turn * level.gap.positive as i32;
    let below = |level: &Level| level.turn * !level.gap.positive as i32;
    let count = above(a_to_b[1]) - above(a_to_b[0]) + below(b_to_a[1]) - below(b_to_a[0]);
    if count == 0 {
        return Crossing { count, gap: Gap::new(0.0, 0.0, false), on_a: 0.0, on_b: 0.0 };
    }
    // The two ends of the stretch that they have in common: a place on a, one on b, and how far a is above b.
    let nothing = (at_end(&a[0], 0.0), at_end(&b[0], 0.0), Gap::new(0.0, 0.0, false));
    let mut ends = [nothing; 2];
    let mut found = 0;
    for i in 0..2 {
        if a_to_b[i].turn != 0 && found < 2 {
            ends[found] = (at_end(&a[i], i as f64), a_to_b[i].on, a_to_b[i].gap);
            found += 1;
        }
        if b_to_a[i].turn != 0 && found < 2 {
            ends[found] = (b_to_a[i].on, at_end(&b[i], i as f64), b_to_a[i].gap.turned());
            found += 1;
        }
    }
    let s = zero_between(&ends[0].2, &ends[1].2);
    let on_a = mix(&ends[0].0, &ends[1].0, s);
    let on_b = mix(&ends[0].1, &ends[1].1, s);
    let value = on_b.point.z - on_a.point.z;
    let (u, v) = (a[1].point - a[0].point, b[1].point - b[0].point);
    let across = u.cross(v);
    let size = u.length() * v.length();
    let flat = across.length() < 1e-9 * size;
    let mut touching = value.abs() < tolerance;
    let mut places = (on_a.t, on_b.t);
    if !touching && (flat || (value * across.z).abs() < tolerance * across.length()) {
        // One of them is steep, so its shadow does not say where they are close to each other.
        let (distance, on_a, on_b) = nearest(a, b);
        if distance < tolerance {
            touching = true;
            places = (on_a, on_b);
        }
    }
    let motion = on_b.motion - on_a.motion;
    let drift = if across.z.abs() > 1e-9 * size {
        across.dot(motion) / across.z
    } else if value.abs() < tolerance {
        motion.z
    } else {
        value
    };
    Crossing { count, gap: Gap::new(value, drift, touching), on_a: places.0, on_b: places.1 }
}

/// Where an edge goes through a triangle of the other body.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// 1 if the edge comes in, so that its second end is inside once more than its first; -1 if it goes out.
    pub count: i32,
    /// The place on the edge.
    pub t: f64,
}

/// `first`: the edge belongs to the first body and the triangle to the second.
pub fn hit(e: &[Corner; 2], face: &Face, first: bool, tolerance: f64) -> Option<Hit> {
    let edges = [face.edge(0), face.edge(1), face.edge(2)];
    let to_edges = [0, 1].map(|i| [0, 1, 2].map(|k| level(&e[i], &edges[k], tolerance)));
    let to_line = [0, 1, 2].map(|k| level(&face.corners[k], e, tolerance));
    // Every place where the edge enters or leaves the shadow, or starts or ends in it: how it counts, where it is, and
    // how far the triangle is above the edge there.
    let mut events = [(0i32, 0.0f64, Gap::new(0.0, 0.0, false)); 5];
    let mut found = 0;
    for i in 0..2 {
        let (depth, gap) = shade(&e[i], face, &to_edges[i], tolerance);
        if depth != 0 {
            events[found] = (if i == 0 { -depth } else { depth }, i as f64, gap);
            found += 1;
        }
    }
    for k in 0..3 {
        let (from, to) = if face.forward[k] { (k, (k + 1) % 3) } else { ((k + 1) % 3, k) };
        let turn = if face.forward[k] { 1 } else { -1 };
        let e_levels = [&to_edges[0][k], &to_edges[1][k]];
        let k_levels = [&to_line[from], &to_line[to]];
        let (count, t, gap) = if first {
            let c = crossing(e, &edges[k], e_levels, k_levels, tolerance);
            (-turn * c.count, c.on_a, c.gap)
        } else {
            let c = crossing(&edges[k], e, k_levels, e_levels, tolerance);
            (turn * c.count, c.on_b, c.gap.turned())
        };
        if count != 0 {
            events[found] = (count, t, gap);
            found += 1;
        }
    }
    let events = &mut events[..found];
    let count: i32 = events.iter().map(|(count, _, gap)| count * gap.positive as i32).sum();
    if count == 0 {
        return None;
    }
    if found > 2 {
        events.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    let i = (1..found).find(|&i| events[i].2.positive != events[i - 1].2.positive)?;
    let (a, b) = (&events[i - 1], &events[i]);
    let s = zero_between(&a.2, &b.2);
    Some(Hit { count, t: a.1 + (b.1 - a.1) * s })
}

/// How often the shadow of a triangle covers a point below it.
pub fn covers(v: &Corner, face: &Face, tolerance: f64) -> i32 {
    let levels = [0, 1, 2].map(|k| level(v, &face.edge(k), tolerance));
    let (depth, gap) = shade(v, face, &levels, tolerance);
    depth * gap.positive as i32
}

/// How far `p` is from the line from a to b, and where on it the nearest place is, from 0 to 1.
fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let d = b - a;
    let t = (p - a).dot(d) / d.dot(d);
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    ((p - a - d * t).length(), t)
}

pub fn distance_to_triangle(p: Vec3, t: &[Vec3; 3]) -> f64 {
    let across = (t[1] - t[0]).cross(t[2] - t[0]);
    let mut inside = across != Vec3::ZERO;
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        inside &= across.dot((b - a).cross(p - a)) >= 0.0;
    }
    if inside {
        return (across.dot(p - t[0]) / across.length()).abs();
    }
    let edge = |k: usize| to_segment(p, t[k], t[(k + 1) % 3]).0;
    edge(0).min(edge(1)).min(edge(2))
}

/// How far two edges are from each other, and the nearest places on both.
fn nearest(a: &[Corner; 2], b: &[Corner; 2]) -> (f64, f64, f64) {
    let (p, q) = ([a[0].point, a[1].point], [b[0].point, b[1].point]);
    let mut best = (f64::INFINITY, 0.0, 0.0);
    for i in 0..2 {
        let (distance, t) = to_segment(p[i], q[0], q[1]);
        if distance < best.0 {
            best = (distance, i as f64, t);
        }
        let (distance, t) = to_segment(q[i], p[0], p[1]);
        if distance < best.0 {
            best = (distance, t, i as f64);
        }
    }
    // If the nearest places lie inside both edges, they are where the edges cross when seen along the common normal.
    let (u, v, w) = (p[1] - p[0], q[1] - q[0], q[0] - p[0]);
    let across = u.cross(v);
    let square = across.dot(across);
    let (s, t) = (w.cross(v).dot(across) / square, w.cross(u).dot(across) / square);
    let distance = w.dot(across).abs() / square.sqrt();
    if s > 0.0 && s < 1.0 && t > 0.0 && t < 1.0 && distance < best.0 {
        best = (distance, s, t);
    }
    best
}
