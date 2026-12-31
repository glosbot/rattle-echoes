// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that repeat: a cell whose copies stand beside each other without a gap, and many of them as one body.
//!
//! A cell lies between pairs of parallel planes, one pair for each step, and a step leads from one plane of a pair to
//! the other. First the body is brought into the cell. Then what lies on the two planes of a pair is made the same: where
//! both have material, they get the same faces, the same corners and the same triangles, one step apart.

mod cell;
mod repeat;
mod side;
mod twin;
mod zip;

pub use repeat::repeated_cell;
pub use twin::Twin;

use crate::checks::missing;
use crate::moved;
use body::partition::{Shared, with_common_faces};
use body::{Body, Shapes, intersect, join};
use cell::Cell;
use num::{Error, Matrix, Result, Vec3};
use side::{Mismatch, Net, Patch};
use std::collections::BTreeMap;

/// What becomes of the parts of a body that stick out of its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overhang {
    /// What sticks out on one side comes in on the other, so that the copies together are what the copies of the whole
    /// body are together, with everything that overlaps there once.
    ComesBack,
    /// It is cut off.
    CutOff,
}

/// Bodies of one cell that fit to each other and to their own copies.
#[derive(Clone, Debug)]
pub struct Periodic {
    /// In the order in which they came. One that others leave no room is an error, so none is empty.
    pub bodies: Vec<Body>,
    /// The faces that two of them have in common inside of the cell.
    pub shared: Vec<Shared>,
    /// Which triangles come together on the sides of the cell.
    pub twins: Vec<Twin>,
}

/// Cuts a solid so that copies moved by each step stand beside each other without a gap and without overlapping. What
/// sticks out of the cell on one side comes in on the other. Where the copies touch, the faces on both sides are the
/// same, triangle by triangle, one step apart.
///
/// `low` is the lowest corner of the cell, and one, two or three `steps` in millimetres lead from it along its edges; they
/// need not be square to each other. With one step the cell is what lies between two planes square to it, with two it has
/// no end in the third direction. A body that fits already keeps its shape. Refused are steps that lie in one plane or
/// one line, and a step below 0.01 mm.
///
/// [`periodic_together`] takes several bodies, or cuts off what sticks out.
pub fn periodic(shapes: &mut Shapes, body: &Body, low: Vec3, steps: &[Vec3]) -> Result<Body> {
    let mut made = periodic_together(shapes, &[body], low, steps, Overhang::ComesBack)?;
    made.bodies.pop().ok_or_else(|| Error::broken("periodic: the body is lost"))
}

/// [`periodic`] for the bodies of one cell, such as a fibre and the resin around it, which must not overlap. Neighbours
/// get one common face with the same triangles, inside of the cell and from one copy to the next.
pub fn periodic_together(
    shapes: &mut Shapes,
    bodies: &[&Body],
    low: Vec3,
    steps: &[Vec3],
    overhang: Overhang,
) -> Result<Periodic> {
    let cell = Cell::new(low, steps)?;
    if bodies.is_empty() {
        return Err(Error::refused("periodic: there is no body"));
    }
    let mut inside = Vec::with_capacity(bodies.len());
    for (i, body) in bodies.iter().enumerate() {
        let name = if bodies.len() == 1 { "the body".to_string() } else { format!("body {}", i + 1) };
        if !body.solid {
            return Err(missing(&format!("periodic with a surface body ({name})")));
        }
        body.mesh.check().map_err(|why| Error::argument(format!("periodic: {name} is no solid: {why}")))?;
        if body.mesh.triangles.is_empty() {
            return Err(Error::refused(format!("periodic: {name} is empty")));
        }
        let own = brought_in(shapes, body, &cell, overhang)?;
        if own.mesh.triangles.is_empty() {
            return Err(Error::refused(format!("periodic: nothing of {name} lies in the cell")));
        }
        inside.push(own);
    }
    matched(shapes, inside, &cell)
}

