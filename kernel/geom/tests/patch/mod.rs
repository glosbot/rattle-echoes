// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What every patch of facets has to keep, for the tests of all kinds of surfaces.

use geom::{Curve, Finder, Foot, Patch, Segment, SplineSurface, Surface};
use num::Vec3;
use std::collections::BTreeSet;

/// How often each edge of the triangles is walked in one direction and not in the other.
pub fn free_edges(triangles: &[[u32; 3]]) -> BTreeSet<(u32, u32)> {
    let mut edges = BTreeSet::new();
    for [a, b, c] in triangles {
        for edge in [(*a, *b), (*b, *c), (*c, *a)] {
            assert!(edge.0 != edge.1 && edges.insert(edge), "edge {edge:?} is walked twice");
        }
    }
    edges.iter().filter(|(a, b)| !edges.contains(&(*b, *a))).copied().collect()
}

fn area(patch: &Patch) -> f64 {
    let corners = |t: &[u32; 3]| t.map(|i| patch.points[i as usize]);
    patch.triangles.iter().map(|t| corners(t)).map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0).sum()
}

/// What was asked for.
pub struct Piece<'a> {
    pub surface: &'a Surface,
    pub u: (f64, f64),
    pub v: (f64, f64),
    /// It goes all around along u, along v.
    pub closed: (bool, bool),
    pub extra: (&'a [f64], &'a [f64]),
    pub distance: f64,
    /// How many steps between the corners of a triangle are looked at.
    pub samples: usize,
}

pub struct Found {
    /// The largest distance from the surface, as a share of the one that was asked for.
    pub worst: f64,
    /// How many samples lie on triangles that nearly stand on the surface.
    pub upright: usize,
}

/// The smooth faces of a spline surface: two of them meet at a kink, where the knots are there as often as the degree.
struct Faces<'a> {
    surface: &'a SplineSurface,
    finder: Finder<'a>,
    /// The ends of the faces along u and along v.
    ends: [Vec<f64>; 2],
}

impl Faces<'_> {
    /// `None` for a surface without kinks.
    fn new(surface: &Surface) -> Option<Faces<'_>> {
        let Surface::Spline(surface) = surface else { return None };
        let ends =
            [(&surface.knots_u, surface.degree_u), (&surface.knots_v, surface.degree_v)].map(|(knots, degree)| {
                let groups = knots.windows(degree).filter(|group| group[0] == group[degree - 1]);
                let mut ends: Vec<f64> = groups.map(|group| group[0]).collect();
                ends.dedup();
                ends
            });
        (ends[0].len() + ends[1].len() > 4).then(|| Faces { surface, finder: surface.finder(), ends })
    }

    /// The place at `foot` on the face of a triangle whose middle has the foot `middle`. The straight side of a
    /// triangle at a kink can lie a little over the other face; then it is the nearest end of its own one.
    fn own_place(&self, foot: &Foot, middle: &Foot, distance: f64) -> (f64, f64) {
        // Where a closed surface begins, the foot can be on the other side of the beginning. So both ends count.
        let [us, vs] = [(0, foot.u, middle.u), (1, foot.v, middle.v)].map(|(axis, t, middle)| {
            let ends = &self.ends[axis];
            let next = ends.partition_point(|end| *end <= middle).clamp(1, ends.len() - 1);
            let same = 1e-9 * (ends[ends.len() - 1] - ends[0]);
            let (low, high) = (ends[next - 1] + same, ends[next] - same);
            if low <= t && t <= high { [t, t] } else { [low, high] }
        });
        let there = self.surface.point(foot.u, foot.v);
        let moved = |place: &(f64, f64)| (self.surface.point(place.0, place.1) - there).length();
        let places = us.into_iter().flat_map(|u| vs.map(|v| (u, v)));
        let place = places.min_by(|a, b| moved(a).total_cmp(&moved(b))).unwrap();
        assert!(moved(&place) <= 2.0 * distance, "a triangle over a kink, {} mm of it", moved(&place));
        place
    }
}

/// The foot of a point on the piece itself, when `foot` lies outside of it. A spline surface can go through itself, and
/// then the nearest place is sometimes one of another part. That says nothing about a triangle of the piece.
fn on_piece(piece: &Piece, foot: &Foot, p: Vec3) -> Option<Foot> {
    let Surface::Spline(surface) = piece.surface else { return None };
    let is_in = |foot: &Foot| {
        let inside = |t: f64, (from, to): (f64, f64)| (from - 1e-9..=to + 1e-9).contains(&t);
        inside(foot.u, piece.u) && inside(foot.v, piece.v)
    };
    if is_in(foot) { None } else { surface.finder().all_near(p, piece.distance).into_iter().find(is_in) }
}

