// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An area turned around an axis: what revolving and the round primitives have in common.

use crate::moved::store;
use crate::outline::{Outline, SAME, Side, plain};
use crate::skin::ring::SMOOTH;
use area2d::triangulate;
use body::{Body, Mesh, Shapes};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec2, Vec3};
use sketch::Border;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Turns an area around the z axis of `around`. In its borders x is the distance from the axis and y the height along
/// it. `angles` count from the x axis of `around`; without them it is a full turn, which has no ends. Without `solid`
/// the borders are the outlines of a surface body, which gets no ends either.
///
/// Curves may touch the axis only at their ends: `profile` cuts them there.
pub(crate) fn turned(
    shapes: &mut Shapes,
    around: &Frame,
    borders: &[Border],
    angles: Option<(f64, f64)>,
    solid: bool,
) -> Result<Body> {
    let borders = &borders.iter().map(divided).collect::<Vec<Border>>()[..];
    let u = angles.unwrap_or((0.0, TAU));
    let first = Outline::turned(borders, &half(around, u.0), solid)?;
    if let Some(p) = first.points.iter().find(|p| p.x < -SAME) {
        return Err(Error::refused(format!("the outline crosses the axis by {} mm", -p.x)));
    }
    let (full, distance) = (angles.is_none(), first.distance);
    let mut lathe = Lathe { around, u, full, distance, mesh: Mesh::default(), rings: BTreeMap::new() };
    let mut caps = Vec::new();
    if !full && solid {
        // A curve can have its points elsewhere at the other end, because they depend on its place in space.
        let last = Outline::turned(borders, &half(around, u.1), solid)?;
        if last.sides.len() != first.sides.len() {
            return Err(Error::broken("revolve: the outline differs between the two ends"));
        }
        caps = vec![lathe.cap(shapes, &first, &first, 0)?, lathe.cap(shapes, &first, &last, 1)?];
    }
    let mut surfaces = Vec::new();
    for (i, side) in first.sides.iter().enumerate() {
        let along: Vec<Vec<(Vec3, u32)>> = caps.iter().map(|cap| cap[i].clone()).collect();
        surfaces.push(if plain(&side.piece) {
            let ends = lathe.ends(&first, side)?;
            lathe.side(shapes, side, ends, &along)?
        } else {
            Some(lathe.free(shapes, &first, side, &along)?)
        });
    }
    for (side, surface) in first.sides.iter().zip(&surfaces) {
        let corner = lathe.place(first.points[side.points[side.points.len() - 1] as usize]);
        if let (Some(a), Some(b)) = (*surface, surfaces[side.next])
            && a != b
            && corner.x > 0.0
            && side.touches(&first.sides[side.next])
        {
            store(shapes, body::Border { surfaces: [a.min(b), a.max(b)], curve: lathe.circle(corner) });
        }
    }
    if lathe.mesh.triangles.is_empty() {
        return Err(Error::refused("the outline lies on the axis and leaves nothing behind"));
    }
    if solid {
        lathe.mesh.check().map_err(|why| Error::broken(format!("revolve: {why}")))?;
    } else if !is_sheet(&lathe.mesh) {
        return Err(Error::broken("revolve: the faces of a surface body do not fit together"));
    }
    Ok(Body { mesh: lathe.mesh, solid })
}

/// A border that is one closed curve with a corner where it begins, as two pieces. In one piece it would leave a surface
/// that meets itself in the corner, and a body has edges only between different surfaces.
fn divided(border: &Border) -> Border {
    let [(number, piece)] = &border[..] else { return border.clone() };
    let way = |t: f64| piece.curve.tangent(t).unwrap_or(Vec3::ZERO);
    let (from, to) = (way(piece.start), way(piece.end));
    let is_closed = (piece.end_point() - piece.start_point()).length() <= SAME;
    if !is_closed || from.cross(to).length().atan2(from.dot(to)) <= SMOOTH {
        return border.clone();
    }
    let half = (piece.start + piece.end) / 2.0;
    vec![(*number, Segment { end: half, ..piece.clone() }), (*number, Segment { start: half, ..piece.clone() })]
}

/// Is every edge used at most once in each direction?
fn is_sheet(mesh: &Mesh) -> bool {
    let mut used = BTreeSet::new();
    mesh.triangles.iter().all(|[a, b, c]| [(a, b), (b, c), (c, a)].into_iter().all(|edge| used.insert(edge)))
}

