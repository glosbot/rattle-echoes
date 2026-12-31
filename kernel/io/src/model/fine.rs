// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How closely triangles follow the exact surfaces, chosen by the caller.

use super::Triangles;
use crate::Error;
use geom::DISTANCE;
use num::Vec3;
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_6;

/// The most triangles that dividing long ones may give one part.
const MOST: usize = 50_000_000;
/// Every pass halves the sides that are too long, so no more passes are needed for any size.
const PASSES: usize = 200;

/// How closely the triangles of a file follow the exact surfaces. The bodies of the kernel stay within 0.002 mm of them,
/// which makes large files; a printer or a picture needs less.
///
/// Neighbouring faces keep the same points along their common edge, so a closed body stays closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fineness {
    /// How far a triangle may be from the surface, in millimetres, not below 0.002. Where a surface bends unevenly, it can
    /// be up to half as much farther away.
    pub distance: f64,
    /// The largest angle between the normals at the corners of a triangle, and between two pieces of an edge, in radians.
    pub angle: f64,
    /// Longer sides are halved until none is longer than this, in millimetres.
    pub longest: Option<f64>,
}

impl Fineness {
    /// For a quick look: 0.2 mm and 30 degrees.
    pub const LOW: Fineness = Fineness { distance: 0.2, angle: FRAC_PI_6, longest: None };
    /// For most prints: 0.05 mm and 15 degrees.
    pub const MEDIUM: Fineness = Fineness { distance: 0.05, angle: FRAC_PI_6 / 2.0, longest: None };
    /// For fine prints: 0.01 mm and 5 degrees.
    pub const HIGH: Fineness = Fineness { distance: 0.01, angle: FRAC_PI_6 / 6.0, longest: None };

    /// Whether these are sizes that can be kept.
    pub(super) fn check(&self) -> Result<(), Error> {
        let wrong = |what: &str| Err(Error::new("the fineness", what));
        if !(self.distance >= DISTANCE && self.distance.is_finite()) {
            return wrong("the distance from the surface is at least 0.002 mm, which the bodies have");
        }
        if !(self.angle > 0.0 && self.angle.is_finite()) {
            return wrong("the angle has to be above 0");
        }
        if self.longest.is_some_and(|longest| !(longest > 0.0)) {
            return wrong("the longest side has to be above 0");
        }
        Ok(())
    }

    /// Halves sides until all triangles have the sizes that were asked for. A side is halved for both of its triangles.
    pub(super) fn divide(&self, part: &mut Triangles) -> Result<(), Error> {
        let Some(longest) = self.longest else { return Ok(()) };
        let name = part.name.clone();
        let too_many = || Error::new(&name, "so small triangles would be more than 50 million");
        // None of them is larger than one with three equal sides
        if part.area() > MOST as f64 * longest * longest * 3f64.sqrt() / 4.0 {
            return Err(too_many());
        }
        for _ in 0..PASSES {
            let mut middles: HashMap<[u32; 2], u32> = HashMap::new();
            for (corners, points) in part.triangles.iter().zip(part.corners()) {
                for i in 0..3 {
                    if (points[(i + 1) % 3] - points[i]).length() > longest {
                        middles.insert(side(corners[i], corners[(i + 1) % 3]), 0);
                    }
                }
            }
            if middles.is_empty() {
                return Ok(());
            }
            if part.triangles.len() + 2 * middles.len() > MOST {
                return Err(too_many());
            }
            halve(part, &mut middles);
        }
        Err(Error::new(&part.name, "its triangles do not get the size that was asked for"))
    }
}

