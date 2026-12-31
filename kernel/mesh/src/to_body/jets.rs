// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a smooth skin runs between the points of a mesh: near each place a surface of the fourth degree over its tangent
//! plane, which gives the point on the skin and its normal (Cazals and Pouget, Estimating differential quantities using
//! polynomial fitting of osculating jets, 2005).

use super::net::Net;
use super::planes::Flat;
use super::small::onto;
use num::{Vec3, solve};
use std::collections::{BTreeMap, HashMap, HashSet};

/// So many numbers has a surface of the fourth degree.
const MOST: usize = 15;
/// So many numbers have surfaces of the third, the second and the first degree.
const TERMS: [usize; 3] = [10, 6, 3];
/// A point whose normal leans more than this from that of the place belongs to another side of the skin.
const LEAST: f64 = 0.4;

/// The points of a skin with their neighbours.
pub struct Jets {
    points: HashMap<u32, Vec3>,
    beside: HashMap<u32, Vec<u32>>,
    normals: BTreeMap<u32, Vec3>,
}

impl Jets {
    /// The skin made of some triangles of a mesh.
    pub fn new(net: &Net, triangles: impl Iterator<Item = u32>) -> Jets {
        let mut jets = Jets { points: HashMap::new(), beside: HashMap::new(), normals: BTreeMap::new() };
        for t in triangles {
            let corners = net.mesh.triangles[t as usize];
            for k in 0..3 {
                let own = corners[k];
                jets.points.insert(own, net.mesh.points[own as usize]);
                let around = jets.beside.entry(own).or_default();
                for other in [corners[(k + 1) % 3], corners[(k + 2) % 3]] {
                    if !around.contains(&other) {
                        around.push(other);
                    }
                }
                let normal = jets.normals.entry(own).or_insert(Vec3::ZERO);
                *normal = *normal + net.normals[t as usize].unit().unwrap_or(Vec3::ZERO);
            }
        }
        jets.normals.values_mut().for_each(|n| *n = n.unit().unwrap_or(*n));
        jets
    }

    /// The points around some others, ring by ring, until they are enough for the fourth degree.
    fn around(&self, homes: &[u32], normal: Vec3) -> Vec<Vec3> {
        let mut seen: HashSet<u32> = homes.iter().copied().collect();
        let mut all: Vec<u32> = Vec::new();
        homes.iter().filter(|home| self.points.contains_key(home)).for_each(|&home| {
            if !all.contains(&home) {
                all.push(home);
            }
        });
        let mut from = 0;
        for ring in 0..5 {
            if ring >= 2 && all.len() >= 2 * MOST {
                break;
            }
            let end = all.len();
            for i in from..end {
                for &other in self.beside.get(&all[i]).into_iter().flatten() {
                    if seen.insert(other) && self.normals.get(&other).is_some_and(|n| n.dot(normal) > LEAST) {
                        all.push(other);
                    }
                }
            }
            from = end;
        }
        all.iter().filter_map(|p| self.points.get(p).copied()).collect()
    }

    /// The place of the skin near `p` and its normal there. `homes` are points of the mesh beside it. The place stays on the
    /// planes that are given, if there are any.
    pub fn at(&self, p: Vec3, homes: &[u32], planes: &[Flat]) -> (Vec3, Vec3) {
        let sum = homes.iter().filter_map(|home| self.normals.get(home)).fold(Vec3::ZERO, |sum, n| sum + *n);
        let mut normal = sum.unit().unwrap_or(Vec3::Z);
        let points = self.around(homes, normal);
        let size = points.iter().map(|q| (*q - p).length()).fold(1e-12, f64::max);
        let mut place = p;
        for _ in 0..4 {
            let Some((height, next)) = skin(&points, place, normal, size) else { break };
            let mut all = vec![(next, -(normal * height).dot(next))];
            all.extend(planes.iter().map(|flat| (flat.normal, flat.above(place))));
            place = place + onto(&all, size);
            normal = next;
        }
        (place, normal)
    }
}

