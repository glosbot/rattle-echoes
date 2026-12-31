// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles that go through each other: where walls lie closer together than their triangles lie from them.

use super::Work;
use super::wanted::size;
use super::work::pieces;
use geom::{DISTANCE, Surface};
use num::Vec3;
use std::collections::BTreeSet;

/// So many triangles lie together in the smallest box.
const LEAF: usize = 6;
/// What reaches less than this through a triangle only touches it, in millimetres.
const TOUCH: f64 = 1e-6;
/// Triangles that one thread looks at in one go.
const MANY: usize = 2_000;

#[derive(Clone, Copy)]
struct Room {
    low: Vec3,
    high: Vec3,
}

impl Room {
    const NONE: Room = Room {
        low: Vec3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
        high: Vec3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
    };

    fn with(self, p: Vec3) -> Room {
        let Room { low, high } = self;
        Room {
            low: Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
            high: Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
        }
    }

    fn meets(&self, other: &Room) -> bool {
        self.low.x <= other.high.x
            && other.low.x <= self.high.x
            && self.low.y <= other.high.y
            && other.low.y <= self.high.y
            && self.low.z <= other.high.z
            && other.low.z <= self.high.z
    }
}

/// A triangle with the numbers of its points, which are the same for neighbours, and its face.
struct Tile {
    points: [u32; 3],
    places: [Vec3; 3],
    face: u32,
}

impl Tile {
    fn room(&self) -> Room {
        self.places.iter().fold(Room::NONE, |room, p| room.with(*p))
    }
}

/// A box with what lies in it: two more boxes, or a few triangles.
struct Node {
    room: Room,
    /// The first triangle and their number; none for a box of boxes, whose second half begins at `start`.
    start: u32,
    count: u32,
}

/// Which triangles have to be looked at at all.
struct Near<'a> {
    /// The box around the triangles of each face.
    rooms: Vec<Room>,
    is_flat: &'a [bool],
    /// Faces that could go through themselves: free ones, and rings whose hole is about as narrow as the triangles lie
    /// beside the surface. Of the others no two places come close to each other.
    winds: Vec<bool>,
}

