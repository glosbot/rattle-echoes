// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The box around a face and around curves, from their exact shapes.

use super::SAME;
use super::bounds::Bounds;
use super::facet::FAR;
use super::patch::{Patch, Side};
use geom::{Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

/// A walk uphill ends after so many steps at the latest. Close to the top each step doubles the number of right digits.
const STEPS: usize = 100;

/// A step that does not lead higher is halved so often before the walk ends.
const HALVINGS: usize = 40;

impl Bounds {
    /// The smallest box around some curves, right to 1e-9 mm. `None` when there are none.
    pub fn of_curves<'a>(curves: impl IntoIterator<Item = &'a Segment>) -> Option<Bounds> {
        let mut bounds = Bounds::NOTHING;
        for curve in curves {
            let (low, high) = curve.bounds();
            bounds.add(low);
            bounds.add(high);
        }
        (bounds.min.x <= bounds.max.x).then_some(bounds)
    }
}

impl Patch<'_> {
    /// The smallest box around the face where `place` puts it, with sides along the axes.
    ///
    /// It comes from the exact edges and the exact surface, not from the facets: right to 2e-6 mm. Only the top of a
    /// spline surface is looked for near the highest facets; one that rises less than they are high, 0.002 mm, above
    /// its surroundings can be missed. A matrix that changes the shape of the face is refused.
    pub fn bounds(&self, place: &Matrix) -> Result<Bounds> {
        let strange = || Error::refused("the matrix changes the shape of the face");
        place.even_scale().filter(|_| place.origin.is_finite()).ok_or_else(strange)?;
        let edges = self.loops.iter().flatten().map(|step| step.segment.moved(place));
        let edges = edges.collect::<Option<Vec<_>>>().ok_or_else(strange)?;
        let mut bounds = Bounds::of_curves(&edges).unwrap_or(Bounds::NOTHING);
        // Where the face ends in a point there may be no edge.
        for pole in self.poles() {
            if self.side(pole.at[0], pole.at[1]) == Side::Inside {
                bounds.add(place.point(pole.place));
            }
        }
        // Up to which direction of the face's own coordinates each axis leads.
        let ways = [|p: Vec3| p.x, |p: Vec3| p.y, |p: Vec3| p.z]
            .map(|pick| Vec3::new(pick(place.x), pick(place.y), pick(place.z)));
        match self.surface {
            // A straight line of the surface runs through each of their places, and one of its ends lies as high.
            Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. } => {}
            Surface::Sphere { .. } | Surface::Torus { .. } => {
                for way in ways {
                    for (u, v) in self.tops(way) {
                        if self.side(u, v) == Side::Inside {
                            bounds.add(place.point(self.surface.point(u, v)));
                        }
                    }
                }
            }
            Surface::Spline(spline) => self.add_tops(spline, place, ways, &mut bounds)?,
        }
        if bounds.min.x > bounds.max.x {
            return Err(Error::broken("a face without an extent"));
        }
        Ok(bounds)
    }

    /// The parameters of the places of a sphere or a torus where its normal runs along a direction, either way.
    fn tops(&self, way: Vec3) -> Vec<(f64, f64)> {
        let (Surface::Sphere { frame, .. } | Surface::Torus { frame, .. }) = self.surface else { return Vec::new() };
        let (x, y, up) = (way.dot(frame.x), way.dot(frame.y), way.dot(frame.z));
        let out = x.hypot(y);
        let u = y.atan2(x);
        let across = [(u, up.atan2(out)), (u + PI, (-up).atan2(out))];
        match self.surface {
            Surface::Sphere { .. } => across.to_vec(),
            // The side of the tube that looks to the axis has the same normals.
            _ => across.into_iter().flat_map(|(u, v)| [(u, v), (u, v + PI)]).collect(),
        }
    }

    /// Puts in the places where a spline surface reaches further than the edges of the face.
    fn add_tops(&self, spline: &SplineSurface, place: &Matrix, ways: [Vec3; 3], bounds: &mut Bounds) -> Result<()> {
        // No place of the face lies outside of the box around the part of the surface that it covers.
        let [u, v] = self.range()?;
        let within =
            |own: (f64, f64), whole: (f64, f64)| if whole.0 <= own.0 && own.1 <= whole.1 { own } else { whole };
        let part = Surface::Spline(Arc::new(spline.moved(place)));
        let (low, high) = part.bounds(within(u, spline.domain_u()), within(v, spline.domain_v()));
        for (axis, way) in ways.into_iter().enumerate() {
            let pick = |p: Vec3| [p.x, p.y, p.z][axis];
            for (sign, limit) in [(-1.0, -pick(low)), (1.0, pick(high))] {
                let reached = |bounds: &Bounds| if sign > 0.0 { pick(bounds.max) } else { -pick(bounds.min) };
                if limit <= reached(bounds) + SAME {
                    continue;
                }
                for start in self.high_corners(way * sign) {
                    let height = sign * pick(place.point(start));
                    if height < reached(bounds) - 2.0 * FAR {
                        break;
                    }
                    let foot = self.ground().nearest(start);
                    let (u, v) = self.climb(spline, way * sign, (foot.u, foot.v));
                    if self.side(u, v) == Side::Inside {
                        bounds.add(place.point(spline.point(u, v)));
                    }
                    if limit <= reached(bounds) + SAME {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// The corners of facets from which no side of a facet leads higher, and the middles of the facets around them. The
    /// highest comes first.
    fn high_corners(&self, up: Vec3) -> Vec<Vec3> {
        let mut is_top = BTreeMap::new();
        for corners in self.triangles() {
            let heights = corners.map(|corner| up.dot(self.corner(corner)));
            let highest = heights.into_iter().fold(f64::NEG_INFINITY, f64::max);
            for (corner, height) in corners.into_iter().zip(heights) {
                *is_top.entry(corner).or_insert(true) &= height == highest;
            }
        }
        let mut places: Vec<Vec3> = is_top.iter().filter(|(_, top)| **top).map(|(&c, _)| self.corner(c)).collect();
        for corners in self.triangles() {
            if corners.iter().any(|corner| is_top[corner]) {
                let [a, b, c] = corners.map(|corner| self.corner(corner));
                places.push((a + b + c) / 3.0);
            }
        }
        places.sort_by(|a, b| up.dot(*b).total_cmp(&up.dot(*a)));
        places
    }

    /// Walks from a place of a spline surface to the top of the hill on which it lies, or to a border of the surface.
    fn climb(&self, spline: &SplineSurface, up: Vec3, from: (f64, f64)) -> (f64, f64) {
        let (domains, closed) = ([spline.domain_u(), spline.domain_v()], self.is_closed());
        let on = |value: f64, way: usize| {
            let (first, last) = domains[way];
            if closed[way] { first + (value - first).rem_euclid(last - first) } else { value.clamp(first, last) }
        };
        let mut at = from;
        let mut height = up.dot(spline.point(at.0, at.1));
        for _ in 0..STEPS {
            let here = spline.derivatives(at.0, at.1);
            let [du, dv, uu, uv, vv] = [here.u, here.v, here.uu, here.uv, here.vv].map(|d| up.dot(d));
            let bend = uu * vv - uv * uv;
            let mut step = if uu < 0.0 && bend > 0.0 {
                // To the top of the paraboloid that fits the surface here.
                ((uv * dv - vv * du) / bend, (uv * du - uu * dv) / bend)
            } else {
                let along = |slope: f64, side: Vec3| if side.dot(side) > 0.0 { slope / side.dot(side) } else { 0.0 };
                (along(du, here.u), along(dv, here.v))
            };
            let mut higher = None;
            for _ in 0..HALVINGS {
                let next = (on(at.0 + step.0, 0), on(at.1 + step.1, 1));
                let reached = up.dot(spline.point(next.0, next.1));
                if reached > height {
                    higher = Some((next, reached));
                    break;
                }
                step = (0.5 * step.0, 0.5 * step.1);
            }
            let Some((next, reached)) = higher else { break };
            at = next;
            let gain = reached - height;
            height = reached;
            if gain < 1e-3 * SAME * SAME {
                break;
            }
        }
        at
    }
}
