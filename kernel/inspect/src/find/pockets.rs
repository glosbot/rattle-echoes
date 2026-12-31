// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pockets: recesses as they are seen from one direction.

use super::look::{Form, Look, PARALLEL, SAME, SMOOTH};
use crate::Subject;
use num::{Error, Result, Vec3};

/// Faces whose normal has less than this part along the direction are side walls; others face up or down. 45 degrees.
const UPRIGHT: f64 = 0.7;
/// The floor of a pocket is square to the direction within this, as a cosine: 1 degree.
const LEVEL: f64 = 0.99984;
/// Parts of the rule of Gauss and Legendre with five points on each sixteenth of an edge.
const GAUSS: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189),
    (-0.538_469_310_105_683, 0.478_628_670_499_366),
    (0.0, 0.568_888_888_888_889),
    (0.538_469_310_105_683, 0.478_628_670_499_366),
    (0.906_179_845_938_664, 0.236_926_885_056_189),
];

/// A recess seen from a direction.
#[derive(Clone, Debug, PartialEq)]
pub struct Pocket {
    /// The flat floors, none when the pocket goes through.
    pub floors: Vec<u32>,
    /// The side walls, with the roundings between floor and wall, and the walls of the islands.
    pub walls: Vec<u32>,
    /// From the highest place of the walls down to the floor, or to the lower end of a through pocket, in millimetres.
    pub depth: f64,
    /// The opening seen along the direction, in mm², islands included.
    pub area: f64,
    /// It goes through: there is no floor.
    pub through: bool,
    /// A side of it is open: the floor ends where the body ends or falls off.
    pub open: bool,
    /// How many raised places stand on the floor.
    pub islands: usize,
    /// The smallest radius of the hollow corners of the walls that stand along the direction, in millimetres: a milling
    /// cutter has to have a smaller one. 0 for a sharp corner, `None` when the walls have no corner.
    pub corner: Option<f64>,
}

impl Subject<'_> {
    /// The pockets seen from `up`, sorted by the lowest number of their faces.
    ///
    /// A pocket has a flat floor that faces `up` with at least one wall rising from its outer border in a hollow corner or
    /// a rounded one; a floor at two heights makes two pockets. A through pocket is a hole in a face that faces `up` whose
    /// walls go down to the underside without a floor. Holes of [`Subject::holes`] are left out, floor included, and so are
    /// the walls of bosses; a plate with a pin or a rib on it has no pocket, while a thin wall between two recesses belongs
    /// to both. An `Argument` for a direction without a length.
    ///
    /// **Not listed:** a recess whose floor is not flat and square to `up`, such as a dish, a slanted floor or a free
    /// surface. Its faces stay in `Features::plain`.
    pub fn pockets(&self, up: Vec3) -> Result<Vec<Pocket>> {
        let look = Look::new(self)?;
        let holes = look.holes()?;
        let bosses = look.bosses(&holes)?;
        let ribs = look.ribs()?;
        let mut taken: Vec<u32> = holes.iter().flat_map(|h| h.faces.iter().copied()).collect();
        taken.extend(bosses.iter().flat_map(|b| b.faces.iter().copied()));
        let ribbed: Vec<u32> = ribs.iter().flat_map(|r| r.faces.iter().copied()).collect();
        look.pockets(up, &taken, &ribbed)
    }
}

impl Look<'_, '_> {
    pub(super) fn pockets(&self, up: Vec3, taken: &[u32], ribbed: &[u32]) -> Result<Vec<Pocket>> {
        let up = up.unit().ok_or_else(|| Error::argument("pockets are seen from a direction"))?;
        let taken = |f: u32| taken.contains(&f);
        // How high a face reaches, lowest and highest.
        let heights: Vec<[f64; 2]> = (0..self.number_of_faces()).map(|f| self.range(f, up, Vec3::ZERO)).collect();
        let level = |f: u32| match self.faces[f as usize].form {
            Form::Plane { normal, .. } => normal.dot(up),
            _ => 0.0,
        };
        // Floors that lie in one plane and hang together are one.
        let floors: Vec<u32> = (0..self.number_of_faces()).filter(|&f| level(f) > LEVEL && !taken(f)).collect();
        let same =
            |a: u32, b: u32| self.adjacent(a, b) && self.faces[a as usize].form.same(&self.faces[b as usize].form);
        let mut found = Vec::new();
        for floor in self.groups(&floors, same) {
            if let Some(pocket) = self.blind(&floor, up, &heights, &taken)?
                // The top of a plate beside a rib that reaches across it is no recess.
                && !(pocket.open && pocket.walls.iter().all(|f| ribbed.contains(f)))
            {
                found.push(pocket);
            }
        }
        for &face in &floors {
            self.through(face, up, &heights, &taken, &mut found)?;
        }
        found.sort_by_key(|p| p.floors.iter().chain(&p.walls).min().copied());
        Ok(found)
    }

