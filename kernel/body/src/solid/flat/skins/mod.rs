// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What lies above each other at a point, and which of it counts.

mod crossing;
mod near;

use super::{APART, SAME, SAME_WAY, SNAP};
use crate::Mesh;
use crate::measure::Ground;
use crate::solid::TOLERANCE;
use crate::solid::decide::distance_to_triangle;
use crate::solid::shape::normal;
use geom::Surface;
use near::Near;
use num::Vec3;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Skins that cross count as equally high within this, in mm.
pub const EVEN: f64 = 1e-9;
/// Facets of a surface that is strongly bent look by an angle with this cosine beside it.
pub const SAME_FACET: f64 = 0.7;

/// A body that went into an operation. Of a tool the inside looks out of what is left.
pub struct Part<'a> {
    pub mesh: &'a Mesh,
    pub tool: bool,
}

/// The skins of the bodies that went in.
pub struct Skins<'a> {
    pub surfaces: &'a [Surface],
    grounds: Vec<OnceCell<Ground<'a>>>,
    bodies: Vec<(Near<'a>, &'a Part<'a>)>,
    /// The first body that has a surface.
    first: BTreeMap<u32, usize>,
    /// Whether the outermost skin counts, as for a join.
    outer: bool,
}

/// What lies above each other at a point.
#[derive(Clone)]
pub struct Spot {
    /// To the outside.
    pub way: Vec3,
    /// All surfaces there that look this way.
    pub here: BTreeSet<u32>,
    /// Those of the skins that can cross there.
    pub near: BTreeSet<u32>,
    /// Whether these skins are of more than one body.
    pub met: bool,
    /// Those that count, more than one on a border.
    pub top: BTreeSet<u32>,
    /// Those of them that end there, because the point is on an edge that a body had before.
    pub ending: BTreeSet<u32>,
    /// The surfaces beside that edge that look another way.
    pub rims: Vec<u32>,
    /// The same for an edge that another skin covers.
    pub hidden: Vec<u32>,
    /// Surfaces that rise at the edge on which the point is, so that no other skin counts behind it.
    pub rises: Vec<u32>,
    /// The skin that ends there and the one that goes on are the same, so that nothing is left of the wall between them.
    pub flush: bool,
    /// Nothing can say better than this point itself where it has to be.
    pub fixed: bool,
    /// Faces beside the point that look another way.
    pub steep: BTreeSet<u32>,
}

/// The skin of one body at a point; two surfaces at an edge between them.
struct Layer {
    own: BTreeSet<u32>,
    rank: f64,
    /// Surfaces whose facets stop just short of the point, as they do inside a curved border.
    beside: BTreeSet<u32>,
    /// Surfaces close by that look another way.
    steep: BTreeSet<u32>,
    /// Those of them in which the skin ends at the point, so that behind them the next deeper one counts.
    rims: Vec<u32>,
    /// Those in which it ends, too, but behind which nothing else counts.
    rises: Vec<u32>,
}

/// A triangle of a body and its surface.
type Facet = (u32, [Vec3; 3]);