/// The half plane at an angle, with x away from the axis and y along it. Its z looks back against the turn.
pub(crate) fn half(around: &Frame, angle: f64) -> Frame {
    let (sin, cos) = angle.sin_cos();
    let x = around.x * cos + around.y * sin;
    Frame { origin: around.origin, x, y: around.z, z: x.cross(around.z) }
}

fn level(a: Vec2, b: Vec2) -> bool {
    (b.y - a.y).abs() <= SAME
}

/// Points that have a number already. `geom` computes the points on an edge again, up to the last digits.
#[derive(Default)]
struct Known(Vec<(f64, Vec3, u32)>);

impl Known {
    fn new(points: impl Iterator<Item = (Vec3, u32)>) -> Known {
        let mut all: Vec<_> = points.map(|(p, number)| (Known::along(p), p, number)).collect();
        all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        Known(all)
    }

    /// In this direction hardly any two points of a turned body lie side by side.
    fn along(p: Vec3) -> f64 {
        p.dot(Vec3::new(0.5377, 0.6821, 0.4957))
    }

    /// Two points of a patch are never closer together than `SAME`.
    fn find(&self, p: Vec3) -> Option<u32> {
        let along = Known::along(p);
        let first = self.0.partition_point(|(a, ..)| *a < along - SAME);
        let near = self.0[first..].iter().take_while(|(a, ..)| *a < along + SAME);
        near.filter(|(_, q, _)| (*q - p).length() < SAME / 2.0).map(|(.., number)| *number).next()
    }
}

/// A corner of the outline on its way around the axis: the angles of its points and their numbers. On the axis it is
/// one point.
type Ring = Vec<(f64, u32)>;

struct Lathe<'a> {
    around: &'a Frame,
    u: (f64, f64),
    full: bool,
    distance: f64,
    mesh: Mesh,
    /// By the number of the corner in the first outline.
    rings: BTreeMap<u32, Ring>,
}