/// Checks that a patch has no gaps, no folds and the points of its four edges, and that it stays close.
pub fn check(piece: &Piece, patch: &Patch, nearest: &dyn Fn(Vec3) -> Foot, what: &dyn Fn() -> String) -> Found {
    let Piece { surface, u, v, closed, extra, distance, samples } = *piece;
    let (mut worst, mut upright) = (0.0f64, 0);

    // Each free edge joins neighbours on one of the four borders, and each step of the borders is a free edge.
    let mut borders = Vec::new();
    if !closed.0 {
        borders.push((surface.line_at_u(u.0, v), &extra.1, true));
        borders.push((surface.line_at_u(u.1, v), &extra.1, false));
    }
    if !closed.1 {
        borders.extend(surface.line_at_v(v.0, u).map(|line| (line, &extra.0, false)));
        borders.extend(surface.line_at_v(v.1, u).map(|line| (line, &extra.0, true)));
    }
    let mut free = free_edges(&patch.triangles);
    let mut by_x: Vec<usize> = (0..patch.points.len()).collect();
    by_x.sort_by(|a, b| patch.points[*a].x.total_cmp(&patch.points[*b].x));
    let find = |p: Vec3| {
        let from = by_x.partition_point(|i| patch.points[*i].x < p.x - 1e-10);
        let beside = by_x[from..].iter().copied().take_while(|i| patch.points[*i].x < p.x + 1e-10);
        let mut near = beside.filter(|i| (patch.points[*i] - p).length() < 1e-10);
        let first = near.next().unwrap_or_else(|| panic!("no point at {p:?}: {}", what()));
        assert!(near.next().is_none(), "two points in one place: {}", what());
        first as u32
    };
    // A side of a spline surface can be a point.
    let is_point = |line: &Segment| matches!(line.curve, Curve::Spline(_)) && line.length() <= 1e-6;
    for (line, extra, backwards) in borders.into_iter().filter(|(line, ..)| !is_point(line)) {
        // On a cone the line counts along the slope.
        let stretch = if v == (line.start, line.end) || u == (line.start, line.end) { 1.0 } else { line.end / v.1 };
        let extra: Vec<f64> = extra.iter().map(|t| t * stretch).collect();
        let points: Vec<u32> =
            line.facets(distance, &extra).unwrap().iter().map(|t| find(line.curve.point(*t))).collect();
        for pair in points.windows(2) {
            let edge = if backwards { (pair[1], pair[0]) } else { (pair[0], pair[1]) };
            assert!(free.remove(&edge), "the border has no edge {edge:?}: {}", what());
        }
    }
    assert!(free.is_empty(), "{free:?}: {}", what());

    // No triangle faces the wrong way, and all points of it are close. Very narrow ones may stand upright.
    let faces = Faces::new(surface);
    let mut widest = 0.0f64;
    for t in &patch.triangles {
        let [a, b, c] = t.map(|i| patch.points[i as usize]);
        let normal = (b - a).cross(c - a);
        let own = faces.as_ref().map(|faces| (faces, faces.finder.nearest((a + b + c) / 3.0)));
        for i in 0..=samples {
            for j in 0..=samples - i {
                let (s, t) = (i as f64 / samples as f64, j as f64 / samples as f64);
                let p = a + (b - a) * s + (c - a) * t;
                let foot = nearest(p);
                worst = worst.max(foot.distance.abs() / distance);
                assert!(foot.distance.abs() <= distance, "{} mm away: {}", foot.distance, what());
                // At a tip and a pole there is no direction u, on a spline surface sometimes none of v.
                let place = surface.derivatives(foot.u, foot.v);
                widest = widest.max(place.u.length());
                let tip = !matches!(surface, Surface::Plane { .. }) && place.u.length().min(place.v.length()) < 1e-6;
                let at =
                    own.as_ref().map_or((foot.u, foot.v), |(faces, middle)| faces.own_place(&foot, middle, distance));
                let to = |(u, v): (f64, f64)| surface.normal(u, v).unwrap().dot(normal) / normal.length();
                let mut facing = if tip { 1.0 } else { to(at) };
                if facing < 0.0
                    && let Some(own) = on_piece(piece, &foot, p)
                {
                    facing = to((own.u, own.v));
                }
                upright += usize::from(facing < 0.1);
                assert!(facing >= -1e-9, "a fold, {facing}: {}", what());
            }
        }
    }
    // Folds would add to the area. Next to a row with half as many points and at the sides a strip as wide as the
    // facets are deep comes on top.
    let exact = surface.area(u, v);
    let edges = surface.line_at_u(u.0, v).length() + surface.line_at_u(u.1, v).length() + (u.1 - u.0) * widest;
    let (area, slack) = (area(&patch), distance * edges);
    assert!(area <= exact + slack, "{area} is more than {exact}: {}", what());
    assert!(area >= exact * 0.99 - slack, "{area} is less than {exact}: {}", what());
    Found { worst, upright }
}