impl<'a> Skins<'a> {
    pub fn new(surfaces: &'a [Surface], outer: bool) -> Skins<'a> {
        let grounds = surfaces.iter().map(|_| OnceCell::new()).collect();
        Skins { surfaces, grounds, bodies: Vec::new(), first: BTreeMap::new(), outer }
    }

    /// The same with the bodies, so that it can say what lies at a point.
    pub fn with(mut self, parts: &'a [Part<'a>]) -> Skins<'a> {
        for (i, part) in parts.iter().enumerate() {
            self.bodies.push((Near::new(part.mesh), part));
            part.mesh.surfaces.iter().for_each(|&surface| {
                self.first.entry(surface).or_insert(i);
            });
        }
        self
    }

    pub fn ground(&self, surface: u32) -> &Ground<'a> {
        let i = surface as usize;
        self.grounds[i].get_or_init(|| Ground::new(&self.surfaces[i]))
    }

    /// How far a point lies above a surface, and the normal there.
    pub fn off(&self, surface: u32, p: Vec3) -> Option<(f64, Vec3)> {
        let ground = self.ground(surface);
        let foot = ground.nearest(p);
        Some((foot.distance, ground.normal(&foot)?))
    }

    /// How high a surface lies above a point, and its direction there. `None` where it ends or looks another way.
    pub fn height(&self, surface: u32, p: Vec3, way: Vec3) -> Option<(f64, Vec3)> {
        let ground = self.ground(surface);
        let foot = ground.nearest(p);
        let normal = ground.normal(&foot)?;
        let off = p - ground.surface.point(foot.u, foot.v);
        let up = off.dot(normal);
        let sign = normal.dot(way).signum();
        let ends = (off - normal * up).length() > APART;
        (!ends && normal.dot(way) * sign > SAME_WAY).then(|| (-sign * up, normal * sign))
    }

    /// What counts for being the skin of the result.
    fn rank(&self, height: f64) -> f64 {
        if self.outer { height } else { -height }
    }

    /// The highest of some surfaces at a point, of those that reach so far.
    pub fn best(&self, surfaces: &BTreeSet<u32>, p: Vec3, way: Vec3) -> Option<(f64, u32)> {
        let ranks = surfaces.iter().filter_map(|&surface| Some((self.rank(self.height(surface, p, way)?.0), surface)));
        ranks.reduce(|best, other| if other.0 > best.0 { other } else { best })
    }

    /// The surface that counts at a point. Of those that are one there it is that of the first body.
    pub fn first(&self, surfaces: &BTreeSet<u32>, p: Vec3, way: Vec3) -> Option<u32> {
        let least = self.best(surfaces, p, way)?.0 - SAME;
        let is_best = |surface: &u32| self.height(*surface, p, way).is_some_and(|height| self.rank(height.0) >= least);
        let body = |surface: &u32| self.first.get(surface).copied().unwrap_or(usize::MAX);
        surfaces.iter().copied().filter(is_best).min_by_key(body)
    }

    /// The direction to the outside at a point of a surface.
    pub fn way(&self, p: Vec3, surface: u32) -> Option<Vec3> {
        self.bodies.iter().find_map(|(near, part)| {
            let mut own = near.at(p, 1.5 * APART).into_iter().filter(|t| part.mesh.surfaces[*t as usize] == surface);
            own.find_map(|t| facing(part, t)).map(|(_, normal)| self.exact(surface, p, normal))
        })
    }

    /// The direction of a surface at a point where one of its facets looks to `normal`.
    fn exact(&self, surface: u32, p: Vec3, normal: Vec3) -> Vec3 {
        let exact = self.off(surface, p).map(|(_, exact)| exact * exact.dot(normal).signum());
        // At a bend of the surface it can be the direction of the other side
        exact.filter(|exact| exact.dot(normal) > SAME_FACET).unwrap_or(normal)
    }

    /// The skin that each body has at a point, among those that look this way. The point is said to lie on `rims`.
    /// `None` where that is not clear.
    fn layers(&self, p: Vec3, way: Vec3, rims: &[u32]) -> Option<Vec<Layer>> {
        let mut layers = Vec::new();
        for (near, part) in &self.bodies {
            let (mut own, mut beside) = (BTreeSet::new(), BTreeMap::<u32, Vec<[Vec3; 3]>>::new());
            let (mut steep, mut skin) = (BTreeMap::new(), Vec::new());
            let (mut thin, mut close, mut exact) = (false, Vec::new(), BTreeMap::new());
            for t in near.at(p, 1.5 * APART) {
                let Some((corners, normal)) = facing(part, t) else {
                    thin = true;
                    continue;
                };
                let surface = part.mesh.surfaces[t as usize];
                let facing = *exact.entry(surface).or_insert_with(|| self.exact(surface, p, normal));
                let along = if facing.dot(normal) > SAME_FACET { facing } else { normal }.dot(way);
                if along < SAME_WAY {
                    if along > -SAME_WAY {
                        steep.insert(surface, normal);
                    }
                    continue;
                }
                skin.push((surface, corners));
                let above = normal.dot(p - corners[0]).abs();
                let distance = distance_to_triangle(p, &corners);
                let aside = (distance * distance - above * above).max(0.0).sqrt();
                if aside <= TOLERANCE {
                    own.insert(surface);
                } else if aside <= APART {
                    close.push((surface, corners, aside <= 0.3 * above));
                }
            }
            for (surface, corners, over) in close {
                // At a bend of the facets the point is beside them, but not past the end of the skin
                if over && !own.contains(&surface) && !steep.keys().any(|e| self.is_past(*e, p, corners)) {
                    own.insert(surface);
                } else {
                    beside.entry(surface).or_default().push(corners);
                }
            }
            // A face with a sharp bend does not end in it
            steep.retain(|surface, _| !own.contains(surface) && !beside.contains_key(surface));
            let is_on = |e: &u32| rims.contains(e) || self.off(*e, p).is_some_and(|(off, _)| off.abs() <= SNAP);
            let mut ends: Vec<(u32, Vec3)> = steep.iter().map(|(e, normal)| (*e, *normal)).collect();
            ends.retain(|(e, _)| is_on(e));
            if !ends.is_empty() {
                let ways: Vec<Vec3> = ends.iter().map(|end| way.cross(end.1)).collect();
                beside.retain(|_, facets| facets.iter().any(|corners| reaches(corners, p, &ways)));
                own.extend(std::mem::take(&mut beside).into_keys());
            }
            let (rims, rises): (Vec<_>, Vec<_>) =
                ends.into_iter().partition(|(e, normal)| self.is_falling(*e, p, *normal, &skin));
            let [rims, rises] = [rims, rises].map(|ends| ends.into_iter().map(|end| end.0).collect());
            if own.is_empty() {
                if thin {
                    return None;
                }
                continue;
            }
            let rank = self.skin(&own, &skin, p, way)?;
            let beside = beside.into_keys().filter(|surface| !own.contains(surface)).collect();
            layers.push(Layer { own, rank, beside, steep: steep.into_keys().collect(), rims, rises });
        }
        Some(layers)
    }

    /// Whether a point lies on the other side of a surface than a triangle that ends there.
    fn is_past(&self, surface: u32, p: Vec3, corners: [Vec3; 3]) -> bool {
        let off = |p: Vec3| self.off(surface, p).map_or(0.0, |(off, _)| off);
        let own = off(p);
        let far = corners.into_iter().map(off).fold(0.0, |far: f64, off| if off.abs() > far.abs() { off } else { far });
        own.abs() > SNAP && own.signum() != far.signum()
    }

    /// Whether the next deeper skin counts behind the surface in which a skin ends. `normal` is its direction there.
    ///
    /// The skin that ends lies behind this face, or before it where the inner one counts. A wall in the body itself has a
    /// skin on both sides.
    fn is_falling(&self, surface: u32, p: Vec3, normal: Vec3, skin: &[Facet]) -> bool {
        let Some((_, exact)) = self.off(surface, p) else { return false };
        let side = if self.outer { -exact.dot(normal) } else { exact.dot(normal) }.signum();
        let is_there = |p: Vec3| self.off(surface, p).is_some_and(|(off, _)| off * side > SNAP);
        skin.iter().flat_map(|facet| facet.1).any(is_there)
    }

    /// The rank of the skin of one body at a point where its surfaces `own` meet. At a bulge the lowest of them is the skin,
    /// in a dent the highest, as its facets around show.
    fn skin(&self, own: &BTreeSet<u32>, facets: &[Facet], p: Vec3, way: Vec3) -> Option<f64> {
        let heights = |p: Vec3| own.iter().filter_map(move |&surface| Some((self.height(surface, p, way)?.0, surface)));
        if own.len() == 1 {
            return Some(self.rank(heights(p).next()?.0));
        }
        let mut most = 0.0f64;
        for (surface, corner) in facets.iter().flat_map(|(surface, corners)| corners.map(|corner| (*surface, corner))) {
            let Some(height) = self.height(surface, corner, way).filter(|_| own.contains(&surface)) else { continue };
            for (other, _) in heights(corner).filter(|other| other.1 != surface) {
                let above = height.0 - other;
                most = if above.abs() > most.abs() { above } else { most };
            }
        }
        if most.abs() <= SAME {
            // Where the surfaces end at the edge between them, only their directions there tell
            let normals = own.iter().filter_map(|&surface| Some((surface, self.height(surface, p, way)?.1)));
            let normals: BTreeMap<u32, Vec3> = normals.collect();
            for (surface, corners) in facets {
                let Some(normal) = normals.get(surface) else { continue };
                let middle = (corners[0] + corners[1] + corners[2]) / 3.0 - p;
                let along = middle - *normal * normal.dot(middle);
                for (_, other) in normals.iter().filter(|other| other.0 != surface) {
                    let above = other.dot(along);
                    most = if above.abs() > most.abs() { above } else { most };
                }
            }
        }
        let all = heights(p).map(|height| height.0);
        all.reduce(|a, b| if most > 0.0 { a.max(b) } else { a.min(b) }).map(|height| self.rank(height))
    }

    /// Where a skin ends, what counts is how high the others are at its edge, not beside it where the point lies.
    fn compare_at_edge(&self, p: Vec3, way: Vec3, layers: &mut [Layer]) {
        let edge = layers
            .iter()
            .find(|layer| !layer.rims.is_empty())
            .and_then(|layer| self.place(&[self.best(&layer.own, p, way)?.1, layer.rims[0]], p, 10.0 * APART));
        let Some(edge) = edge else { return };
        for layer in layers {
            layer.rank = self.best(&layer.own, edge, way).map_or(layer.rank, |best| best.0);
        }
    }

    /// What lies above each other at a point, which is said to lie on `rims`. `None` where that is not clear.
    pub fn spot(&self, p: Vec3, way: Vec3, rims: &[u32]) -> Option<Spot> {
        let mut layers = self.layers(p, way, rims)?;
        end_together(&mut layers);
        self.compare_at_edge(p, way, &mut layers);
        let mut passed = Vec::new();
        let ending = layers.iter().filter(|layer| !layer.rims.is_empty());
        if let Some((rank, rims)) =
            ending.max_by(|a, b| a.rank.total_cmp(&b.rank)).map(|top| (top.rank, top.rims.clone()))
        {
            // At a corner a deeper skin that ends at another edge goes on behind this one
            for layer in layers.iter_mut().filter(|layer| layer.rank < rank - SAME) {
                if layer.rims.iter().all(|rim| !rims.contains(rim)) {
                    passed.append(&mut layer.rims);
                }
            }
        }
        let most = |ending: bool| {
            let ranks = layers.iter().filter(|layer| layer.rims.is_empty() != ending).map(|layer| layer.rank);
            ranks.fold(f64::NEG_INFINITY, f64::max)
        };
        let tops = |ending: bool, reach: f64| -> BTreeSet<u32> {
            let least = most(ending) - reach;
            let own = layers.iter().filter(|layer| layer.rims.is_empty() != ending && layer.rank >= least);
            own.flat_map(|layer| layer.own.iter().copied()).collect()
        };
        let [ends, stays] = [most(true), most(false)];
        let best = ends.max(stays);
        let within = |layer: &&Layer| layer.rank >= best - APART;
        let mut spot = Spot {
            way,
            here: layers.iter().flat_map(|layer| layer.own.iter().copied()).collect(),
            near: layers.iter().filter(within).flat_map(|layer| layer.own.iter().copied()).collect(),
            met: layers.iter().filter(within).count() > 1,
            top: tops(false, EVEN),
            ending: BTreeSet::new(),
            rims: Vec::new(),
            hidden: Vec::new(),
            rises: layers.iter().filter(within).flat_map(|layer| layer.rises.iter().copied()).collect(),
            flush: false,
            fixed: false,
            steep: BTreeSet::new(),
        };
        let mut rims: Vec<u32> = layers.iter().flat_map(|layer| layer.rims.iter().copied()).chain(passed).collect();
        rims.sort_unstable();
        rims.dedup();
        if ends < stays - SAME {
            spot.hidden = rims;
        } else if ends.is_finite() {
            let ending = tops(true, EVEN);
            spot.top.extend(ending.iter().copied());
            spot.rims = rims;
            if stays.is_finite() {
                (spot.ending, spot.flush) = (ending, ends <= stays + SAME);
            }
        }
        spot.top.extend(self.short(&layers, &spot.top, p, way));
        best.is_finite().then_some(spot)
    }

    /// The surfaces whose facets, but not they themselves, end just short of a point, and which are one there with the skin
    /// of another body, in `top`. Of those that are one the first body's has to count.
    fn short(&self, layers: &[Layer], top: &BTreeSet<u32>, p: Vec3, way: Vec3) -> Vec<u32> {
        let height = |surface: &u32| self.height(*surface, p, way).map(|height| height.0);
        let mut short = Vec::new();
        for (i, layer) in layers.iter().enumerate().filter(|(_, layer)| !layer.beside.is_empty()) {
            let others = layers.iter().enumerate().filter(|(k, _)| *k != i).flat_map(|(_, other)| &other.own);
            let others: Vec<f64> = others.filter(|surface| top.contains(surface)).filter_map(height).collect();
            let is_one = |surface: &&u32| {
                height(surface).is_some_and(|own| others.iter().any(|other| (own - other).abs() <= SAME))
            };
            short.extend(layer.beside.iter().filter(is_one));
        }
        short
    }
}

