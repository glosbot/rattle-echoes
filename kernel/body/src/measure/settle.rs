// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving a point of the mesh to where it belongs: onto the exact surfaces that meet there.

use super::SAME;
use super::ground::Ground;
use num::Vec3;

/// Surfaces that meet at less than this angle touch rather than cross: the mesh cannot say where exactly.
pub(super) const FLAT: f64 = 0.01;

/// The same for a place beside one that is on both surfaces already: only the rounding of the surfaces counts there.
pub(super) const FINE: f64 = 0.001;

/// How far facets may lie from their surface, 0.002 mm, with some room.
const OFF: f64 = 0.0025;

/// The largest distance of a mesh point from its place, where the surfaces cross at the smallest angle.
pub(super) const FAR: f64 = 2.0 * OFF / FLAT;

#[derive(Clone, Copy, Debug)]
pub(super) struct Settled {
    pub point: Vec3,
    /// The smallest sine of the angles at which the surfaces cross each other, 1 for a single surface.
    pub sine: f64,
    /// The direction of the curve in which the first two of them cross, zero for a single surface.
    pub way: Vec3,
}

/// The place near `start` that lies on all these surfaces. A mesh point is off by the distance of the facets, more so
/// where the surfaces cross at a small angle; `reach` is allowed on top of that. `None` when there is no such place.
pub(super) fn settle(surfaces: &[&Ground], start: Vec3, reach: f64) -> Option<Settled> {
    settle_above(FLAT, surfaces, start, reach)
}

/// The same where the surfaces may meet at this small an angle.
pub(super) fn settle_above(flat: f64, surfaces: &[&Ground], start: Vec3, reach: f64) -> Option<Settled> {
    let mut p = start;
    // The step of a point that is right already is rounding only. It keeps its place.
    let still = 1e-13 * (1.0 + p.length());
    // Farther away than this no place is taken. Where surfaces only touch, the steps run off along them, and searching
    // whole spline surfaces for places that are refused in the end takes most of the time.
    let most = reach + FAR;
    let mut last = f64::INFINITY;
    for _ in 0..20 {
        let mut step = Vec3::ZERO;
        let mut off: f64 = 0.0;
        let mut axes: [Vec3; 3] = [Vec3::ZERO; 3];
        let mut count = 0;
        let mut sine: f64 = 1.0;
        for surface in surfaces {
            let foot = surface.nearest(p);
            let normal = surface.normal(&foot)?;
            off = off.max(foot.distance.abs());
            // What this normal adds to those before it. A step along it leaves the others alone.
            let new = axes[..count].iter().fold(normal, |rest, axis| rest - *axis * rest.dot(*axis));
            let size = new.length();
            if count < 3 {
                sine = sine.min(size);
            }
            if count < 3 && size > flat {
                step = step - new * ((foot.distance + normal.dot(step)) / (size * size));
                axes[count] = new / size;
                count += 1;
            }
        }
        let size = step.length();
        if size <= still || size < 1e-9 && size >= last / 2.0 {
            let near = (p - start).length() <= reach + 2.0 * OFF / sine.max(FLAT);
            return (near && off <= SAME).then_some(Settled { point: p, sine, way: axes[0].cross(axes[1]) });
        }
        p = p + step;
        if (p - start).length() > most {
            return None;
        }
        last = size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{Frame, Surface};

    fn plane(through: Vec3, normal: Vec3) -> Surface {
        Surface::Plane { frame: Frame::around(through, normal).unwrap() }
    }

    fn settled(surfaces: &[Surface], start: Vec3, reach: f64) -> Option<Settled> {
        let grounds: Vec<Ground> = surfaces.iter().map(Ground::new).collect();
        settle(&grounds.iter().collect::<Vec<_>>(), start, reach)
    }

    #[test]
    fn surfaces_at_a_small_angle() {
        // A plane and one that rises with 0.05 meet along y; a point 0.001 above both is 0.02 beside that line.
        let wedge = [plane(Vec3::ZERO, Vec3::Z), plane(Vec3::ZERO, Vec3::new(-0.05, 0.0, 1.0))];
        let found = settled(&wedge, Vec3::new(0.02, 3.0, 0.001), 0.0).unwrap();
        assert!((found.point - Vec3::new(0.0, 3.0, 0.0)).length() < 1e-12, "{found:?}");
        assert!((found.sine - 0.05).abs() < 1e-3, "{found:?}");
        // The same on a round side, which is not straight.
        let bar = Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 };
        let cut = [bar, plane(Vec3::new(4.99, 0.0, 0.0), Vec3::X)];
        let found = settled(&cut, Vec3::new(4.991, 0.3, 1.0), 0.05).unwrap();
        let wanted = Vec3::new(4.99, (25.0f64 - 4.99 * 4.99).sqrt(), 1.0);
        assert!((found.point - wanted).length() < 1e-9, "{found:?} {wanted:?}");
    }

    #[test]
    fn no_place_on_all_of_them() {
        // Four sides of a pyramid whose last one misses the tip by a little.
        let slopes = [Vec3::new(1.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 1.0), Vec3::new(-1.0, 0.0, 1.0)];
        let mut sides: Vec<Surface> = slopes.iter().map(|&slope| plane(Vec3::ZERO, slope)).collect();
        assert!(settled(&sides, Vec3::new(0.001, 0.0, 0.0), 0.0).is_some());
        sides.push(plane(Vec3::new(0.0, 0.0, 0.001), Vec3::new(0.0, -1.0, 1.0)));
        assert!(settled(&sides, Vec3::new(0.001, 0.0, 0.0), 0.0).is_none());
    }

    #[test]
    fn surfaces_that_nearly_touch() {
        // The plane passes the round side at 0.001, beside a mesh point that lies between them.
        let sides =
            [Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 }, plane(Vec3::new(5.001, 0.0, 0.0), Vec3::X)];
        for y in [0.0, 1e-6, 0.01, 0.1] {
            assert!(settled(&sides, Vec3::new(5.0005, y, 2.0), 0.0).is_none(), "{y}");
        }
    }

    #[test]
    fn a_place_farther_away_than_the_mesh_can_be_wrong() {
        let block = [plane(Vec3::ZERO, Vec3::X), plane(Vec3::ZERO, Vec3::Y)];
        let start = Vec3::new(0.1, 0.0, 2.0);
        assert!(settled(&block, start, 0.0).is_none());
        assert!(settled(&block, start, 0.2).is_some_and(|found| (found.point - Vec3::Z * 2.0).length() < 1e-12));
    }
}
