// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface as triangles in the tetrahedra.

use super::cells::Net;
use super::edges::{Found, change, corner, fold};
use super::grid::{Grid, Map, Node};
use super::many::each;
use crate::Lattice;
use num::{Error, Result, Vec3};

/// Stands for a triangle that lies on no side of the box.
pub const INNER: u8 = u8::MAX;
/// Stands for no place of the net.
pub const FREE: Node = Node::MAX;
/// Stands for no point.
const NONE: u32 = u32::MAX;

/// So far a crossing keeps away from the ends of its side at first, as a part of it.
pub const AWAY: f64 = 1e-3;

/// The places of the net that hold a point, in rising order and then `FREE`: one for a place itself, two for a crossing on
/// the side between them, three for a fold in a face, four for a corner in a tetrahedron.
pub type Owner = [Node; 4];

/// What was found on the sides, on the faces and in the tetrahedra in earlier rounds: a crossing as a part of the side, a
/// fold, and a corner. Each with a mark that tells where its places of the net stood then.
#[derive(Default)]
pub struct Known {
    crossings: Memory<f64>,
    folds: Memory<Found>,
    corners: Memory<Found>,
}

struct Memory<T>(Map<Owner, (u64, T)>);

impl<T> Default for Memory<T> {
    fn default() -> Memory<T> {
        Memory(Map::default())
    }
}

/// Something found, and its mark when it was not known before.
type Made<T> = Result<(Option<u64>, T)>;

impl<T: Copy> Memory<T> {
    /// What is known about these places as they stand now, or what `make` finds.
    fn look(&self, grid: &Grid, key: &Owner, make: impl Fn() -> Result<T>) -> Made<T> {
        let mark = mark(grid, key);
        match self.0.get(key) {
            Some((own, found)) if *own == mark => Ok((None, *found)),
            _ => make().map(|found| (Some(mark), found)),
        }
    }

    /// Takes in what is new.
    fn keep(&mut self, keys: &[Owner], made: Vec<Made<T>>) -> Result<Vec<T>> {
        let mut all = Vec::with_capacity(made.len());
        for (key, made) in keys.iter().zip(made) {
            let (mark, found) = made?;
            if let Some(mark) = mark {
                self.0.insert(*key, (mark, found));
            }
            all.push(found);
        }
        Ok(all)
    }
}

/// A number for the moves of some places: 0 when none of them was moved.
fn mark(grid: &Grid, key: &Owner) -> u64 {
    let moved = key.iter().filter(|&&node| node != FREE && grid.is_moved(node));
    moved.fold(0, |mark, &node| {
        let spot = grid.spot(node);
        let parts = [node, spot.x.to_bits(), spot.y.to_bits(), spot.z.to_bits()];
        parts.into_iter().fold(mark, |mark, part| (mark ^ part).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29) | 1)
    })
}

/// Triangles on the way to the mesh.
pub struct Surface {
    pub points: Vec<Vec3>,
    /// Where the crossings are to the last digit. In `points` they keep a little away from the places of the net.
    pub crossings: Vec<Vec3>,
    pub owners: Vec<Owner>,
    /// Its points; the same number three times when the triangle is gone.
    pub triangles: Vec<[u32; 3]>,
    /// The side of the box on which a triangle lies, or `INNER`.
    pub sides: Vec<u8>,
    /// The tetrahedra through which the surface runs.
    pub tets: Vec<[Node; 4]>,
    /// Edges and corners of the surface just beside a face or a tetrahedron, with the places of the net around it.
    pub beside: Vec<(Owner, Vec3)>,
}

fn owner(nodes: &[Node]) -> Owner {
    let mut all = [FREE; 4];
    all[..nodes.len()].copy_from_slice(nodes);
    all.sort_unstable();
    all
}

/// Things while they get their numbers.
#[derive(Default)]
struct Numbers {
    of: Map<Owner, u32>,
    owners: Vec<Owner>,
}

impl Numbers {
    fn number(&mut self, nodes: &[Node]) -> u32 {
        let key = owner(nodes);
        let owners = &mut self.owners;
        *self.of.entry(key).or_insert_with(|| {
            owners.push(key);
            owners.len() as u32 - 1
        })
    }
}

/// The border of the surface in a tetrahedron: three or four crossings, counter-clockwise as seen from outside of the
/// material, and the face between each of them and the next one.
struct Ring {
    crossings: [u32; 4],
    faces: [u32; 4],
    count: usize,
}

/// A face with a crossing on two of its sides: the corner between them, the two others, and the numbers of the crossings.
struct Side {
    alone: Node,
    others: [Node; 2],
    crossings: [u32; 2],
}

/// The part of a triangle on a side of the box that lies in the material: its border, and between which of its points the
/// fold of the triangle belongs.
struct Lid {
    border: Vec<u32>,
    face: Option<(usize, u32)>,
    side: u8,
}