    /// Whether the direction out of a face leans no more than 45 degrees from the level.
    fn upright(&self, face: u32, up: Vec3) -> bool {
        match self.faces[face as usize].form {
            Form::Plane { normal, .. } => normal.dot(up).abs() < UPRIGHT,
            _ => true,
        }
    }

    fn blind(
        &self,
        floor: &[u32],
        up: Vec3,
        heights: &[[f64; 2]],
        taken: &impl Fn(u32) -> bool,
    ) -> Result<Option<Pocket>> {
        let base = heights[floor[0] as usize][0];
        let rises = |f: u32| !taken(f) && !floor.contains(&f) && heights[f as usize][1] > base + SAME;
        let (mut walls, mut inner, mut open) = (Vec::new(), Vec::new(), false);
        for &face in floor {
            for own in &self.s.topology.faces[face as usize].loops {
                for &(edge, _) in &own.edges {
                    for &other in &self.s.topology.edges[edge as usize].faces {
                        if other == face || floor.contains(&other) {
                            continue;
                        }
                        let link = self.links[edge as usize];
                        let up_to = link.fold < -SMOOTH || (link.kink < SMOOTH && self.concave(other)?);
                        if up_to && rises(other) {
                            if own.outer { walls.push(other) } else { inner.push(other) }
                        } else if own.outer && heights[other as usize][0] < base - SAME {
                            open = true;
                        }
                    }
                }
            }
        }
        if walls.is_empty() {
            return Ok(None);
        }
        walls.sort_unstable();
        walls.dedup();
        inner.sort_unstable();
        inner.dedup();
        let outer = self.spread(&walls, floor, up, heights, base, taken)?;
        let islands = self.groups(&inner, |a, b| self.adjacent(a, b)).len();
        let island_walls = self.spread(&inner, floor, up, heights, base, taken)?;
        let rim = outer.iter().map(|&f| heights[f as usize][1]).fold(base, f64::max);
        let mut walls = outer.clone();
        walls.extend(&island_walls);
        walls.sort_unstable();
        walls.dedup();
        // The floor inside its outer border, and what the slanted and rounded walls add seen from above.
        let mut area = 0.0;
        for &face in floor {
            for own in self.s.topology.faces[face as usize].loops.iter().filter(|l| l.outer) {
                area += self.enclosed(own, up);
            }
        }
        area += outer.iter().map(|&f| self.shadow(f, up)).sum::<f64>();
        let corner = self.corner(&walls, up)?;
        let floors = floor.to_vec();
        Ok(Some(Pocket { floors, walls, depth: rim - base, area, through: false, open, islands, corner }))
    }

    /// The side walls that hang together with these over hollow or smooth edges and stay above the floor.
    fn spread(
        &self,
        seeds: &[u32],
        floor: &[u32],
        up: Vec3,
        heights: &[[f64; 2]],
        base: f64,
        taken: &impl Fn(u32) -> bool,
    ) -> Result<Vec<u32>> {
        let mut walls = seeds.to_vec();
        let mut at = 0;
        while at < walls.len() {
            let face = walls[at];
            at += 1;
            for &(other, edge) in &self.faces[face as usize].next {
                let link = self.links[edge as usize];
                let goes_on = link.fold < -SMOOTH || link.kink < SMOOTH && self.concave(other)?;
                let beside = goes_on && self.upright(other, up) && heights[other as usize][0] > base - SAME;
                if beside && !taken(other) && !floor.contains(&other) && !walls.contains(&other) {
                    walls.push(other);
                }
            }
        }
        walls.sort_unstable();
        Ok(walls)
    }

