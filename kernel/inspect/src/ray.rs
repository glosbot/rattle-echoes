// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a ray, or any other curve, meets on its way through a body.

use crate::line::roots;
use crate::{Spot, Subject};
use body::measure::{Place, Thing, apart, exact_place};
use geom::crossing::{Area, curve_and_surface};
use geom::{Curve, Segment};
use num::{Error, Matrix, Result, Vec3};

/// What a ray does in a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passes {
    /// It goes into the solid.
    In,
    /// It comes out of the solid.
    Out,
    /// It only touches: an edge or a round face from outside, or a hollow one from inside. It is on the same side after it
    /// as before.
    Touches,
    /// It goes through the skin of a surface body, which has no inside.
    Through,
}

/// A place where a ray meets a body, or the way that it runs in one of its faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Meet {
    /// How far from the origin of the ray, in millimetres; for another curve its parameter.
    pub t: f64,
    /// Where it leaves the face again in which it runs from `t` on. `None` where it meets only one point.
    pub until: Option<f64>,
    /// The point at `t`.
    pub point: Vec3,
    /// The faces that it meets here, each with the direction out of the body: one inside of a face, two on an edge, more
    /// in a corner. In a tip, where a face has no direction, the normal is zero.
    pub faces: Vec<Spot>,
    /// What it does here. Where it runs in a face: what it has done when it leaves that face.
    pub passes: Passes,
}

/// An edge or a corner of the topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A number in `Topology::edges`.
    Edge(u32),
    /// A number in `Topology::corners`.
    Corner(u32),
}

/// An edge or a corner close to a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside {
    /// What it is.
    pub part: Part,
    /// How far from the origin of the ray, in millimetres.
    pub t: f64,
    /// How far beside the ray, in millimetres.
    pub distance: f64,
    /// The nearest place on it.
    pub point: Vec3,
}

/// Places of a ray up to this far from each other are one, in millimetres: an edge lies up to 1e-6 mm beside each of its
/// faces.
const ONE: f64 = 4e-6;
/// The facets lie this close to their surface, in millimetres.
const FACETS: f64 = 0.01;
/// A ray that passes a facet closer than this, in millimetres, may meet the exact surface under it: facets lie within
/// 0.002 mm of it.
const GRAZE: f64 = 0.004;
/// The ray goes this far beyond the box of the body.
const BEYOND: f64 = 1.0;
/// Below this sine a ray and a face run along each other, and the side to which the ray goes is not read off the normal.
const LEVEL: f64 = 1e-5;

struct Hit {
    from: f64,
    to: f64,
    face: u32,
    touches: bool,
}

