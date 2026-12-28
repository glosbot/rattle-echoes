// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact curve of an edge, read from its points in the mesh.
//!
//! The points of an edge between two surfaces are moved onto both, and so are the middles between them. Then a line,
//! circle or ellipse that runs through all of them within `SAME` is the edge; whatever else it is becomes a spline.
//! Where the surfaces only touch (along a fillet), nothing can be moved, and the curve comes from `Shapes::borders` or
//! from the axes of the surfaces.

use super::SAME;
use super::facet::FAR;
use super::ground::Ground;
use super::guess::{circle, circles, ellipse, ellipses, line};
use super::order::{Stand, filled, finer, put_in_order, turn};
use super::settle::{FLAT, settle};
use super::smooth::spline;
use super::stored::meeting;
use geom::{Curve, Frame, Segment, Spline, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far a mesh point may lie from its edge where it could not be moved onto it.
const LOOSE: f64 = 0.005;
/// Where an edge turns more than this at one point, it is two edges. Facets turn by less than 0.3.
const KINK: f64 = 0.5;
/// So far to both sides of a point the direction of a curve tells whether it has a corner there. Beside the tip of a
/// surface it tells how the curve comes out of the tip.
const BESIDE: f64 = 1e-4;

pub(super) struct Traced {
    /// The number of the point at which it begins.
    pub from: usize,
    /// It runs around and has no corner.
    pub ring: bool,
    pub segment: Segment,
    pub length: f64,
    /// Places on the curve: one for every mesh point along it and one between each two.
    pub places: Vec<Vec3>,
}

/// The edges along `points`, one after the other; more than one only where the line has a kink. A line that runs around
/// ends with the point it begins with and has no `ends`; otherwise these are the exact corners.
///
/// It is refused where an edge lies on a stored curve that is closed and its points leave open which part of it it is.
pub(super) fn trace(
    points: &[Vec3],
    ends: Option<[Vec3; 2]>,
    surfaces: &[&Ground],
    borders: &[&Segment],
) -> Result<Vec<Traced>> {
    let stored = borders;
    let borders: &[&Curve] = &stored.iter().map(|border| &border.curve).collect::<Vec<_>>();
    let mut run = Run::new(points, ends, surfaces);
    let whole = |ring: bool, (segment, places, length): (Segment, Vec<Vec3>, f64)| {
        vec![Traced { from: 0, ring, length, segment, places }]
    };
    let ring = ends.is_none();
    let joints = if surfaces.len() == 1 { joints(points, ring, stored) } else { Vec::new() };
    // Where stored curves meet, one of them is the whole line only when it reaches over all of it by itself. An arc whose
    // ends a short straight side joins has all points of the mesh on it, too.
    let one = |border: &&Segment| {
        let closed = (border.start_point() - border.end_point()).length() <= SAME;
        let holds = |p: &Vec3| (border.curve.point(border.nearest(*p)) - *p).length() <= SAME;
        (closed || !ring) && run.samples.iter().all(holds)
    };
    if (joints.is_empty() || stored.iter().any(one))
        && let Some(found) = run.known(&run.samples, ends, borders, SAME)?
    {
        return Ok(whole(ring, measured(found)));
    }
    let mut kinks = run.kinks(ring);
    if !joints.is_empty() {
        kinks.extend(joints);
        kinks.sort_unstable();
        kinks.dedup();
    }
    // Two parts of one surface have as little to say about the line between them as one face about its free border
    let alike = surfaces.windows(2).all(|pair| pair[0].surface == pair[1].surface);
    if surfaces.len() > 1 && alike && borders.len() > 1 {
        kinks.extend(run.changes(ring, borders));
        kinks.sort_unstable();
        kinks.dedup();
    }
    if alike {
        // At a bend the points of the mesh lie up to its tolerance beside the exact corner
        for &kink in &kinks {
            let at = kink * run.stride;
            let place = run.samples[at];
            let near = borders.iter().copied().filter(|c| (c.point(c.nearest(place)) - place).length() <= FAR);
            if let Some(exact) = meeting(&near.collect::<Vec<_>>(), &[], place) {
                run.samples[at] = exact;
                if ring && at == 0 {
                    let last = run.samples.len() - 1;
                    run.samples[last] = exact;
                }
            }
        }
    }
    if kinks.is_empty() {
        return Ok(whole(ring, run.any(&run.samples, &run.ways, ends, borders)?));
    }
    // A ring begins at its first kink.
    let steps = points.len() - 1;
    let (mut samples, mut ways, first) = (run.samples.clone(), run.ways.clone(), if ring { kinks[0] } else { 0 });
    if ring {
        for row in [&mut samples, &mut ways] {
            row.pop();
            row.rotate_left(first * run.stride);
            row.push(row[0]);
        }
    }
    let mut stops: Vec<usize> = kinks.iter().map(|kink| kink - first).collect();
    if !ring {
        stops.insert(0, 0);
    }
    stops.push(steps);
    let mut found = Vec::new();
    for stop in stops.windows(2) {
        let [part, ways] = [&samples, &ways].map(|row| &row[stop[0] * run.stride..=stop[1] * run.stride]);
        let own = [part[0], part[part.len() - 1]];
        let (segment, places, length) = match run.known(part, Some(own), borders, SAME)? {
            Some(known) => measured(known),
            None => run.any(part, ways, Some(own), borders)?,
        };
        found.push(Traced { from: (first + stop[0]) % steps, ring: false, segment, length, places });
    }
    Ok(found)
}

/// Where one stored curve goes on into another without a kink, as numbers of points: a side of a sheet into its round
/// corner. No surface tells that there are two.
fn joints(points: &[Vec3], ring: bool, stored: &[&Segment]) -> Vec<usize> {
    let steps = points.len() - 1;
    let ends: Vec<[Vec3; 2]> = stored.iter().map(|border| [border.start_point(), border.end_point()]).collect();
    let near = |a: Vec3, b: Vec3| (a - b).length() <= SAME;
    // Two pieces of one circle are no joint
    let on = |a: &Segment, b: &Segment| {
        [0.25, 0.5, 0.75].into_iter().all(|part| {
            let p = a.curve.point(a.start + (a.end - a.start) * part);
            near(b.curve.point(b.curve.nearest(p)), p)
        })
    };
    let one = |a: usize, b: usize| a == b || (on(stored[a], stored[b]) && on(stored[b], stored[a]));
    (if ring { 0 } else { 1 }..steps)
        .filter(|&i| {
            let here = points[i];
            // The stored curves that end here and lead to a neighbour of the point
            let to = |p: Vec3| {
                let leads = |k: &usize| {
                    ends[*k].iter().any(|end| near(*end, here))
                        && !near(ends[*k][0], ends[*k][1])
                        && (stored[*k].curve.point(stored[*k].nearest(p)) - p).length() <= LOOSE
                };
                (0..stored.len()).filter(leads).collect::<Vec<_>>()
            };
            let (before, after) = (to(points[(i + steps - 1) % steps]), to(points[i + 1]));
            before.iter().any(|a| after.iter().any(|b| !one(*a, *b)))
        })
        .collect()
}

struct Run<'a> {
    surfaces: &'a [&'a Ground<'a>],
    /// Places on the edge. Two per mesh point when the middles between them are known, otherwise one.
    samples: Vec<Vec3>,
    /// The direction of the edge at each of them, zero where the surfaces do not tell it.
    ways: Vec<Vec3>,
    stride: usize,
}