/// The part of a body that lies in the cell, with what comes in from the other side.
fn brought_in(shapes: &mut Shapes, body: &Body, cell: &Cell, overhang: Overhang) -> Result<Body> {
    let ranges = cell.ranges(&body.mesh);
    let home = [0; 3];
    let shifts = match overhang {
        Overhang::ComesBack => cell.shifts(&ranges)?,
        Overhang::CutOff => vec![home],
    };
    let fits = cell.holds(&ranges);
    if fits && shifts == [home] {
        return Ok(body.clone());
    }
    let room = cell.body(shapes, &ranges)?;
    let mut parts = Vec::with_capacity(shifts.len());
    for shift in shifts {
        let origin = cell.way(shift) * -1.0;
        let there = moved(shapes, body, &Matrix { origin, ..Matrix::IDENTITY })?;
        let part = if cell.holds(&cell.ranges(&there.mesh)) { there } else { intersect(shapes, &there, &room)? };
        if !part.mesh.triangles.is_empty() {
            parts.push(part);
        }
    }
    match &parts[..] {
        [] => Ok(Body { mesh: Default::default(), solid: true }),
        [_] => Ok(parts.remove(0)),
        _ => join(shapes, &parts.iter().collect::<Vec<_>>()),
    }
}

/// Gives the sides of the cell the same faces and triangles where both have material.
fn matched(shapes: &mut Shapes, bodies: Vec<Body>, cell: &Cell) -> Result<Periodic> {
    // Mostly both sides of each body have the same outlines, and only their triangles differ. Then the copies are not needed
    // to divide the faces, which takes long
    let (own, shared) = match &bodies[..] {
        [_] => (bodies.clone(), Vec::new()),
        _ => with_common_faces(shapes, &bodies.iter().collect::<Vec<_>>())
            .map_err(|fault| Error { text: format!("periodic: {}", fault.text), ..fault })?,
    };
    let mut net = Net::new(&own, cell);
    if let Some(patches) = net.whole_sides(shapes) {
        match net.fit(&patches) {
            Ok(()) => return finished(net.bodies()?, shared, cell),
            Err(Mismatch::Outline(_)) => {}
            Err(Mismatch::Fault(fault)) => return Err(fault),
        }
    }
    let (bodies, shared, patches) = divided(shapes, &bodies, cell)?;
    let mut net = Net::new(&bodies, cell);
    net.fit(&patches).map_err(|mismatch| match mismatch {
        Mismatch::Outline(p) => {
            Error::broken(format!("periodic: two sides of the cell do not fit, at {} {} {}", p.x, p.y, p.z))
        }
        Mismatch::Fault(fault) => fault,
    })?;
    finished(net.bodies()?, shared, cell)
}

fn finished(bodies: Vec<Body>, shared: Vec<Shared>, cell: &Cell) -> Result<Periodic> {
    let twins = twin::twins(&bodies.iter().collect::<Vec<_>>(), cell);
    Ok(Periodic { bodies, shared, twins })
}

/// The bodies with their faces divided where they touch each other and where they touch the copies one step before and
/// behind; and which parts of the sides come together.
fn divided(shapes: &mut Shapes, bodies: &[Body], cell: &Cell) -> Result<(Vec<Body>, Vec<Shared>, Vec<Patch>)> {
    let count = bodies.len() as u32;
    let mut all: Vec<Body> = bodies.to_vec();
    for step in 0..cell.count {
        for side in [1.0, -1.0] {
            let place = Matrix { origin: cell.steps[step] * side, ..Matrix::IDENTITY };
            for body in bodies {
                all.push(moved(shapes, body, &place)?);
            }
        }
    }
    let (mut all, shared) = with_common_faces(shapes, &all.iter().collect::<Vec<_>>()).map_err(|fault| {
        let text = format!("periodic: the bodies with their copies one step away: {}", fault.text);
        Error { text, ..fault }
    })?;
    all.truncate(bodies.len());
    let mut inside = Vec::new();
    // For each step, the body on the low side and the one on the high side, their faces there
    let mut sides: BTreeMap<(usize, u32, u32), [Vec<u32>; 2]> = BTreeMap::new();
    for face in shared {
        let [own, other] = face.bodies;
        if other < count {
            inside.push(face);
        } else if own < count {
            let copy = (other - count) / count;
            let (step, there) = (copy as usize / 2, other % count);
            // The copy one step ahead lies on the high side
            let is_ahead = copy.is_multiple_of(2);
            let key = if is_ahead { (step, there, own) } else { (step, own, there) };
            sides.entry(key).or_default()[usize::from(is_ahead)].push(face.surface);
        }
    }
    let mut patches = Vec::new();
    for ((step, low, high), [low_faces, high_faces]) in sides {
        let bodies = [low, high];
        patches.extend(side::paired(&all, cell, step, bodies, &low_faces, &high_faces)?);
    }
    Ok((all, inside, patches))
}