impl Surface {
    /// Where the function changes its sign along the sides of the tetrahedra, where it folds in between, and the triangles
    /// between these points.
    pub fn new(net: &Net, known: &mut Known, limit: f64) -> Result<Surface> {
        let grid = &net.grid;
        let (mut points, mut faces) = (Numbers::default(), Numbers::default());
        let mut sides: Vec<Side> = Vec::new();
        let (mut tets, mut rings, mut lids) = (Vec::new(), Vec::new(), Vec::new());
        for made in net.pieces() {
            for &tet in &made.tets {
                rings.push(ring(grid, tet, &mut points, &mut faces, &mut sides));
            }
            for &(triangle, side) in &made.sides {
                lids.push(lid(grid, triangle, side, &mut points, &mut faces, &mut sides));
            }
            tets.extend(made.tets);
        }
        if rings.len().max(lids.len()) > (u32::MAX / 16) as usize {
            return Err(Error::limit("a mesh of a function with more than two hundred million triangles"));
        }
        let Numbers { mut owners, .. } = points;
        let least = grid.width(grid.finest);
        let close = 1e-5 * least.x.min(least.y).min(least.z);
        let made = each(&owners, |key| known.crossings.look(grid, key, || crossing(grid, *key, close)));
        let parts = known.crossings.keep(&owners, made)?;
        // Points at one end would lie on each other, and the triangles between them would have no direction. So they keep
        // away from it by less than a thousandth of a cell, until they are moved with the place there.
        let between = |least: f64| {
            let place = |(&[a, b, ..], &part): (&Owner, &f64)| {
                let from = grid.spot(a);
                if b == FREE { from } else { from + (grid.spot(b) - from) * part.clamp(least, 1.0 - least) }
            };
            owners.iter().zip(&parts).map(place).collect::<Vec<Vec3>>()
        };
        let (crossings, mut points) = (between(0.0), between(AWAY));

        let all: Vec<usize> = (0..sides.len()).collect();
        let made = each(&all, |&i| {
            let Side { alone, others, crossings: ends } = sides[i];
            let make = || fold(grid, alone, others, ends.map(|point| crossings[point as usize]), limit);
            known.folds.look(grid, &faces.owners[i], make)
        });
        let found = known.folds.keep(&faces.owners, made)?;
        let mut folds = vec![NONE; sides.len()];
        let mut beside = Vec::new();
        for (i, fold) in found.into_iter().enumerate() {
            match fold {
                Found::Nothing => {}
                Found::Beside(place) => beside.push((faces.owners[i], place)),
                Found::Here(place) => {
                    folds[i] = points.len() as u32;
                    points.push(place);
                    owners.push(faces.owners[i]);
                }
            }
        }

        // The crossings that keep a little away from a place that was moved onto an edge
        let is_beside = |i: usize| {
            let [a, b, ..] = owners[i];
            let ends = [(a, 0.0), (b, 1.0)];
            b != FREE && ends.iter().any(|&(end, at)| grid.is_moved(end) && (parts[i] - at).abs() <= 2.0 * AWAY)
        };
        let on_edge: Vec<bool> = (0..parts.len()).map(is_beside).collect();
        // Only few tetrahedra have three edges or more.
        let meet = |i: usize| rings[i].meet(&folds, &on_edge, &points).map(|(on, ends)| (i, on, ends));
        let meets: Vec<(usize, Vec<Vec3>, Vec<Vec3>)> = (0..rings.len()).filter_map(meet).collect();
        let keys: Vec<Owner> = meets.iter().map(|(i, ..)| owner(&tets[*i])).collect();
        let made = each(&meets, |(i, on, ends)| {
            known.corners.look(grid, &owner(&tets[*i]), || corner(grid, tets[*i], on, ends, limit))
        });
        let mut corners = vec![Found::Nothing; rings.len()];
        for ((i, ..), place) in meets.iter().zip(known.corners.keep(&keys, made)?) {
            corners[*i] = place;
        }
        let mut triangles = Vec::with_capacity(rings.len() * 2 + lids.len());
        for (i, place) in corners.into_iter().enumerate() {
            let middle = match place {
                Found::Nothing => None,
                Found::Beside(place) => {
                    beside.push((owner(&tets[i]), place));
                    None
                }
                Found::Here(place) => {
                    points.push(place);
                    owners.push(owner(&tets[i]));
                    Some(points.len() as u32 - 1)
                }
            };
            rings[i].fill(&folds, &on_edge, middle, &points, &mut triangles);
        }
        let mut on = vec![INNER; triangles.len()];
        for lid in &lids {
            lid.fill(&folds, &mut triangles);
            on.resize(triangles.len(), lid.side);
        }
        Ok(Surface { points, crossings, owners, triangles, sides: on, tets, beside })
    }

