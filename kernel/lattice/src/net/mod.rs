// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The mesh of a function in space.
//!
//! The box is filled with cells in the shape of an octree, and the cells with tetrahedra whose corners are the corners and
//! the middles of the cells: neighbouring ones share whole sides, also where a cell has smaller neighbours. In each
//! tetrahedron the border is flat, so the mesh is closed, whatever the function does, and never runs through itself.
//! Only the moves of its corners onto edges can bring that about; it is looked for, and cells get smaller there. The sides
//! of the box are sides of tetrahedra, so the edges along them are sharp. The pattern, and the move of corners onto the
//! surface that keeps thin triangles away, follow F. Labelle and J. R. Shewchuk, "Isosurface Stuffing", 2007.

mod cells;
mod cross;
pub mod crumbs;
mod decide;
mod edges;
mod grid;
mod many;
mod mend;
mod snap;
mod surface;

use crate::Lattice;
use num::{Error, Result, Vec3};

/// So often the net is changed for edges beside its sides, in each round. More would leave fewer triangles in all, but every
/// pass costs as much as a round.
const PASSES: usize = 6;
/// One part in so many of all changes is not worth another pass.
const FEW: usize = 20;
/// So many rounds go by before the last triangles are mended without smaller cells. These are the better way, as they find
/// the edges, but an edge can always lie so that some of the smaller cells miss it as well.
const PATIENT: usize = 8;
/// So many rounds go by before the cells along an edge get smaller together. That can bring up new faults, so it comes last.
const CHAIN: usize = 14;
/// One triangle in so many may be mended.
const RARE: usize = 100;
/// So often the mesh is measured and made finer where it is too far from the surface.
const ROUNDS: usize = 24;

