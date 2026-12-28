// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A convex body on a straight line needs no joining: its room is bounded by the faces that do not go forwards, the
//! forward ones where the body ends, and what the borders between the two leave on the way. So no two of its faces lie
//! on each other.

use super::motion::Motion;
use super::patch::{Patch, SEWN, Side, along, wall};
use body::faces::{Piece, sew};
use body::{Body, Shapes, Topology};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// How far a point of a convex body may lie in front of the plane of one of its triangles, in mm.
const FLAT: f64 = 1e-6;
/// Larger meshes are not asked: that would take too long. They are joined like any other body.
const MOST: usize = 40_000_000;

/// Whether the body lies behind the tangent plane of its surface at every point of its mesh: the points are on the
/// exact surfaces, the facets between them are not.
pub(super) fn is_convex(shapes: &Shapes, body: &Body, faces: &Topology) -> bool {
    let mesh = &body.mesh;
    let mut asked = 0usize;
    for face in &faces.faces {
        let Some(surface) = shapes.surfaces.get(face.surface as usize) else { return false };
        let corners: BTreeSet<u32> = face.triangles.iter().flat_map(|&t| mesh.triangles[t as usize]).collect();
        asked = asked.saturating_add(corners.len().saturating_mul(mesh.points.len()));
        if asked > MOST {
            return false;
        }
        for corner in corners {
            let p = mesh.points[corner as usize];
            // The tip of a cone has no tangent plane
            if let Surface::Cone { frame, radius, half_angle } = surface {
                let out = (p - frame.origin) - frame.z * (p - frame.origin).dot(frame.z);
                if out.length() <= FLAT && (radius + (p - frame.origin).dot(frame.z) * half_angle.tan()).abs() <= FLAT {
                    continue;
                }
            }
            let foot = surface.nearest(p);
            let Some(normal) = surface.normal(foot.u, foot.v) else { return false };
            let normal = if face.reversed { -normal } else { normal };
            if mesh.points.iter().any(|q| normal.dot(*q - p) > FLAT) {
                return false;
            }
        }
    }
    true
}

fn same(a: Vec3, b: Vec3) -> bool {
    (a - b).length() <= 10.0 * SEWN
}

/// Cuts the pieces of the borders at all of the `stops` that lie inside of them: two faces share only whole pieces.
fn divided(patches: &[Patch], stops: &[Vec3]) -> Vec<Patch> {
    let cut = |side: &Side| {
        let piece = &side.piece;
        let span = piece.end - piece.start;
        let mut shares: Vec<f64> = stops
            .iter()
            .filter_map(|&p| {
                let mut t = piece.curve.nearest(p);
                if let Some(period) = piece.curve.period() {
                    let low = piece.start.min(piece.end);
                    t = low + (t - low).rem_euclid(period);
                }
                let inside =
                    same(piece.curve.point(t), p) && !same(p, piece.start_point()) && !same(p, piece.end_point());
                let share = (t - piece.start) / span;
                (inside && share > 0.0 && share < 1.0).then_some(share)
            })
            .collect();
        shares.sort_by(f64::total_cmp);
        shares.dedup_by(|a, b| same(along(piece, *a), along(piece, *b)));
        shares.push(1.0);
        let mut from = piece.start;
        let parts = shares.into_iter().map(|share| {
            let to = piece.start + span * share;
            let part = Segment { curve: piece.curve.clone(), start: from, end: to };
            from = to;
            Side { piece: part, whole: side.whole.clone() }
        });
        parts.collect::<Vec<_>>()
    };
    let chain = |chain: &Vec<Side>| chain.iter().flat_map(cut).collect();
    let patch =
        |patch: &Patch| Patch { surface: patch.surface.clone(), borders: patch.borders.iter().map(chain).collect() };
    patches.iter().map(patch).collect()
}

/// Whether two border pieces are the same curve walked in opposite directions.
fn meet(one: &Side, two: &Side) -> bool {
    let at = |side: &Side, share: f64| along(&side.piece, share);
    same(at(one, 0.0), at(two, 1.0))
        && same(at(one, 1.0), at(two, 0.0))
        && same(at(one, 0.5), at(two, 0.5))
        && same(at(one, 0.25), at(two, 0.75))
}

/// The room of a convex body: `forward` are the parts of its faces that go forwards on the stretch, `rest` all others
/// (or `forward` again, for only what these sweep), both walked counter-clockwise seen against the normal of their surface.
pub(super) fn room(shapes: &mut Shapes, forward: &[Patch], rest: &[Patch], motion: &Motion) -> Result<Body> {
    let matrix = motion.matrix()?;
    let lost = || Error::broken("a shape does not follow its body");
    let mut pieces = Vec::new();
    let sides = forward.iter().chain(rest).flat_map(|patch| patch.borders.iter().flatten());
    let stops: Vec<Vec3> = sides.map(|side| side.piece.start_point()).collect();
    let (forward, rest) = (divided(forward, &stops), divided(rest, &stops));
    let ahead: Vec<&Side> = forward.iter().flat_map(|patch| patch.borders.iter().flatten()).collect();
    for patch in &forward {
        let mut moved = Vec::new();
        for border in &patch.borders {
            let chain = border.iter().map(|side| side.piece.moved(&matrix).ok_or_else(lost));
            moved.push(chain.collect::<Result<Vec<_>>>()?);
            for side in border {
                // A piece between two forward parts is inside of where the body ends
                if !ahead.iter().any(|other| meet(side, other)) {
                    pieces.extend(wall(side, motion, &matrix)?);
                }
            }
        }
        pieces.push(Piece { surface: patch.surface.moved(&matrix).ok_or_else(lost)?, borders: moved });
    }
    for patch in &rest {
        let borders = patch.borders.iter().map(|chain| chain.iter().map(|side| side.piece.clone()).collect());
        pieces.push(Piece { surface: patch.surface.clone(), borders: borders.collect() });
    }
    Ok(sew(shapes, &pieces, SEWN)?.body)
}