    /// The mesh with only the points that it needs, looked through once more.
    pub fn finish(self) -> Result<Lattice> {
        let mut number = vec![u32::MAX; self.points.len()];
        let mut made = Lattice::default();
        for t in self.triangles.iter().filter(|t| t[0] != t[1]) {
            made.triangles.push(t.map(|corner| {
                let own = &mut number[corner as usize];
                if *own == u32::MAX {
                    *own = made.points.len() as u32;
                    made.points.push(self.points[corner as usize]);
                }
                *own
            }));
        }
        made.check().map_err(|text| Error::broken(format!("a mesh of a function: {text}")))?;
        Ok(made)
    }
}

impl Ring {
    /// Its points with the folds between them.
    fn whole(&self, folds: &[u32]) -> Vec<u32> {
        let pairs = (0..self.count).flat_map(|i| [self.crossings[i], folds[self.faces[i] as usize]]);
        pairs.filter(|&point| point != NONE).collect()
    }

    /// Where in the whole border the edges of the surface come in: at the folds, and at crossings beside places of the net
    /// that were moved onto an edge. The folds stand first.
    fn edges(&self, border: &[u32], on_edge: &[bool]) -> Vec<usize> {
        let is_fold = |&i: &usize| !self.crossings[..self.count].contains(&border[i]);
        let own = (0..border.len()).filter(is_fold);
        own.chain((0..border.len()).filter(|&i| on_edge.get(border[i] as usize).is_some_and(|on| *on))).collect()
    }

    /// A place on or near each smooth piece of the surface, and the ends of the edges between them, when there are three
    /// edges or more.
    fn meet(&self, folds: &[u32], on_edge: &[bool], points: &[Vec3]) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
        let border = self.whole(folds);
        let mut ends = self.edges(&border, on_edge);
        if ends.len() < 3 {
            return None;
        }
        ends.sort_unstable();
        let at = |i: usize| points[border[i % border.len()] as usize];
        let on = (0..ends.len()).map(|k| {
            let (from, to) = (ends[k], if k + 1 < ends.len() { ends[k + 1] } else { ends[0] + border.len() });
            if to - from > 1 { at(from + 1) } else { (at(from) + at(to)) / 2.0 }
        });
        Some((on.collect(), ends.iter().map(|&i| at(i)).collect()))
    }

    /// The triangles in it: around a corner, on both sides of an edge from fold to fold, or flat.
    fn fill(
        &self,
        folds: &[u32],
        on_edge: &[bool],
        middle: Option<u32>,
        points: &[Vec3],
        triangles: &mut Vec<[u32; 3]>,
    ) {
        let border = self.whole(folds);
        let count = border.len();
        if let Some(middle) = middle {
            triangles.extend((0..count).map(|i| [middle, border[i], border[(i + 1) % count]]));
            return;
        }
        let ends = self.edges(&border, on_edge);
        // Two ends beside each other lie on one side of a tetrahedron or a face: the edge between them is there already.
        let apart = |a: usize, b: usize| (a + 1) % count != b && (b + 1) % count != a;
        match ends[..] {
            [one, two, ..] if apart(one, two) => {
                let (one, two) = (one.min(two), one.max(two));
                flat(&border[one..=two], points, triangles);
                let rest: Vec<u32> = (two..=one + count).map(|i| border[i % count]).collect();
                flat(&rest, points, triangles);
            }
            [one, ..] if border.len() > self.count => {
                triangles.extend((1..count - 1).map(|i| [0, i, i + 1].map(|k| border[(one + k) % count])));
            }
            _ => flat(&border, points, triangles),
        }
    }
}

/// Fills a border of points that lie nearly in one plane; one of four points along its shorter way across.
fn flat(border: &[u32], points: &[Vec3], triangles: &mut Vec<[u32; 3]>) {
    let across = |a: u32, b: u32| (points[a as usize] - points[b as usize]).length();
    if let [a, b, c, d] = *border
        && across(b, d) < across(a, c)
    {
        triangles.extend([[a, b, d], [b, c, d]]);
        return;
    }
    triangles.extend((2..border.len()).map(|i| [border[0], border[i - 1], border[i]]));
}

impl Lid {
    fn fill(&self, folds: &[u32], triangles: &mut Vec<[u32; 3]>) {
        let (border, count) = (&self.border, self.border.len());
        match self.face.map(|(after, face)| (after, folds[face as usize])).filter(|(_, fold)| *fold != NONE) {
            // From the fold one sees all of the border, because it lies in the triangle.
            Some((after, fold)) => {
                let other = (0..count).filter(|&i| i != after);
                triangles.extend(other.map(|i| [fold, border[i], border[(i + 1) % count]]));
            }
            None => triangles.extend((2..count).map(|i| [border[0], border[i - 1], border[i]])),
        }
    }
}