/// A curve through the samples, the parameter of each, and the largest distance.
struct Fit {
    curve: Curve,
    at: Vec<f64>,
    off: f64,
    /// The samples lie on both parts into which their ends divide a closed curve.
    open: bool,
}

impl<'a> Run<'a> {
    fn new(points: &[Vec3], ends: Option<[Vec3; 2]>, surfaces: &'a [&'a Ground<'a>]) -> Run<'a> {
        // The exact corners are known, so the line begins and ends there.
        let last = points.len() - 1;
        let mut points = points.to_vec();
        if let Some([start, end]) = ends {
            (points[0], points[last]) = (start, end);
        }
        let settled = || {
            let on_both = |p: Vec3, reach: f64| {
                let found = settle(surfaces, p, reach).filter(|found| found.sine > FLAT);
                found.map(|found| Stand { place: found.point, way: found.way })
            };
            let (mut row, mut found) = (vec![points[0]], Vec::with_capacity(2 * points.len()));
            for (i, &p) in points.iter().enumerate() {
                if i > 0 {
                    let last = points[i - 1];
                    row.extend([(last + p) * 0.5, p]);
                    found.push(on_both((last + p) * 0.5, 0.3 * (p - last).length()));
                }
                let stand = if ends.is_none() || (i != 0 && i != last) {
                    on_both(p, 0.0)
                } else if surfaces.iter().any(|ground| shrinks(ground, p)) {
                    let next = if i == 0 { points[1] } else { points[last - 1] };
                    Some(Stand { place: p, way: out_of_tip(surfaces, p, next).unwrap_or(Vec3::ZERO) })
                } else {
                    // Equal bars that cross touch where their edges end. There the corner has to do.
                    on_both(p, 0.0).or(Some(Stand { place: p, way: Vec3::ZERO }))
                };
                found.push(stand);
                // Surfaces that only touch have hardly a place, and looking for all of them takes long
                if found[0].is_none() || found.iter().rev().take_while(|stand| stand.is_none()).count() > 3 {
                    return None;
                }
            }
            let mut samples = filled(surfaces, &row, &found)?;
            put_in_order(surfaces, &mut samples);
            Some(samples)
        };
        match if surfaces.len() == 2 { settled() } else { None } {
            Some(samples) => {
                let (samples, ways) = samples.into_iter().map(|stand| (stand.place, stand.way)).unzip();
                Run { surfaces, samples, ways, stride: 2 }
            }
            None => Run { surfaces, ways: vec![Vec3::ZERO; points.len()], samples: points, stride: 1 },
        }
    }

    /// The curve through the samples if it is a border of `Shapes`, a line, a circle or an ellipse.
    fn known(
        &self,
        samples: &[Vec3],
        ends: Option<[Vec3; 2]>,
        borders: &[&Curve],
        tolerance: f64,
    ) -> Result<Option<(Segment, Vec<Vec3>)>> {
        let ring = ends.is_none();
        // Among curves that are about as good as each other the first one counts.
        let best = |curves: &mut dyn Iterator<Item = Curve>, tolerance: f64| {
            let fits = curves.filter_map(|curve| self.fit(curve, samples, ring, tolerance));
            fits.reduce(|best, fit| if fit.off + 0.1 * tolerance < best.off { fit } else { best })
        };
        // A stored border is the truth, even where the mesh points lie a little beside it.
        let near = if self.stride == 1 { LOOSE } else { SAME };
        // Any curve goes through two points, so between only two a stored one has to stay beside the step as well
        let stored = |tolerance: f64| {
            let beside = |fit: Fit| {
                let single = self.stride == 1 && !fit.open && fit.at.len() == 2;
                let off = if single { beside(&fit.curve, fit.at[0], fit.at[1]) } else { 0.0 };
                Some(Fit { off: fit.off.max(off), ..fit }).filter(|fit| fit.off <= tolerance)
            };
            let fits = borders.iter().filter_map(|curve| self.fit((*curve).clone(), samples, ring, tolerance));
            fits.filter_map(beside).reduce(|best, fit| if fit.off + 0.1 * tolerance < best.off { fit } else { best })
        };
        let found = stored(SAME)
            .or_else(|| stored(near))
            .or_else(|| {
                // What the surfaces say is exact; what follows from the samples alone is as good as these.
                let round = circles(self.surfaces, samples).into_iter().chain(ellipses(self.surfaces, samples));
                best(&mut { round }, tolerance)
            })
            .or_else(|| {
                // Planes, cylinders and cones have no other circles than those. What looks like one is a short piece of
                // another curve.
                let simple = |ground: &&Ground| {
                    matches!(ground.surface, Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. })
                };
                let round = if self.stride == 1 || !self.surfaces.iter().all(simple) {
                    [circle(samples, ring), if ring && tolerance <= SAME { ellipse(samples) } else { None }]
                } else {
                    [None, None]
                };
                best(&mut line(samples).into_iter().chain(round.into_iter().flatten()), tolerance)
            });
        found.map(|fit| fit.finish(ends, self.stride)).transpose()
    }

