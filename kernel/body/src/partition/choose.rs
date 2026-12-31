// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which rooms and pieces belong to the result of an operation on solids and surface bodies.
//!
//! A piece of a face lies in a solid when the solid is on both sides of it, and on the solid when it lies in its skin. As
//! with other kernels, what lies on the skin belongs to what both have in common, and a cut takes it away.

use super::{Partition, Piece, REACH, Room};
use crate::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

/// How a piece of a face lies to another body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Inside of a solid.
    Inside,
    /// In the skin of a solid, or on the faces of a surface body.
    On,
    /// Neither.
    Outside,
}

/// A part of the space or of a surface body that nothing divides any further, and where it comes from.
#[derive(Clone, Debug)]
pub struct Part {
    /// A solid, or a surface body that hangs together.
    pub body: Body,
    /// Of a solid part: the solids that it lies in. Of a surface part: the surface bodies that have it, and the solids
    /// in whose skin it lies. Numbers of the bodies that went in, in rising order.
    pub from: Vec<u32>,
}

/// All parts of solids and surface bodies that divide each other.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// Every piece of material once, but none that is only between facets, not between the surfaces. Neighbours have the same triangles in the face between them.
    pub solids: Vec<Part>,
    /// Every piece of a surface body once.
    pub sheets: Vec<Part>,
}

impl Partition {
    /// The rooms that lie in all solids of `take` and in none of `avoid`; with an empty `take` those in any solid. The
    /// numbers fit `solids`.
    pub fn rooms_in(&self, take: &[u32], avoid: &[u32]) -> Vec<u32> {
        let fits = |room: &Room| {
            let has = |body: &u32| room.inside.contains(body);
            !room.inside.is_empty() && take.iter().all(has) && !avoid.iter().any(has)
        };
        (0..).zip(self.rooms()).filter(|(_, room)| fits(room)).map(|(number, _)| number).collect()
    }

    /// How a piece lies to one of the bodies.
    pub fn side(&self, piece: &Piece, body: u32) -> Side {
        if piece.shared.contains(&body) {
            return Side::On;
        }
        let inside = |room: &Option<u32>| room.is_some_and(|room| self.cells.inside[room as usize + 1].contains(&body));
        if piece.rooms.iter().all(inside) { Side::Inside } else { Side::Outside }
    }

    /// The pieces of one body in groups that hang together: other bodies only divide them, edges between the faces of
    /// the body itself do not. The answer holds places in `pieces`.
    pub fn fragments(&self, pieces: &[Piece], body: u32) -> Vec<Vec<usize>> {
        let mut own: BTreeMap<u32, usize> = BTreeMap::new();
        for (number, piece) in pieces.iter().enumerate().filter(|(_, piece)| piece.body == body) {
            own.extend(piece.triangles.iter().map(|&t| (t, number)));
        }
        let mut group = crate::solid::meet::Groups::new(pieces.len());
        for side in super::cells::sides(&self.net) {
            let numbers: Option<Vec<usize>> = side.iter().map(|(_, t, _)| own.get(t).copied()).collect();
            let Some(numbers) = numbers else { continue };
            for pair in numbers.windows(2) {
                if pieces[pair[0]].shared == pieces[pair[1]].shared {
                    group.join(pair[0] as u32, pair[1] as u32);
                }
            }
        }
        let mut fragments: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (number, _) in pieces.iter().enumerate().filter(|(_, piece)| piece.body == body) {
            fragments.entry(group.of(number as u32)).or_default().push(number);
        }
        fragments.into_values().collect()
    }

