// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A skin of quads around a network of straight links, as the skin of a sculpting modeller has it.
//!
//! Every link is a tube with a square cross-section whose half side is the radius at its nodes (the smooth surface is then
//! nearly round, about 0.93 of that radius). The square is changed along the link from one radius to the other.
//!
//! - A node with one link gets a square lid.
//! - A node with two links gets one square ring in the plane that halves the angle between them (a mitre).
//! - A node with three or more gets a square at each of its links, pushed out along the link until it lies outside of all
//!   the others, and the convex hull of these squares without the squares themselves. Faces of the hull that lie in one
//!   plane are one face, so links along the axes give a block. The squares are turned to the other links of the node.
//!
//! Between the nodes the squares are carried along without twist; what is left at the far end (at most 45°, a square looks
//! the same after a quarter turn) is spread by length, so closed loops have no bow-ties.

use crate::cage::{Cage, FAR, near_enough};
use crate::start::count;
use num::{Error, Result, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The most links at one node.
const MOST_LINKS: usize = 24;
/// The most nodes or links of a network.
const MOST_NODES: usize = 10_000;
/// How far a square of a junction stays outside of the other squares, as a part of its half side.
const CLEAR: f64 = 0.1;
/// The largest turn of a path through a node with two links: 150°.
const SHARPEST_TURN: f64 = 150.0 * std::f64::consts::PI / 180.0;

/// A node of the network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Its place, in mm.
    pub place: Vec3,
    /// The half side of the square tube here, in mm, above 0.
    pub radius: f64,
}

/// How the skin is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipeOptions {
    /// The number of faces along each link, 1 to 1000.
    pub along: u32,
}

impl Default for PipeOptions {
    fn default() -> PipeOptions {
        PipeOptions { along: 1 }
    }
}

/// The corners of a square around a direction, counter-clockwise as seen against it, relative to its middle.
type Square = [Vec3; 4];

fn square(u: Vec3, along: Vec3, half: f64) -> Square {
    let v = along.cross(u);
    [(u + v) * half, (v - u) * half, (-u - v) * half, (u - v) * half]
}

/// Turns a direction by the smallest rotation that takes `from` to `to` (unit vectors).
fn turn(v: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    let k = from.cross(to);
    let c = from.dot(to);
    v * c + k.cross(v) + k * (k.dot(v) / (1.0 + c))
}

/// Turns a direction by an angle around a unit axis at right angles to it.
fn spin(v: Vec3, axis: Vec3, angle: f64) -> Vec3 {
    v * angle.cos() + axis.cross(v) * angle.sin()
}

/// The part of `v` at right angles to the unit vector `along`, of length 1.
fn across(v: Vec3, along: Vec3) -> Option<Vec3> {
    (v - along * v.dot(along)).unit()
}

struct Network<'a> {
    nodes: &'a [Node],
    links: &'a [[u32; 2]],
    at: Vec<Vec<usize>>,
}

impl Network<'_> {
    fn other(&self, link: usize, node: usize) -> usize {
        let [a, b] = self.links[link];
        if a as usize == node { b as usize } else { a as usize }
    }

    /// The direction of a link from a node.
    fn out(&self, link: usize, node: usize) -> Vec3 {
        let d = self.nodes[self.other(link, node)].place - self.nodes[node].place;
        d / d.length()
    }
}

