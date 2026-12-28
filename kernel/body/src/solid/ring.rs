// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round surfaces of two bodies that share a circle around their common axis.
//!
//! A bore touches a cone with its edge where the cone is as wide as the bore. Each of the two faces has corners of its
//! own on this circle, and facets with corners in different places go through each other there: strips of one body seem
//! to lie inside the other one. So both surfaces get the same lines. The same holds for two surfaces that are almost one:
//! rods with nearly the same radius and axis, whose difference is less than their facets are wrong.
//!
//! A face can end inside of a facet. Its last corners are then beside the exact surface, and in order to know the facet
//! that they are on, the surface gets the line in which it would have ended.

use super::bounds::Bounds;
use super::grid::{Grid, Mark, have_one_axis, takes_part, way};
use super::walls::{Wall, margin};
use crate::Mesh;
use geom::Surface;
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// Two surfaces of different bodies with a circle in common on which one of the bodies has an edge.
pub struct Ring {
    pub bodies: [usize; 2],
    pub surfaces: [u32; 2],
    /// Where the edges are.
    pub region: Bounds,
    /// A point of the circle.
    at: Vec3,
}

impl Ring {
    /// `None` if the two have no circle in common, or no edge on it.
    pub fn new(surfaces: &[Surface], a: &Wall, b: &Wall, tolerance: f64) -> Option<Ring> {
        if a.number == b.number {
            return None;
        }
        let (own, other) = (Grid::new(a.number, surfaces, tolerance)?, Grid::new(b.number, surfaces, tolerance)?);
        if let Some(ring) = Ring::of_twins([a, b], [&own, &other], tolerance) {
            return Some(ring);
        }
        if !have_one_axis(&own, &other) {
            return None;
        }
        let reach = a.reach + b.reach + 4.0 * tolerance;
        let (mut region, mut at) = (Bounds::NOTHING, None);
        for (wall, grid, second, place) in [(a, &own, &other, b.bounds), (b, &other, &own, a.bounds)] {
            let place = place.grown(reach);
            for side in wall.sides().filter(|side| place.meets(&Bounds::of(side))) {
                let [from, to] = side.map(|end| grid.frame.local(end));
                let radius = grid.radius_at(from.z);
                let gap = radius - second.radius_at(second.frame.local(side[0]).z);
                if (from.z - to.z).abs() <= 2.0 * tolerance && gap.abs() <= 2.0 * tolerance && radius > reach {
                    region.add(side[0]);
                    region.add(side[1]);
                    at = at.or(Some(side[0]));
                }
            }
        }
        let region = region.grown(reach);
        Some(Ring { bodies: [a.body, b.body], surfaces: [a.number, b.number], region, at: at? })
    }

