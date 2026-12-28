// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders of two bodies whose surfaces cross at a flat angle.
//!
//! Facets lie up to 0.002 mm beside their surface (`geom::DISTANCE`), so those of two surfaces can go through each other
//! wherever the surfaces are less than 0.004 mm apart. At an angle of some degrees that is a narrow strip beside the
//! exact border. At a flat one it is wide, 2 mm to both sides at 0.1 degrees, and the facets cross many times in it:
//! what stays is no border but a field of crumbs, small faces of both bodies that lie on the same skin.
//!
//! There the exact surfaces decide anew. Of the skins that lie above each other at a point the outermost counts for a
//! join, the innermost for a cut and for what two bodies have in common. The border is where two of them are equally
//! high; triangles are divided there and every one gets the surface of the skin that counts. Nothing is followed and
//! nothing is guessed: each point of the border lies on both surfaces, and between them the border goes from triangle to
//! triangle.
//!
//! Two skins are one where they are at most twice the tolerance apart, 0.000002 mm: closer together the points of a body
//! become one, too. Where one of them ends there, its edge is the border, and no wall stays between them. The face is that
//! of the first body.
//!
//! - It begins only where there are crumbs: faces that lie within these 0.004 mm of a face beside them that looks the
//!   same way; or where a border at a flat angle lies beside its surfaces. It ends where the two surfaces are farther
//!   apart. No other face changes.
//! - A step that is higher than that stays a step, and gets back the wall that the facets have lost.
//! - Faces that look against each other, as those of a narrow gap or of a thin skin, are not compared at all.
//! - When a border cannot be found, the body stays as the facets give it, and `rough` tells where.

mod crumbs;
mod net;
mod piece;
mod skins;
mod steps;
mod walls;
mod work;

use super::shape::{Edges, NONE};
use crate::Mesh;
use geom::{DISTANCE, Surface};
use num::Vec3;
pub use skins::Part;
use skins::Skins;
use work::Work;

/// Farther apart than this, in mm, the facets of two surfaces cannot cross.
const APART: f64 = 2.0 * DISTANCE;
/// Two skins that are at most so far apart, in mm, are one.
const SAME: f64 = 2.0 * super::TOLERANCE;
/// Two faces look the same way when the angle between them has a larger cosine. The facets of a face turn by less.
const SAME_WAY: f64 = 0.95;
/// Of surfaces that cross with a smaller sine the points of a border can tell nobody where they cross.
const FLAT: f64 = 0.01;
/// A point that comes this close to an edge or to a corner, in mm, is on it.
const SNAP: f64 = 1e-5;

/// The result with exact borders where its surfaces cross at a flat angle, or `None` when nothing is to be done.
/// `outer` tells whether the outermost skin counts, as for a join.
pub fn settled(surfaces: &[Surface], parts: &[Part], outer: bool, result: &Mesh) -> Option<Mesh> {
    if result.surfaces.iter().any(|&number| number as usize >= surfaces.len()) {
        return None;
    }
    let skins = Skins::new(surfaces, outer);
    let wrong = crumbs::wrong(&skins, parts, result);
    if wrong.is_empty() {
        return None;
    }
    let (made, clear) = Work::new(skins.with(parts), result, &wrong).done()?;
    let left = crumbs::wrong(&Skins::new(surfaces, outer), parts, &made);
    (left.iter().all(|&t| clear[t as usize]) && made.check().is_ok()).then_some(made)
}

/// A place on a border that only facets have given although their surfaces cross there at a flat angle or lie on each
/// other: what `settled` could not decide. `None` when there is none.
pub fn rough(surfaces: &[Surface], parts: &[Part], result: &Mesh) -> Option<Vec3> {
    if result.surfaces.iter().any(|&number| number as usize >= surfaces.len()) {
        return None;
    }
    let skins = Skins::new(surfaces, true);
    let wrong = crumbs::wrong(&skins, parts, result);
    if wrong.is_empty() {
        return None;
    }
    let edges = Edges::new(result).ok()?;
    let is_wrong = |t: u32| t != NONE && wrong.binary_search(&t).is_ok();
    edges.edges.iter().filter(|edge| edge.triangles.into_iter().any(is_wrong)).find_map(|edge| {
        let ends = edge.ends.map(|end| result.points[end as usize]);
        let sides = edge.triangles.iter().filter(|&&t| t != NONE).map(|&t| result.surfaces[t as usize]);
        let sides: Vec<u32> = sides.collect();
        let is_border = matches!(sides[..], [a, b] if a != b) && !crumbs::is_steep(result, edge.triangles);
        let is_beside =
            |p: &Vec3| sides.iter().any(|&side| skins.off(side, *p).is_some_and(|(off, _)| off.abs() > SNAP));
        ends.into_iter().find(|p| is_border && is_beside(p))
    })
}