/// The closed mesh of all points of the box where the function is below 0, seen from outside counter-clockwise. A box
/// without such a point gives a mesh without triangles.
///
/// `step` is the width of the net, in millimetres. `limit` is the largest distance between the mesh and the true surface:
/// the net gets finer where a cell is too wide for it, and every triangle is measured at seven points at the end. No
/// triangle goes through another one; that is looked at as well. The
/// function need not be a distance, but it has to be continuous near its surface, to give a finite number everywhere in
/// the box and up to `limit` beside it, and to change its sign nowhere without a trace: the net asks at places half a
/// step apart, follows the function from there to its surface, and gets finer until every wall, gap and bar that it met is
/// wider than its cells. A wall much thinner than the step is found so. One thinner than the limit counts as nothing, and so does
/// a piece or a room that is smaller than the limit in every direction, or on the average thinner than a tenth of it.
///
/// Edges where the surface meets the box are sharp, and so are edges of the function itself, as where two bars meet; the few
/// places where the net does not find such an edge are cut off by at most `limit`. The function is called from several
/// threads; the same input gives the same mesh all the same.
///
/// `Argument` for a box, a step or a limit that is none; `Refused` where the function has no finite value; `Limit` where the
/// net would need too many cells, with a place.
pub fn mesh(function: &(dyn Fn(Vec3) -> f64 + Sync), low: Vec3, high: Vec3, step: f64, limit: f64) -> Result<Lattice> {
    let size = high - low;
    if !low.is_finite() || !size.is_finite() || !(size.x > 0.0 && size.y > 0.0 && size.z > 0.0) {
        return Err(Error::argument("a mesh of a function: the box has to be larger than 0 along x, y and z"));
    }
    if !(step.is_finite() && step > 0.0 && limit.is_finite() && limit > 0.0) {
        return Err(Error::argument("a mesh of a function: the step and the limit have to be above 0"));
    }
    let largest = [low, high].iter().fold(0.0f64, |far, p| far.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
    if limit < 1e-9 * largest {
        return Err(Error::argument(format!(
            "a mesh of a function: a limit of {limit} mm is lost in numbers of this size"
        )));
    }
    let mut net = cells::Net::new(function, low, high, step, limit)?;
    net.look_closer()?;
    let mut known = surface::Known::default();
    let mut is_crossed = false;
    for round in 0..ROUNDS {
        // Where edges pass beside a side of a tetrahedron the net is changed, and the surface is made once more.
        net.balance()?;
        let mut changes = cells::Changes::default();
        let mut surface;
        let mut pass = 0;
        loop {
            loop {
                net.change(changes.clone());
                surface = surface::Surface::new(&net, &mut known, limit)?;
                let turned = surface.turned(&net.grid, &changes);
                if turned.is_empty() || changes.is_empty() {
                    break;
                }
                turned.into_iter().for_each(|node| changes.undo(node));
            }
            pass += 1;
            let before = changes.count();
            let has_more = pass <= PASSES && surface.wishes(&net, &mut changes, limit);
            // The last few are cheaper to reach with smaller cells than with one more look at everything, as long as many
            // cells get smaller anyway.
            if !has_more || round < 3 && pass > 1 && (changes.count() - before) * FEW < before {
                break;
            }
        }
        surface.snap(&net.grid, limit)?;
        let far = surface.far(&net.grid, limit)?;
        let is_rare = round >= PATIENT && far.len() * RARE < surface.triangles.len();
        // Where mending helps the cells stay as they are, so that it helps in the next round, too.
        let mut rest =
            if is_rare { surface.mend(&net.grid, &far, limit)? } else { far.iter().map(|(_, p)| *p).collect() };
        is_crossed = rest.is_empty();
        if is_crossed {
            // The moves onto edges can push a triangle through one beside it.
            let across = cross::crossings(&surface.points, &surface.triangles, (10.0 * limit).max(step / 8.0));
            let corners = across.into_iter().flat_map(|i| surface.triangles[i]);
            rest = corners.map(|corner| surface.points[corner as usize]).collect();
        }
        if rest.is_empty() {
            let mut made = surface.finish()?;
            crumbs::sweep(&mut made.points, &mut made.triangles, &mut Vec::<()>::new(), limit);
            return Ok(made);
        }
        net.change(cells::Changes::default());
        // Where small cells meet large ones on an edge, a new fault can come up in each round, one cell farther along. So the
        // cells along the edge get as small, each time twice as far, but never so far that all edges would become fine.
        let mut along = Vec::new();
        for reach in (CHAIN..=round).rev().map(|more| 0.5 * step * f64::from(1u32 << (more - CHAIN))) {
            along = surface.edges_near(&rest, reach);
            if along.len() * RARE < surface.triangles.len() {
                break;
            }
            along.clear();
        }
        net.split_at(&rest, &along)?;
    }
    let what = if is_crossed { "goes through itself".into() } else { format!("is more than {limit} mm off") };
    Err(Error::limit(format!("a mesh of a function: after {ROUNDS} rounds it still {what}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Struts, bars, repeat, struts};

    #[test]
    fn no_triangle_goes_through_another_one() {
        // Many bars meet in one ball there, and corners that move onto their edges once went through triangles beside them.
        for (size, radius, limit, off) in [(14.0, 1.8, 0.3, 2.0), (16.0, 1.5, 0.2, 0.0), (20.0, 2.2, 0.3, 0.0)] {
            let cell = Vec3::new(size, size, 15.0 - 2.0 * radius);
            let all = repeat(&struts(Struts::Octet, cell, radius).unwrap(), cell, [2, 2, 1]).unwrap();
            let low = Vec3::new(-2.3 - 0.7 * off, -2.1 - 0.45 * off, -1.7 - 0.4 * off);
            let high = Vec3::new(2.0 * size + 2.0, size + 3.0, cell.z + 2.0);
            let made = mesh(&bars(&all).unwrap(), low, high, 3.0, limit).unwrap();
            assert_eq!(cross::crossings(&made.points, &made.triangles, 1.0), [] as [usize; 0], "{size} {radius}");
        }
    }
}