    /// The curve through the samples in any case, with its places and its length.
    fn any(
        &self,
        samples: &[Vec3],
        ways: &[Vec3],
        ends: Option<[Vec3; 2]>,
        borders: &[&Curve],
    ) -> Result<(Segment, Vec<Vec3>, f64)> {
        let loose = self.stride == 1 && !self.exact(samples);
        let loose = if loose { self.known(samples, ends, borders, LOOSE)? } else { None };
        let more = if self.stride == 2 { finer(self.surfaces, samples, ways) } else { None };
        if let Some((more, ways)) = more {
            // The curve goes through all of them, and the chords between the samples do not tell its length any more
            let (segment, _) = spline(&more, &ways, self.stride);
            let Curve::Spline(curve) = &segment.curve else { return Err(Error::broken("places that are all one")) };
            let length = curve.length(segment.start, segment.end);
            return Ok((segment, samples.to_vec(), length));
        }
        Ok(measured(loose.unwrap_or_else(|| spline(samples, ways, self.stride))))
    }

    /// Whether the samples of a free border lie on their curved surface. Points that a cut has left on facets do not.
    /// These do, so a circle that misses them is not their edge. On a plane the points tell nothing about it.
    fn exact(&self, samples: &[Vec3]) -> bool {
        let [ground] = self.surfaces else { return false };
        !matches!(ground.surface, Surface::Plane { .. })
            && samples.iter().all(|&p| ground.nearest(p).distance.abs() <= SAME)
    }

