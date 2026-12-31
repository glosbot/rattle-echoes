// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the walls of a hole end: in a floor of any shape, in the open, or in another hollow.

use super::holes::Bottom;
use super::look::{Form, Line, Look, PARALLEL, SAME};
use super::walls::Wall;
use std::f64::consts::PI;

/// A floor may reach this far beyond the radius of its walls, in millimetres: its facets and spline edges do.
const BESIDE: f64 = 0.01;
/// A bore across is one that covers more than half a turn by this, in radians.
const HALF: f64 = 0.01;

/// A floor: faces that close one end of the walls and lie wholly within their radius.
pub(super) struct Floor {
    /// -1 for the end at the lower places along the line, 1 for the other.
    pub side: f64,
    /// Where the axis meets it.
    pub at: f64,
    /// Flat and square to the axis.
    pub flat: bool,
    /// Its faces beside the walls.
    pub faces: Vec<u32>,
}

/// One end of the walls as it was found.
pub(super) struct End {
    /// `None` for an open end.
    pub closed: Option<Bottom>,
    /// An open end on the wall of another round hollow.
    pub hollow: bool,
    pub at: f64,
    /// The floor.
    pub faces: Vec<u32>,
}

/// What lies beyond the walls of one hole besides its flat steps.
pub(super) struct Beyond {
    pub floors: Vec<Floor>,
    /// Faces of steps that are not flat and square to the axis.
    pub steps: Vec<u32>,
}

impl Look<'_, '_> {
    /// Every patch of faces that lies wholly within the radius of the walls and caps them: a floor of any shape, or a
    /// step between two walls. `None` when something stands on one of them: then the wall is part of a groove.
    pub(super) fn beyond(&self, wall: &Wall, range: [f64; 2], stepped: &[u32]) -> Option<Beyond> {
        let line = wall.line;
        let member = |f: u32| wall.faces.binary_search(&f).is_ok();
        let radius =
            wall.faces.iter().flat_map(|&f| self.points(f)).map(|p| line.across(p).length()).fold(0.0f64, f64::max);
        let mut seen: Vec<u32> = Vec::new();
        let mut found = Beyond { floors: Vec::new(), steps: Vec::new() };
        let seeds = wall.faces.iter().flat_map(|&f| self.faces[f as usize].next.iter().map(|n| n.0));
        for seed in seeds {
            if member(seed) || stepped.contains(&seed) || seen.contains(&seed) {
                continue;
            }
            let mut patch = vec![seed];
            seen.push(seed);
            let (mut at, mut open, mut island, mut step) = (0, false, false, false);
            while at < patch.len() && !open {
                let face = patch[at];
                at += 1;
                open = self.points(face).any(|p| line.across(p).length() > radius + BESIDE);
                for own in &self.s.topology.faces[face as usize].loops {
                    for &(edge, _) in &own.edges {
                        for &other in &self.s.topology.edges[edge as usize].faces {
                            if other == face {
                                continue;
                            }
                            if member(other) {
                                step |= !own.outer;
                            } else if !own.outer {
                                // A further hole goes down from here; something rising is an island.
                                island |= self.links[edge as usize].fold < 0.0;
                            } else if !stepped.contains(&other) && !patch.contains(&other) {
                                patch.push(other);
                                seen.push(other);
                            }
                        }
                    }
                }
            }
            if open {
                continue;
            }
            if island {
                return None;
            }
            let faces: Vec<u32> =
                patch.iter().copied().filter(|&f| (wall.faces.iter()).any(|&w| self.adjacent(w, f))).collect();
            if step {
                found.steps.extend(faces);
            } else if !faces.is_empty() {
                found.floors.push(self.floor(&line, range, faces));
            }
        }
        Some(found)
    }

