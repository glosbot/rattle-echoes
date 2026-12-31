// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A tree of boxes over the triangles of one skin: the pairs that come near each other, and the ones around a place.

use super::triangle::Triangle;
use num::Vec3;

/// At most so many triangles are in a leaf.
const LEAF: usize = 4;

#[derive(Clone, Copy)]
struct Room {
    low: Vec3,
    high: Vec3,
}

struct Node {
    room: Room,
    /// The range of its triangles in `order`.
    first: usize,
    last: usize,
    /// Its second half; the first one follows directly behind it. Zero for a leaf.
    second: usize,
}

pub(super) struct Tree {
    rooms: Vec<Room>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Room {
    const NOTHING: Room = Room {
        low: Vec3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
        high: Vec3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
    };

    fn add(&mut self, p: Vec3) {
        self.low = Vec3::new(self.low.x.min(p.x), self.low.y.min(p.y), self.low.z.min(p.z));
        self.high = Vec3::new(self.high.x.max(p.x), self.high.y.max(p.y), self.high.z.max(p.z));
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

impl Tree {
    /// `margin` says for each triangle by how much its box is larger than itself, in millimetres.
    pub fn new(triangles: &[Triangle], margin: impl Fn(usize) -> f64) -> Tree {
        let room = |(i, triangle): (usize, &Triangle)| {
            let mut room = Room::NOTHING;
            triangle.corners.iter().for_each(|p| room.add(*p));
            let by = Vec3::new(1.0, 1.0, 1.0) * margin(i);
            Room { low: room.low - by, high: room.high + by }
        };
        let rooms: Vec<Room> = triangles.iter().enumerate().map(room).collect();
        let mut tree = Tree { order: (0..rooms.len() as u32).collect(), rooms, nodes: Vec::new() };
        if !triangles.is_empty() {
            tree.grow(0, triangles.len());
        }
        tree
    }

    fn grow(&mut self, first: usize, last: usize) {
        let rooms = &self.rooms;
        let part = &mut self.order[first..last];
        let mut room = Room::NOTHING;
        for &i in part.iter() {
            room.add(rooms[i as usize].low);
            room.add(rooms[i as usize].high);
        }
        let here = self.nodes.len();
        self.nodes.push(Node { room, first, last, second: 0 });
        if last - first <= LEAF {
            return;
        }
        let size = room.high - room.low;
        let key = |i: u32| {
            let sum = rooms[i as usize].low + rooms[i as usize].high;
            if size.x >= size.y && size.x >= size.z {
                sum.x
            } else if size.y >= size.z {
                sum.y
            } else {
                sum.z
            }
        };
        let half = (last - first) / 2;
        // The number breaks ties, so the halves are always the same
        part.select_nth_unstable_by(half, |&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        self.grow(first, first + half);
        self.nodes[here].second = self.nodes.len();
        self.grow(first + half, last);
    }

    /// Shows `look` every pair of triangles whose boxes meet, once, the smaller number first, until it says that it has
    /// seen enough.
    pub fn pairs(&self, look: &mut dyn FnMut(usize, usize) -> bool) {
        let mut open = if self.nodes.is_empty() { Vec::new() } else { vec![(0, 0)] };
        while let Some((a, b)) = open.pop() {
            let (one, two) = (&self.nodes[a], &self.nodes[b]);
            if a != b && !one.room.meets(&two.room) {
                continue;
            }
            match (one.second, two.second) {
                (0, 0) => {
                    for i in one.first..one.last {
                        let from = if a == b { i + 1 } else { two.first };
                        for k in from..two.last {
                            let (i, k) = (self.order[i] as usize, self.order[k] as usize);
                            if self.rooms[i].meets(&self.rooms[k]) && look(i.min(k), i.max(k)) {
                                return;
                            }
                        }
                    }
                }
                (second, _) if a == b => open.extend([(a + 1, a + 1), (second, second), (a + 1, second)]),
                (0, second) => open.extend([(a, b + 1), (a, second)]),
                (second, 0) => open.extend([(a + 1, b), (second, b)]),
                // The larger one is divided
                (first, second) => {
                    if one.last - one.first >= two.last - two.first {
                        open.extend([(a + 1, b), (first, b)]);
                    } else {
                        open.extend([(a, b + 1), (a, second)]);
                    }
                }
            }
        }
    }

    /// The triangles whose boxes come within `reach` of a place, in rising order.
    pub fn around(&self, p: Vec3, reach: f64) -> Vec<usize> {
        let by = Vec3::new(reach, reach, reach);
        let wanted = Room { low: p - by, high: p + by };
        let mut found = Vec::new();
        let mut open = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(here) = open.pop() {
            let node = &self.nodes[here];
            if !node.room.meets(&wanted) {
                continue;
            }
            if node.second == 0 {
                let own = self.order[node.first..node.last].iter().map(|i| *i as usize);
                found.extend(own.filter(|i| self.rooms[*i].meets(&wanted)));
            } else {
                open.extend([here + 1, node.second]);
            }
        }
        found.sort_unstable();
        found
    }
}
