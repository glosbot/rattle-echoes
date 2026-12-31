// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The line on a face without a name on which its levels come farthest from the axis, found between the points of its mesh
//! and then followed on the exact surface.

use super::half::{Half, whole};
use crate::ground::Ground;
use body::{Body, Topology};
use geom::{Foot, Segment, Spline, Surface};
use num::{Error, Result, Vec3, root};
use std::cell::Cell;
use std::collections::BTreeMap;

/// A face on which the normal leans out of the plane of the axis by no more than this sine was made by turning a curve
/// around the axis.
const ROUND: f64 = 1e-7;
/// The last step of a search is shorter than this, in millimetres.
const ARRIVED: f64 = 1e-11;
/// A search that ends in rounding has come this close, in millimetres.
const SETTLED: f64 = 1e-8;
/// So many steps a search may take.
const STEPS: usize = 40;
/// A smooth curve through known places of the line may lie this part of their distance beside the line between them.
const BESIDE: f64 = 0.003;
/// So many places are enough for such a curve, or the line has a kink.
const MOST: usize = 1024;
/// Places closer than this, in millimetres, are one.
const ONE: f64 = 1e-6;
/// Where the line through the mesh turns by more than this, in radians, two such lines cross, and it goes over from one to
/// the other.
const CORNER: f64 = 0.6;
/// A walk along a spline surface that ends this close to a place, in millimetres, has found the nearest one: the mesh lies
/// 0.002 mm from its surface, and other parts of a surface that comes back to itself lie farther away.
const BESIDE_FACETS: f64 = 0.01;
/// Two places this far apart, in millimetres, show how fast something changes.
const NUDGE: f64 = 1e-4;
/// Heights this close are the same, in millimetres.
const LEVEL: f64 = 1e-9;

/// A place that has been found, by the points of the mesh beside it: the side of a triangle, or twice the same point for
/// one in which the surface has no normal, such as the tip of a cone.
type Name = [u32; 2];