    fn fit(&self, curve: Curve, samples: &[Vec3], ring: bool, tolerance: f64) -> Option<Fit> {
        let period = curve.period();
        let mut at: Vec<f64> = Vec::with_capacity(samples.len());
        let mut off: f64 = 0.0;
        for &p in samples {
            let mut t = curve.nearest(p);
            if let (Some(_), Some(&last)) = (period, at.last()) {
                t = angle_near(t, last);
                // The corners of a square lie on a circle, too. Without places between them, only points close
                // together tell a curve.
                if self.stride == 1 && (t - last).abs() > KINK {
                    return None;
                }
            }
            off = off.max((curve.point(t) - p).length());
            if off > tolerance {
                return None;
            }
            at.push(t);
        }
        let sweep = (at[at.len() - 1] - at[0]).abs();
        let whole = match period {
            Some(period) if ring => (sweep - period).abs() < 0.1,
            Some(period) => sweep < period + 0.1,
            None => !ring || comes_back(&curve).is_some(),
        };
        if !whole {
            return None;
        }
        let open = if let Some(length) = comes_back(&curve) { on_both_parts(&mut at, length)? } else { false };
        Some(Fit { curve, at, off, open })
    }

    /// Where a line passes from one stored curve to another, as numbers of mesh points. Faces on several surfaces have a
    /// corner at such a place, but a free border and the edge between two parts of one surface can go on smoothly.
    fn changes(&self, ring: bool, borders: &[&Curve]) -> Vec<usize> {
        let off = |curve: &Curve, p: Vec3| (curve.point(curve.nearest(p)) - p).length();
        let best = |pair: &[Vec3]| {
            let far: Vec<f64> = borders.iter().map(|curve| off(curve, pair[0]).max(off(curve, pair[1]))).collect();
            let near = far.iter().copied().fold(LOOSE, f64::min);
            // The same curve can be stored several times
            far.iter().position(|&far| far <= near + 0.1 * SAME)
        };
        let points: Vec<Vec3> = self.samples.iter().copied().step_by(self.stride).collect();
        let own: Vec<Option<usize>> = points.windows(2).map(best).collect();
        let first = if ring { 0 } else { 1 };
        (first..own.len()).filter(|&i| own[i] != own[(i + own.len() - 1) % own.len()]).collect()
    }

    /// Where the line turns sharply, as numbers of mesh points.
    fn kinks(&self, ring: bool) -> Vec<usize> {
        let steps = (self.samples.len() - 1) / self.stride;
        let point = |i: usize| self.samples[i % steps * self.stride];
        let last = self.samples[self.samples.len() - 1];
        let mut kinks: Vec<usize> = Vec::new();
        for i in if ring { 0 } else { 1 }..steps {
            let here = point(i);
            // The direction of a tiny step is nothing but rounding.
            let far = |p: &Vec3| (*p - here).length() > SAME;
            let (before, after) = if ring {
                ((1..steps).map(|k| point(i + steps - k)).find(far), (1..steps).map(|k| point(i + k)).find(far))
            } else {
                ((0..i).rev().map(point).find(far), (i + 1..steps).map(point).chain([last]).find(far))
            };
            let (Some(before), Some(after)) = (before, after) else { continue };
            let (a, b) = (here - before, after - here);
            let again = kinks.last().is_some_and(|&kink| !far(&point(kink)));
            if turn(a, b) > KINK && !again && !self.is_smooth(here, [before, after]) {
                kinks.push(i);
            }
        }
        // The last point of a ring can be the first one once more.
        if ring && kinks.len() > 1 && (point(kinks[0]) - point(kinks[kinks.len() - 1])).length() <= SAME {
            kinks.pop();
        }
        kinks
    }

