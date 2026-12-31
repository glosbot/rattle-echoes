// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What each face of the body becomes, and into how many steps each edge is divided.

use super::{AGREE, AT, Division, SNAP, STEPS, STRAIGHT, angle, direction, is_closed, length_of};
use body::{Face, Loop, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};

/// A part of an edge of the body: part `part` of `of` equal parts, backwards or not.
#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    pub(super) edge: usize,
    pub(super) part: u32,
    pub(super) of: u32,
    pub(super) back: bool,
}

/// A side of a face: runs one after the other.
pub(super) type Side = Vec<Run>;

/// Ends edges at the corners of spline faces that they go through: at a corner of the rim of a smooth sheet the border goes
/// on as one curve, but the face has a corner there.
pub(super) fn patch_corners(shapes: &Shapes, parts: &mut Topology) {
    for face in 0..parts.faces.len() {
        let Surface::Spline(spline) = &shapes.surfaces[parts.faces[face].surface as usize] else { continue };
        let ends = |knots: &[f64], degree: usize| [knots[degree], knots[knots.len() - 1 - degree]];
        let (us, vs) = (ends(&spline.knots_u, spline.degree_u), ends(&spline.knots_v, spline.degree_v));
        for corner in [(us[0], vs[0]), (us[1], vs[0]), (us[1], vs[1]), (us[0], vs[1])] {
            let p = shapes.surfaces[parts.faces[face].surface as usize].point(corner.0, corner.1);
            split_at(parts, face, p);
        }
    }
}

/// Divides the edge of a face that goes through a point, unless one ends there.
pub(super) fn split_at(parts: &mut Topology, face: usize, p: Vec3) {
    let walked: Vec<u32> = parts.faces[face].loops.iter().flat_map(|l| l.edges.iter().map(|e| e.0)).collect();
    // A corner that is there already is only put where the patch has it
    for &number in &walked {
        for corner in parts.edges[number as usize].corners.into_iter().flatten() {
            if (parts.corners[corner as usize] - p).length() < SNAP {
                parts.corners[corner as usize] = p;
                return;
            }
        }
    }
    for number in walked {
        let edge = &parts.edges[number as usize];
        let curve = edge.curve.clone();
        let t = curve.nearest(p);
        if (curve.curve.point(t) - p).length() >= AT {
            continue;
        }
        let corner = parts.corners.len() as u32;
        parts.corners.push(p);
        let piece = |start: f64, end: f64, corners: [u32; 2]| {
            let curve = Segment { curve: curve.curve.clone(), start, end };
            let length = length_of(&curve);
            body::Edge { curve, faces: edge.faces.clone(), corners: Some(corners), length }
        };
        let [first, last] = edge.corners.unwrap_or([corner; 2]);
        if edge.corners.is_none() {
            // A closed edge now begins and ends at the new corner
            let whole = piece(t, t + (curve.end - curve.start), [corner; 2]);
            parts.edges[number as usize] = whole;
            return;
        }
        let (one, two) = (piece(curve.start, t, [first, corner]), piece(t, curve.end, [corner, last]));
        let new = parts.edges.len() as u32;
        parts.edges[number as usize] = one;
        parts.edges.push(two);
        for border in parts.faces.iter_mut().flat_map(|f| f.loops.iter_mut()) {
            let mut walk = Vec::with_capacity(border.edges.len() + 1);
            for &(e, back) in &border.edges {
                match (e == number, back) {
                    (false, _) => walk.push((e, back)),
                    (true, false) => walk.extend([(number, false), (new, false)]),
                    (true, true) => walk.extend([(new, true), (number, true)]),
                }
            }
            border.edges = walk;
        }
        return;
    }
}

/// What a face of the body becomes.
pub(super) enum Plan {
    /// Four sides, opposite ones with equal counts.
    Grid([Side; 4]),
    /// Another number of sides, all with one even count.
    Star(Vec<Side>),
    /// Between two closed borders, each with the same count, the second one walked as it is.
    Strip([Side; 2]),
    Sphere,
    Torus,
}

pub(super) fn whole(walk: &[(u32, bool)]) -> Side {
    walk.iter().map(|&(edge, back)| Run { edge: edge as usize, part: 0, of: 1, back }).collect()
}

/// The sides of a face with one border.
pub(super) fn sides(parts: &Topology, walk: &[(u32, bool)]) -> Vec<Side> {
    if let [(edge, back)] = walk {
        let run = |part| vec![Run { edge: *edge as usize, part, of: 4, back: *back }];
        return (0..4).map(run).collect();
    }
    if walk.len() == 2 {
        return walk
            .iter()
            .flat_map(|&(edge, back)| (0..2).map(move |part| vec![Run { edge: edge as usize, part, of: 2, back }]))
            .collect();
    }
    let one_each = || walk.iter().map(|e| whole(&[*e])).collect();
    if walk.len() <= 4 {
        return one_each();
    }
    // Edges that go on straight belong to one side
    let n = walk.len();
    let breaks: Vec<usize> = (0..n)
        .filter(|&i| {
            let into = direction(parts, walk[(i + n - 1) % n], true);
            let out = direction(parts, walk[i], false);
            into.zip(out).is_none_or(|(a, b)| angle(a, b) > STRAIGHT)
        })
        .collect();
    if breaks.len() < 3 {
        return one_each();
    }
    (0..breaks.len())
        .map(|k| {
            let (from, to) = (breaks[k], breaks[(k + 1) % breaks.len()]);
            let chain: Vec<(u32, bool)> = (0..(to + n - from) % n).map(|i| walk[(from + i) % n]).collect();
            whole(&chain)
        })
        .collect()
}

