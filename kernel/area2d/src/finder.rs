// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which rings of a net go around areas, which lie in which, and how often loops go around them.

use crate::Area;
use crate::boxes::{Box2, Tree};
use crate::enclosed::TOUCH;
use crate::net::{Net, Ring};
use crate::outlines::{before, rounded};
use geom::Segment;
use num::Vec2;
use std::f64::consts::PI;

/// Looks for areas in a net of curves.
pub struct Finder<'a> {
    pub curves: &'a [(u32, Segment)],
    /// The same curves in the plane, with rising parameters.
    pub level: &'a [Segment],
    /// The net has some of them in several parts: the number of the curve for each part.
    pub given: &'a [u32],
    pub net: &'a Net<'a>,
    /// Whether a curve goes on where a piece of another one that lies on it is the border.
    pub goes_on: bool,
}

/// Which ring lies in which. Rings are given by their number.
pub struct Nesting {
    /// The rings around areas.
    pub inside: Vec<usize>,
    /// Of each ring, whether what it goes around is too thin to be an area.
    pub thin: Vec<bool>,
    /// Of each part of the net: the ring around it from outside, and the ring of another part in which it lies.
    pub parts: Vec<(Option<usize>, Option<usize>)>,
}

impl Finder<'_> {
    /// The same with another net of the same curves.
    pub fn with<'a>(&'a self, net: &'a Net<'a>) -> Finder<'a> {
        Finder { net, ..*self }
    }

    /// The areas inside the rings that are wanted. `None` when the rings contradict each other.
    pub fn areas(&self, rings: &[Ring], is_wanted: impl Fn(&Ring) -> bool) -> Option<Vec<Area>> {
        let areas = self.numbered(rings, &self.nesting(rings)?, is_wanted)?;
        Some(areas.into_iter().map(|(_, area)| area).collect())
    }

    /// The same, each with the number of its ring.
    pub fn numbered(
        &self,
        rings: &[Ring],
        Nesting { inside, parts, .. }: &Nesting,
        is_wanted: impl Fn(&Ring) -> bool,
    ) -> Option<Vec<(usize, Area)>> {
        let mut holes: Vec<Vec<usize>> = vec![Vec::new(); rings.len()];
        for &(outside, around) in parts {
            if let Some(around) = around {
                holes[around].extend(outside);
            }
        }
        let mut areas = Vec::with_capacity(inside.len());
        for &ring in inside.iter().filter(|&&ring| is_wanted(&rings[ring])) {
            let area = self.area(&rings[ring], holes[ring].iter().map(|&part| &rings[part]))?;
            areas.extend(area.map(|(first, area)| (first, ring, area)));
        }
        areas.sort_by(|a, b| {
            let size = rounded(a.2.size).total_cmp(&rounded(b.2.size));
            size.then_with(|| before(&a.0, &b.0))
        });
        Some(areas.into_iter().map(|(_, ring, area)| (ring, area)).collect())
    }

    /// How often the loops of each group go around what each ring encloses, clockwise ones counted as -1. `None` when
    /// the pieces contradict each other.
    pub fn rounds(&self, rings: &[Ring]) -> Option<Vec<[i32; 2]>> {
        let mut left = vec![0; 2 * self.net.pieces.len()];
        for (i, ring) in rings.iter().enumerate() {
            ring.steps.iter().for_each(|&step| left[step as usize] = i);
        }
        // A part lies in a larger one, which is done first.
        let parts = self.nesting(rings)?.parts.into_iter();
        let mut parts: Vec<_> = parts.filter_map(|(outside, around)| Some((outside?, around))).collect();
        parts.sort_by(|&(a, _), &(b, _)| rings[a].area.total_cmp(&rings[b].area));
        let mut rounds: Vec<Option<[i32; 2]>> = vec![None; rings.len()];
        for (outside, around) in parts {
            rounds[outside] = match around {
                Some(around) => Some(rounds[around]?),
                None => Some([0; 2]),
            };
            let mut open = vec![outside];
            while let Some(ring) = open.pop() {
                let here = rounds[ring]?;
                for &step in &rings[ring].steps {
                    // Over the piece to the ring on its other side.
                    let sides = self.net.pieces[step as usize / 2].sides;
                    let way = if step % 2 == 0 { -1 } else { 1 };
                    let there = [here[0] + way * sides[0], here[1] + way * sides[1]];
                    let other = left[step as usize ^ 1];
                    match rounds[other] {
                        Some(known) if known != there => return None,
                        Some(_) => {}
                        None => {
                            rounds[other] = Some(there);
                            open.push(other);
                        }
                    }
                }
            }
        }
        rounds.into_iter().collect()
    }

    /// Which ring lies in which. `None` when they contradict each other.
    pub fn nesting(&self, rings: &[Ring]) -> Option<Nesting> {
        // Too thin to be an area, also in a net that tells nearer points apart.
        let is_thin = |ring: &Ring| self.net.is_thin(&ring.steps, ring.area, ring.length, TOUCH);
        let thin: Vec<bool> = rings.iter().map(is_thin).collect();
        let mut parts: Vec<(Option<usize>, Option<usize>)> = vec![(None, None); self.net.places];
        let mut inside = Vec::new();
        for (i, ring) in rings.iter().enumerate() {
            if ring.area > 0.0 && !thin[i] {
                inside.push(i);
                continue;
            }
            let outside = &mut parts[ring.part as usize].0;
            match outside {
                Some(old) if thin[i] || !thin[*old] => {
                    if !thin[i] {
                        return None;
                    }
                }
                _ => *outside = Some(i),
            }
        }

        // Each part lies in the smallest area of another part that goes around it.
        let bounds = |ring: &Ring| {
            let pieces = ring.steps.iter().map(|&step| &self.net.pieces[step as usize / 2]);
            pieces.fold(Box2::NOTHING, |all, piece| all.and(piece.flat.bounds()))
        };
        let tree = Tree::new(inside.iter().map(|&i| bounds(&rings[i])).collect());
        for (outside, around) in &mut parts {
            let Some(outside) = *outside else { continue };
            let ring = &rings[outside];
            let p = self.net.flat(ring.steps[0]).ends()[0];
            tree.visit(&Box2::around(&[p]), &mut |i| {
                let other = &rings[inside[i]];
                let smaller = around.is_none_or(|old| other.area < rings[old].area);
                if other.part != ring.part && smaller && self.goes_around(other, p) {
                    *around = Some(inside[i]);
                }
                true
            });
        }
        Some(Nesting { inside, thin, parts })
    }

    fn goes_around(&self, ring: &Ring, p: Vec2) -> bool {
        ring.steps.iter().map(|&step| self.net.flat(step).turning(p)).sum::<f64>().abs() > PI
    }
}
