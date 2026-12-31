// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving a point of the mesh to where it belongs: onto the exact surfaces that meet there.

use super::SAME;
use super::ground::Ground;
use geom::{Foot, Surface};
use num::Vec3;

/// Surfaces that meet at less than this angle touch rather than cross: the mesh cannot say where exactly.
pub(super) const FLAT: f64 = 0.01;

/// The same for a place beside one that is on both surfaces already: only the rounding of the surfaces counts there.
pub(super) const FINE: f64 = 0.001;

/// How far facets may lie from their surface, 0.002 mm, with some room.
const OFF: f64 = 0.0025;

/// The largest distance of a mesh point from its place, where the surfaces cross at the smallest angle.
pub(super) const FAR: f64 = 2.0 * OFF / FLAT;

/// A place this close to all surfaces is taken when the steps from it do not come to an end but stay below `JUMP`, in
/// millimetres.
const THERE: f64 = 1e-7;
const JUMP: f64 = 1e-5;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Settled {
    pub point: Vec3,
    /// The smallest sine of the angles at which the surfaces cross each other, 1 for a single surface.
    pub sine: f64,
    /// The direction of the curve in which the first two of them cross, zero for a single surface.
    pub way: Vec3,
}

/// How high a point lies above the plane that touches the surface at its foot. Beside the end of a spline surface the foot
/// lies on that end, and the distance has a part along the surface, too: a step as long as that would never come to rest.
fn height(ground: &Ground, p: Vec3, foot: &Foot, normal: Vec3) -> f64 {
    match ground.surface {
        Surface::Spline(spline) => normal.dot(p - spline.point(foot.u, foot.v)),
        _ => foot.distance,
    }
}

/// The place near `start` that lies on all these surfaces. A mesh point is off by the distance of the facets, more so
/// where the surfaces cross at a small angle; `reach` is allowed on top of that. `None` when there is no such place.
pub(crate) fn settle(surfaces: &[&Ground], start: Vec3, reach: f64) -> Option<Settled> {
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
    // Where a spline surface ends in the place, the steps can jump over its border and back for ever
    let mut jumping: Option<(f64, Settled)> = None;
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
                step = step - new * ((height(surface, p, &foot, normal) + normal.dot(step)) / (size * size));
                axes[count] = new / size;
                count += 1;
            }
        }
        let size = step.length();
        let near = |sine: f64| (p - start).length() <= reach + 2.0 * OFF / sine.max(FLAT);
        if size <= JUMP && off <= THERE && jumping.is_none_or(|(least, _)| off < least) && near(sine) {
            jumping = Some((off, Settled { point: p, sine, way: axes[0].cross(axes[1]) }));
        }
        // Where two spline surfaces both end in their edge, a place a hair beyond it is beside both, and no step along
        // their normals brings it closer
        if size <= still || size < SAME && size >= last / 2.0 {
            return (near(sine) && off <= SAME).then_some(Settled { point: p, sine, way: axes[0].cross(axes[1]) });
        }
        p = p + step;
        if (p - start).length() > most {
            return None;
        }
        last = size;
    }
    jumping.map(|(_, settled)| settled)
}

