// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a tool goes on at the end of its edge, and what is taken off it there.

use super::cut::Cut;
use super::path::Path;
use super::tool::closed;
use super::{MARGIN, SAME, missing};
use body::{Body, Mesh};
use geom::{Frame, angle_near};
use num::{Error, Result, Vec2, Vec3};

/// The parameter at which a place of the cross-section comes through a plane, the one nearest to `near` around an axis.
/// `None` if it never does.
pub(crate) fn meets(path: &Path, q: Vec2, plane: &Frame, near: f64) -> Option<f64> {
    match path {
        Path::Line(line) => {
            let slope = line.z.dot(plane.z);
            (slope.abs() > 1e-9).then(|| (plane.origin - path.point(0.0, q)).dot(plane.z) / slope)
        }
        Path::Circle(frame) => {
            let low = (plane.origin - frame.origin).dot(plane.z);
            let (x, y) = (frame.x.dot(plane.z) * q.x, frame.y.dot(plane.z) * q.x);
            let share = (low - frame.z.dot(plane.z) * q.y) / x.hypot(y);
            if share.is_nan() || share.abs() > 1.0 {
                return None;
            }
            let (middle, half) = (y.atan2(x), share.acos());
            let [one, other] = [middle - half, middle + half].map(|at| angle_near(at, near));
            Some(if (one - near).abs() < (other - near).abs() { one } else { other })
        }
    }
}

/// How far a tool along a line has to go on from `from`, in the direction `way` (1 or -1), until all of the body is
/// behind it. `None` if that is further than `limit`, or if it runs into the body once more before that.
pub(crate) fn behind(mesh: &Mesh, path: &Path, cut: &Cut, from: f64, way: f64, limit: f64) -> Result<Option<f64>> {
    /// A facet that looks against the tool by more than this, as a cosine, is in its way.
    const AGAINST: f64 = 1e-3;
    let [_, first, second, outer] = cut.section(2.0 * MARGIN)?;
    let turned = (second - first).cross(outer - first) < 0.0;
    let area = if turned { [first, outer, second] } else { [first, second, outer] };
    let mut found: Vec<([f64; 2], bool)> = Vec::new();
    for triangle in &mesh.triangles {
        let corners = triangle.map(|point| {
            let (at, q) = path.place(mesh.points[point as usize]);
            Vec3::new(q.x, q.y, way * (at - from))
        });
        if corners.iter().all(|p| p.z < SAME) {
            continue;
        }
        let inside = clipped(&corners, &area);
        let range = inside.iter().fold([f64::MAX, f64::MIN], |[low, high], p| [low.min(p.z), high.max(p.z)]);
        if range[1] > SAME {
            let [a, b, c] = corners;
            let out = (b - a).cross(c - a).unit().map_or(0.0, |out| out.z * way);
            found.push((range, out < -AGAINST));
        }
    }
    found.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let mut end = 0.0;
    for ([low, high], against) in found {
        if low > end + 2.0 * MARGIN {
            break;
        }
        if against {
            return Ok(None);
        }
        end = high.max(end);
    }
    Ok((end < limit).then_some(from + way * (end + MARGIN)))
}

/// The part of a triangle over an area whose three corners run counter-clockwise.
fn clipped(triangle: &[Vec3; 3], area: &[Vec2; 3]) -> Vec<Vec3> {
    let mut rest = triangle.to_vec();
    for k in 0..3 {
        let (from, to) = (area[k], area[(k + 1) % 3]);
        let inwards = |p: &Vec3| (to - from).cross(Vec2::new(p.x, p.y) - from);
        let before = std::mem::take(&mut rest);
        for (i, p) in before.iter().enumerate() {
            let q = &before[(i + 1) % before.len()];
            let (here, there) = (inwards(p), inwards(q));
            if here >= 0.0 {
                rest.push(*p);
            }
            if (here < 0.0) != (there < 0.0) {
                rest.push(*p + (*q - *p) * (here / (here - there)));
            }
        }
    }
    rest
}