    /// Where a patch that caps one end lies.
    fn floor(&self, line: &Line, range: [f64; 2], faces: Vec<u32>) -> Floor {
        let parts: Vec<[f64; 2]> = faces.iter().map(|&f| self.range(f, line.dir, line.origin)).collect();
        let low = parts.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min);
        let high = parts.iter().map(|r| r[1]).fold(f64::NEG_INFINITY, f64::max);
        let middle = 0.5 * (range[0] + range[1]);
        let side = if low + high < 2.0 * middle { -1.0 } else { 1.0 };
        let square = |f: &u32| match self.faces[*f as usize].form {
            Form::Plane { normal, .. } => normal.cross(line.dir).length() < PARALLEL,
            _ => false,
        };
        let flat = faces.iter().all(square) && high - low < SAME;
        // The body itself says where the axis meets the floor; a ray from the middle of the walls along it.
        let way = line.dir * side;
        let hit = self.s.first(line.point(middle), way).ok().flatten().filter(|hit| faces.contains(&hit.1.face));
        let far = if side < 0.0 { low } else { high };
        let at = if flat { low } else { hit.map_or(far, |hit| middle + side * hit.0) };
        Floor { side, at, flat, faces }
    }

    /// One end of the walls: at `at`, the lowest (`side` -1) or highest (1) place of them.
    pub(super) fn end(&self, wall: &Wall, floors: &[Floor], at: f64, side: f64) -> End {
        let line = wall.line;
        if let Some(floor) = floors.iter().find(|f| f.side == side) {
            let bottom = if floor.flat { Bottom::Flat } else { Bottom::Other };
            return End { closed: Some(bottom), hollow: false, at: floor.at, faces: floor.faces.clone() };
        }
        let closed = |bottom, at| End { closed: Some(bottom), hollow: false, at, faces: Vec::new() };
        for &face in &wall.faces {
            let range = self.range(face, line.dir, line.origin);
            let here = if side < 0.0 { range[0] } else { range[1] };
            if (here - at).abs() > SAME {
                continue;
            }
            match self.faces[face as usize].form {
                Form::Sphere { centre, radius } if (line.along(centre) + side * radius - at).abs() < SAME => {
                    // A dome wider than the walls is a floor, but not the end of a ball mill.
                    let widest = wall.faces.iter().flat_map(|&f| self.points(f)).map(|p| line.across(p).length());
                    let ball = radius <= widest.fold(0.0f64, f64::max) + BESIDE;
                    return closed(if ball { Bottom::Ball } else { Bottom::Other }, at);
                }
                Form::Cone { line: own, radius, slope } if slope.abs() > 1e-9 => {
                    let apex = line.along(own.point(-radius / slope));
                    if (apex - at).abs() < SAME {
                        return closed(Bottom::Tip(2.0 * slope.abs().atan()), apex);
                    }
                }
                _ => {}
            }
        }
        let (at, faces) = self.open_end(wall, at, side);
        let hollow = !faces.is_empty() && faces.iter().all(|&f| self.in_a_hollow(f, &line));
        End { closed: None, hollow, at, faces: Vec::new() }
    }

    /// Whether a face is the wall of a round hollow other than the hole itself: a bore across it, or a ball inside.
    fn in_a_hollow(&self, face: u32, line: &Line) -> bool {
        match self.faces[face as usize].form {
            Form::Sphere { radius, .. } => {
                self.faces[face as usize].reversed
                    && self.s.topology.faces[face as usize].area > 2.0 * PI * radius * radius
            }
            form => form.line().is_some_and(|own| {
                if own.same(line) || !self.hollow(face, &own) {
                    return false;
                }
                // All pieces of that wall, as other holes cut it.
                let form = self.faces[face as usize].form;
                let alike: Vec<u32> =
                    (0..self.number_of_faces()).filter(|&f| self.faces[f as usize].form.same(&form)).collect();
                let pieces = self.groups(&alike, |a, b| self.adjacent(a, b)).into_iter().find(|g| g.contains(&face));
                let pieces = pieces.unwrap_or_default();
                self.turn(&pieces, &own) > PI + HALF
            }),
        }
    }

    /// Where the axis meets the face around an open end of the walls, and those faces.
    fn open_end(&self, wall: &Wall, at: f64, side: f64) -> (f64, Vec<u32>) {
        let line = wall.line;
        // The faces beyond the walls, each with the reach of its border with them.
        let mut beyond: Vec<(u32, [f64; 3])> = Vec::new();
        for &face in &wall.faces {
            for &(other, edge) in &self.faces[face as usize].next {
                if wall.faces.binary_search(&other).is_ok() {
                    continue;
                }
                let [low, mean, high] = self.places(edge, &line);
                match beyond.iter_mut().find(|b| b.0 == other) {
                    Some((_, b)) => *b = [b[0].min(low), 0.5 * (b[1] + mean), b[2].max(high)],
                    None => beyond.push((other, [low, mean, high])),
                }
            }
        }
        let outer = |b: &[f64; 3]| if side < 0.0 { b[0] } else { b[2] };
        let mut best: Option<f64> = None;
        let mut faces = Vec::new();
        for &(face, [low, mean, high]) in beyond.iter().filter(|b| (outer(&b.1) - at).abs() < 1e-3) {
            let spread = high - low + 1.0;
            let t = self.meets(face, &line, mean).filter(|t| *t >= low - spread && *t <= high + spread).unwrap_or(mean);
            best = Some(best.map_or(t, |b| if side * t > side * b { t } else { b }));
            faces.push(face);
        }
        (best.unwrap_or(at), faces)
    }

    /// Where the line meets the surface of a face, near `seed`.
    pub(super) fn meets(&self, face: u32, line: &Line, seed: f64) -> Option<f64> {
        if let Form::Plane { point, normal } = self.faces[face as usize].form {
            let slope = normal.dot(line.dir);
            return (slope.abs() > 0.05).then(|| (point - line.origin).dot(normal) / slope);
        }
        let surface = self.s.grounds[face as usize].surface;
        let mut t = seed;
        for _ in 0..40 {
            let foot = self.s.grounds[face as usize].nearest(line.point(t));
            let slope = surface.normal(foot.u, foot.v)?.dot(line.dir);
            if slope.abs() < 0.05 {
                return None;
            }
            let step = foot.distance / slope;
            t -= step;
            if step.abs() < 1e-11 * (1.0 + t.abs()) {
                return Some(t);
            }
        }
        None
    }
}