impl<'a> Near<'a> {
    fn new(work: &Work, is_flat: &'a [bool]) -> Near<'a> {
        let rooms = work.parts.iter().map(|part| {
            let Some(part) = part else { return Room::NONE };
            let ends = part.own.iter().copied();
            let on_edges = part.spots.iter().filter(|spot| spot.point & super::OWN == 0);
            let all = ends.chain(on_edges.map(|spot| work.lines.points[spot.point as usize]));
            all.fold(Room::NONE, Room::with)
        });
        let narrow = |distance: f64, major: f64, minor: f64| major - minor < 4.0 * distance;
        let winds = (0..work.parts.len()).map(|face| match work.surface(face) {
            Surface::Spline(_) => true,
            Surface::Torus { major, minor, .. } => {
                work.fineness.steps.is_some() || narrow(work.fineness.distance, *major, *minor)
            }
            Surface::Cone { .. } | Surface::Cylinder { .. } | Surface::Sphere { .. } | Surface::Plane { .. } => false,
        });
        Near { rooms: rooms.collect(), is_flat, winds: winds.collect() }
    }

    /// Whether a triangle of this face reaches into the box of a face with which it could cross.
    fn has_partner(&self, face: usize, places: &[Vec3; 3]) -> bool {
        let own = places.iter().fold(Room::NONE, |room, p| room.with(*p));
        self.winds[face]
            || (0..self.rooms.len()).any(|other| {
                other != face && !(self.is_flat[face] && self.is_flat[other]) && self.rooms[other].meets(&own)
            })
    }
}

/// Pairs of faces whose triangles go through each other, the smaller number first; a face can cross itself.
pub(super) fn crossing(work: &Work) -> Vec<[u32; 2]> {
    // As close as the mesh of the body itself nothing crosses that did not cross before
    if work.fineness.distance <= DISTANCE && work.fineness.steps.is_none() {
        return Vec::new();
    }
    let flat = |face: usize| matches!(work.surface(face), Surface::Plane { .. });
    if (0..work.parts.len()).all(flat) {
        return Vec::new();
    }
    let is_flat: Vec<bool> = (0..work.parts.len()).map(flat).collect();
    let near = Near::new(work, &is_flat);
    let mut tiles: Vec<Tile> = Vec::new();
    let mut own = work.lines.points.len() as u32;
    for (face, part) in work.parts.iter().enumerate() {
        let Some(part) = part else { continue };
        let mut put = |corners: [u32; 3]| {
            let points = corners.map(|i| {
                let point = part.spots[i as usize].point;
                if point & super::OWN != 0 { own + (point ^ super::OWN) } else { point }
            });
            let places = corners.map(|i| part.place(&work.lines.points, i));
            if !near.has_partner(face, &places) {
                return;
            }
            tiles.push(Tile { points, places, face: face as u32 });
        };
        part.triangles.iter().for_each(|t| put(*t));
        for [a, b, c, d] in &part.quads {
            put([*a, *b, *c]);
            put([*a, *c, *d]);
        }
        own += part.own.len() as u32;
    }
    if tiles.is_empty() {
        return Vec::new();
    }
    let (nodes, order) = tree(&tiles);
    let found = pieces(tiles.len(), MANY, work.fineness.threads, |range| {
        let mut found: BTreeSet<[u32; 2]> = BTreeSet::new();
        let mut open = Vec::new();
        for i in range {
            let one = &tiles[i];
            let room = one.room();
            open.push(0u32);
            while let Some(at) = open.pop() {
                let node = &nodes[at as usize];
                if !node.room.meets(&room) {
                    continue;
                }
                if node.count == 0 {
                    open.extend([at + 1, node.start]);
                    continue;
                }
                for &j in &order[node.start as usize..(node.start + node.count) as usize] {
                    let other = &tiles[j as usize];
                    if j as usize <= i || is_flat[one.face as usize] && is_flat[other.face as usize] {
                        continue;
                    }
                    let pair = [one.face.min(other.face), one.face.max(other.face)];
                    if found.contains(&pair) || one.points.iter().any(|p| other.points.contains(p)) {
                        continue;
                    }
                    if other.room().meets(&room) && cross(&one.places, &other.places) {
                        found.insert(pair);
                    }
                }
            }
        }
        found
    });
    let all: BTreeSet<[u32; 2]> = found.into_iter().flatten().collect();
    all.into_iter().collect()
}

/// Boxes around boxes around triangles, each cut in two halves along its longest side.
fn tree(tiles: &[Tile]) -> (Vec<Node>, Vec<u32>) {
    let middles: Vec<Vec3> = tiles.iter().map(|t| t.places[0] + t.places[1] + t.places[2]).collect();
    let mut order: Vec<u32> = (0..tiles.len() as u32).collect();
    let mut nodes: Vec<Node> = Vec::with_capacity(tiles.len() / 2);
    // What is still to be cut: from, to, and the box whose second half it is
    let mut open: Vec<(usize, usize, Option<usize>)> = vec![(0, tiles.len(), None)];
    while let Some((from, to, parent)) = open.pop() {
        let at = nodes.len();
        if let Some(parent) = parent {
            nodes[parent].start = at as u32;
        }
        let own = &mut order[from..to];
        let room = own.iter().flat_map(|i| &tiles[*i as usize].places).fold(Room::NONE, |room, p| room.with(*p));
        if to - from <= LEAF {
            nodes.push(Node { room, start: from as u32, count: (to - from) as u32 });
            continue;
        }
        let wide = room.high - room.low;
        let along = |i: &u32| {
            let p = middles[*i as usize];
            if wide.x >= wide.y && wide.x >= wide.z {
                p.x
            } else if wide.y >= wide.z {
                p.y
            } else {
                p.z
            }
        };
        let half = (to - from) / 2;
        own.select_nth_unstable_by(half, |a, b| along(a).total_cmp(&along(b)).then(a.cmp(b)));
        nodes.push(Node { room, start: 0, count: 0 });
        // The first half comes next, directly behind this box
        open.push((from + half, to, Some(at)));
        open.push((from, from + half, None));
    }
    (nodes, order)
}

/// Whether a side of one triangle goes through the other.
fn cross(one: &[Vec3; 3], other: &[Vec3; 3]) -> bool {
    pierces(one, other) || pierces(other, one)
}

/// Whether a side of the first triangle goes through the inside of the second, more than touching it.
fn pierces(sides: &[Vec3; 3], [a, b, c]: &[Vec3; 3]) -> bool {
    let normal = (*b - *a).cross(*c - *a);
    let double = size(normal);
    if double < 1e-14 {
        return false;
    }
    let up = normal * (1.0 / double);
    let away = sides.map(|p| (p - *a).dot(up));
    if away.iter().all(|h| *h > -TOUCH) || away.iter().all(|h| *h < TOUCH) {
        return false;
    }
    (0..3).any(|k| {
        let (from, to) = (k, (k + 1) % 3);
        let (h, g) = (away[from], away[to]);
        if h.min(g) > -TOUCH || h.max(g) < TOUCH {
            return false;
        }
        let p = sides[from] + (sides[to] - sides[from]) * (h / (h - g));
        // As far inside of each side as counts for more than touching
        [(a, b), (b, c), (c, a)].into_iter().all(|(from, to)| {
            let way = *to - *from;
            way.cross(p - *from).dot(up) > TOUCH * size(way)
        })
    })
}
