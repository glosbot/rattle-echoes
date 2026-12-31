// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the solids of a whole assembly lie to each other: which pairs overlap, touch or come nearer than a wanted
//! clearance. A sweep over the boxes leaves out the pairs that are far apart, the trees of the triangles those that
//! are not that near, and only the rest is measured on the exact surfaces with [`apart`].

use super::apart::{apart, back};
use super::place_in::{Placed, Proto};
use super::{Gap, SAME, Tree};
use crate::solid::bodies::common;
use crate::solid::touch::contact;
use crate::{Body, Shapes, measure};
use num::{Error, Matrix, Result, Vec3};

/// The facets of each of two bodies lie up to 0.002 mm beside their surfaces, in mm for both together.
pub(super) const BOTH: f64 = 0.004;

/// What [`clashes`] lists beside the overlapping pairs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClashOptions {
    /// Pairs that are apart but nearer than this, in mm, are listed as [`ClashKind::Near`]. 0 lists none; not negative.
    pub clearance: f64,
    /// Whether pairs that only touch are listed. Left out, faces that lie on each other count as no clash.
    pub touching: bool,
}

/// Two parts that clash, see [`clashes`].
#[derive(Clone, Debug)]
pub struct Clash {
    /// The numbers of the two parts in the list that was given, the smaller one first.
    pub parts: [usize; 2],
    /// How they lie to each other.
    pub kind: ClashKind,
}

/// How two parts lie to each other. All places are in the coordinates to which the matrices of the parts lead.
#[derive(Clone, Debug)]
pub enum ClashKind {
    /// They share a solid.
    Overlap {
        /// Its volume in mm³, on the exact surfaces.
        volume: f64,
        /// Its centre of volume.
        centre: Vec3,
        /// The surfaces on which `body` lies.
        shapes: Shapes,
        /// The solid that both share, which can be shown, and measured with [`crate::measure`](crate::measure()).
        body: Body,
    },
    /// They share no solid but are 1e-6 mm or less apart. Parts whose exact surfaces cross by less than their facets
    /// show (less than 0.004 mm on round faces) can be listed here as well.
    Touch {
        /// A place where they are in touch.
        at: Vec3,
        /// How much of their faces touches, in mm², measured from the side of the first part. 0 where they meet in a
        /// line or a point.
        area: f64,
        /// The surfaces on which `contact` lies.
        shapes: Shapes,
        /// The parts of the first one's faces that touch the second one, a surface body. Empty in a line or a point.
        contact: Body,
    },
    /// They are apart, but nearer than the clearance.
    Near {
        /// The smallest distance and the nearest places, exact as [`apart`] is.
        gap: Gap,
    },
}

