// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which triangles come together when copies stand beside each other.

use super::cell::{Cell, ON};
use super::zip::Near;
use body::Body;
use num::Vec3;
use std::collections::{BTreeMap, HashMap};

/// Faces on two opposite sides of a cell that come together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twin {
    /// The place of the step in the list.
    pub step: u32,
    /// The bodies on the side where the step begins and on the one where it ends.
    pub bodies: [u32; 2],
    /// The numbers of their surfaces there, in `Shapes`.
    pub surfaces: [u32; 2],
    /// The triangles where the step begins, in rising order.
    pub low: Vec<u32>,
    /// The triangle where the step ends for each of `low`: moved by the step, that one covers it and looks the other way.
    pub high: Vec<u32>,
}

/// The step, the bodies at its beginning and end, and their surfaces there.
type Key = (u32, [u32; 2], [u32; 2]);

/// All twins of some bodies in a cell.
pub fn twins(bodies: &[&Body], cell: &Cell) -> Vec<Twin> {
    let mut found: BTreeMap<Key, Vec<(u32, u32)>> = BTreeMap::new();
    let mut sides: Vec<[Vec<(u32, u32)>; 2]> = vec![Default::default(); cell.count];
    for (number, body) in (0..).zip(bodies) {
        for (t, corners) in (0..).zip(&body.mesh.triangles) {
            if let Some((step, high)) = cell.side(corners.map(|i| body.mesh.points[i as usize])) {
                sides[step][usize::from(high)].push((number, t));
            }
        }
    }
    let corners = |(number, t): (u32, u32)| -> [Vec3; 3] {
        let mesh = &bodies[number as usize].mesh;
        mesh.triangles[t as usize].map(|i| mesh.points[i as usize])
    };
    for (step, [low, high]) in sides.iter().enumerate() {
        let mut near = Near::new(ON);
        let mut known: HashMap<[u32; 3], (u32, u32)> = HashMap::new();
        for &own in low {
            let [a, b, c] = corners(own).map(|p| near.number(p));
            known.insert(first_lowest([a, b, c]), own);
        }
        for &own in high {
            let places = corners(own).map(|p| near.find(p - cell.steps[step]));
            let [Some(a), Some(b), Some(c)] = places else { continue };
            if let Some(&other) = known.get(&first_lowest([a, c, b])) {
                let surface = |(number, t): (u32, u32)| bodies[number as usize].mesh.surfaces[t as usize];
                let key = (step as u32, [other.0, own.0], [surface(other), surface(own)]);
                found.entry(key).or_default().push((other.1, own.1));
            }
        }
    }
    let made = found.into_iter().map(|((step, bodies, surfaces), mut pairs)| {
        pairs.sort_unstable();
        let (low, high) = pairs.into_iter().unzip();
        Twin { step, bodies, surfaces, low, high }
    });
    made.collect()
}

/// The same way around, from the lowest number on.
fn first_lowest([a, b, c]: [u32; 3]) -> [u32; 3] {
    if a < b && a < c {
        [a, b, c]
    } else if b < c {
        [b, c, a]
    } else {
        [c, a, b]
    }
}
