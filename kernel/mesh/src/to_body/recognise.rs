// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body whose faces lie on the surfaces that a mesh was made from.

use super::build::Build;
use super::groups::{Group, Skin, groups, unite};
use super::laid::laid;
use super::net::Net;
use super::parts::Parts;
use super::round::Kind;
use super::tidy::tidy;
use body::measure::Tree;
use body::{Body, Mesh, Shapes, exact, faces};
use num::{Error, Result};

/// What becomes of the parts of a mesh that lie on none of the known surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rest {
    /// The body is refused, and the error says how much is left.
    #[default]
    Refuse,
    /// One flat face for each triangle, neighbours in one plane as one.
    Flat,
    /// Smooth free surfaces, from which no corner of the mesh lies farther than so many millimetres. The corners count as
    /// points of a smooth skin: a scan with noise has to be made smooth first.
    Laid(f64),
}

/// How a mesh becomes a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToBody {
    /// The corners of the mesh lie this near to the surfaces, in millimetres. A file with numbers of six digits or a scan
    /// needs more than the usual 0.0001.
    pub near: f64,
    /// Flat sides that meet with a smaller angle, in radians, can belong to one round surface; those with a larger one are
    /// divided by an edge. The usual 31 degrees take a circle of 12 sides as round and one of 8 as a prism.
    pub bend: f64,
    /// What becomes of the rest.
    pub rest: Rest,
}

impl Default for ToBody {
    fn default() -> ToBody {
        ToBody { near: 1e-4, bend: 31f64.to_radians(), rest: Rest::Refuse }
    }
}

/// A body from a mesh, and what was found in it.
#[derive(Clone, Debug)]
pub struct Made {
    /// The body on its surfaces, a solid when the mesh is closed.
    pub body: Body,
    /// The same as exact faces, edges and corners.
    pub exact: exact::Body,
    /// The numbers of planes, cylinders, cones, balls, rings and free surfaces among the faces.
    pub kinds: [usize; 6],
    /// The largest distance of a corner of the mesh from the body, in millimetres. It is larger than `near` where a cut
    /// had left corners on the flat sides of a round face.
    pub farthest: f64,
    /// Two free surfaces that are one smooth skin meet with no larger angle than this, in radians; 0 without such surfaces.
    pub kink: f64,
}

/// The exact body that a mesh was made from: planes, cylinders, cones, balls and rings are found with their places and
/// sizes, and joined at the curves in which they meet.
///
/// Sizes and places that lie within a part of `near` from whole thousandths of a millimetre become these, and axes that are
/// parallel or in one line within what the points allow become so. A body is a solid when the mesh is closed and a surface
/// body otherwise. The surface numbers of the mesh do not count.
///
/// With `Rest::Laid` the skin that is left gets free surfaces: it is cut into pieces that can be seen from one side, and
/// these meet with the same tangent planes, nearly (`Made::kink`).
///
/// Refused: a mesh whose triangles do not fit together, which `repair` can change; with `Rest::Refuse` a mesh with parts on
/// no known surface; and one from which only a body would come that lies elsewhere than the mesh.
pub fn body(shapes: &mut Shapes, mesh: &Mesh, how: &ToBody) -> Result<Made> {
    check(how)?;
    let parts = Parts::new(Net::new(mesh, how.near)?, how.near, how.bend);
    let (mut found, mut of) = groups(&parts, true, how.rest != Rest::Flat);
    let left: usize = found.iter().filter(|g| g.skin == Skin::Free).map(|g| g.patches.len()).sum();
    if left > 0 && how.rest == Rest::Refuse {
        return Err(Error::refused(format!(
            "{left} flat sides of the mesh lie on no plane, cylinder, cone, ball or ring; say what becomes of them (`rest`)"
        )));
    }
    tidy(&parts, &mut found);
    unite(&parts, &mut found, &mut of);
    finished(shapes, parts, &found, &of, how)
}

