// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which plane, cylinder, cone, ball or ring a spline surface is.

use super::bound::{beside_surface, farthest};
use super::guess::{self, Look, looks};
use super::{EXACT, Known, LARGEST, check, limits, settle};
use crate::spline::net::Piece;
use crate::{SplineSurface, Surface};
use num::{Error, Result, Vec3};

/// The plane, cylinder, cone, ball or ring that a spline surface is within a distance, or `None`. Everything that is no
/// spline comes back as it is.
///
/// - The shape has no borders: the spline surface is a part of it. Its normal can point to the other side than that of the
///   spline, see `Surface` for which way it does.
/// - Of several kinds within the distance it is the simplest, in the order above, but one that fits exactly (1e-6 mm) goes
///   before one that only lies near.
/// - A surface that folds back onto itself is none of them, and neither is one that is smaller than the distance.
///
/// Refused: a distance that is not above 0, and a spline that is none.
pub fn surface(surface: &Surface, within: f64) -> Result<Option<Known<Surface>>> {
    check(within)?;
    let Surface::Spline(spline) = surface else {
        return Ok(Some(Known { shape: surface.clone(), gap: 0.0 }));
    };
    spline.check().map_err(Error::refused)?;
    Ok(named(spline, within))
}

/// The same for the part of a spline surface over a range of u and v, for a face that covers no more of it. What the
/// surface does elsewhere does not count.
pub fn surface_between(surface: &Surface, u: (f64, f64), v: (f64, f64), within: f64) -> Result<Option<Known<Surface>>> {
    let Surface::Spline(spline) = surface else { return self::surface(surface, within) };
    spline.check().map_err(Error::refused)?;
    let inside = |(from, to): (f64, f64), (first, last): (f64, f64)| first <= from && from < to && to <= last;
    if !inside(u, spline.domain_u()) || !inside(v, spline.domain_v()) {
        return Err(Error::refused("a part of a surface that is empty or beyond its end"));
    }
    if (u, v) == (spline.domain_u(), spline.domain_v()) {
        return self::surface(surface, within);
    }
    check(within)?;
    Ok(named(&spline.piece(u, v), within))
}

/// The shape of these five kinds that lies nearest to a spline surface, however far that is, with the largest distance that
/// was found at places of it. It tells why `surface` gave no answer. `None` where no shape comes near.
pub fn closest(surface: &Surface) -> Result<Option<Known<Surface>>> {
    let Surface::Spline(spline) = surface else {
        return Ok(Some(Known { shape: surface.clone(), gap: 0.0 }));
    };
    spline.check().map_err(Error::refused)?;
    let looks = looks(spline);
    let mut places: Vec<Vec3> = looks.iter().map(|look| look.point).collect();
    places.extend(corners(&pieces(spline)));
    let all = guesses(&looks).into_iter().map(|surface| far(surface, &places));
    let best = all.min_by(|a, b| a.1.total_cmp(&b.1));
    Ok(best.filter(|(_, gap)| gap.is_finite()).map(|(shape, gap)| Known { shape, gap }))
}

fn far(surface: Surface, places: &[Vec3]) -> (Surface, f64) {
    let gap = places.iter().map(|p| surface.nearest(*p).distance.abs()).fold(0.0, f64::max);
    (surface, gap)
}

fn pieces(spline: &SplineSurface) -> Vec<Piece> {
    let net = spline.pieces_net();
    let (count_u, count_v) = (net.spans_u.len(), net.spans_v.len());
    (0..count_u).flat_map(|a| (0..count_v).map(move |b| (a, b))).map(|(a, b)| net.piece(a, b)).collect()
}

fn corners(pieces: &[Piece]) -> impl Iterator<Item = Vec3> + '_ {
    pieces.iter().flat_map(|piece| [0, piece.net.len() - 1].map(|i| piece.net[i].point()))
}

/// The best shape of each kind, from the simplest on.
fn guesses(looks: &[Look]) -> Vec<Surface> {
    let places: Vec<Vec3> = looks.iter().map(|look| look.point).collect();
    if places.len() < 9 {
        return Vec::new();
    }
    let mut first = vec![guess::plane(looks), guess::cylinder(looks), guess::cone(looks), guess::ball(looks)];
    first.extend(guess::rings(looks).into_iter().map(Some));
    let settled = first.into_iter().flatten().filter(small).map(|surface| match surface {
        Surface::Plane { .. } => surface,
        _ => settle::surface(surface, &places).0,
    });
    settled.filter(small).map(begun).collect()
}

/// Whether a surface is one that a kernel can work with.
fn small(surface: &Surface) -> bool {
    match surface {
        Surface::Plane { .. } | Surface::Spline(_) => true,
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius < LARGEST,
        Surface::Cone { radius, half_angle, .. } => radius.abs() < LARGEST && half_angle.abs() > 1e-9,
        Surface::Torus { major, minor, .. } => major.max(*minor) < LARGEST && *major > EXACT,
    }
}

/// A cone opens along its axis.
fn begun(surface: Surface) -> Surface {
    match surface {
        Surface::Cone { frame, radius, half_angle } if half_angle < 0.0 => {
            let frame = crate::Frame { y: -frame.y, z: -frame.z, ..frame };
            Surface::Cone { frame, radius, half_angle: -half_angle }
        }
        surface => surface,
    }
}

fn named(spline: &SplineSurface, within: f64) -> Option<Known<Surface>> {
    let looks = looks(spline);
    let pieces = pieces(spline);
    let mut places: Vec<Vec3> = looks.iter().map(|look| look.point).collect();
    places.extend(corners(&pieces));
    let middle = super::round::middle(&places);
    if !(places.iter().map(|p| (*p - middle).length()).fold(0.0, f64::max) > within) {
        return None;
    }
    let guesses: Vec<(Surface, f64)> = guesses(&looks).into_iter().map(|surface| far(surface, &places)).collect();
    for within in limits(within) {
        for (shape, _) in guesses.iter().filter(|(shape, far)| *far <= within && is_one_sheet(shape, &looks)) {
            let at = |p: Vec3| shape.nearest(p).distance.abs();
            if let Some(gap) = farthest(pieces.clone(), within, &|piece| beside_surface(shape, piece), &at) {
                return Some(Known { shape: shape.clone(), gap });
            }
        }
    }
    None
}

/// Whether the normals of the spline and of the shape agree everywhere, or are opposite everywhere. Where the spline folds
/// back they change over.
fn is_one_sheet(shape: &Surface, looks: &[Look]) -> bool {
    let side = |look: &Look| {
        let foot = shape.nearest(look.point);
        shape.normal(foot.u, foot.v).map_or(0.0, |normal| normal.dot(look.normal))
    };
    let mut sides = looks.iter().map(side);
    let Some(first) = sides.next() else { return false };
    first.abs() > 0.5 && sides.all(|side| side * first > 0.0 && side.abs() > 0.5)
}