    /// Whether the surfaces cross in a curve without a corner there. Then a sharp turn is a tight one of this curve.
    fn is_smooth(&self, here: Vec3, beside: [Vec3; 2]) -> bool {
        if self.stride == 1 {
            return false;
        }
        let way = |p: Vec3| {
            let near = here + (p - here) * (BESIDE / (p - here).length()).min(1.0);
            settle(self.surfaces, near, BESIDE).filter(|found| found.sine > FLAT).map(|found| found.way)
        };
        matches!(beside.map(way), [Some(a), Some(b)] if turn(a, b) < KINK)
    }
}

impl Fit {
    /// The piece of the curve from the first sample to the last. Circles and ellipses turn counter-clockwise around
    /// their z axis, a circle from its x axis on, a line from its origin.
    fn finish(self, ends: Option<[Vec3; 2]>, stride: usize) -> Result<(Segment, Vec<Vec3>)> {
        let Fit { mut curve, mut at, open, .. } = self;
        let last = at.len() - 1;
        if open {
            let Vec3 { x, y, z } = curve.point(at[0]);
            let text = "an edge of a closed curve whose points do not tell which part of the curve it is";
            return Err(Error::missing(&format!("{text}, at {x:.3} {y:.3} {z:.3},"), "body"));
        }
        let period = comes_back(&curve).or(curve.period());
        if let Some(ends) = ends {
            for (i, end) in [0, last].into_iter().zip(ends) {
                let t = curve.nearest(end);
                at[i] = period.map_or(t, |period| near(t, at[i], period));
            }
        }
        if let Curve::Spline(spline) = &curve
            && let Some(longer) = beyond_its_end(spline, &mut at)
        {
            curve = Curve::Spline(Arc::new(longer));
        }
        let mut places = Vec::with_capacity(2 * last / stride + 1);
        for i in 0..=last {
            if i > 0 && stride == 1 {
                places.push(curve.point((at[i - 1] + at[i]) / 2.0));
            }
            places.push(curve.point(at[i]));
        }
        let (start, end) = (at[0], at[last]);
        let sweep = if ends.is_none() { TAU.copysign(end - start) } else { end - start };
        let turned = |frame: Frame| if sweep < 0.0 { Frame { y: -frame.y, z: -frame.z, ..frame } } else { frame };
        let segment = match curve {
            Curve::Line { direction, .. } => {
                let direction = if sweep < 0.0 { -direction } else { direction };
                Segment { curve: Curve::Line { origin: places[0], direction }, start: 0.0, end: sweep.abs() }
            }
            Curve::Circle { frame, radius } => {
                let begin = places[0] - frame.origin;
                let frame = Frame::new(frame.origin, frame.z, begin).unwrap_or(frame);
                Segment { curve: Curve::Circle { frame: turned(frame), radius }, start: 0.0, end: sweep.abs() }
            }
            Curve::Ellipse { frame, major, minor } => {
                let start = if sweep < 0.0 { -start } else { start };
                let curve = Curve::Ellipse { frame: turned(frame), major, minor };
                Segment { curve, start, end: start + sweep.abs() }
            }
            curve => Segment { curve, start, end },
        };
        Ok((segment, places))
    }
}

/// Whether a surface shrinks to a point here: at the tip of a cone, or where a side of a spline surface has no length.
fn shrinks(ground: &Ground, p: Vec3) -> bool {
    let foot = ground.nearest(p);
    match ground.surface {
        Surface::Cone { radius, half_angle, .. } => (radius + foot.v * half_angle.tan()).abs() <= SAME,
        Surface::Spline(spline) => {
            let along = spline.derivatives(foot.u, foot.v);
            let long = |way: Vec3, (first, last): (f64, f64)| way.length() * (last - first);
            long(along.u, spline.domain_u()).min(long(along.v, spline.domain_v())) <= SAME
        }
        _ => false,
    }
}

/// The direction of an edge in such a tip: along the edge, or against it as everywhere on its way to the next point. The
/// tip itself does not tell it: all lines of the surface end there, each with a normal of its own, and with which of them
/// the surface answers is chance.
fn out_of_tip(surfaces: &[&Ground], tip: Vec3, next: Vec3) -> Option<Vec3> {
    let step = next - tip;
    let near = BESIDE.min(0.1 * step.length());
    let way = |far: f64| {
        let found = settle(surfaces, tip + step * (far / step.length()), far);
        found.filter(|found| found.sine > FLAT).map(|found| found.way)
    };
    // On so short a way it changes evenly
    (way(near)? * 2.0 - way(2.0 * near)?).unit()
}