/// The height of the skin above a place, along `normal`, and its own normal there.
fn skin(points: &[Vec3], place: Vec3, normal: Vec3, size: f64) -> Option<(f64, Vec3)> {
    let x = super::round::any_across(normal);
    let y = normal.cross(x);
    // Points at a distance count less, so that the skin passes close to a point of the mesh that is near
    let mut far: Vec<f64> = points.iter().map(|q| (*q - place).length() / size).collect();
    far.sort_by(f64::total_cmp);
    let soft = 0.02 * far.get(far.len().min(7) - 1)?.powi(2);
    let rows: Vec<([f64; MOST], f64, f64)> = points
        .iter()
        .map(|q| {
            let d = (*q - place) / size;
            let (u, v) = (d.dot(x), d.dot(y));
            let (uu, uv, vv) = (u * u, u * v, v * v);
            let row =
                [1.0, u, v, uu, uv, vv, uu * u, uu * v, u * vv, vv * v, uu * uu, uu * uv, uu * vv, uv * vv, vv * vv];
            (row, d.dot(normal), 1.0 / (d.dot(d) + soft).powi(2))
        })
        .collect();
    let found = if points.len() >= MOST + 5 { fitted::<MOST>(&rows) } else { None };
    let found = found.or_else(|| if points.len() >= TERMS[0] + 3 { fitted::<10>(&rows) } else { None });
    let found = found.or_else(|| if points.len() > TERMS[1] { fitted::<6>(&rows) } else { None });
    let [height, u, v] = found.or_else(|| if points.len() >= TERMS[2] { fitted::<3>(&rows) } else { None })?;
    Some((height * size, (normal - x * u - y * v).unit()?))
}

/// The first three numbers of the surface with `N` of them that has the smallest sum of squares.
fn fitted<const N: usize>(rows: &[([f64; MOST], f64, f64)]) -> Option<[f64; 3]> {
    let (mut m, mut right) = ([[0.0; N]; N], [0.0; N]);
    for (row, height, weight) in rows {
        for i in 0..N {
            right[i] += weight * row[i] * height;
            for j in 0..N {
                m[i][j] += weight * row[i] * row[j];
            }
        }
    }
    let found = solve(m, right)?;
    Some([found[0], found[1], found[2]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use body::Mesh;

    #[test]
    fn the_skin_of_a_ball_between_its_points() {
        // A part of a ball of 10 mm around the origin, a point every 1.2 mm
        let at = |i: u32, j: u32| {
            let (u, v) = (f64::from(i) * 0.12 - 0.54 + f64::from(j % 2) * 0.05, f64::from(j) * 0.12 - 0.54);
            Vec3::new(u.sin() * v.cos(), v.sin(), u.cos() * v.cos()) * 10.0
        };
        let mut mesh = Mesh::default();
        (0..10).for_each(|j| (0..10).for_each(|i| mesh.points.push(at(i, j))));
        for j in 0..9 {
            for i in 0..9 {
                let [a, b, c, d] = [j * 10 + i, j * 10 + i + 1, j * 10 + i + 11, j * 10 + i + 10];
                mesh.triangles.extend([[a, b, c], [a, c, d]]);
            }
        }
        mesh.surfaces = vec![0; mesh.triangles.len()];
        let net = Net::new(&mesh, 1e-4).unwrap();
        let jets = Jets::new(&net, 0..mesh.triangles.len() as u32);
        for (a, b) in [(44, 45), (55, 66), (0, 1), (90, 80)] {
            let middle = (mesh.points[a as usize] + mesh.points[b as usize]) / 2.0;
            let (place, normal) = jets.at(middle, &[a, b], &[]);
            // The middle itself lies 0.018 mm below the skin. A surface of the third degree would leave out up to
            // r^4 / (8 * 10^3) at the distance r, 0.007 mm at 2.7 mm
            assert!((place.length() - 10.0).abs() < 1.8e-3, "{}", place.length());
            assert!(normal.cross(place / 10.0).length() < 5e-3);
            let flat = Flat { normal: Vec3::Y, height: middle.y };
            let (place, _) = jets.at(middle, &[a, b], &[flat]);
            assert!(flat.above(place).abs() < 1e-9 && (place.length() - 10.0).abs() < 1.8e-3);
        }
    }
}