    /// Every part of the solids and of the surface bodies, each once.
    pub fn parts(&self, shapes: &mut Shapes) -> Result<Parts> {
        let chosen = self.rooms_in(&[], &[]);
        let rooms = self.rooms();
        let lists: Vec<Vec<u32>> = chosen.iter().map(|&room| vec![room]).collect();
        let bodies = self.solids(shapes, &lists)?;
        let from = chosen.iter().map(|&room| rooms[room as usize].inside.clone());
        let solids = bodies.into_iter().zip(from).map(|(body, from)| Part { body, from });
        let solids = solids.filter(|part| !is_crumb(shapes, &part.body)).collect();
        let mut sheets = Vec::new();
        if self.solid.iter().all(|solid| *solid) {
            return Ok(Parts { solids, sheets });
        }
        let pieces = self.pieces();
        for body in (0..self.solid.len() as u32).filter(|&body| !self.solid[body as usize]) {
            for fragment in self.fragments(&pieces, body) {
                let own: Vec<&Piece> = fragment.iter().map(|&i| &pieces[i]).collect();
                let from = own[0].shared.clone();
                // What two surface bodies share comes with the first of them
                if from.iter().any(|&other| other < body && !self.solid[other as usize]) {
                    continue;
                }
                let bodies = self.sheets(shapes, &own)?;
                sheets.extend(bodies.into_iter().map(|body| Part { body, from: from.clone() }));
            }
        }
        Ok(Parts { solids, sheets })
    }

    fn chosen(&self, shapes: &mut Shapes, keep: impl Fn(&Piece) -> bool) -> Result<Vec<Body>> {
        let pieces = self.pieces();
        self.sheets(shapes, &pieces.iter().filter(|piece| keep(piece)).collect::<Vec<_>>())
    }
}

/// Where two round faces touch or meet at a flat angle, rooms come into being between their facets, thinner than
/// 0.002 mm, that the exact surfaces do not have. Such a room is no part. It has no volume between the surfaces, or one
/// that is on average thinner than what counts as touching.
fn is_crumb(shapes: &Shapes, body: &Body) -> bool {
    let mesh = &body.mesh;
    let at = |i: u32| mesh.points[i as usize];
    let base = mesh.points.first().copied().unwrap_or(Vec3::ZERO);
    let (mut volume, mut area) = (0.0, 0.0);
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| at(i) - base);
        volume += a.dot(b.cross(c)) / 6.0;
        area += (b - a).cross(c - a).length() / 2.0;
    }
    if 2.0 * volume > 0.004 * area {
        return false;
    }
    match crate::examine(shapes, body) {
        // Nothing has more volume in its skin than a ball. A crumb can seem to, by the rounding of its measures
        Ok((_, Ok(size))) => {
            2.0 * size.volume <= REACH * size.area || 36.0 * PI * size.volume.powi(2) > 1.01 * size.area.powi(3)
        }
        // It has faces, but encloses nothing
        Ok((_, Err(_))) => true,
        Err(_) => false,
    }
}

fn sheet(operation: &str, name: &str, body: &Body) -> Result<()> {
    if body.solid {
        return Err(Error::refused(format!("{operation}: {name} is a solid, not a surface body")));
    }
    Ok(())
}

/// All parts into which solids and surface bodies divide each other, see `Partition::parts`.
pub fn divide(shapes: &mut Shapes, bodies: &[&Body]) -> Result<Parts> {
    Partition::new(shapes, bodies)?.parts(shapes)
}

/// Surface bodies as one: what lies on each other is there once, and bodies whose edges meet hang together there and
/// look to the same side. Where they cross, or where three faces meet at an edge, all of them end; so the result can be
/// several bodies, the largest first.
pub fn join_sheets(shapes: &mut Shapes, sheets: &[&Body]) -> Result<Vec<Body>> {
    for (i, body) in sheets.iter().enumerate() {
        sheet("join", &format!("body {}", i + 1), body)?;
    }
    Partition::new(shapes, sheets)?.chosen(shapes, |_| true)
}