/// The surface in a tetrahedron with corners on both sides.
fn ring(grid: &Grid, tet: [Node; 4], points: &mut Numbers, faces: &mut Numbers, sides: &mut Vec<Side>) -> Ring {
    let inside = tet.map(|node| grid.is_in(node));
    // Each order is an even one, so that the tetrahedron is still turned the same way.
    let alone = |i: usize| [[0, 1, 2, 3], [1, 0, 3, 2], [2, 3, 0, 1], [3, 2, 1, 0]][i];
    // The two ends of each crossing, and the corner alone on its side in the face between a crossing and the next one, with
    // the two others in the order of the crossings.
    let (ends, between): (Vec<[usize; 2]>, Vec<[usize; 3]>) = match inside.iter().filter(|&&inside| inside).count() {
        1 => {
            let [a, b, c, d] = alone(inside.iter().position(|&inside| inside).unwrap_or(0));
            (vec![[a, b], [a, c], [a, d]], vec![[a, b, c], [a, c, d], [a, d, b]])
        }
        3 => {
            let [a, b, c, d] = alone(inside.iter().position(|&inside| !inside).unwrap_or(0));
            (vec![[a, b], [a, d], [a, c]], vec![[a, b, d], [a, d, c], [a, c, b]])
        }
        _ => {
            let pairs = [[0, 1, 2, 3], [0, 2, 3, 1], [0, 3, 1, 2], [1, 2, 0, 3], [1, 3, 2, 0], [2, 3, 0, 1]];
            let is_pair = |pair: &[usize; 4]| inside[pair[0]] && inside[pair[1]];
            let [a, b, c, d] = pairs.into_iter().find(is_pair).unwrap_or(pairs[0]);
            (vec![[a, c], [a, d], [b, d], [b, c]], vec![[a, c, d], [d, a, b], [b, d, c], [c, b, a]])
        }
    };
    let count = ends.len();
    let mut made = Ring { crossings: [NONE; 4], faces: [NONE; 4], count };
    for (i, [a, b]) in ends.into_iter().enumerate() {
        made.crossings[i] = points.number(&[tet[a], tet[b]]);
    }
    for (i, face) in between.into_iter().enumerate() {
        let crossings = [made.crossings[i], made.crossings[(i + 1) % count]];
        made.faces[i] = side(face.map(|i| tet[i]), crossings, faces, sides);
    }
    made
}

/// The number of a face with two crossings.
fn side([alone, b, c]: [Node; 3], crossings: [u32; 2], faces: &mut Numbers, sides: &mut Vec<Side>) -> u32 {
    let number = faces.number(&[alone, b, c]);
    if number as usize == sides.len() {
        sides.push(Side { alone, others: [b, c], crossings });
    }
    number
}

/// The part of a triangle on a side of the box that lies in the material.
fn lid(
    grid: &Grid,
    triangle: [Node; 3],
    on: u8,
    points: &mut Numbers,
    faces: &mut Numbers,
    sides: &mut Vec<Side>,
) -> Lid {
    let inside = triangle.map(|node| grid.is_in(node));
    let (mut border, mut crossings) = (Vec::with_capacity(4), Vec::with_capacity(2));
    for i in 0..3 {
        let next = (i + 1) % 3;
        if inside[i] {
            border.push(points.number(&[triangle[i]]));
        }
        if inside[i] != inside[next] {
            // The place in the border, the corner that this side of the triangle does not touch, and whether the border
            // leaves the material here
            crossings.push((border.len(), (i + 2) % 3, inside[i]));
            border.push(points.number(&[triangle[i], triangle[next]]));
        }
    }
    let face = (crossings.len() == 2).then(|| {
        let alone = (0..3).find(|&i| inside[i] != inside[(i + 1) % 3] && inside[i] != inside[(i + 2) % 3]).unwrap_or(0);
        let [first, second] = [crossings[0], crossings[1]];
        // The crossing on the side without a corner lies between the two others.
        let corners = [triangle[alone], triangle[3 - alone - first.1], triangle[3 - alone - second.1]];
        let number = side(corners, [border[first.0], border[second.0]], faces, sides);
        // The fold is on the way from where the border leaves the material to where it comes back.
        let after = if first.2 { first.0 } else { second.0 };
        (after, number)
    });
    Lid { border, face, side: on }
}

/// Where the function changes its sign between two places, as a part of the way. `close` is in millimetres.
fn crossing(grid: &Grid, [a, b, ..]: Owner, close: f64) -> Result<f64> {
    if b == FREE {
        return Ok(0.0);
    }
    let (from, way) = (grid.spot(a), grid.spot(b) - grid.spot(a));
    let ask = |part: f64| grid.at(from + way * part);
    change(ask, (0.0, grid.value(a)), (1.0, grid.value(b)), close / way.length())
}