fn network<'a>(nodes: &'a [Node], links: &'a [[u32; 2]]) -> Result<Network<'a>> {
    if nodes.len() > MOST_NODES || links.len() > MOST_NODES {
        return Err(Error::limit(format!("a network of more than {MOST_NODES} nodes or links")));
    }
    if links.is_empty() {
        return Err(Error::refused("a network without links"));
    }
    for (i, node) in nodes.iter().enumerate() {
        if !(node.place.is_finite() && node.radius > 0.0 && node.radius.is_finite()) {
            return Err(Error::refused(format!("node {i} needs a finite place and a radius above 0")));
        }
        if !(near_enough(node.place) && node.radius <= FAR) {
            return Err(Error::refused(format!("node {i} is too far out or too thick: more than 1e9 mm")));
        }
    }
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (number, &[a, b]) in links.iter().enumerate() {
        let (a, b) = (a as usize, b as usize);
        if a >= nodes.len() || b >= nodes.len() {
            return Err(Error::refused(format!("link {number} names a node that is not there")));
        }
        if a == b {
            return Err(Error::refused(format!("link {number} joins a node with itself")));
        }
        let d = (nodes[b].place - nodes[a].place).length();
        if !(d > 1e-9 * nodes[a].radius.max(nodes[b].radius) && d.is_finite()) {
            return Err(Error::refused(format!("the two nodes of link {number} are in one place")));
        }
        if at[a].iter().any(|l| links[*l].contains(&(b as u32))) {
            return Err(Error::refused(format!("link {number} is there twice")));
        }
        at[a].push(number);
        at[b].push(number);
    }
    if let Some(i) = at.iter().position(Vec::is_empty) {
        return Err(Error::refused(format!("node {i} has no link")));
    }
    if let Some(i) = at.iter().position(|l| l.len() > MOST_LINKS) {
        return Err(Error::limit(format!("more than {MOST_LINKS} links at node {i}")));
    }
    Ok(Network { nodes, links, at })
}

/// The squares of a junction, one for each of its links, around the node: the square's middle and its corners.
fn junction(net: &Network, node: usize) -> Result<Vec<(Vec3, Square)>> {
    let half = net.nodes[node].radius;
    let out: Vec<Vec3> = net.at[node].iter().map(|l| net.out(*l, node)).collect();
    let d = out.len();
    let too_close = || Error::refused(format!("two links at node {node} are too close in angle for their radius"));
    let mut shape = Vec::with_capacity(d);
    for i in 0..d {
        for j in 0..i {
            if out[i].dot(out[j]) > 1.0 - 1e-6 {
                return Err(too_close());
            }
        }
        // Turned to the link that is nearest to a right angle with this one
        let mut best: Option<(f64, Vec3)> = None;
        for j in 0..d {
            let cos = out[i].dot(out[j]).abs();
            if i != j
                && let Some(u) = across(out[j], out[i])
                && cos < 1.0 - 1e-6
                && best.is_none_or(|(least, _)| cos < least - 1e-9)
            {
                best = Some((cos, u));
            }
        }
        let u = best.ok_or_else(too_close)?.1;
        shape.push(square(u, out[i], half));
    }
    // Push each square out until its plane lies beyond all corners of the others
    let mut push = vec![half * (1.0 + CLEAR); d];
    for _ in 0..1000 {
        let mut moved = 0.0f64;
        for i in 0..d {
            for j in 0..d {
                if i == j {
                    continue;
                }
                for c in shape[j] {
                    let need = out[i].dot(out[j] * push[j] + c) + half * CLEAR;
                    if need > push[i] {
                        moved = moved.max(need - push[i]);
                        push[i] = need;
                    }
                }
            }
        }
        if push.iter().any(|p| *p > 100.0 * half) {
            return Err(too_close());
        }
        if moved <= 1e-12 * half {
            return Ok((0..d).map(|i| (out[i] * push[i], shape[i])).collect());
        }
    }
    Err(too_close())
}

/// The faces of the convex hull of points, each counter-clockwise from outside; points in one plane form one face. All
/// points have to be corners of the hull. Every plane through three points is tried.
fn hull(points: &[Vec3], size: f64) -> Vec<Vec<usize>> {
    let n = points.len();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut known: std::collections::BTreeSet<Vec<usize>> = Default::default();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let Some(mut normal) = (points[j] - points[i]).cross(points[k] - points[i]).unit() else { continue };
                let side = |normal: Vec3, p: Vec3| normal.dot(p - points[i]);
                let most = points.iter().map(|p| side(normal, *p)).fold(0.0, f64::max);
                let least = points.iter().map(|p| side(normal, *p)).fold(0.0, f64::min);
                if most > 1e-9 * size && least < -1e-9 * size {
                    continue;
                }
                if most > -least {
                    normal = -normal;
                }
                let on: Vec<usize> = (0..n).filter(|p| side(normal, points[*p]).abs() <= 1e-9 * size).collect();
                if !known.insert(on.clone()) {
                    continue;
                }
                let middle = on.iter().fold(Vec3::ZERO, |sum, p| sum + points[*p]) / on.len() as f64;
                let x = points[on[0]] - middle;
                let y = normal.cross(x);
                let angle = |p: usize| (points[p] - middle).dot(y).atan2((points[p] - middle).dot(x));
                let mut face = on;
                face.sort_by(|a, b| angle(*a).total_cmp(&angle(*b)));
                faces.push(face);
            }
        }
    }
    faces
}