/// Every pair of the parts that overlap, and on request those that touch or are nearer than a clearance, in the order of
/// their numbers. Each part is a solid of `shapes` and the matrix that puts it where it stands; several parts may be
/// copies of one body. The matrices move, turn and mirror; they do not change sizes.
///
/// The faces, edges and facets of a body are worked out once for all its copies, and only for parts with a neighbour.
/// Refused for surface bodies, empty bodies and matrices that change sizes; an `Argument` for a clearance that is
/// negative or no number. An error of the Boolean on an overlapping pair is passed on with the numbers of the pair:
/// no pair is left out.
pub fn clashes(shapes: &Shapes, parts: &[(&Body, Matrix)], options: ClashOptions) -> Result<Vec<Clash>> {
    let ClashOptions { clearance, touching } = options;
    if !(clearance >= 0.0 && clearance.is_finite()) {
        return Err(Error::argument(format!("a clearance of {clearance} mm: it is a number from 0 on")));
    }
    let (mut protos, placed) = Placed::all(shapes, parts, true)?;
    let reach = clearance + BOTH + SAME;
    let mut found = Vec::new();
    let pairs = sweep(&placed, reach);
    let mut trees: Vec<Option<Tree>> = vec![None; parts.len()];
    for [i, j] in pairs {
        for k in [i, j] {
            if trees[k].is_none() {
                trees[k] = Some(placed[k].tree(&protos)?);
            }
        }
        let (Some(one), Some(two)) = (&trees[i], &trees[j]) else { continue };
        // Parts that are not that near on the facets are not on the surfaces either.
        let near = one.gap(two).distance;
        if near > reach {
            continue;
        }
        let in_pair = |error: Error| Error { text: format!("parts {i} and {j}: {}", error.text), ..error };
        let [a, b] = [&placed[i], &placed[j]];
        // Where the facets cross, what both share is mostly thicker than facets can pretend, and nothing has to be
        // measured before it.
        if near <= 0.0
            && let Some((kind, thickness)) = overlap(&protos, [a, b]).map_err(in_pair)?
            && thickness > BOTH
        {
            found.push(Clash { parts: [i, j], kind });
            continue;
        }
        for k in [i, j] {
            Proto::finish(&mut protos, placed[k].proto)?;
        }
        let gap = apart(&a.thing(&protos)?, &b.thing(&protos)?, &b.place.then(&back(&a.place)))?;
        let gap = Gap { points: gap.points.map(|p| a.place.point(p)), ..gap };
        if gap.distance > SAME {
            if gap.distance < clearance {
                found.push(Clash { parts: [i, j], kind: ClashKind::Near { gap } });
            }
            continue;
        }
        if let Some((kind, _)) = overlap(&protos, [a, b]).map_err(in_pair)? {
            found.push(Clash { parts: [i, j], kind });
        } else if touching {
            let (shapes, contact, area) = touch(&protos, [a, b]).map_err(in_pair)?;
            found.push(Clash { parts: [i, j], kind: ClashKind::Touch { at: gap.points[0], area, shapes, contact } });
        }
    }
    Ok(found)
}

/// The pairs whose boxes are nearer than `reach`, the smaller number first, in rising order. A sweep along x over the
/// lower ends of the boxes, so that boxes that are far apart along x cost nothing.
fn sweep(placed: &[Placed], reach: f64) -> Vec<[usize; 2]> {
    let mut order: Vec<usize> = (0..placed.len()).collect();
    order.sort_by(|&a, &b| placed[a].bounds.min.x.total_cmp(&placed[b].bounds.min.x).then(a.cmp(&b)));
    let mut pairs = Vec::new();
    for (at, &i) in order.iter().enumerate() {
        let here = placed[i].bounds;
        for &j in &order[at + 1..] {
            if placed[j].bounds.min.x > here.max.x + reach {
                break;
            }
            if here.square_to(&placed[j].bounds) <= reach * reach {
                pairs.push([i.min(j), i.max(j)]);
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// The overlap of two parts, with twice its volume over its area, in mm: how thick it is as a plate. `None` when they
/// share no solid.
fn overlap(protos: &[Proto], pair: [&Placed; 2]) -> Result<Option<(ClashKind, f64)>> {
    let (shapes, [a, b]) = bake(protos, pair)?;
    let body = common(&shapes, &[&a, &b])?;
    if body.mesh.triangles.is_empty() {
        return Ok(None);
    }
    let size = measure(&shapes, &body)?;
    // Two faces that lie on each other can leave a film as thick as the rounding.
    if size.volume <= SAME * size.area / 2.0 {
        return Ok(None);
    }
    let thickness = 2.0 * size.volume / size.area;
    Ok(Some((ClashKind::Overlap { volume: size.volume, centre: size.centre, shapes, body }, thickness)))
}

/// Where two parts that share no solid are in touch: the surfaces, the faces of the first, and their area.
fn touch(protos: &[Proto], pair: [&Placed; 2]) -> Result<(Shapes, Body, f64)> {
    let (shapes, [a, b]) = bake(protos, pair)?;
    let body = contact(&shapes, &a, &b)?;
    let area = if body.mesh.triangles.is_empty() { 0.0 } else { measure(&shapes, &body)?.area };
    Ok((shapes, body, area))
}

/// Both bodies where they stand, on one table of surfaces of their own.
fn bake(protos: &[Proto], pair: [&Placed; 2]) -> Result<(Shapes, [Body; 2])> {
    let mut shapes = Shapes::default();
    let a = pair[0].body(protos, &mut shapes)?;
    let b = pair[1].body(protos, &mut shapes)?;
    Ok((shapes, [a, b]))
}