    /// The holes of a face that faces up whose walls lead to the underside.
    fn through(
        &self,
        face: u32,
        up: Vec3,
        heights: &[[f64; 2]],
        taken: &impl Fn(u32) -> bool,
        found: &mut Vec<Pocket>,
    ) -> Result<()> {
        let top = heights[face as usize][1];
        'loops: for own in self.s.topology.faces[face as usize].loops.iter().filter(|l| !l.outer) {
            let mut walls = Vec::new();
            for &(edge, _) in &own.edges {
                for &other in &self.s.topology.edges[edge as usize].faces {
                    if other != face {
                        let down = self.links[edge as usize].fold > SMOOTH || self.links[edge as usize].kink < SMOOTH;
                        if !down || taken(other) || !self.upright(other, up) {
                            continue 'loops;
                        }
                        walls.push(other);
                    }
                }
            }
            let mut at = 0;
            let mut underside = None;
            while at < walls.len() {
                let wall = walls[at];
                at += 1;
                for &(other, _) in &self.faces[wall as usize].next {
                    if other == face || walls.contains(&other) {
                        continue;
                    }
                    if self.upright(other, up) {
                        if taken(other) {
                            continue 'loops;
                        }
                        walls.push(other);
                        continue;
                    }
                    let Form::Plane { normal, .. } = self.faces[other as usize].form else { continue 'loops };
                    // A floor, or anything but the underside, means that this is not a way through.
                    if normal.dot(up) > -LEVEL || heights[other as usize][1] > top - SAME {
                        continue 'loops;
                    }
                    underside = Some(heights[other as usize][0]);
                }
            }
            let Some(underside) = underside else { continue };
            if walls.is_empty() {
                continue;
            }
            walls.sort_unstable();
            walls.dedup();
            let (depth, area) = (top - underside, self.enclosed(own, up).abs());
            let corner = self.corner(&walls, up)?;
            let (floors, islands) = (Vec::new(), 0);
            found.push(Pocket { floors, walls, depth, area, through: true, open: false, islands, corner });
        }
        Ok(())
    }

    /// The area inside one border seen along `up`, by the theorem of Green.
    fn enclosed(&self, own: &body::Loop, up: Vec3) -> f64 {
        let mut sum = 0.0;
        for &(edge, against) in &own.edges {
            let curve = &self.s.topology.edges[edge as usize].curve;
            let (start, end) = if against { (curve.end, curve.start) } else { (curve.start, curve.end) };
            for piece in 0..16 {
                let step = (end - start) / 16.0;
                let middle = start + step * (piece as f64 + 0.5);
                for (at, weight) in GAUSS {
                    let [point, way, _] = curve.curve.derivatives(middle + 0.5 * step * at);
                    sum += weight * 0.5 * step * point.cross(way).dot(up);
                }
            }
        }
        (0.5 * sum).abs()
    }

    /// The area of the facets that look up, seen along `up`.
    fn shadow(&self, face: u32, up: Vec3) -> f64 {
        let points: Vec<Vec3> = self.points(face).collect();
        let areas = points.chunks_exact(3).map(|t| 0.5 * (t[1] - t[0]).cross(t[2] - t[0]).dot(up));
        areas.filter(|a| *a > 0.0).sum()
    }

    /// The smallest radius of a hollow corner that runs along `up`.
    fn corner(&self, walls: &[u32], up: Vec3) -> Result<Option<f64>> {
        let mut smallest: Option<f64> = None;
        let mut put = |r: f64| smallest = Some(smallest.map_or(r, |s| s.min(r)));
        for &face in walls {
            match self.faces[face as usize].form {
                Form::Cylinder { line, radius }
                    if line.dir.cross(up).length() < PARALLEL && self.hollow(face, &line) =>
                {
                    put(radius);
                }
                _ => {}
            }
            for &(other, edge) in &self.faces[face as usize].next {
                if walls.contains(&other) && self.links[edge as usize].fold < -SMOOTH {
                    let curve = &self.s.topology.edges[edge as usize].curve;
                    let way = (curve.end_point() - curve.start_point()).unit();
                    if way.is_some_and(|w| w.cross(up).length() < PARALLEL) {
                        put(0.0);
                    }
                }
            }
        }
        Ok(smallest)
    }
}