/// Whether a triangle beside a point on a rim, which runs in the direction `ways` there, stops only short of the rim, as
/// facets do. Along the rim nothing goes beyond its end. At a corner of two rims nobody can tell these apart.
fn reaches(corners: &[Vec3; 3], p: Vec3, ways: &[Vec3]) -> bool {
    let [along] = ways else { return true };
    let far = corners.map(|corner| along.dot(corner - p));
    far.iter().any(|far| *far <= TOLERANCE) && far.iter().any(|far| *far >= -TOLERANCE)
}

/// Behind a surface at which one skin rises nothing counts, so another one that ends in it, too, leaves no wall there: a
/// tool that ends where the body does.
fn end_together(layers: &mut [Layer]) {
    let rises: BTreeSet<u32> = layers.iter().flat_map(|layer| layer.rises.iter().copied()).collect();
    for layer in layers {
        let (rising, falling) = layer.rims.iter().partition(|rim| rises.contains(*rim));
        layer.rims = falling;
        layer.rises.extend::<Vec<u32>>(rising);
    }
}

/// The corners of a triangle and its direction to the outside of the result. `None` for one that is too thin for that.
fn facing(part: &Part, t: u32) -> Option<([Vec3; 3], Vec3)> {
    let corners = part.mesh.triangles[t as usize].map(|corner| part.mesh.points[corner as usize]);
    let longest = (0..3).map(|k| (corners[(k + 1) % 3] - corners[k]).length()).fold(0.0, f64::max);
    let height = (corners[1] - corners[0]).cross(corners[2] - corners[0]).length() / longest;
    let normal = normal(&corners);
    (height > 1e-5).then_some((corners, if part.tool { -normal } else { normal }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::SplineSurface;
    use std::sync::Arc;

    #[test]
    fn beside_a_bent_edge_the_skin_is_that_of_the_face_which_is_there() {
        // A flat face and one that goes on from it with another slope. Both end at the bent edge between them, which leaves
        // the straight one between their facets by `bend`
        for (slope, bend) in [(-0.158, 2e-4), (-0.158, -2e-4), (0.158, 2e-4), (0.158, -2e-4)] {
            let sheet = |y: f64, z: f64| {
                let row = |x: f64, middle: f64| [Vec3::new(x, 2.0 * bend * middle, 0.0), Vec3::new(x, y, z)];
                Surface::Spline(Arc::new(SplineSurface {
                    degree_u: 2,
                    degree_v: 1,
                    knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    knots_v: vec![0.0, 0.0, 1.0, 1.0],
                    points: [row(-1.0, 0.0), row(0.0, 1.0), row(1.0, 0.0)].concat(),
                    weights: Vec::new(),
                }))
            };
            let surfaces = [sheet(-1.0, 0.0), sheet(1.0, slope)];
            let points = [(-1.0, 0.0, 0.0), (0.0, -1.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, slope)];
            let points = points.map(|(x, y, z)| Vec3::new(x, y, z)).to_vec();
            let mesh = Mesh { points, triangles: vec![[0, 1, 2], [2, 3, 0]], surfaces: vec![0, 1] };
            let parts = [Part { mesh: &mesh, tool: false }];
            let layers = Skins::new(&surfaces, true).with(&parts).layers(Vec3::ZERO, Vec3::Z, &[]).unwrap();
            let there = if bend > 0.0 { 0.0 } else { -bend * slope };
            assert_eq!(layers[0].own.len(), 2);
            assert!((layers[0].rank - there).abs() < 1e-6, "slope {slope}, bend {bend}: {}", layers[0].rank);
        }
    }
}