impl Lathe<'_> {
    /// Nothing is left between the axis and what is closer to it than `SAME`.
    fn place(&self, corner: Vec2) -> Vec2 {
        if corner.x <= SAME { Vec2::new(0.0, corner.y) } else { corner }
    }

    fn put(&mut self, p: Vec3) -> u32 {
        self.mesh.points.push(p);
        self.mesh.points.len() as u32 - 1
    }

    fn add(&mut self, [a, b, c]: [u32; 3], surface: u32, turn: bool) {
        self.mesh.triangles.push(if turn { [a, c, b] } else { [a, b, c] });
        self.mesh.surfaces.push(surface);
    }

    /// The plane, or the frame of a round surface, at a height.
    fn frame(&self, height: f64) -> Frame {
        Frame { origin: self.around.point(Vec3::Z * height), ..*self.around }
    }

    fn circle(&self, corner: Vec2) -> Segment {
        let curve = Curve::Circle { frame: self.frame(corner.y), radius: corner.x };
        Segment { curve, start: self.u.0, end: self.u.1 }
    }

    fn ring(&mut self, outline: &Outline, corner: u32) -> Result<Ring> {
        if let Some(ring) = self.rings.get(&corner) {
            return Ok(ring.clone());
        }
        let p = self.place(outline.points[corner as usize]);
        if p.x == 0.0 {
            let ring = vec![(self.u.0, self.put(self.around.point(Vec3::Z * p.y)))];
            // Two sides that meet on the axis touch there after a full turn, but do not hang together.
            if !self.full {
                self.rings.insert(corner, ring.clone());
            }
            return Ok(ring);
        }
        let ring = self.way(p, None)?;
        self.rings.insert(corner, ring.clone());
        Ok(ring)
    }

    /// The points of a circle; `ends` are the numbers of the first and the last one where a flat end has them already.
    fn way(&mut self, p: Vec2, ends: Option<[u32; 2]>) -> Result<Ring> {
        let stops = self.circle(p).facets(self.distance, &[])?;
        let last = stops.len() - 1;
        let mut ring = Ring::with_capacity(stops.len());
        for (i, &t) in stops.iter().enumerate() {
            let number = match ends {
                _ if self.full && i == last => ring[0].1,
                Some([first, _]) if i == 0 => first,
                Some([_, end]) if i == last => end,
                _ => {
                    let (sin, cos) = t.sin_cos();
                    self.put(self.around.point(Vec3::new(p.x * cos, p.x * sin, p.y)))
                }
            };
            ring.push((t, number));
        }
        Ok(ring)
    }

    /// Both ends of a side with their rings; none for a whole circle, and none on the axis. The middle of a whole disc
    /// needs no point.
    fn ends(&mut self, outline: &Outline, side: &Side) -> Result<Option<[(Vec2, Ring); 2]>> {
        let corners = [side.points[0], side.points[side.points.len() - 1]];
        let places = corners.map(|corner| self.place(outline.points[corner as usize]));
        let on_axis = matches!(side.piece.curve, Curve::Line { .. }) && places[0].x == 0.0 && places[1].x == 0.0;
        if corners[0] == corners[1] || on_axis {
            return Ok(None);
        }
        let disc = self.full && matches!(side.piece.curve, Curve::Line { .. }) && level(places[0], places[1]);
        let mut end = |i: usize| -> Result<(Vec2, Ring)> {
            let middle = disc && places[i].x == 0.0;
            Ok((places[i], if middle { Ring::new() } else { self.ring(outline, corners[i])? }))
        };
        Ok(Some([end(0)?, end(1)?]))
    }

    /// The area at one end of the turn. The answer holds for each side the points it has there.
    fn cap(
        &mut self,
        shapes: &mut Shapes,
        first: &Outline,
        own: &Outline,
        end: usize,
    ) -> Result<Vec<Vec<(Vec3, u32)>>> {
        let frame = half(self.around, [self.u.0, self.u.1][end]);
        let mut numbers = vec![None; own.points.len()];
        for (side, there) in own.sides.iter().zip(&first.sides) {
            // A whole circle has no corner.
            if !there.whole() || !plain(&there.piece) {
                let ring = self.ring(first, there.points[0])?;
                numbers[side.points[0] as usize] = Some(ring[end * (ring.len() - 1)].1);
            }
        }
        let numbers: Vec<u32> = numbers
            .into_iter()
            .zip(&own.points)
            .map(|(number, p)| number.unwrap_or_else(|| self.put(frame.point(Vec3::new(p.x, p.y, 0.0)))))
            .collect();
        let surface = shapes.number(Surface::Plane { frame });
        for t in &own.triangles {
            self.add(t.map(|i| numbers[i as usize]), surface, end == 1);
        }
        let point = |i: &u32| (self.mesh.points[numbers[*i as usize] as usize], numbers[*i as usize]);
        Ok(own.sides.iter().map(|side| side.points.iter().map(point).collect()).collect())
    }

    /// What a side leaves behind, and the number of its surface. A side on the axis leaves nothing.
    fn side(
        &mut self,
        shapes: &mut Shapes,
        side: &Side,
        ends: Option<[(Vec2, Ring); 2]>,
        caps: &[Vec<(Vec3, u32)>],
    ) -> Result<Option<u32>> {
        // The surface, the range of its v in walking direction, and whether its normal points into the body.
        let (surface, v, turn) = match (&side.piece.curve, &ends) {
            (Curve::Line { .. }, None) => return Ok(None),
            (Curve::Line { .. }, Some([(a, inner), (b, outer)])) => {
                if level(*a, *b) {
                    return self.disc(shapes, [(*a, inner), (*b, outer)]).map(Some);
                }
                // Measured from the wider end, so that no digits are lost at the tip.
                let (wide, narrow) = if a.x > b.x { (a, b) } else { (b, a) };
                let frame = self.frame(wide.y);
                let surface = if wide.x - narrow.x <= SAME {
                    Surface::Cylinder { frame, radius: wide.x }
                } else {
                    let half_angle = ((narrow.x - wide.x) / (narrow.y - wide.y)).atan();
                    Surface::Cone { frame, radius: wide.x, half_angle }
                };
                (surface, (a.y - wide.y, b.y - wide.y), b.y < a.y)
            }
            (Curve::Circle { frame, radius }, _) => {
                let (centre, radius) = (frame.origin, *radius);
                let turn = frame.z.z * (side.piece.end - side.piece.start) < 0.0;
                let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x);
                if centre.x.abs() > SAME {
                    // With the centre across the axis `major` is below 0 here. That is the inner part of the ring.
                    let from = angle(side.piece.start_point());
                    let sweep = (side.piece.end - side.piece.start).abs() * if turn { -1.0 } else { 1.0 };
                    let surface = Surface::Torus { frame: self.frame(centre.y), major: centre.x, minor: radius };
                    (surface, (from, from + sweep), turn)
                } else if let Some([(a, _), (b, _)]) = &ends {
                    let v = [a, b].map(|p| (p.y - centre.y).atan2(p.x));
                    (Surface::Sphere { frame: self.frame(centre.y), radius }, (v[0], v[1]), turn)
                } else {
                    return Err(Error::refused("the outline crosses the axis: a circle around a point on it"));
                }
            }
            (Curve::Ellipse { .. } | Curve::Spline(_), _) => {
                return Err(Error::broken("revolve: an ellipse or a spline is no round surface"));
            }
        };
        let patch = surface.facets(self.u, v, self.distance, (&[], &[]))?;

        let rings = ends.iter().flatten().flat_map(|(_, ring)| ring).map(|(_, number)| *number);
        let edges = rings.map(|number| (self.mesh.points[number as usize], number));
        let known = Known::new(edges.chain(caps.iter().flatten().copied()));
        let number = shapes.number(match surface {
            // Half a turn on, the inner part of a ring that crosses itself is a part of the ring itself.
            Surface::Torus { frame, major, minor } => Surface::Torus { frame, major: major.abs(), minor },
            surface => surface,
        });
        let numbers: Vec<u32> = patch.points.iter().map(|p| known.find(*p).unwrap_or_else(|| self.put(*p))).collect();
        for t in &patch.triangles {
            self.add(t.map(|i| numbers[i as usize]), number, turn);
        }
        Ok(Some(number))
    }

    /// What an ellipse or a spline leaves behind, an exact spline surface, and its number. Every point of the outline
    /// has its circle, and the outside lies to the right of the way along the outline.
    fn free(&mut self, shapes: &mut Shapes, outline: &Outline, side: &Side, caps: &[Vec<(Vec3, u32)>]) -> Result<u32> {
        let place = half(self.around, 0.0);
        let space = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
        let curve = side.piece.to_spline().moved(&space);
        let surface = Surface::Spline(Arc::new(SplineSurface::revolved(&curve, self.around, self.u.0, self.u.1)));
        let number = shapes.number(surface);
        let last = side.points.len() - 1;
        let mut rings: Vec<Ring> = Vec::with_capacity(side.points.len());
        for (k, &corner) in side.points.iter().enumerate() {
            let ring = if k == 0 || k == last {
                self.ring(outline, corner)?
            } else {
                let ends = if let [low, high] = caps { Some([low[k].1, high[k].1]) } else { None };
                self.way(outline.points[corner as usize], ends)?
            };
            rings.push(ring);
        }
        for pair in rings.windows(2) {
            self.strip(&pair[0], &pair[1], number);
        }
        Ok(number)
    }

    /// The triangles between two circles. The one whose next step has its middle first takes that step.
    fn strip(&mut self, one: &Ring, two: &Ring, surface: u32) {
        let middle = |ring: &Ring, i: usize| ring[i].0 + ring[i + 1].0;
        let (mut i, mut j) = (0, 0);
        while i + 1 < one.len() || j + 1 < two.len() {
            if j + 1 == two.len() || i + 1 < one.len() && middle(one, i) <= middle(two, j) {
                self.add([one[i].1, one[i + 1].1, two[j].1], surface, false);
                i += 1;
            } else {
                self.add([one[i].1, two[j + 1].1, two[j].1], surface, false);
                j += 1;
            }
        }
    }

    /// The flat ring or disc behind a level line.
    fn disc(&mut self, shapes: &mut Shapes, ends: [(Vec2, &Ring); 2]) -> Result<u32> {
        let height = ends[0].0.y;
        let outwards = ends[1].0.x > ends[0].0.x;
        let (mut points, mut numbers, mut loops) = (Vec::new(), Vec::new(), Vec::new());
        for (corner, ring) in ends {
            let own = &ring[..ring.len() - usize::from(self.full && ring.len() > 1)];
            let mut border = Vec::new();
            for (t, number) in own {
                border.push(points.len() as u32);
                points.push(Vec2::new(corner.x * t.cos(), corner.x * t.sin()));
                numbers.push(*number);
            }
            loops.push(border);
        }
        // The wider one runs around the area, the other one back.
        loops[usize::from(!outwards)].reverse();
        if !self.full {
            loops = vec![loops.concat()];
        }
        let filled = triangulate(&points, &loops).map_err(|e| Error::broken(format!("revolve: {e}")))?;
        if filled.fault > SAME {
            return Err(Error::broken(format!("revolve: a flat ring crosses itself by {} mm", filled.fault)));
        }
        let surface = shapes.number(Surface::Plane { frame: self.frame(height) });
        for t in &filled.triangles {
            self.add(t.map(|i| numbers[i as usize]), surface, outwards);
        }
        Ok(surface)
    }
}