/// For an arc that ends in a flat face which does not stand square to it: how far the tool goes on, and the block
/// behind the face that is taken off it again. `None` where the face does stand square. `caps` are the surfaces of the
/// face and of the other sides of the block.
pub(crate) fn slanted(cut: &Cut, end: usize, plane: &Frame, caps: [u32; 2]) -> Result<Option<(f64, Body)>> {
    /// So many steps are tried.
    const STEPS: u32 = 40;
    let site = &cut.site;
    let axis = site.path.frame();
    if plane.z.dot(axis.z).abs() < 1e-9 && (axis.origin - plane.origin).dot(plane.z).abs() < SAME {
        return Ok(None);
    }
    let along = || missing("a bevel or rounding along an arc that ends in a slanted face");
    let corner = site.path.point(site.ends[end], site.at);
    let back = if site.away(end).dot(plane.z) > 0.0 { -plane.z } else { plane.z };
    let frame = Frame::around(corner, back).ok_or_else(|| Error::broken("a plane has no direction"))?;
    let section = cut.section(2.0 * MARGIN)?;
    let size = cut.reach[0] + cut.reach[1];
    let step = (size / (8.0 * site.at.x)).min(0.025) * if end == 0 { -1.0 } else { 1.0 };
    // The box around the cross-section at a place, seen from the face with z behind it.
    let around = |at: f64| {
        let places = section.map(|q| frame.local(site.path.point(at, q)));
        let least = |p: Vec3, q: Vec3| Vec3::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z));
        let low = places.into_iter().fold(places[0], least);
        let high = -places.into_iter().fold(-places[0], |p, q| least(p, -q));
        [low, high]
    };
    let steps = (1..=STEPS).map(|k| site.ends[end] + step * f64::from(k));
    let far = steps.into_iter().find(|at| around(*at)[0].z > SAME).ok_or_else(along)?;
    // Back from there everything belongs to this end until all of the cross-section is before the face.
    let length = site.ends[1] - site.ends[0];
    let spare = Vec3::new(size, size, size) * 0.125;
    let mut block = around(far);
    let mut left = false;
    let mut gone = 0.0;
    while gone < length + 2.0 * (far - site.ends[end]).abs() {
        gone += step.abs();
        let [low, high] = around(far - step.signum() * gone);
        if left {
            // Coming back into the block, the tool would lose a part that it needs.
            let [from, to] = [block[0] - spare, block[1] + spare];
            let apart = high.x < from.x || low.x > to.x || high.y < from.y || low.y > to.y;
            if high.z > 0.0 && low.z < to.z && !apart {
                return Err(along());
            }
        } else if high.z > SAME {
            block = [
                Vec3::new(block[0].x.min(low.x), block[0].y.min(low.y), 0.0),
                Vec3::new(block[1].x.max(high.x), block[1].y.max(high.y), block[1].z.max(high.z)),
            ];
        } else {
            left = true;
        }
    }
    Ok(Some((far, cuboid(&frame, block[0] - spare, block[1] + spare, caps)?)))
}

/// A box that stands on the plane of a frame, between two corners whose heights do not count below it.
fn cuboid(frame: &Frame, low: Vec3, high: Vec3, [bottom, sides]: [u32; 2]) -> Result<Body> {
    let mut mesh = Mesh::default();
    for height in [0.0, high.z] {
        for (x, y) in [(low.x, low.y), (high.x, low.y), (high.x, high.y), (low.x, high.y)] {
            mesh.points.push(frame.point(Vec3::new(x, y, height)));
        }
    }
    for (corners, surface) in [([3, 2, 1, 0], bottom), ([4, 5, 6, 7], sides)] {
        mesh.triangles.extend([[corners[0], corners[1], corners[2]], [corners[0], corners[2], corners[3]]]);
        mesh.surfaces.extend([surface; 2]);
    }
    for k in 0..4u32 {
        let next = (k + 1) % 4;
        mesh.triangles.extend([[k, next, next + 4], [k, next + 4, k + 4]]);
        mesh.surfaces.extend([sides; 2]);
    }
    closed(mesh)
}