pub(super) fn plan(shapes: &Shapes, parts: &Topology, face: &Face) -> Result<Plan> {
    let surface = &shapes.surfaces[face.surface as usize];
    match face.loops.as_slice() {
        [] => match surface {
            Surface::Sphere { .. } => Ok(Plan::Sphere),
            Surface::Torus { .. } => Ok(Plan::Torus),
            _ => Err(Error::missing("a cage from a face without a border that is no sphere or torus", "form")),
        },
        [Loop { outer: true, edges }] => {
            let mut all = sides(parts, edges);
            if all.len() == 4 {
                let [a, b, c, d] = [0, 1, 2, 3].map(|i| std::mem::take(&mut all[i]));
                Ok(Plan::Grid([a, b, c, d]))
            } else {
                Ok(Plan::Star(all))
            }
        }
        [one @ Loop { outer: true, .. }, two @ Loop { outer: true, .. }] => {
            Ok(Plan::Strip([whole(&one.edges), whole(&two.edges)]))
        }
        _ => Err(Error::missing("a cage from a face with holes", "form")),
    }
}

/// Steps of an edge that keep all faces in agreement.
pub(super) struct Counts {
    pub(super) steps: Vec<u32>,
    /// What the steps of each edge have to be a multiple of.
    of: Vec<u32>,
}

impl Counts {
    fn of_side(&self, side: &Side) -> u32 {
        side.iter().map(|r| self.steps[r.edge] / r.of).sum()
    }

    /// Adds at least `more` steps to a side.
    fn raise(&mut self, side: &Side, more: u32) -> Result<()> {
        let run = side[0];
        let unit = self.of[run.edge];
        let new = (self.steps[run.edge] + more * run.of).next_multiple_of(unit);
        if new > STEPS {
            return Err(Error::limit("a cage with more than 1000 steps on one edge"));
        }
        self.steps[run.edge] = new;
        Ok(())
    }
}

pub(super) fn agree(parts: &Topology, plans: &[Plan], division: Division) -> Result<Counts> {
    let mut of = vec![1u32; parts.edges.len()];
    let need = |of: &mut Vec<u32>, side: &Side| {
        side.iter().for_each(|r| of[r.edge] = of[r.edge].max(r.of));
    };
    for plan in plans {
        match plan {
            Plan::Grid(s) => s.iter().for_each(|s| need(&mut of, s)),
            Plan::Star(s) => s.iter().for_each(|s| need(&mut of, s)),
            _ => {}
        }
    }
    let steps = parts.edges.iter().zip(&of).map(|(edge, &of)| {
        let mut steps = match division {
            // A closed edge needs four steps to go around
            Division::Steps(d) => d.saturating_mul(if is_closed(edge) { 4 } else { of }),
            Division::Side(side) => (length_of(&edge.curve) / side).ceil().min(f64::from(STEPS) + 1.0) as u32,
        };
        steps = steps.max(if is_closed(edge) { 4 } else { 1 });
        steps.next_multiple_of(of)
    });
    let mut counts = Counts { steps: steps.collect(), of };
    if counts.steps.iter().any(|s| *s > STEPS) {
        return Err(Error::limit("a cage with more than 1000 steps on one edge"));
    }
    for _ in 0..AGREE {
        let mut same: Vec<(&Side, &Side)> = Vec::new();
        let mut even: Vec<&Side> = Vec::new();
        for plan in plans {
            match plan {
                Plan::Grid([a, b, c, d]) => same.extend([(a, c), (b, d)]),
                Plan::Strip([a, b]) => same.push((a, b)),
                Plan::Star(sides) => {
                    even.extend(sides);
                    same.extend(sides.windows(2).map(|w| (&w[0], &w[1])));
                }
                _ => {}
            }
        }
        let mut changed = false;
        for side in even {
            if counts.of_side(side) % 2 == 1 {
                counts.raise(side, 1)?;
                changed = true;
            }
        }
        for (a, b) in same {
            let (x, y) = (counts.of_side(a), counts.of_side(b));
            if x != y {
                counts.raise(if x < y { a } else { b }, x.abs_diff(y))?;
                changed = true;
            }
        }
        if !changed {
            return Ok(counts);
        }
    }
    Err(Error::limit("edges whose step counts cannot be made to agree"))
}