/// Free surfaces over the whole mesh, whatever it was made from. Its corners count as points of a smooth skin, from which
/// none lies farther than `within` millimetres; where neighbours meet with a larger angle than `bend` there is an edge.
///
/// Refused: a mesh whose triangles do not fit together, and one over which no smooth surface fits.
pub fn free(shapes: &mut Shapes, mesh: &Mesh, within: f64, bend: f64) -> Result<Made> {
    let how = ToBody { rest: Rest::Laid(within), bend, ..ToBody::default() };
    check(&how)?;
    let parts = Parts::new(Net::new(mesh, how.near)?, how.near, how.bend);
    let (found, of) = groups(&parts, false, true);
    finished(shapes, parts, &found, &of, &how)
}

fn check(how: &ToBody) -> Result<()> {
    if !(how.near > 0.0 && how.near.is_finite()) || !(how.bend > 0.0 && how.bend < 1.6) {
        return Err(Error::refused(
            "a body from a mesh needs a distance above 0 and an angle between 0 and 90 degrees",
        ));
    }
    match how.rest {
        Rest::Laid(within) if !(within > 0.0 && within.is_finite()) => {
            Err(Error::refused("free surfaces over a mesh need a distance above 0"))
        }
        _ => Ok(()),
    }
}

/// The body on the surfaces of its groups.
fn finished(shapes: &mut Shapes, parts: Parts, found: &[Group], of: &[u32], how: &ToBody) -> Result<Made> {
    let (exact, deep, kinds, angle) = match how.rest {
        Rest::Laid(within) if found.iter().any(|group| group.skin == Skin::Free) => {
            let laid = laid(&parts, found, of, within)?;
            (laid.exact, laid.deep + within, kinds(&laid.groups), laid.angle)
        }
        _ => {
            let build = Build::new(&parts, found, of);
            let exact = build.faces(build.edges()?, &std::collections::BTreeMap::new())?;
            (exact, build.deep.iter().copied().fold(0.0, f64::max), kinds(found), 0.0)
        }
    };
    let body = faces::body(shapes, &exact)?;
    let farthest = compared(&parts, &body, 2.0 * deep + 20.0 * how.near)?;
    Ok(Made { body, exact, kinds, farthest, kink: 2.0 * angle })
}

fn kinds(groups: &[Group]) -> [usize; 6] {
    let mut kinds = [0; 6];
    for group in groups {
        kinds[match group.skin {
            Skin::Flat(_) => 0,
            Skin::Round(round, _) => match round.kind {
                Kind::Cylinder => 1,
                Kind::Cone => 2,
                Kind::Ball => 3,
                Kind::Ring => 4,
            },
            Skin::Free => 5,
        }] += 1;
    }
    kinds
}

/// How far the corners of the mesh lie from the body. Refused when one of them, or a triangle of the body from the mesh,
/// lies farther than `most`: then a face or a border has taken another way.
fn compared(parts: &Parts, body: &Body, most: f64) -> Result<f64> {
    let own = Tree::new(&body.mesh)?;
    let mut farthest: f64 = 0.0;
    let mut used = vec![false; parts.net.mesh.points.len()];
    parts.net.mesh.triangles.iter().flatten().for_each(|&p| used[p as usize] = true);
    for (p, _) in parts.net.mesh.points.iter().zip(&used).filter(|(_, used)| **used) {
        farthest = farthest.max(own.nearest_within(*p, f64::INFINITY).map_or(f64::INFINITY, |near| near.distance));
    }
    let old = Tree::new(&parts.net.mesh)?;
    let mut beside: f64 = 0.0;
    for t in &body.mesh.triangles {
        let [a, b, c] = t.map(|p| body.mesh.points[p as usize]);
        let near = old.nearest_within((a + b + c) / 3.0, f64::INFINITY);
        beside = beside.max(near.map_or(f64::INFINITY, |near| near.distance));
    }
    if farthest.max(beside) > most + 2.0 * geom::DISTANCE {
        return Err(Error::refused(format!(
            "the body would lie {:.3} mm beside the mesh, more than the {most:.3} mm of its flat sides",
            farthest.max(beside)
        )));
    }
    Ok(farthest)
}