/// The place near a mesh point that is as close to all these surfaces as they come to each other, for surfaces that nearly
/// touch there. Where they cross in between the mesh cannot say, but a facet lies up to 0.002 mm beside each of them, and
/// this place does not. `None` where there is none near the point, and for a point that is on all of them already.
pub(super) fn amid(surfaces: &[&Ground], start: Vec3) -> Option<Vec3> {
    let far = |p: Vec3| surfaces.iter().fold(0.0f64, |far, ground| far.max(ground.nearest(p).distance.abs()));
    if far(start) <= SAME {
        return None;
    }
    let mut p = start;
    for _ in 0..20 {
        let mut step = Vec3::ZERO;
        for ground in surfaces {
            let foot = ground.nearest(p);
            step = step - ground.normal(&foot)? * (foot.distance / surfaces.len() as f64);
        }
        p = p + step;
        if step.length() < 1e-9 {
            break;
        }
    }
    ((p - start).length() <= 2.0 * OFF && far(p) < far(start)).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::patches::as_spline;
    use geom::{Frame, SplineSurface};
    use std::sync::Arc;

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
    fn spline_surfaces_that_end_where_they_meet() {
        // Two cones on each other as patches, both of which end in the circle with radius 11 at a height of 7.5
        let cone = |z: f64, radius: f64, high: f64, end: f64| {
            let half_angle = ((end - radius) / high).atan();
            let frame = Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD };
            let cone = Surface::Cone { frame, radius, half_angle };
            Surface::Spline(Arc::new(as_spline(&cone, (0.0, std::f64::consts::FRAC_PI_2), (0.0, high)).unwrap()))
        };
        let both = [cone(4.5, 17.0, 3.0, 11.0), cone(7.5, 11.0, 18.5, 4.5)];
        for i in 1..40 {
            let (sin, cos) = (0.0375 * f64::from(i)).sin_cos();
            // The middle of a step along the circle lies inside of it
            for beside in [0.003, 0.0005, -0.0005] {
                let start = Vec3::new((11.0 - beside) * cos, (11.0 - beside) * sin, 7.5);
                let found = settled(&both, start, 0.1).expect("a place on both");
                let off = (found.point.x.hypot(found.point.y) - 11.0).hypot(found.point.z - 7.5);
                assert!(off < 1e-9, "{off} at {start:?}");
            }
        }
    }

    #[test]
    fn two_patches_that_end_in_their_edge() {
        // Both end 1e-7 mm before the line in which their planes cross, as fitted surfaces do
        let patch = |across: Vec3| {
            let corner = |i: f64, j: f64| across * (1e-7 + i) + Vec3::Y * j;
            let points = vec![corner(0.0, 0.0), corner(0.0, 9.0), corner(9.0, 0.0), corner(9.0, 9.0)];
            let knots = vec![0.0, 0.0, 1.0, 1.0];
            let (knots_u, knots_v) = (knots.clone(), knots);
            let patch = SplineSurface { degree_u: 1, degree_v: 1, knots_u, knots_v, points, weights: Vec::new() };
            Surface::Spline(patch.into())
        };
        let found = settled(&[patch(Vec3::X), patch(Vec3::Z)], Vec3::new(0.0, 3.0, 0.0), 0.0).unwrap();
        assert!((found.point - Vec3::Y * 3.0).length() < 1e-6 && found.sine > 0.99, "{found:?}");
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

    #[test]
    fn beside_the_border_in_which_two_walls_end() {
        // Two walls that end in a bent edge and lean over it in all directions. The middle between two places on the edge
        // often lies beside the end of both.
        let edge = [Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 1.0, 0.0), Vec3::new(4.0, 2.0, 0.0)];
        let wall = |away: Vec3| {
            let points = edge.iter().flat_map(|&p| [p, p + away]).collect();
            let (knots_u, knots_v) = (vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.0, 0.0, 1.0, 1.0]);
            let wall = SplineSurface { degree_u: 2, degree_v: 1, knots_u, knots_v, points, weights: Vec::new() };
            Surface::Spline(Arc::new(wall))
        };
        let place = |t: f64| edge[0] * ((1.0 - t) * (1.0 - t)) + edge[1] * (2.0 * t * (1.0 - t)) + edge[2] * (t * t);
        for lean in 0..64 {
            let away = |k: i32| {
                let (sin, cos) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                Vec3::new(3.0 * cos, 0.0, 3.0 * sin)
            };
            // Walls in one plane do not cross
            if (lean / 8 - lean % 8) % 4 == 0 {
                continue;
            }
            let walls = [wall(away(lean / 8)), wall(away(lean % 8))];
            for (from, to) in [(0.1, 0.2), (0.4, 0.6), (0.7, 1.0)] {
                let (from, to) = (place(from), place(to));
                let (middle, room) = ((from + to) * 0.5, 0.3 * (to - from).length());
                let found = settled(&walls, middle, room).unwrap_or_else(|| panic!("walls {lean}, from {from:?}"));
                // On the edge x = 5 - t², y = 2 t and z = 0
                let t = found.point.y / 2.0;
                assert!((found.point - Vec3::new(5.0 - t * t, 2.0 * t, 0.0)).length() < 1e-9, "{lean}: {found:?}");
                assert!((found.point - middle).length() < room, "{lean}: {found:?}");
            }
        }
    }

    #[test]
    fn between_surfaces_that_nearly_touch() {
        // A ball in a pipe that is 0.0002 mm wider: the place is halfway between them, at the height of the point
        let sides = [
            Surface::Cylinder { frame: Frame::WORLD, radius: 5.0002 },
            Surface::Sphere { frame: Frame::WORLD, radius: 5.0 },
        ];
        let grounds: Vec<Ground> = sides.iter().map(Ground::new).collect();
        let grounds: Vec<&Ground> = grounds.iter().collect();
        let found = amid(&grounds, Vec3::new(4.9985, 0.0, 0.0)).unwrap();
        assert!((found - Vec3::X * 5.0001).length() < 1e-8, "{found:?}");
        // Farther away than facets lie from their surface there is none
        assert!(amid(&grounds, Vec3::new(4.9, 0.0, 0.0)).is_none());
    }
}