    /// For two surfaces that are almost one: everywhere closer together than their facets are to them.
    fn of_twins([a, b]: [&Wall; 2], [own, other]: [&Grid; 2], tolerance: f64) -> Option<Ring> {
        let margin = margin(a, b, tolerance);
        let place = a.bounds.grown(margin);
        let corners: Vec<Vec3> = b.sides().map(|side| side[0]).filter(|p| place.holds(*p)).collect();
        // The first one that is not near the tip of a cone, where no angle can be told.
        let width = |p: &Vec3| own.radius_at(own.frame.local(*p).z);
        let widest = corners.iter().map(width).fold(0.0, f64::max);
        let at = *corners.iter().find(|p| width(p) > 0.9 * widest)?;
        let is_beside = own.frame.z.cross(other.frame.z).length() <= 0.01;
        let is_near = |p: Vec3| own.off(own.frame.local(p)).abs() <= margin;
        if !is_beside || width(&at) <= 10.0 * margin || !corners.iter().all(|p| is_near(*p)) {
            return None;
        }
        // A strip of one can be near to a surface that bends away from it, so both axes have to be near as well.
        let away = own.frame.local(other.frame.point(Vec3::Z * other.frame.local(at).z));
        if away.x.hypot(away.y) > margin {
            return None;
        }
        let low = |p: Vec3, q: Vec3| Vec3::new(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z));
        let high = |p: Vec3, q: Vec3| Vec3::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z));
        let (one, two) = (place, b.bounds.grown(margin));
        let region = Bounds { low: low(one.low, two.low), high: high(one.high, two.high) };
        Some(Ring { bodies: [a.body, b.body], surfaces: [a.number, b.number], region, at })
    }

    /// Gives each of the two grids the lines of the other one. Tells whether one of them has got a new one.
    fn exchange(&self, grids: [&mut Grid; 2]) -> bool {
        let [a, b] = grids;
        let images = |from: &Grid, to: &Grid| -> Vec<f64> {
            let height = from.frame.local(self.at).z;
            let image = |&angle: &f64| to.angle(to.frame.local(from.frame.point(from.on(angle, height))));
            from.angles.iter().map(image).collect()
        };
        let (for_b, for_a) = (images(a, b), images(b, a));
        // Corners of one body can stand on facets of the other one, which may be wider than its own.
        let reach = a.reach.max(b.reach);
        (a.reach, b.reach) = (reach, reach);
        let mut is_new = false;
        for (grid, angles) in [(a, for_a), (b, for_b)] {
            let near = 2.0 * grid.tolerance / grid.radius_at(grid.frame.local(self.at).z);
            let known = grid.angles.len();
            for angle in angles {
                if !grid.angles[..known].iter().any(|&line| way(line, angle).abs() <= near) {
                    grid.angles.push(angle);
                    is_new = true;
                }
            }
            grid.angles.sort_by(f64::total_cmp);
        }
        is_new
    }
}

/// Surfaces with a common circle get the same lines. The grids are in the order of their surfaces.
pub fn exchange(grids: &mut [Grid], rings: &[Ring]) {
    // A new line can belong to a second pair, too.
    for _ in 0..4 {
        let mut any = false;
        for ring in rings {
            let place = ring.surfaces.map(|number| grids.binary_search_by_key(&number, |grid| grid.surface));
            if let [Ok(a), Ok(b)] = place
                && let Ok(pair) = grids.get_disjoint_mut([a, b])
            {
                any |= ring.exchange(pair);
            }
        }
        if !any {
            break;
        }
    }
}

/// Adds the angles at which facets would end that the border of a face has cut off, unless there is a corner nearby.
pub fn mark_cut_facets(grid: &Grid, mesh: &Mesh, regions: &[Bounds], marks: &mut Vec<Mark>) {
    let mut ends: Vec<(f64, f64)> = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        if mesh.surfaces[i] != grid.surface || !takes_part(mesh, i, regions) {
            continue;
        }
        let [a, b, c] = t.map(|corner| grid.frame.local(mesh.points[corner as usize]));
        let longest = [b - a, c - b, a - c].iter().map(|side| side.dot(*side)).fold(0.0, f64::max);
        let normal = (b - a).cross(c - a);
        for p in [a, b, c].into_iter().filter(|&p| grid.off(p).abs() > 2.0 * grid.tolerance) {
            // The facet and the surface at the height of the corner: a line and a circle.
            let radius = grid.on(0.0, p.z).x;
            let share = (normal.x * p.x + normal.y * p.y) / (normal.x.hypot(normal.y) * radius);
            if normal.length() > 1e-3 * longest && share.abs() < 1.0 {
                let (middle, half) = (normal.y.atan2(normal.x), share.acos());
                let wide = half.min(PI - half);
                ends.extend([middle - half, middle + half].map(|end| (end.rem_euclid(TAU), wide)));
            }
        }
    }
    for (end, wide) in ends {
        if marks.iter().all(|mark| way(mark.0, end).abs() > 0.1 * wide) {
            marks.push((end, false, 0.0));
        }
    }
}
