// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rooms between the triangles of a net, and which bodies each room belongs to.
//!
//! Around every side the triangles are sorted by their angle: what lies between one and the next belongs to one room. So
//! the two sides of all triangles fall into groups. A part that hangs together has one group outside of it; it belongs
//! to the smallest room of another part around it, or to the endless room.

use super::net::Net;
use crate::solid::bounds::Bounds;
use crate::solid::meet::Groups;
use crate::solid::part::solid_angle;
use num::{Vec3, side_of_plane};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// The endless room around everything.
pub const OUTSIDE: u32 = 0;

pub struct Cells {
    /// The rooms in front of each triangle and behind it. In front is where a triangle with its corners in rising order
    /// looks.
    pub beside: Vec<[u32; 2]>,
    /// For each room the solids that it lies in, in rising order.
    pub inside: Vec<Vec<u32>>,
    /// The volume between the facets; infinite for the endless room.
    pub volume: Vec<f64>,
}

/// Six times the volume between a triangle and a point.
fn wedge(t: &[Vec3; 3], from: Vec3) -> f64 {
    let [a, b, c] = t.map(|p| p - from);
    a.dot(b.cross(c))
}

impl Cells {
    pub fn new(net: &Net) -> Result<Cells, String> {
        let count = net.triangles.len();
        // Side 2 t is the front of triangle t, 2 t + 1 its back
        let mut group = Groups::new(2 * count);
        let mut part = Groups::new(count);
        for around in sides(net) {
            for (i, &(_, t, forward)) in around.iter().enumerate() {
                let (_, next, next_forward) = around[(i + 1) % around.len()];
                // A triangle that runs along the side looks to where the angles rise
                group.join(2 * t + u32::from(!forward), 2 * next + u32::from(next_forward));
                part.join(t, next);
            }
        }
        let mut parts: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for t in 0..count as u32 {
            parts.entry(part.of(t)).or_default().push(t);
        }
        let parts: Vec<Part> = parts.into_values().map(|own| Part::new(net, own, &mut group)).collect();
        // The rooms by the group that stands for them
        let mut room: BTreeMap<u32, u32> = BTreeMap::new();
        let mut volume = vec![f64::INFINITY];
        for part in &parts {
            part.check(net)?;
            for &(root, size) in &part.rooms {
                if root != part.outer {
                    room.insert(root, volume.len() as u32);
                    volume.push(size);
                }
            }
        }
        for (i, part) in parts.iter().enumerate() {
            let mut home = (f64::INFINITY, OUTSIDE);
            for (_, other) in parts.iter().enumerate().filter(|(j, other)| *j != i && other.bounds.holds(part.sample)) {
                for (root, size) in other.around(net, part.sample, &mut group) {
                    if size < home.0 {
                        home = (size, room.get(&root).copied().unwrap_or(OUTSIDE));
                    }
                }
            }
            room.insert(part.outer, home.1);
            if home.1 != OUTSIDE {
                volume[home.1 as usize] -= part.size;
            }
        }
        // A part can have a home that is found later: `room` gives numbers of rooms, never of outer groups
        let mut beside = Vec::with_capacity(count);
        for t in 0..count as u32 {
            beside.push([2 * t, 2 * t + 1].map(|side| room.get(&group.of(side)).copied().unwrap_or(OUTSIDE)));
        }
        let inside = depths(net, &beside, volume.len())?;
        Ok(Cells { beside, inside, volume })
    }
}

/// Triangles this close to each other around a side, as an angle, are put in order by the exact test.
const CLOSE: f64 = 1e-3;

/// For each side of the net its triangles by their angle around it: the angle, the number, and whether the triangle runs
/// from the lower point to the higher one. Where there are two, the angle only says which one is the first.
pub fn sides(net: &Net) -> Vec<Vec<(f64, u32, bool)>> {
    // Both ends in one number, the lower one first: that sorts faster
    let mut all: Vec<(u64, u32, u8)> = Vec::with_capacity(3 * net.triangles.len());
    for (i, t) in net.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            all.push((u64::from(a.min(b)) << 32 | u64::from(a.max(b)), i as u32, k as u8));
        }
    }
    all.sort_unstable();
    let mut sides = Vec::new();
    for same in all.chunk_by(|a, b| a.0 == b.0) {
        let (low, high) = ((same[0].0 >> 32) as u32, same[0].0 as u32);
        let forward = |t: u32, k: u8| net.triangles[t as usize][k as usize] == low;
        if let [(_, one, k), (_, two, l)] = *same {
            // Two have one order only, whatever the angle between them
            sides.push(vec![(0.0, one, forward(one, k)), (PI, two, forward(two, l))]);
            continue;
        }
        let from = net.pool.at(low);
        let way = (net.pool.at(high) - from).unit().unwrap_or(Vec3::Z);
        let tip = |t: u32, k: u8| net.pool.at(net.triangles[t as usize][(k as usize + 2) % 3]);
        // On which side of the one triangle the other one goes on: above where its angle is greater
        let exactly = |one: (u64, u32, u8), other: (u64, u32, u8)| {
            side_of_plane(from, net.pool.at(high), tip(one.1, one.2), tip(other.1, other.2))
        };
        let mut around = Vec::with_capacity(same.len());
        let (mut u, mut v) = (Vec3::ZERO, Vec3::ZERO);
        for (n, &(_, t, k)) in same.iter().enumerate() {
            let tip = tip(t, k) - from;
            let across = tip - way * tip.dot(way);
            if n == 0 {
                u = across.unit().unwrap_or(Vec3::X);
                v = way.cross(u);
            }
            // The first one is at 0, not at a full turn, whatever the rounding says
            let mut angle = if n == 0 { 0.0 } else { across.dot(v).atan2(across.dot(u)).rem_euclid(TAU) };
            if n > 0 && angle.min(TAU - angle) < CLOSE {
                angle = match exactly(same[0], (0, t, k)) {
                    Ordering::Greater => angle.min(TAU - angle),
                    Ordering::Less => angle.max(TAU - angle),
                    Ordering::Equal => angle,
                };
            }
            around.push((angle, t, forward(t, k), k));
        }
        around.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // Neighbours that rounding could have exchanged change places until they fit; so few of them need no better way
        for end in 2..around.len() {
            for i in (2..=end).rev() {
                let (a, b) = (around[i - 1], around[i]);
                if b.0 - a.0 >= CLOSE || exactly((0, a.1, a.3), (0, b.1, b.3)) != Ordering::Less {
                    break;
                }
                around.swap(i - 1, i);
            }
        }
        let around = around.into_iter().map(|(angle, t, forward, _)| (angle, t, forward)).collect();
        sides.push(around);
    }
    sides
}

