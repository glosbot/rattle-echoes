// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Neighbours that lie in one plane.

use super::net::Net;
use geom::{Frame, Surface};
use num::Vec3;

/// A plane as its normal and the distance from the origin along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    pub normal: Vec3,
    pub height: f64,
}

impl Flat {
    /// How far a point lies above it.
    pub fn above(&self, p: Vec3) -> f64 {
        p.dot(self.normal) - self.height
    }

    /// The plane as a surface whose normal is this one.
    pub fn surface(&self) -> Option<Surface> {
        Some(Surface::Plane { frame: Frame::around(self.normal * self.height, self.normal)? })
    }
}

/// Triangles that hang together in one plane.
#[derive(Clone, Debug)]
pub struct Patch {
    pub flat: Flat,
    pub triangles: Vec<u32>,
    /// In mm².
    pub area: f64,
}

/// Every triangle in one patch: the largest triangle that is left takes all around it whose corners lie within `near` of
/// its plane, and so on. Also for each triangle the number of its patch.
pub fn patches(net: &Net, near: f64) -> (Vec<Patch>, Vec<u32>) {
    let count = net.mesh.triangles.len();
    let mut order: Vec<u32> = (0..count as u32).collect();
    order.sort_by(|&a, &b| net.normals[b as usize].length().total_cmp(&net.normals[a as usize].length()));
    let mut of = vec![u32::MAX; count];
    let mut patches: Vec<Patch> = Vec::new();
    for first in order {
        if of[first as usize] != u32::MAX {
            continue;
        }
        let number = patches.len() as u32;
        of[first as usize] = number;
        let mut triangles = vec![first];
        if let Some(normal) = net.normals[first as usize].unit() {
            let seed = Flat { normal, height: net.corners(first)[0].dot(normal) };
            let mut next = 0;
            while next < triangles.len() {
                for (t, _) in net.beyond[triangles[next] as usize].into_iter().flatten() {
                    // A triangle without a height has no direction that counts
                    let own = net.normals[t as usize];
                    let [a, b, c] = net.corners(t);
                    let long = (b - a).length().max((c - b).length()).max((a - c).length());
                    let looks = own.dot(normal) > 0.0 || own.length() <= near * long;
                    let fits = looks && [a, b, c].iter().all(|&p| seed.above(p).abs() <= near);
                    if fits && of[t as usize] == u32::MAX {
                        of[t as usize] = number;
                        triangles.push(t);
                    }
                }
                next += 1;
            }
        }
        patches.push(patch(net, triangles, near));
    }
    share(net, &mut patches, near);
    (patches, of)
}

/// The plane that fits these triangles best: their areas give the direction, their corners the height.
pub fn patch(net: &Net, triangles: Vec<u32>, near: f64) -> Patch {
    let sum = triangles.iter().fold(Vec3::ZERO, |sum, &t| sum + net.normals[t as usize]);
    let normal = sum.unit().or_else(|| net.normals[triangles[0] as usize].unit()).unwrap_or(Vec3::Z);
    let normal = straight(normal, near / net.size.max(near));
    let flat = Flat { normal, height: level(net, &triangles, normal) };
    let area = triangles.iter().map(|&t| net.normals[t as usize].length() / 2.0).sum();
    Patch { flat, triangles, area }
}

/// The middle of the heights of the corners.
fn level(net: &Net, triangles: &[u32], normal: Vec3) -> f64 {
    let heights = || triangles.iter().flat_map(|&t| net.corners(t)).map(|p| p.dot(normal));
    let (low, high) = (heights().fold(f64::INFINITY, f64::min), heights().fold(f64::NEG_INFINITY, f64::max));
    low / 2.0 + high / 2.0
}

/// A direction that differs from an axis of space by less than `angle` becomes that axis.
pub fn straight(way: Vec3, angle: f64) -> Vec3 {
    let all = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z];
    all.into_iter().find(|axis| (*axis - way).length() <= angle).unwrap_or(way)
}

/// Patches apart from each other that lie in one plane and look the same way get the plane of the largest of them, when all
/// of their corners are near it.
pub fn share(net: &Net, patches: &mut [Patch], near: f64) {
    let mut order: Vec<usize> = (0..patches.len()).collect();
    order.sort_by(|&a, &b| patches[a].flat.height.total_cmp(&patches[b].flat.height).then(a.cmp(&b)));
    let mut given = vec![false; patches.len()];
    let mut by_size = order.clone();
    by_size.sort_by(|&a, &b| patches[b].area.total_cmp(&patches[a].area).then(a.cmp(&b)));
    let mut place = vec![0; patches.len()];
    order.iter().enumerate().for_each(|(i, &p)| place[p] = i);
    for one in by_size {
        if given[one] {
            continue;
        }
        given[one] = true;
        let flat = patches[one].flat;
        let close = |i: &usize| (patches[*i].flat.height - flat.height).abs() <= 2.0 * near;
        let up = order[place[one] + 1..].iter().take_while(|i| close(i));
        let down = order[..place[one]].iter().rev().take_while(|i| close(i));
        let fits = |i: &&usize| {
            let normal = patches[**i].flat.normal;
            let on = |&t: &u32| net.corners(t).iter().all(|&p| flat.above(p).abs() <= near);
            !given[**i] && normal.dot(flat.normal) > 0.999 && patches[**i].triangles.iter().all(on)
        };
        let all: Vec<usize> = up.chain(down).filter(fits).copied().collect();
        for i in all {
            given[i] = true;
            patches[i].flat = flat;
        }
    }
}
