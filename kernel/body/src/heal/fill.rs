// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat faces that are missing.

use super::Kind;
use super::soup::{Patch, Ring, Soup, Way};
use geom::{Frame, Surface};
use num::{Result, Vec3};
use std::collections::BTreeMap;

/// How far an outline may be from its plane, in millimetres.
const FLAT: f64 = 1e-5;

/// Gives every closed flat chain of free edges a face. Those in one plane become one face with holes, or several.
pub(super) fn fill(soup: &mut Soup) -> Result<()> {
    let free: Vec<Way> = (soup.sides().into_values().filter(|sides| sides.len() == 1))
        // The new face goes along them the other way
        .map(|sides| soup.way(sides[0]).reversed())
        .collect();
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for end in free.iter().flat_map(|way| soup.ends(way)) {
        *count.entry(end).or_default() += 1;
    }
    // Where more than two free edges meet nobody knows which belong together
    let mut pool: Vec<Way> = free.into_iter().filter(|way| soup.ends(way).iter().all(|end| count[end] == 2)).collect();
    let mut planes: Vec<(Frame, Vec<Ring>)> = Vec::new();
    while let Some(first) = pool.pop() {
        let mut ways = vec![first];
        let closed = loop {
            let here = soup.root(ways[ways.len() - 1].ends[1]);
            if here == soup.root(ways[0].ends[0]) {
                break true;
            }
            let Some(i) = pool.iter().position(|way| soup.ends(way).contains(&here)) else { break false };
            let way = pool.remove(i);
            // The faces beside may still look here and there
            ways.push(if soup.root(way.ends[0]) == here { way } else { way.reversed() });
        };
        if !closed {
            continue;
        }
        let points: Vec<Vec3> =
            ways.iter().flat_map(|way| (0..32).map(|i| way.at(f64::from(i) / 32.0)).collect::<Vec<_>>()).collect();
        let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len() as f64;
        let next = points.iter().skip(1).chain([&points[0]]);
        let normal = points.iter().zip(next).fold(Vec3::ZERO, |sum, (a, b)| sum + (*a - middle).cross(*b - middle));
        let Some(frame) = Frame::around(middle, normal) else { continue };
        if points.iter().any(|p| (*p - middle).dot(frame.z).abs() > FLAT) {
            continue;
        }
        let ring = Ring { ways, turned: false };
        let same = |plane: &(Frame, Vec<Ring>)| {
            plane.0.z.cross(frame.z).length() < 1e-7 && (plane.0.origin - middle).dot(frame.z).abs() < FLAT
        };
        match planes.iter_mut().find(|plane| same(plane)) {
            Some((_, rings)) => rings.push(ring),
            None => planes.push((frame, vec![ring])),
        }
    }
    let first = soup.patches.len();
    for (frame, rings) in planes {
        soup.patches.push(Patch {
            face: u32::MAX,
            name: String::new(),
            color: None,
            surface: Surface::Plane { frame },
            flipped: false,
            rings,
            tips: Vec::new(),
            unsure: false,
            seam: false,
        });
    }
    if soup.patches.len() == first {
        return Ok(());
    }
    super::outline::direct(soup)?;
    let new: Vec<(Vec3, f64)> = (soup.patches.iter().filter(|patch| patch.face == u32::MAX))
        .map(|patch| (patch.rings[0].ways[0].middle(), patch.ways().map(|way| way.curve.length()).sum()))
        .collect();
    for (place, long) in new {
        soup.log(Kind::MissingFace, None, place, long, 0.0);
    }
    Ok(())
}
