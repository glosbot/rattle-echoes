// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rounded foot of a post on a flat face, as a turned solid.
//!
//! The ring between the side of the post, the face and the arc that touches both is what a ball would leave there. It
//! only counts above material: the upright walls over the borders of the face cut it, so that the rounding runs out over
//! the edge of an opening or of the plate.

use super::fill::{ON, pieces_at, raised};
use crate::extrude::straight;
use crate::outline::SAME;
use crate::turned::turned;
use body::{Body, Shapes, Topology, intersect, measure, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

/// How far the volume of a post may be from that of a frustum to count as one, as a share. Volumes of exact bodies are
/// right to about a millionth.
const FRUSTUM: f64 = 1e-5;

/// A post above the body: from the upper end at the origin of `place` down.
pub(super) struct Post<'a> {
    pub place: &'a Frame,
    /// At the upper end, in millimetres.
    pub radius: f64,
    /// The lean of its side, in radians.
    pub draft: f64,
}

/// The post with its rounded foot where it stands, cut to the faces below it, in as many bodies as there are faces.
/// `parts` is what the post adds without the foot.
///
/// None when this way does not apply: the post does not stand on a flat face square to its axis with its whole width,
/// the rounding would reach above the post, or something of the body stands in the way of the ring.
pub(super) fn footed(
    shapes: &mut Shapes,
    body: &Body,
    post: &Post,
    parts: &[Body],
    foot: f64,
) -> Result<Option<Vec<Body>>> {
    let Post { place, radius, draft } = *post;
    let [part] = parts else { return Ok(None) };
    let floor = part.mesh.points.iter().map(|p| place.local(*p).z).fold(0.0, f64::min);
    let height = -floor;
    // Where the arc touches the side, above the floor, and how far out it reaches
    let touches = foot * (1.0 - draft.sin());
    let base = radius + height * draft.tan();
    let outer = base + foot * (1.0 - draft.sin()) / draft.cos();
    if height <= SAME || touches >= height - SAME {
        return Ok(None);
    }
    let frustum = PI * height / 3.0 * (base * base + base * radius + radius * radius);
    if (measure(shapes, part)?.volume - frustum).abs() > FRUSTUM * frustum {
        return Ok(None);
    }

    let level = Frame { origin: place.origin + place.z * floor, ..*place };
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let centre = Frame { origin: at(outer, foot), ..Frame::WORLD };
    let side = at(outer - foot * draft.cos(), touches);
    let mut profile = vec![
        straight([at(0.0, 0.0), at(outer, 0.0)])?,
        Segment { curve: Curve::Circle { frame: centre, radius: foot }, start: 3.0 * FRAC_PI_2, end: PI + draft },
    ];
    if height - touches > SAME {
        profile.push(straight([side, at(radius, height)])?);
    }
    profile.push(straight([at(radius, height), at(0.0, height)])?);
    profile.push(straight([at(0.0, height), at(0.0, 0.0)])?);
    let profile: Border = (0..).zip(profile).collect();
    let footed = turned(shapes, &level, &[profile], None, true)?;
    if !intersect(shapes, body, &footed)?.mesh.triangles.is_empty() {
        return Ok(None);
    }

    let faces = topology(shapes, body)?;
    let mut trimmed = Vec::new();
    for borders in floors(shapes, &faces, &level)? {
        let prism = raised(shapes, &level, &borders, [0.0, height], [0.0; 2])?;
        let above = intersect(shapes, &footed, &prism)?;
        // Only what stands where the post does
        trimmed.extend(pieces_at(&above, |p| (place.local(p).z).abs() <= ON)?);
    }
    let found = !trimmed.is_empty();
    Ok(found.then_some(trimmed))
}

/// The borders of the flat faces of the body that look up out of the plane of `level`, in its coordinates.
fn floors(shapes: &Shapes, faces: &Topology, level: &Frame) -> Result<Vec<Vec<Border>>> {
    let lost = || Error::broken("boss: a border of a face does not follow into the plane of the foot");
    let Frame { origin, x, y, z } = *level;
    // From the space of the body into the coordinates of `level`
    let into = Matrix {
        x: Vec3::new(x.x, y.x, z.x),
        y: Vec3::new(x.y, y.y, z.y),
        z: Vec3::new(x.z, y.z, z.z),
        origin: -Vec3::new(x.dot(origin), y.dot(origin), z.dot(origin)),
    };
    let mut found = Vec::new();
    for face in &faces.faces {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        let normal = if face.reversed { -frame.z } else { frame.z };
        if normal.dot(z) < 1.0 - 1e-9 || (frame.origin - origin).dot(z).abs() > ON {
            continue;
        }
        let mut borders = Vec::new();
        for way in &face.loops {
            let mut border = Border::new();
            for (number, &(edge, backwards)) in (0..).zip(&way.edges) {
                let curve = &faces.edges[edge as usize].curve;
                let curve = if backwards { curve.reversed() } else { curve.clone() };
                border.push((number, curve.moved(&into).ok_or_else(lost)?));
            }
            borders.push(border);
        }
        found.push(borders);
    }
    Ok(found)
}