impl Subject<'_> {
    /// Every place where a ray meets the body, in order, on the exact surfaces and edges: right to about 1e-9 mm where
    /// it goes through a face, and to 1e-6 mm at edges and where it only touches.
    ///
    /// The ray begins at `origin` and goes on without an end in the direction `way`, which may have any length. An
    /// `Argument` for a direction without a length and for numbers that are not finite; a `Limit` where it cannot be told
    /// whether the ray is inside, as between two walls less than 0.00002 mm from each other.
    pub fn ray(&self, origin: Vec3, way: Vec3) -> Result<Vec<Meet>> {
        self.ray_between(origin, way, 0.0, f64::INFINITY)
    }

    /// The same between two distances from the origin. Below 0 lies what is behind it, so that from minus to plus infinity
    /// is the whole line. An `Argument` when `from` lies behind `to`.
    pub fn ray_between(&self, origin: Vec3, way: Vec3, from: f64, to: f64) -> Result<Vec<Meet>> {
        let way = direction(origin, way)?;
        if from.is_nan() || to.is_nan() {
            return Err(Error::argument("the ends of a ray must be numbers"));
        }
        if from > to {
            return Err(Error::argument("a ray must end behind its beginning"));
        }
        let Some((from, to)) = self.reach(origin, way, from, to) else { return Ok(Vec::new()) };
        let line = Segment { curve: Curve::Line { origin, direction: way }, start: from, end: to };
        let faces = self.faces_of(self.boxes.along(origin, way, [from, to], FACETS));
        self.meets(&line, &faces)
    }

    /// Every place where any curve meets the body, in the order of its parameter, which `Meet::t` holds.
    pub fn curve(&self, curve: &Segment) -> Result<Vec<Meet>> {
        let curve = if curve.end < curve.start { curve.reversed() } else { curve.clone() };
        let mut near = Vec::new();
        for ends in curve.facets(FACETS, &[])?.windows(2) {
            let [a, b] = [curve.curve.point(ends[0]), curve.curve.point(ends[1])];
            if let Some(way) = (b - a).unit() {
                near.extend(self.boxes.along(a, way, [0.0, (b - a).length()], 2.0 * FACETS));
            }
        }
        self.meets(&curve, &self.faces_of(near))
    }

    /// The first place in front of `origin` at which a ray meets the skin of the body, on the exact surface, and how far it
    /// is. Much quicker than all places: for many rays. What only touches may be left out. In the tip of a cone the face
    /// has no direction and the normal is zero.
    pub fn first(&self, origin: Vec3, way: Vec3) -> Result<Option<(f64, Spot)>> {
        let way = direction(origin, way)?;
        self.first_behind(origin, way, 0.0)
    }

    /// The edges and corners at most `within` millimetres beside a ray, the first one along it first.
    pub fn beside_ray(&self, origin: Vec3, way: Vec3, within: f64) -> Result<Vec<Beside>> {
        let way = direction(origin, way)?;
        if !(within >= 0.0 && within.is_finite()) {
            return Err(Error::argument("the distance from a ray must be a number not below 0"));
        }
        let mut found = Vec::new();
        let size = self.size() + (self.bounds().middle() - origin).length() + within;
        for (number, &point) in (0..).zip(&self.topology.corners) {
            let t = (point - origin).dot(way).max(0.0);
            let distance = (origin + way * t - point).length();
            if distance <= within {
                found.push(Beside { part: Part::Corner(number), t, distance, point });
            }
        }
        let line = Thing::Edge(Segment { curve: Curve::Line { origin, direction: way }, start: 0.0, end: size });
        for (number, edge) in (0..).zip(&self.topology.edges) {
            let gap = apart(&line, &Thing::Edge(edge.curve.clone()), &Matrix::IDENTITY)?;
            if gap.distance <= within {
                let t = (gap.points[0] - origin).dot(way);
                found.push(Beside { part: Part::Edge(number), t, distance: gap.distance, point: gap.points[1] });
            }
        }
        found.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ok(found)
    }

    /// As `first`, for a direction with length 1 and for what lies more than `from` away. With `from` above 0 the ray
    /// begins on the skin, and faces that it only grazes do not count.
    pub(crate) fn first_behind(&self, origin: Vec3, way: Vec3, from: f64) -> Result<Option<(f64, Spot)>> {
        // An exact place lies up to a facet's error before or behind that of its facet, more where the ray is slanted.
        let mut start = from - FACETS;
        let mut best: Option<(f64, u32)> = None;
        // Faces whose facets the ray meets where the exact face is not.
        let mut doubted = Vec::new();
        for round in 0.. {
            if round == 1000 {
                return Err(Error::limit("a ray meets more than a thousand facets beside their faces"));
            }
            let Some((t, triangle)) = self.boxes.first(origin, way, start, f64::INFINITY) else { break };
            let face = self.owner[triangle as usize];
            match self.exact(face, origin, way, t) {
                // The skin on which the ray begins.
                Some(exact) if exact <= from && from > 0.0 => {}
                Some(exact) if exact > from && self.holds_place(face, origin + way * exact)? => {
                    best = Some((exact, face));
                    break;
                }
                exact => {
                    // At a border the ray may pass one facet and yet meet the face beside it.
                    let point = origin + way * exact.unwrap_or(t);
                    for other in self.faces_of(self.boxes.near(point, GRAZE)) {
                        if let Some(there) = self.exact(other, origin, way, t).filter(|&there| there > from)
                            && best.is_none_or(|(best, _)| there < best)
                            && self.holds_place(other, origin + way * there)?
                        {
                            best = Some((there, other));
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                    doubted.push(face);
                }
            }
            start = t + 1e-9 * (1.0 + t.abs());
        }
        // Where the ray only grazes a face, or passes its border closely, the facets may miss what the surface does not.
        // On its way from the skin into a wall that is no end of the wall, and every ray beside an edge would do it.
        let Some((low, high)) = self.reach(origin, way, from, f64::INFINITY).filter(|_| from <= 0.0) else {
            return Ok(best.map(|(t, face)| (t, self.spot_or_tip(face, origin + way * t))));
        };
        let end = best.map_or(high, |(t, _)| t);
        doubted.extend(self.boxes.missed(origin, way, [low, end], GRAZE).iter().map(|&t| self.owner[t as usize]));
        doubted.sort_unstable();
        doubted.dedup();
        if low < end {
            let line = Segment { curve: Curve::Line { origin, direction: way }, start: low, end };
            for face in doubted {
                let mut hits = Vec::new();
                self.hits(face, &line, &mut hits)?;
                for hit in hits {
                    if hit.from > from && best.is_none_or(|(t, _)| hit.from < t) {
                        best = Some((hit.from, face));
                    }
                }
            }
        }
        Ok(best.map(|(t, face)| (t, self.spot_or_tip(face, origin + way * t))))
    }

    /// Adds what a curve has in common with one face.
    fn hits(&self, face: u32, line: &Segment, hits: &mut Vec<Hit>) -> Result<()> {
        if let Curve::Line { origin, direction } = line.curve
            && (direction.length() - 1.0).abs() < 1e-12
            && let Some(found) = self.line_on(face, origin, direction, [line.start, line.end])?
        {
            hits.extend(found.places.iter().map(|&(t, touches)| Hit { from: t, to: t, face, touches }));
            hits.extend(found.along.iter().map(|&(from, to)| Hit { from, to, face, touches: false }));
            return Ok(());
        }
        let area = self.trimmed.area(face);
        // The whole surface is searched and each place asked about on its own, because the search knows the borders of a
        // face only roughly. A way inside the surface is cut at the borders by the search itself.
        let whole = Area::whole(area.surface.clone());
        let mut common = curve_and_surface(line, &whole).map_err(Error::limit)?;
        if common.along.is_empty() {
            let mut own = Vec::with_capacity(common.places.len());
            for place in common.places {
                if self.holds_place(face, place.point)? {
                    own.push(place);
                }
            }
            common.places = own;
        } else {
            common = curve_and_surface(line, area).map_err(Error::limit)?;
        }
        for place in common.places {
            let t = if place.touches { place.t } else { self.polished(face, line, place.t) };
            hits.push(Hit { from: t, to: t, face, touches: place.touches });
        }
        hits.extend(common.along.iter().map(|&(from, to)| Hit { from, to, face, touches: false }));
        Ok(())
    }

    /// Where the ray meets the exact surface of a face, near a place on its facets. `None` where it runs along it.
    fn exact(&self, face: u32, origin: Vec3, way: Vec3, near: f64) -> Option<f64> {
        let ground = &self.grounds[face as usize];
        // A ball and a cone have places without a direction, where the walk fails.
        if let Some(roots) = roots(ground.surface, origin, way) {
            let away = |t: f64| (t - near).abs();
            let closest = roots.iter().map(|root| root.0).min_by(|a, b| away(*a).total_cmp(&away(*b)));
            return closest.filter(|t| away(*t) <= 1.0);
        }
        let mut t = near;
        for _ in 0..30 {
            let foot = ground.place(origin + way * t);
            let slope = ground.surface.normal(foot.u, foot.v)?.dot(way);
            let step = foot.distance / slope;
            // A facet belongs to a place close by. Far away the way has left what it stands for.
            if !step.is_finite() || (t - step - near).abs() > 1.0 {
                return None;
            }
            t -= step;
            if step.abs() <= 1e-12 * (1.0 + t.abs()) {
                return Some(t);
            }
        }
        // The last digits may go on trembling; a place on the surface is one all the same.
        (ground.place(origin + way * t).distance.abs() <= 1e-9 * (1.0 + t.abs())).then_some(t)
    }

    /// The part of a ray that can meet the body.
    fn reach(&self, origin: Vec3, way: Vec3, from: f64, to: f64) -> Option<(f64, f64)> {
        let box_ = self.bounds();
        let middle = (box_.middle() - origin).dot(way);
        let half = 0.5 * box_.size().length() + BEYOND;
        let (from, to) = (from.max(middle - half), to.min(middle + half));
        (from < to).then_some((from, to))
    }

    fn faces_of(&self, triangles: Vec<u32>) -> Vec<u32> {
        let mut faces: Vec<u32> = triangles.into_iter().map(|t| self.owner[t as usize]).collect();
        faces.sort_unstable();
        faces.dedup();
        faces
    }

    fn meets(&self, line: &Segment, faces: &[u32]) -> Result<Vec<Meet>> {
        let mut hits = Vec::new();
        for &face in faces {
            self.hits(face, line, &mut hits)?;
        }
        hits.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.face.cmp(&b.face)));
        // Places at one spot are one; so is whatever lies on a way inside of a face, and ways that go on into each other.
        let speed = |t: f64| line.curve.derivatives(t)[1].length().max(1e-300);
        let mut groups: Vec<(f64, f64, Vec<Hit>)> = Vec::new();
        for hit in hits {
            match groups.last_mut() {
                Some((_, to, own)) if (hit.from - *to) * speed(*to) <= ONE => {
                    *to = to.max(hit.to);
                    own.push(hit);
                }
                _ => groups.push((hit.from, hit.to, vec![hit])),
            }
        }
        let inside = self.insides(line, &groups)?;
        let mut meets = Vec::with_capacity(groups.len());
        for (at, (from, to, hits)) in groups.into_iter().enumerate() {
            let long = (to - from) * speed(from) > 2.0 * ONE;
            // One place through one face is known best, whatever its neighbours add.
            let t = if long || hits.len() > 1 { from } else { hits[0].from };
            let point = line.curve.point(t);
            let passes = if !self.body.solid {
                if hits.iter().all(|hit| hit.touches) || long { Passes::Touches } else { Passes::Through }
            } else {
                match (inside[at], inside[at + 1]) {
                    (Some(false), Some(true)) => Passes::In,
                    (Some(true), Some(false)) => Passes::Out,
                    (Some(_), Some(_)) => Passes::Touches,
                    _ => return Err(unknown(point)),
                }
            };
            if self.body.solid && hits.len() == 1 && !long && !hits[0].touches {
                self.agree(line, &hits[0], passes)?;
            }
            let mut faces: Vec<Spot> = Vec::with_capacity(hits.len());
            // Those in which it runs come first.
            let (ways, places): (Vec<&Hit>, Vec<&Hit>) = hits.iter().partition(|hit| hit.to > hit.from);
            for hit in ways.into_iter().chain(places) {
                if faces.iter().all(|spot| spot.face != hit.face) {
                    faces.push(self.spot_or_tip(hit.face, line.curve.point(hit.from)));
                }
            }
            meets.push(Meet { t, until: long.then_some(to), point, faces, passes });
        }
        Ok(meets)
    }

    fn spot_or_tip(&self, face: u32, p: Vec3) -> Spot {
        let ground = &self.grounds[face as usize];
        let foot = ground.nearest(p);
        let normal = ground.out(foot.u, foot.v).unwrap_or(Vec3::ZERO);
        Spot { face, u: foot.u, v: foot.v, point: ground.surface.point(foot.u, foot.v), normal, area: 0.0 }
    }

    /// The same place with all its digits.
    fn polished(&self, face: u32, line: &Segment, t: f64) -> f64 {
        let ground = &self.grounds[face as usize];
        let mut best = (f64::INFINITY, t);
        let mut now = t;
        for _ in 0..4 {
            let [point, along, _] = line.curve.derivatives(now);
            let foot = ground.nearest(point);
            if foot.distance.abs() < best.0 {
                best = (foot.distance.abs(), now);
            }
            let slope = ground.surface.normal(foot.u, foot.v).map_or(0.0, |normal| normal.dot(along));
            if slope.abs() < LEVEL * along.length() || foot.distance == 0.0 {
                break;
            }
            now -= foot.distance / slope;
        }
        best.1
    }

    /// Whether the line is inside the solid before the first group, between each two and after the last one.
    fn insides(&self, line: &Segment, groups: &[(f64, f64, Vec<Hit>)]) -> Result<Vec<Option<bool>>> {
        if !self.body.solid {
            return Ok(vec![None; groups.len() + 1]);
        }
        let ends = [line.start].into_iter().chain(groups.iter().map(|group| group.1));
        let starts = groups.iter().map(|group| group.0).chain([line.end]);
        let mut inside = Vec::with_capacity(groups.len() + 1);
        for (from, to) in ends.zip(starts) {
            let mut found = None;
            // In the middle first; where that lies too close to a face at a small angle, beside it.
            for part in [0.5, 0.35, 0.65, 0.2, 0.8] {
                match exact_place(&self.thing(), line.curve.point(from + (to - from) * part), 0.0)? {
                    Some(Place::On) | None => {}
                    Some(place) => {
                        found = Some(place == Place::Inside);
                        break;
                    }
                }
            }
            inside.push(found);
        }
        // A line that begins or ends on the skin has nothing before or after it: there the normal says where it is.
        let last = groups.len();
        for (end, group) in [(0, groups.first()), (last, groups.last())] {
            let Some((_, _, hits)) = group.filter(|_| inside[end].is_none()) else { continue };
            let slope = |hit: &Hit| {
                let spot = self.spot_or_tip(hit.face, line.curve.point(hit.from));
                line.curve.tangent(hit.from).map_or(0.0, |along| along.dot(spot.normal))
            };
            let slopes: Vec<f64> = hits.iter().map(slope).collect();
            let goes_in = slopes.iter().all(|slope| *slope < -LEVEL);
            let comes_out = slopes.iter().all(|slope| *slope > LEVEL);
            if goes_in || comes_out {
                inside[end] = Some(if end == 0 { comes_out } else { goes_in });
            }
        }
        Ok(inside)
    }

    /// The normal of a face has to say the same as the places before and behind it. When not, something was missed.
    fn agree(&self, line: &Segment, hit: &Hit, passes: Passes) -> Result<()> {
        let point = line.curve.point(hit.from);
        let spot = self.spot_or_tip(hit.face, point);
        let slope = line.curve.tangent(hit.from).map_or(0.0, |along| along.dot(spot.normal));
        let fits = match passes {
            Passes::In => slope < LEVEL,
            Passes::Out => slope > -LEVEL,
            _ => slope.abs() < 1e-3 || spot.normal == Vec3::ZERO,
        };
        if fits { Ok(()) } else { Err(unknown(point)) }
    }
}

fn unknown(p: Vec3) -> Error {
    Error::limit(format!("whether the ray is inside the body cannot be told near ({:.4}, {:.4}, {:.4})", p.x, p.y, p.z))
}

fn direction(origin: Vec3, way: Vec3) -> Result<Vec3> {
    if !origin.is_finite() {
        return Err(Error::argument("a ray must begin at a point with finite coordinates"));
    }
    way.unit().ok_or_else(|| Error::argument("a ray needs a direction"))
}