/// The cage while it is made.
struct Skin {
    cage: Cage,
    /// The corners of the square of each link at each of its two nodes, as numbers of the cage.
    squares: Vec<[Option<[u32; 4]>; 2]>,
}

impl Skin {
    fn add(&mut self, points: impl IntoIterator<Item = Vec3>) -> [u32; 4] {
        let first = self.cage.points.len() as u32;
        self.cage.points.extend(points);
        [first, first + 1, first + 2, first + 3]
    }

    /// The faces between two rings that both run counter-clockwise around the direction from the first to the second.
    fn band(&mut self, a: [u32; 4], b: [u32; 4]) {
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.cage.faces.push(vec![a[i], a[j], b[j], b[i]]);
        }
    }
}

/// The square at a junction as the ring of a path that leaves it (`leaving`) or arrives there.
fn oriented(ring: [u32; 4], leaving: bool) -> [u32; 4] {
    if leaving { ring } else { [ring[0], ring[3], ring[2], ring[1]] }
}

/// A path of links from a node that is not a plain bend to the next one, or a closed loop.
struct Path {
    nodes: Vec<usize>,
    links: Vec<usize>,
    closed: bool,
}

fn paths(net: &Network) -> Vec<Path> {
    let mut used = vec![false; net.links.len()];
    let mut all = Vec::new();
    let mut walk = |start: usize, link: usize, used: &mut Vec<bool>| {
        let mut path = Path { nodes: vec![start], links: Vec::new(), closed: false };
        let (mut at, mut link) = (start, link);
        loop {
            used[link] = true;
            path.links.push(link);
            at = net.other(link, at);
            if at == start && net.at[at].len() == 2 {
                path.closed = true;
                break;
            }
            path.nodes.push(at);
            let Some(&next) = net.at[at].iter().find(|l| !used[**l] && net.at[at].len() == 2) else { break };
            link = next;
        }
        all.push(path);
    };
    for node in 0..net.nodes.len() {
        if net.at[node].len() != 2 {
            for &link in &net.at[node] {
                if !used[link] {
                    walk(node, link, &mut used);
                }
            }
        }
    }
    // What is left are loops of plain bends
    for link in 0..net.links.len() {
        if !used[link] {
            let start = net.links[link][0].min(net.links[link][1]) as usize;
            walk(start, net.at[start][0], &mut used);
        }
    }
    all
}