fn side(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// Divides every triangle at the middles of those of its sides that are named.
fn halve(part: &mut Triangles, middles: &mut HashMap<[u32; 2], u32>) {
    // In the order of the triangles, so that the same input gives the same numbers
    for corners in &part.triangles {
        for i in 0..3 {
            let [a, b] = side(corners[i], corners[(i + 1) % 3]);
            if let Some(middle) = middles.get_mut(&[a, b])
                && *middle == 0
            {
                *middle = part.points.len() as u32;
                part.points.push((part.points[a as usize] + part.points[b as usize]) / 2.0);
            }
        }
    }
    let old = std::mem::take(&mut part.triangles);
    let (looks, normals) = (std::mem::take(&mut part.looks), std::mem::take(&mut part.normals));
    for (number, corners) in old.into_iter().enumerate() {
        let middle = [0, 1, 2].map(|i| middles.get(&side(corners[i], corners[(i + 1) % 3])).copied());
        // Corners 0 to 2, and 3 to 5 for the middles of the sides behind them
        let pieces: &[[usize; 3]] = match middle.map(|m| m.is_some()) {
            [false, false, false] => &[[0, 1, 2]],
            [true, false, false] => &[[0, 3, 2], [3, 1, 2]],
            [false, true, false] => &[[1, 4, 0], [4, 2, 0]],
            [false, false, true] => &[[2, 5, 1], [5, 0, 1]],
            [true, true, false] => &[[3, 1, 4], [0, 3, 4], [0, 4, 2]],
            [false, true, true] => &[[4, 2, 5], [1, 4, 5], [1, 5, 0]],
            [true, false, true] => &[[5, 0, 3], [2, 5, 3], [2, 3, 1]],
            [true, true, true] => &[[0, 3, 5], [3, 1, 4], [5, 4, 2], [3, 4, 5]],
        };
        let point = |i: usize| if i < 3 { corners[i] } else { middle[i - 3].unwrap_or(corners[i - 3]) };
        for piece in pieces {
            part.triangles.push(piece.map(point));
            if let Some(look) = looks.get(number) {
                part.looks.push(*look);
            }
            if let Some(normals) = normals.get(number) {
                part.normals.push(
                    piece.map(|i| if i < 3 { normals[i] } else { between(normals[i - 3], normals[(i - 2) % 3]) }),
                );
            }
        }
    }
}

/// The normal in the middle between two.
fn between(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let sum = [0, 1, 2].map(|i| f64::from(a[i]) + f64::from(b[i]));
    let sum = Vec3::new(sum[0], sum[1], sum[2]);
    sum.unit().map_or(a, |v| [v.x as f32, v.y as f32, v.z as f32])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles of a square of 8 mm, whose diagonal both share.
    fn square() -> Triangles {
        let points = [[0., 0.], [8., 0.], [8., 8.], [0., 8.]].map(|[x, y]| Vec3::new(x, y, 0.0)).to_vec();
        Triangles { name: "square".into(), points, triangles: vec![[0, 1, 2], [0, 2, 3]], ..Triangles::default() }
    }

    #[test]
    fn sides_are_halved_for_both_neighbours() {
        let mut part = square();
        let how = Fineness { longest: Some(5.7), ..Fineness::LOW };
        how.divide(&mut part).unwrap();
        // All five sides are longer than 5.7: four triangles from each. The halves have 4 and 5.657 mm
        assert_eq!((part.triangles.len(), part.points.len()), (8, 9));
        assert!((part.area() - 64.0).abs() < 1e-12);
        assert!(part.corners().all(|[a, b, c]| (b - a).cross(c - a).z > 0.0));
        // No side is there twice in one direction, and the eight outer halves have no partner
        let mut sides: Vec<[u32; 2]> =
            part.triangles.iter().flat_map(|[a, b, c]| [[*a, *b], [*b, *c], [*c, *a]]).collect();
        sides.sort_unstable();
        assert!(sides.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(sides.iter().filter(|[a, b]| sides.binary_search(&[*b, *a]).is_err()).count(), 8);
    }

    #[test]
    fn sizes_that_cannot_be_kept_are_errors() {
        for how in [
            Fineness { distance: 0.001, ..Fineness::HIGH },
            Fineness { distance: f64::NAN, ..Fineness::HIGH },
            Fineness { angle: 0.0, ..Fineness::HIGH },
            Fineness { longest: Some(0.0), ..Fineness::HIGH },
        ] {
            assert!(how.check().is_err(), "{how:?}");
        }
        let error = Fineness { longest: Some(1e-4), ..Fineness::HIGH }.divide(&mut square()).unwrap_err();
        assert!(error.to_string().contains("50 million"), "{error}");
    }
}