/// A face and the axis.
pub(super) struct Trace<'a> {
    body: &'a Body,
    topology: &'a Topology,
    face: usize,
    around: &'a Half,
    ground: Ground<'a>,
    /// Where the last place was found on the surface: the next one is mostly beside it.
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Trace<'a> {
    pub fn new(
        body: &'a Body,
        topology: &'a Topology,
        face: usize,
        surface: &'a Surface,
        around: &'a Half,
    ) -> Trace<'a> {
        Trace { body, topology, face, around, ground: Ground::new(surface), last: Cell::new(None) }
    }

    /// The nearest place of the surface.
    fn foot(&self, p: Vec3) -> Foot {
        let is_near = |foot: &Foot| foot.distance.abs() < BESIDE_FACETS;
        let walked = self.last.get().map(|from| self.ground.nearest(p, Some(from))).filter(is_near);
        let foot = walked.unwrap_or_else(|| self.ground.nearest(p, None));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    fn triangles(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.topology.faces[self.face].triangles.iter().map(|&t| self.body.mesh.triangles[t as usize])
    }

    fn corner(&self, point: u32) -> Vec3 {
        self.body.mesh.points[point as usize]
    }

    /// How fast the distance from the axis changes along the level through a place, times that distance: 0 where it is
    /// largest or smallest. Counted from the front of the body. None where the surface has no normal.
    fn change(&self, p: Vec3) -> Option<f64> {
        let foot = self.foot(p);
        let normal = self.ground.surface.normal(foot.u, foot.v)?;
        if let Surface::Cone { radius, half_angle, .. } = self.ground.surface
            && (radius + foot.v * half_angle.tan()).abs() <= ONE
        {
            return None;
        }
        let value = normal.dot(self.around.along.cross(self.around.out(self.ground.surface.point(foot.u, foot.v))));
        Some(if self.topology.faces[self.face].reversed { -value } else { value })
    }

    /// Whether the surface was made by turning a curve around the axis.
    pub fn is_round(&self) -> bool {
        let mut points: Vec<u32> = self.triangles().flatten().collect();
        points.sort_unstable();
        points.dedup();
        points.into_iter().all(|point| {
            let p = self.corner(point);
            self.change(p).is_none_or(|value| value.abs() <= ROUND * self.around.out(p).length().max(1e-3))
        })
    }

    /// The lines in the half plane.
    pub fn curves(&self, limit: f64) -> Result<Vec<Segment>> {
        let mut found = Vec::new();
        let ways = self.ways();
        for way in ways.iter().flat_map(|way| self.uncrossed(way)) {
            for run in self.falling(&way) {
                let (inner, wide) = run;
                // One place more at each end holds the highest and the lowest point, but there can be a corner beyond it
                let curve = self.followed(&wide, limit);
                let curve = match curve {
                    Ok(curve) => curve,
                    Err(_) if inner.len() < 2 => continue,
                    Err(_) => self.followed(&inner, limit)?,
                };
                found.extend(curve);
            }
        }
        Ok(found)
    }

    /// Lines through the mesh from side to side, on which the distance stays the same along its level. Where it grows is on
    /// the left, seen from outside.
    fn ways(&self) -> Vec<Vec<Vec3>> {
        let mut values: BTreeMap<u32, Option<f64>> = BTreeMap::new();
        let mut sides: BTreeMap<Name, u32> = BTreeMap::new();
        for corners in self.triangles() {
            for i in 0..3 {
                let (a, b) = (corners[i], corners[(i + 1) % 3]);
                values.entry(a).or_insert_with(|| self.change(self.corner(a)));
                *sides.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        let mut places: BTreeMap<Name, Vec3> = BTreeMap::new();
        let mut after: BTreeMap<Name, Vec<Name>> = BTreeMap::new();
        let mut coming: BTreeMap<Name, usize> = BTreeMap::new();
        for corners in self.triangles() {
            let own = corners.map(|corner| values[&corner]);
            let mut ends: [Option<Name>; 2] = [None; 2];
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (Some(a), Some(b)) = (own[i], own[j]) else { continue };
                if (a > 0.0) == (b > 0.0) {
                    continue;
                }
                let name = [corners[i].min(corners[j]), corners[i].max(corners[j])];
                places.entry(name).or_insert_with(|| self.crossing(name, name.map(|p| values[&p]), sides[&name] == 1));
                // Counter-clockwise from less to more: the line leaves here with more on its left
                ends[usize::from(b > 0.0)] = Some(name);
            }
            if let Some(tip) = (0..3).find(|&i| own[i].is_none()) {
                let name = [corners[tip]; 2];
                places.insert(name, self.corner(corners[tip]));
                match ends {
                    [Some(_), None] => ends[1] = Some(name),
                    [None, Some(_)] => ends[0] = Some(name),
                    _ => {}
                }
            }
            if let [Some(from), Some(to)] = ends {
                after.entry(from).or_default().push(to);
                *coming.entry(to).or_default() += 1;
            }
        }
        // First from the open ends, then around what is closed
        let is_tip = |name: &Name| name[0] == name[1];
        let mut starts: Vec<Name> =
            after.keys().filter(|name| is_tip(name) || !coming.contains_key(*name)).copied().collect();
        starts.extend(after.keys().copied());
        let mut ways = Vec::new();
        for start in starts {
            while let Some(mut next) = after.get_mut(&start).and_then(Vec::pop) {
                let mut way = vec![places[&start], places[&next]];
                while !is_tip(&next) && next != start {
                    let Some(on) = after.get_mut(&next).and_then(Vec::pop) else { break };
                    way.push(places[&on]);
                    next = on;
                }
                ways.push(way);
            }
        }
        ways
    }

    /// Where the change is 0 on a side of a triangle: on the surface, and on the exact edge at the border of the face.
    fn crossing(&self, name: Name, values: [Option<f64>; 2], is_border: bool) -> Vec3 {
        let [a, b] = name.map(|point| self.corner(point));
        if is_border && let Some(p) = self.on_edge(a, b) {
            return p;
        }
        let at = |s: f64| a + (b - a) * s;
        let share = root(|s| (self.change(at(s)).unwrap_or(0.0), 0.0), 0.0, 1.0);
        let guess = match values {
            [Some(a), Some(b)] if a != b => (a / (a - b)).clamp(0.0, 1.0),
            _ => 0.5,
        };
        let foot = self.foot(at(share.unwrap_or(guess)));
        self.ground.surface.point(foot.u, foot.v)
    }

    fn on_edge(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let edges = self.topology.faces[self.face].loops.iter().flat_map(|own| &own.edges);
        let curves = edges.map(|&(edge, _)| &self.topology.edges[edge as usize].curve);
        let far = |curve: &Segment, p: Vec3| (curve.curve.point(curve.nearest(p)) - p).length();
        let miss = |curve: &Segment| far(curve, a).max(far(curve, b)).max(far(curve, (a + b) / 2.0));
        let curve = curves.min_by(|one, two| miss(one).total_cmp(&miss(two)))?;
        let from = curve.nearest(a);
        let to = curve.nearest(b);
        let to = curve.curve.period().map_or(to, |period| to - ((to - from) / period).round() * period);
        let reach = (to - from) * 0.05;
        let value = |t: f64| (self.change(curve.curve.point(t)).unwrap_or(0.0), 0.0);
        let t = root(value, from, to).or_else(|| root(value, from - reach, to + reach))?;
        Some(curve.curve.point(t))
    }

    /// A way in pieces that end where two lines cross: there the way through the mesh goes over from one to the other.
    fn uncrossed(&self, way: &[Vec3]) -> Vec<Vec<Vec3>> {
        let mut way = thinned(way);
        if way.len() < 4 {
            return vec![way];
        }
        let is_ring = (way[0] - way[way.len() - 1]).length() <= ONE;
        if is_ring {
            way.pop();
        }
        let count = way.len();
        let turn = |i: usize| {
            if !is_ring && (i == 0 || i + 1 >= count) {
                return 0.0;
            }
            bend(way[(i + count - 1) % count], way[i % count], way[(i + 1) % count])
        };
        let mut pieces = Vec::new();
        let mut now = vec![way[0]];
        for i in 1..count + usize::from(is_ring) {
            let (a, b) = (way[i - 1], way[i % count]);
            if turn(i - 1) + turn(i) > CORNER
                && let Some(cross) = self.cross((a + b) / 2.0)
                && (cross - a).length().max((cross - b).length()) <= 2.0 * (b - a).length()
            {
                now.push(cross);
                pieces.push(std::mem::replace(&mut now, vec![cross]));
            }
            now.push(b);
        }
        if is_ring && !pieces.is_empty() {
            now.extend(pieces.remove(0).into_iter().skip(1));
        }
        pieces.push(now);
        pieces
    }

    /// A place near another one at which two lines cross: the change is 0 there, and so are both of its derivatives.
    fn cross(&self, near: Vec3) -> Option<Vec3> {
        let foot = self.foot(near);
        let slopes = |[u, v]: [f64; 2]| {
            let [_, by_u, by_v] = self.changes([u, v]);
            [by_u, by_v]
        };
        let mut at = [foot.u, foot.v];
        for _ in 0..STEPS {
            let d = self.ground.surface.derivatives(at[0], at[1]);
            let steps = [NUDGE / d.u.length(), NUDGE / d.v.length()];
            let now = slopes(at);
            let next = [slopes([at[0] + steps[0], at[1]]), slopes([at[0], at[1] + steps[1]])];
            let by = |i: usize, k: usize| (next[i][k] - now[k]) / steps[i];
            let whole = by(0, 0) * by(1, 1) - by(0, 1) * by(1, 0);
            let step =
                [(now[0] * by(1, 1) - now[1] * by(1, 0)) / whole, (now[1] * by(0, 0) - now[0] * by(0, 1)) / whole];
            let length = (d.u * step[0] + d.v * step[1]).length();
            if !length.is_finite() {
                return None;
            }
            if length <= SETTLED {
                // Without its length the change is how far the farthest place lies beside this one
                let own = self.changes(at)[0] / d.u.cross(d.v).length();
                return (own.abs() <= ONE).then_some(d.point);
            }
            at = inside(self.ground.surface, [at[0] - step[0], at[1] - step[1]]);
        }
        None
    }

    /// The parts of a way on which the height falls: there the distance is the largest one of its level, where it rises the
    /// smallest one. Each part comes alone, and with one place more at both ends.
    fn falling(&self, way: &[Vec3]) -> Vec<(Vec<Vec3>, Vec<Vec3>)> {
        let mut way = way.to_vec();
        if way.len() < 2 {
            return Vec::new();
        }
        let is_ring = (way[0] - way[way.len() - 1]).length() <= ONE && way.len() > 3;
        let falls = |a: Vec3, b: Vec3| self.around.height(b) < self.around.height(a) - LEVEL;
        if is_ring {
            // Begin where a part begins
            way.pop();
            let count = way.len();
            let begins =
                |&i: &usize| falls(way[i], way[(i + 1) % count]) && !falls(way[(i + count - 1) % count], way[i]);
            let first = (0..count).find(begins).unwrap_or(0);
            way.rotate_left(first);
            let (start, last) = (way[0], way[count - 1]);
            way.push(start);
            way.insert(0, last);
        }
        let mut runs = Vec::new();
        let mut from = usize::from(is_ring);
        while from + 1 < way.len() {
            let mut to = from;
            while to + 1 < way.len() && falls(way[to], way[to + 1]) {
                to += 1;
            }
            if to > from {
                let goes_on = |i: usize| bend(way[i - 1], way[i], way[i + 1]) < CORNER;
                let first = if from > 0 && goes_on(from) { from - 1 } else { from };
                let last = if to + 1 < way.len() && goes_on(to) { to + 1 } else { to };
                let wide = way[first..=last].to_vec();
                runs.push((way[from..=to].to_vec(), wide));
            }
            from = to.max(from + 1);
        }
        runs
    }

    /// The line itself, from the first to the last of some places on it.
    fn followed(&self, places: &[Vec3], limit: f64) -> Result<Vec<Segment>> {
        let lost = |p: Vec3| {
            let Vec3 { x, y, z } = p;
            Error::broken(format!("the line farthest from the axis cannot be followed at ({x:.4}, {y:.4}, {z:.4})"))
        };
        let guide = self.guide(places).ok_or_else(|| lost(places[places.len() / 2]))?;
        let (first, end) = (places[0], places[places.len() - 1]);
        let spline = Spline::fitted(&guide, false, [None; 2]).map_err(Error::broken)?;
        let (start, last) = spline.domain();
        let place = |t: f64| {
            if t == 0.0 {
                return Ok(self.around.place(first));
            }
            if t == last - start {
                return Ok(self.around.place(end));
            }
            let [near, way, _] = spline.derivatives(start + t);
            let way = way.unit().ok_or_else(|| lost(near))?;
            Ok(self.around.place(self.exact(near, way).ok_or_else(|| lost(near))?))
        };
        // The third derivative of the guide jumps in its places
        let mut kinks: Vec<f64> = spline.knots.iter().map(|knot| knot - start).collect();
        kinks.retain(|&t| t > 0.0 && t < last - start);
        kinks.dedup();
        let found =
            Spline::along(last - start, &kinks, limit / 2.0, &place).map_err(|_| lost(guide[guide.len() / 2]))?;
        Ok(vec![whole(found, limit)])
    }

    /// Places on the line at even distances, so many that a smooth curve through them stays close to it.
    fn guide(&self, places: &[Vec3]) -> Option<Vec<Vec3>> {
        let mut far = vec![0.0];
        for pair in places.windows(2) {
            far.push(far[far.len() - 1] + (pair[1] - pair[0]).length());
        }
        let length = far[far.len() - 1];
        // The place that the mesh has at a distance from the start, and the way there
        let coarse = |at: f64| {
            let i = far.partition_point(|&f| f <= at).clamp(1, far.len() - 1);
            let way = places[i] - places[i - 1];
            Some((places[i - 1] + way * ((at - far[i - 1]) / (far[i] - far[i - 1])), way.unit()?))
        };
        let mut count = 2;
        while count <= MOST {
            count *= 2;
            let part = length / count as f64;
            let exact =
                |(near, way): (Vec3, Vec3)| self.exact(near, way).filter(|p| (*p - near).length() <= part.max(ONE));
            let between = (1..count).map(|i| exact(coarse(part * i as f64)?));
            let Some(between) = between.collect::<Option<Vec<Vec3>>>() else { continue };
            let mut guide = vec![places[0]];
            guide.extend(between);
            guide.push(places[places.len() - 1]);
            let Ok(spline) = Spline::fitted(&guide, false, [None; 2]) else { continue };
            let mut stops = spline.knots.clone();
            stops.dedup();
            let is_close = |pair: &[f64]| {
                let [near, way, _] = spline.derivatives((pair[0] + pair[1]) / 2.0);
                let place = way.unit().and_then(|way| self.exact(near, way));
                place.is_some_and(|p| (p - near).length() <= BESIDE * part)
            };
            if stops.windows(2).all(is_close) {
                return Some(guide);
            }
        }
        None
    }

    /// The change at a place, times the length of the normal, and how it grows with both parameters.
    fn changes(&self, [u, v]: [f64; 2]) -> [f64; 3] {
        let d = self.ground.surface.derivatives(u, v);
        let (normal, way) = (d.u.cross(d.v), self.around.along.cross(d.point - self.around.origin));
        let turned = |by: Vec3| normal.dot(self.around.along.cross(by));
        let by_u = (d.uu.cross(d.v) + d.u.cross(d.uv)).dot(way) + turned(d.u);
        let by_v = (d.uv.cross(d.v) + d.u.cross(d.vv)).dot(way) + turned(d.v);
        [normal.dot(way), by_u, by_v]
    }

    /// The place of the line in the plane through a point beside it, square to `across`.
    fn exact(&self, near: Vec3, across: Vec3) -> Option<Vec3> {
        let foot = self.foot(near);
        let mut at = [foot.u, foot.v];
        let mut before = f64::INFINITY;
        for _ in 0..STEPS {
            let d = self.ground.surface.derivatives(at[0], at[1]);
            let [value, by_u, by_v] = self.changes(at);
            let (off, off_u, off_v) = ((d.point - near).dot(across), d.u.dot(across), d.v.dot(across));
            let whole = by_u * off_v - by_v * off_u;
            let step = [(value * off_v - by_v * off) / whole, (by_u * off - value * off_u) / whole];
            let length = (d.u * step[0] + d.v * step[1]).length();
            if !length.is_finite() {
                return None;
            }
            let next = inside(self.ground.surface, [at[0] - step[0], at[1] - step[1]]);
            if length <= ARRIVED || length >= before && before <= SETTLED {
                return Some(d.point);
            }
            before = length;
            at = next;
        }
        None
    }
}

/// Back onto a spline surface: around where it is closed, and to its border elsewhere.
fn inside(surface: &Surface, [u, v]: [f64; 2]) -> [f64; 2] {
    let Surface::Spline(spline) = surface else { return [u, v] };
    let one = |t: f64, (first, last): (f64, f64), is_closed: bool| {
        if is_closed && !(first..=last).contains(&t) {
            first + (t - first).rem_euclid(last - first)
        } else {
            t.clamp(first, last)
        }
    };
    [one(u, spline.domain_u(), spline.is_closed_u()), one(v, spline.domain_v(), spline.is_closed_v())]
}

/// The angle by which a way turns at its middle one of three places.
fn bend(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (before, after) = (b - a, c - b);
    before.cross(after).length().atan2(before.dot(after))
}

/// Without places that lie much closer to their neighbour than the others do: a smooth curve through them would swing.
fn thinned(way: &[Vec3]) -> Vec<Vec3> {
    let length: f64 = way.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
    let least = (0.2 * length / way.len() as f64).max(ONE);
    let mut kept = vec![way[0]];
    for &p in &way[1..] {
        if kept.last().is_none_or(|last| (p - *last).length() > least) {
            kept.push(p);
        }
    }
    let end = way[way.len() - 1];
    if kept.last() != Some(&end) {
        if kept.len() > 1 {
            kept.pop();
        }
        kept.push(end);
    }
    kept
}