/// Triangles that hang together along sides.
struct Part {
    triangles: Vec<u32>,
    bounds: Bounds,
    /// The groups of its sides, each with the volume that it encloses. What is around the part has a volume below 0.
    rooms: Vec<(u32, f64)>,
    outer: u32,
    /// The volume of all its rooms together.
    size: f64,
    area: f64,
    /// A point of the part that no other one has.
    sample: Vec3,
}

impl Part {
    fn new(net: &Net, triangles: Vec<u32>, group: &mut Groups) -> Part {
        let mut bounds = Bounds::NOTHING;
        let mut largest = (-1.0, Vec3::ZERO);
        let mut area = 0.0;
        for &t in &triangles {
            let corners = net.place(t as usize);
            corners.iter().for_each(|&p| bounds.add(p));
            let own = (corners[1] - corners[0]).cross(corners[2] - corners[0]).length();
            area += own / 2.0;
            if own > largest.0 {
                largest = (own, corners[0] * 0.41 + corners[1] * 0.27 + corners[2] * 0.32);
            }
        }
        let middle = (bounds.low + bounds.high) / 2.0;
        let mut rooms: BTreeMap<u32, f64> = BTreeMap::new();
        for &t in &triangles {
            let size = wedge(&net.place(t as usize), middle) / 6.0;
            *rooms.entry(group.of(2 * t)).or_insert(0.0) -= size;
            *rooms.entry(group.of(2 * t + 1)).or_insert(0.0) += size;
        }
        let rooms: Vec<(u32, f64)> = rooms.into_iter().collect();
        let least = rooms.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        Part { triangles, bounds, rooms, outer: least.0, size: -least.1, area, sample: largest.1 }
    }

    /// Only what is around the part may have a volume below 0.
    fn check(&self, net: &Net) -> Result<(), String> {
        let slack = 4.0 * net.pool.reach * self.area;
        match self.rooms.iter().find(|(root, size)| *root != self.outer && *size < -slack) {
            Some((_, size)) => Err(format!("a room has the volume {size}")),
            None => Ok(()),
        }
    }

    /// The rooms of this part that a point lies in.
    fn around(&self, net: &Net, p: Vec3, group: &mut Groups) -> Vec<(u32, f64)> {
        let mut seen: BTreeMap<u32, f64> = BTreeMap::new();
        for &t in &self.triangles {
            let angle = solid_angle(&net.place(t as usize), p);
            *seen.entry(group.of(2 * t)).or_insert(0.0) -= angle;
            *seen.entry(group.of(2 * t + 1)).or_insert(0.0) += angle;
        }
        self.rooms.iter().copied().filter(|(root, _)| *root != self.outer && seen[root] > TAU).collect()
    }
}

/// The solids that each room lies in: from the endless room through one triangle after the other.
fn depths(net: &Net, beside: &[[u32; 2]], count: usize) -> Result<Vec<Vec<u32>>, String> {
    let mut doors: Vec<Vec<(u32, u32)>> = vec![Vec::new(); count];
    for (t, &[front, back]) in beside.iter().enumerate() {
        if front != back {
            doors[front as usize].push((back, t as u32));
            doors[back as usize].push((front, t as u32));
        } else if net.solids(t).next().is_some() {
            return Err("a room goes on through the skin of a solid".to_string());
        }
    }
    let mut depth: Vec<Option<BTreeMap<u32, i32>>> = vec![None; count];
    depth[OUTSIDE as usize] = Some(BTreeMap::new());
    let mut waiting = vec![OUTSIDE];
    while let Some(room) = waiting.pop() {
        let own = depth[room as usize].clone().unwrap_or_default();
        for &(next, t) in &doors[room as usize] {
            let mut there = own.clone();
            // Whoever goes from the front to the back of a triangle that looks out of a solid gets into it
            let inwards = beside[t as usize][0] == room;
            for tag in net.solids(t as usize) {
                let step = if tag.forward == inwards { 1 } else { -1 };
                let deep = there.entry(tag.thing).or_insert(0);
                *deep += step;
                if *deep == 0 {
                    there.remove(&tag.thing);
                }
            }
            match &depth[next as usize] {
                Some(known) if *known != there => return Err("the skins of the solids do not fit together".to_string()),
                Some(_) => {}
                None => {
                    depth[next as usize] = Some(there);
                    waiting.push(next);
                }
            }
        }
    }
    let mut inside = Vec::with_capacity(count);
    for depth in depth {
        let depth = depth.ok_or("a room has no way out")?;
        if let Some((thing, _)) = depth.iter().find(|(_, deep)| **deep < 0) {
            return Err(format!("the faces of body {} look inwards", thing + 1));
        }
        inside.push(depth.into_keys().collect());
    }
    Ok(inside)
}
