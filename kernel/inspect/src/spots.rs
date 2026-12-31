// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places spread over the faces of a body.

use crate::Subject;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// A place on a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The number of the face in the topology.
    pub face: u32,
    /// The parameters on the surface of the face.
    pub u: f64,
    /// See `u`.
    pub v: f64,
    /// The point on the exact surface, in millimetres.
    pub point: Vec3,
    /// Out of the body, with length 1.
    pub normal: Vec3,
    /// The area for which this place stands, in mm²; 0 for a place that was asked for alone.
    pub area: f64,
}

/// More places than this are refused: a finer grid than anybody needs, or a mistake in the unit.
const MOST: f64 = 4e6;

impl Subject<'_> {
    /// Places spread over all faces, or over the faces with these numbers, about `spacing` millimetres from each other or
    /// closer, and at least one on every face. They lie on the exact surfaces, and the area that they stand for adds up to
    /// that of the triangles.
    ///
    /// An `Argument` for a spacing that is not above 0, a `Limit` for more than four million places.
    pub fn spots(&self, spacing: f64, faces: Option<&[u32]>) -> Result<Vec<Spot>> {
        if !(spacing > 0.0) {
            return Err(Error::argument("the distance between two places must be above 0"));
        }
        let all: Vec<u32>;
        let faces = match faces {
            Some(faces) => faces,
            None => {
                all = (0..self.topology.faces.len() as u32).collect();
                &all
            }
        };
        let mesh = &self.body.mesh;
        let mut spots = Vec::new();
        for &number in faces {
            let ground = self.ground(number)?;
            // Small triangles lie together in cells as wide as the distance; the one in the middle of a cell speaks for it.
            let mut cells: BTreeMap<[i64; 3], Vec<(f64, Vec3)>> = BTreeMap::new();
            for &t in &self.topology.faces[number as usize].triangles {
                let mut open = vec![mesh.triangles[t as usize].map(|i| mesh.points[i as usize])];
                let [a, b, c] = open[0];
                if spots.len() as f64 + (b - a).cross(c - a).length() / (spacing * spacing) > MOST {
                    return Err(Error::limit("so many places on a body take too long, a larger distance is needed"));
                }
                while let Some([a, b, c]) = open.pop() {
                    let sides = [(a - b).length(), (b - c).length(), (c - a).length()];
                    let longest = sides[0].max(sides[1]).max(sides[2]);
                    let area = 0.5 * (b - a).cross(c - a).length();
                    // Two triangles of a square have places about two thirds of a side apart. A needle is not cut into
                    // more pieces than its area asks for.
                    if longest > 1.2 * spacing && area > 0.02 * spacing * spacing {
                        let [a, b, c] = match longest {
                            side if side == sides[0] => [a, b, c],
                            side if side == sides[1] => [b, c, a],
                            _ => [c, a, b],
                        };
                        let middle = (a + b) * 0.5;
                        open.extend([[a, middle, c], [middle, b, c]]);
                        continue;
                    }
                    let middle = (a + b + c) / 3.0;
                    let cell = [middle.x, middle.y, middle.z].map(|x| (x / spacing).floor() as i64);
                    cells.entry(cell).or_default().push((area, middle));
                }
            }
            for pieces in cells.into_values() {
                let area: f64 = pieces.iter().map(|piece| piece.0).sum();
                let sum = pieces.iter().fold(Vec3::ZERO, |sum, (area, p)| sum + *p * *area);
                let centre = if area > 0.0 { sum / area } else { pieces[0].1 };
                let away = |piece: &&(f64, Vec3)| (piece.1 - centre).length();
                let Some(&(_, middle)) = pieces.iter().min_by(|a, b| away(a).total_cmp(&away(b))) else { continue };
                let foot = ground.place(middle);
                // A tip has no direction; what lies beside it speaks for it.
                let Some(normal) = ground.out(foot.u, foot.v) else { continue };
                let point = ground.surface.point(foot.u, foot.v);
                spots.push(Spot { face: number, u: foot.u, v: foot.v, point, normal, area });
            }
        }
        Ok(spots)
    }
}