/// How far a curve lies beside the one straight step of the mesh between two places on it. A straight side has only its
/// two ends in the mesh. A bent one with the same ends goes through both of them, but leaves the way between. A point
/// between the ends tells the two apart, so this is asked only where there is none.
fn beside(curve: &Curve, start: f64, end: f64) -> f64 {
    let [a, middle, b] = [start, (start + end) / 2.0, end].map(|t| curve.point(t));
    let foot = (b - a).unit().map_or(a, |way| a + way * (middle - a).dot(way).clamp(0.0, (b - a).length()));
    (middle - foot).length()
}

/// How far the parameters of a closed spline reach. Unlike the angle of a circle, they do not go on behind its end.
fn comes_back(curve: &Curve) -> Option<f64> {
    let Curve::Spline(spline) = curve else { return None };
    let (first, last) = spline.domain();
    spline.is_closed().then_some(last - first)
}

/// The same place on a curve that comes back to itself, moved by whole periods to at most half a one from `other`.
fn near(t: f64, other: f64, period: f64) -> f64 {
    t - ((t - other) / period).round() * period
}

/// The ends of an edge divide a closed curve into two parts. The edge is the one on which its points follow each other
/// from end to end; the parameters `at` along it then only rise or only fall, even over the place where the curve begins.
/// `None` when that is neither part, and true when it is both, as without a point between the ends.
fn on_both_parts(at: &mut [f64], period: f64) -> Option<bool> {
    // So much of it is only rounding, in either direction
    let nothing = 1e-6 * period;
    let steps: Vec<f64> = at.windows(2).map(|t| (t[1] - t[0] + nothing).rem_euclid(period) - nothing).collect();
    let falling = |step: f64| if step.abs() <= nothing { step } else { step - period };
    let up: f64 = steps.iter().sum();
    let down: f64 = steps.iter().map(|&step| falling(step)).sum();
    let [rises, falls] = [up, -down].map(|way| way <= period + nothing);
    for i in 1..at.len() {
        at[i] = at[i - 1] + if rises { steps[i - 1] } else { falling(steps[i - 1]) };
    }
    (rises || falls).then_some(rises && falls)
}

/// An edge can run over the place where a closed spline begins. The parameters `at` along it then lead out of the domain.
/// They are moved so that the lowest one is inside; where the highest one still is not, the answer is the same spline from
/// the lowest to the highest one.
fn beyond_its_end(spline: &Spline, at: &mut [f64]) -> Option<Spline> {
    let (first, last) = spline.domain();
    let period = last - first;
    let nothing = 1e-8 * period;
    let lowest = at.iter().copied().fold(f64::INFINITY, f64::min);
    let turns = ((lowest - first + nothing) / period).floor() * period;
    at.iter_mut().for_each(|t| *t = (*t - turns).max(first));
    let low = (lowest - turns).max(first);
    let high = at.iter().copied().fold(low, f64::max);
    if high <= last + nothing {
        at.iter_mut().for_each(|t| *t = t.min(last));
        return None;
    }
    let mut longer = spline.piece(low, last);
    let rest = spline.piece(first, (high - period).min(last));
    longer.knots.pop();
    longer.knots.extend(rest.knots[spline.degree + 1..].iter().map(|knot| knot + period));
    longer.points.extend(&rest.points[1..]);
    if let (Some(&end), Some(&start)) = (longer.weights.last(), rest.weights.first()) {
        longer.weights.extend(rest.weights[1..].iter().map(|weight| weight * end / start));
    }
    Some(longer)
}

/// With the length, which the places tell where the curve does not.
fn measured((segment, places): (Segment, Vec<Vec3>)) -> (Segment, Vec<Vec3>, f64) {
    let length = length(&segment, &places);
    (segment, places, length)
}

fn length(segment: &Segment, places: &[Vec3]) -> f64 {
    match &segment.curve {
        Curve::Line { .. } => segment.end - segment.start,
        Curve::Circle { radius, .. } => radius * (segment.end - segment.start),
        // Chords over whole and half steps; together they leave an error in the fourth power of the step only.
        _ => places
            .windows(3)
            .step_by(2)
            .map(|p| (4.0 * ((p[1] - p[0]).length() + (p[2] - p[1]).length()) - (p[2] - p[0]).length()) / 3.0)
            .sum(),
    }
}

#[cfg(test)]
mod tests;