/// The skin of the tubes along one path.
fn tube(net: &Network, skin: &mut Skin, path: &Path, along: usize) -> Result<()> {
    let count = path.links.len();
    let node = |k: usize| path.nodes[k % path.nodes.len()];
    let place = |k: usize| net.nodes[node(k)].place;
    let d: Vec<Vec3> = (0..count).map(|k| net.out(path.links[k], node(k))).collect();
    let lengths: Vec<f64> = (0..count).map(|k| (place(k + 1) - place(k)).length()).collect();
    // The bends: where a segment turns into the next one
    let bends = if path.closed { count } else { count - 1 };
    for k in 0..bends {
        if d[k].dot(d[(k + 1) % count]) < SHARPEST_TURN.cos() {
            let at = node(k + 1);
            return Err(Error::refused(format!("the links at node {at} fold back by more than 150°")));
        }
    }
    let slot =
        |k: usize, end: usize| (path.links[k], usize::from(net.links[path.links[k]][0] as usize != node(k + end)));
    let fixed = |k: usize, end: usize| {
        let (link, side) = slot(k, end);
        skin.squares[link][side]
    };
    let start = if path.closed { None } else { fixed(0, 0) };
    let end = if path.closed { None } else { fixed(count - 1, 1) };
    let from_points = |ring: [u32; 4], points: &[Vec3], at: Vec3| -> [Vec3; 4] {
        [0, 1, 2, 3].map(|i| points[ring[i] as usize] - at)
    };
    // The first direction of the squares on each segment, carried without twist
    let first = match start {
        Some(ring) => {
            let c = from_points(oriented(ring, true), &skin.cage.points, place(0));
            across(c[0] - c[1], d[0])
        }
        None => {
            // Turned so that a side lies in the plane of the first bend, or of the end's junction
            let normal = (0..bends).find_map(|k| d[k].cross(d[(k + 1) % count]).unit());
            normal
                .and_then(|n| across(n, d[0]))
                .or_else(|| across(if d[0].x.abs() < 0.9 { Vec3::X } else { Vec3::Y }, d[0]))
        }
    };
    let mut u = vec![first.ok_or_else(|| Error::broken("a path of links without a first direction"))?];
    for k in 1..count {
        u.push(turn(u[k - 1], d[k - 1], d[k]));
    }
    // What is left of a twist where the path ends on something fixed, or comes around to its start
    let wrap = |angle: f64| angle - FRAC_PI_2 * (angle / FRAC_PI_2).round();
    let mut left = 0.0;
    let target = if path.closed {
        Some(u[0])
    } else if let Some(ring) = end.filter(|_| start.is_some()) {
        let c = from_points(oriented(ring, false), &skin.cage.points, place(count));
        across(c[0] - c[1], d[count - 1])
    } else {
        None
    };
    if let Some(target) = target {
        let have = if path.closed { turn(u[count - 1], d[count - 1], d[0]) } else { u[count - 1] };
        let axis = if path.closed { d[0] } else { d[count - 1] };
        left = wrap(have.cross(target).dot(axis).atan2(have.dot(target)));
    } else if start.is_none() && end.is_some() {
        // Only the far end is fixed: everything turns with it
        let ring = end.map(|r| from_points(oriented(r, false), &skin.cage.points, place(count)));
        if let Some(target) = ring.and_then(|c| across(c[0] - c[1], d[count - 1])) {
            let all = wrap(u[count - 1].cross(target).dot(d[count - 1]).atan2(u[count - 1].dot(target)));
            for k in 0..count {
                u[k] = spin(u[k], d[k], all);
            }
        }
    }
    let total: f64 = lengths.iter().sum();
    let mut gone = 0.0;
    for k in 0..count {
        // The square at a node takes the share of the way up to it
        let share = gone / total;
        u[k] = spin(u[k], d[k], left * share);
        gone += lengths[k];
    }

    // The rings at the nodes, all counter-clockwise around the direction of the path
    let mut rings: Vec<[u32; 4]> = Vec::with_capacity(count + 1);
    let stations = if path.closed { count } else { count + 1 };
    for k in 0..stations {
        let half = net.nodes[node(k)].radius;
        let ring = if !path.closed && (k == 0 || k == count) {
            let segment = if k == 0 { 0 } else { count - 1 };
            match if k == 0 { start } else { end } {
                Some(ring) => oriented(ring, k == 0),
                None => {
                    let c = square(u[segment], d[segment], half);
                    let ring = skin.add(c.map(|c| place(k) + c));
                    let mut lid = ring.to_vec();
                    if k == 0 {
                        lid.reverse();
                    }
                    skin.cage.faces.push(lid);
                    ring
                }
            }
        } else {
            // The mitre: the square of the segment that leaves, pushed along it onto the plane that halves the bend
            let (into, out) = ((k + count - 1) % count, k % count);
            let t = (d[into] + d[out]).unit().ok_or_else(|| Error::broken("a bend without a plane"))?;
            let c = square(u[out], d[out], half);
            skin.add(c.map(|c| place(k) + c - d[out] * (c.dot(t) / d[out].dot(t))))
        };
        rings.push(ring);
    }
    // The last bend of a loop may arrive a quarter turn or more further than it left
    for k in 0..count {
        let a = rings[k];
        let mut b = rings[(k + 1) % rings.len()];
        let from: [Vec3; 4] = from_points(a, &skin.cage.points, place(k));
        let to: [Vec3; 4] = from_points(b, &skin.cage.points, place(k + 1));
        let next = d[k];
        let shift = (0..4)
            .map(|s| {
                let far: f64 = (0..4)
                    .map(|i| {
                        let a = across(from[i], next).unwrap_or(Vec3::ZERO);
                        let b = across(to[(i + s) % 4], next).unwrap_or(Vec3::ZERO);
                        (a - b).dot(a - b)
                    })
                    .sum();
                (s, far)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |best| best.0);
        b = [0, 1, 2, 3].map(|i| b[(i + shift) % 4]);
        let ends = [0, 1, 2, 3].map(|i| (skin.cage.points[a[i] as usize], skin.cage.points[b[i] as usize]));
        let half = net.nodes[node(k)].radius.min(net.nodes[node(k + 1)].radius);
        if ends.iter().any(|(a, b)| !((*b - *a).dot(d[k]) > 1e-6 * half)) {
            let link = path.links[k];
            return Err(Error::refused(format!("link {link} is too short for the radii at its nodes")));
        }
        let mut last = a;
        for step in 1..along {
            let part = step as f64 / along as f64;
            let ring = skin.add(ends.map(|(a, b)| a + (b - a) * part));
            skin.band(last, ring);
            last = ring;
        }
        skin.band(last, b);
    }
    Ok(())
}

/// A closed cage around a network of straight links, see the module. A network in several parts gives a cage in several
/// parts. The Euler number of each part is 2 - 2 × its number of independent loops.
///
/// Refused: no links, a link to a node that is not there or to itself, a double link, a node without links, a radius that
/// is not above 0, links that are too short for their radii, links at one node too close in angle, a bend beyond 150°.
/// Parts of the skin that are far apart along the network are not looked at for crossing each other.
pub fn pipe(nodes: &[Node], links: &[[u32; 2]], options: &PipeOptions) -> Result<Cage> {
    let along = count(options.along, 1, "the number of faces along a link")?;
    let net = network(nodes, links)?;
    if links.len().saturating_mul(along) > 100_000 {
        return Err(Error::limit("a skin with more than 100000 rings"));
    }
    let mut skin = Skin { cage: Cage::default(), squares: vec![[None; 2]; links.len()] };
    for node in 0..nodes.len() {
        if net.at[node].len() < 3 {
            continue;
        }
        let found = junction(&net, node)?;
        let points: Vec<Vec3> =
            found.iter().flat_map(|(middle, c)| c.map(|c| nodes[node].place + *middle + c)).collect();
        let local: Vec<Vec3> = points.iter().map(|p| *p - nodes[node].place).collect();
        let size = local.iter().map(|p| p.length()).fold(0.0, f64::max);
        let faces = hull(&local, size);
        let first = skin.cage.points.len() as u32;
        skin.cage.points.extend(&points);
        let mut holes = 0;
        for face in faces {
            if face.len() == 4 && face.iter().all(|p| p / 4 == face[0] / 4) {
                holes += 1;
                continue;
            }
            skin.cage.faces.push(face.iter().map(|p| first + *p as u32).collect());
        }
        if holes != net.at[node].len() {
            return Err(Error::refused(format!("two links at node {node} are too close in angle for their radius")));
        }
        for (i, &link) in net.at[node].iter().enumerate() {
            let side = usize::from(links[link][0] as usize != node);
            let base = first + 4 * i as u32;
            skin.squares[link][side] = Some([base, base + 1, base + 2, base + 3]);
        }
    }
    for path in paths(&net) {
        tube(&net, &mut skin, &path, along)?;
    }
    skin.cage.check()?;
    Ok(skin.cage)
}