/// What is left of a surface body without the tools: solids take away what lies in them and on them, surface bodies what
/// lies on them. A surface body that only crosses it takes nothing away; `divide` parts it there.
pub fn cut_sheet(shapes: &mut Shapes, body: &Body, tools: &[&Body]) -> Result<Vec<Body>> {
    sheet("cut", "the target", body)?;
    let all: Vec<&Body> = [body].into_iter().chain(tools.iter().copied()).collect();
    let parts = Partition::new(shapes, &all)?;
    let left = |piece: &Piece| piece.body == 0 && (1..all.len() as u32).all(|i| parts.side(piece, i) == Side::Outside);
    parts.chosen(shapes, left)
}

/// The part of a surface body that lies in a solid or on its skin, or on the faces of another surface body. Two surface
/// bodies that only cross have lines in common and no face; `crossings` gives them.
pub fn common_sheet(shapes: &mut Shapes, body: &Body, other: &Body) -> Result<Vec<Body>> {
    sheet("intersect", "the first body", body)?;
    let parts = Partition::new(shapes, &[body, other])?;
    parts.chosen(shapes, |piece| piece.body == 0 && parts.side(piece, 1) != Side::Outside)
}

/// The parts of a solid between surface bodies and other solids, however these run: a surface body may end inside, and
/// then it divides nothing there; several together can enclose a part. The largest part comes first, and neighbours have
/// the same triangles in the face between them.
pub fn split_solid(shapes: &Shapes, body: &Body, tools: &[&Body]) -> Result<Vec<Body>> {
    if !body.solid {
        return Err(Error::refused("split: the body is a surface body, not a solid"));
    }
    if body.mesh.triangles.is_empty() {
        return Err(Error::refused("split: the body is empty"));
    }
    let all: Vec<&Body> = [body].into_iter().chain(tools.iter().copied()).collect();
    let parts = Partition::new(shapes, &all)?;
    let mut rooms = parts.rooms_in(&[0], &[]);
    let size = parts.rooms();
    rooms.sort_by(|&a, &b| size[b as usize].volume.total_cmp(&size[a as usize].volume).then(a.cmp(&b)));
    let all = parts.solids(shapes, &rooms.into_iter().map(|room| vec![room]).collect::<Vec<_>>())?;
    Ok(all.into_iter().filter(|part| !is_crumb(shapes, part)).collect())
}

/// Some rooms of a partition as solids: all that `materials` puts into one list become one, without walls between them.
/// Two lists that touch keep the wall between them, with the same triangles on both sides. Each list names rooms by the
/// solids that they lie in and those that they do not.
pub fn select(shapes: &Shapes, bodies: &[&Body], materials: &[Vec<Choice>]) -> Result<Vec<Body>> {
    let parts = Partition::new(shapes, bodies)?;
    let mut seen = BTreeSet::new();
    let mut lists = Vec::with_capacity(materials.len());
    for choices in materials {
        let mut own = BTreeSet::new();
        for Choice { take, avoid } in choices {
            if let Some(body) =
                take.iter().chain(avoid).find(|body| !bodies.get(**body as usize).is_some_and(|b| b.solid))
            {
                return Err(Error::argument(format!("select: there is no solid {body}")));
            }
            own.extend(parts.rooms_in(take, avoid));
        }
        if own.iter().any(|room| !seen.insert(*room)) {
            return Err(Error::refused("select: a part belongs to two materials"));
        }
        lists.push(own.into_iter().collect());
    }
    parts.solids(shapes, &lists)
}

/// The parts that lie in all of `take` and in none of `avoid`, by the places of the bodies in their list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// With none, the parts in any solid.
    pub take: Vec<u32>,
    /// These are left out.
    pub avoid: Vec<u32>,
}

/// Several bodies as one, side by side and not joined: for whoever measures or writes them together.
pub fn together(bodies: &[Body]) -> Body {
    let mut all = Mesh::default();
    for body in bodies {
        let first = all.points.len() as u32;
        all.points.extend_from_slice(&body.mesh.points);
        all.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|i| i + first)));
        all.surfaces.extend_from_slice(&body.mesh.surfaces);
    }
    Body { mesh: all, solid: bodies.iter().all(|body| body.solid) }
}
