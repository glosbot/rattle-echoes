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
use super::guess::{circle, circles, ellipse, ellipses, line, own_lines, touching};
use super::order::{Stand, filled, finer, put_in_order};
use super::settle::{FLAT, amid, settle};
use super::smooth::spline;
use super::stored::meeting_near;
use geom::{Curve, DISTANCE, Frame, Segment, Spline, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far a mesh point may lie from its edge where it could not be moved onto it.
const LOOSE: f64 = 0.005;
/// So far from its faces an edge may lie that only its points tell: half of the 0.001 mm that is promised.
pub(super) const BARELY: f64 = 0.0005;
/// Where an edge turns more than this at one point, it is two edges. Facets turn by less than 0.3.
const KINK: f64 = 0.5;
/// A smaller turn is a corner, too, where the steps beside it are too long for a curve: the turn times the shorter step,
/// in mm. The chords of a curve lie within `DISTANCE` of it, so on a curve this is 8 times `DISTANCE` at most.
const COARSE: f64 = 80.0 * DISTANCE;
/// A circle through points whose chords lie further beside it, in mm, is none: the points are the corners of a polygon.
const ROUND: f64 = COARSE / 8.0;
/// A curve that was only guessed from the points is not the edge where it leaves a chord by more than this, in mm.
const SWING: f64 = 3.0 * DISTANCE;
/// Some curve goes through any three points. Two steps are a bent edge only where it leaves them by no more than this, in
/// mm: a mesh follows its edges within `DISTANCE`.
const FEW: f64 = 1.5 * DISTANCE;
/// Of the two ends of a step only one is a corner where the line turns so many times as much there. Along a round corner
/// it turns twice as much as at its end.
const MUCH: f64 = 3.0;
/// So far to both sides of a point the direction of a curve tells whether it has a corner there. Beside the tip of a
/// surface it tells how the curve comes out of the tip.
const BESIDE: f64 = 1e-4;

/// A curve, places on it as in `Traced`, and its length.
type Measured = (Segment, Vec<Vec3>, f64);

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
    if let Some((segment, places)) = held(points, ends, surfaces, borders)? {
        let length = length(&segment, &places);
        return Ok(vec![Traced { from: 0, ring: ends.is_none(), length, segment, places }]);
    }
    let mut run = Run::new(points, ends, surfaces);
    let whole =
        |ring: bool, (segment, places, length): Measured| vec![Traced { from: 0, ring, length, segment, places }];
    let ring = ends.is_none();
    let joints = if surfaces.len() == 1 || stored.len() > 1 { joints(points, ring, stored) } else { Vec::new() };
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
    kinks.retain(|&kink| !stored.iter().any(|border| run.goes_through(kink, ring, border)));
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
    // Along a spline surface one curve can be a line here and an arc there; it is one all the same
    if let [ground] = surfaces
        && matches!(ground.surface, Surface::Plane { .. })
    {
        kinks = run.chains(ring, kinks, borders)?;
    }
    if alike {
        // At a bend the points of the mesh lie up to its tolerance beside the exact corner
        let points: Vec<Vec3> = run.samples.iter().step_by(run.stride).copied().collect();
        for &kink in &kinks {
            let at = kink * run.stride;
            let place = points[kink];
            let before = kink.checked_sub(1).or_else(|| ring.then(|| points.len() - 2));
            let next: Vec<Vec3> =
                [before, Some(kink + 1)].iter().flatten().filter_map(|i| points.get(*i)).copied().collect();
            let near = borders.iter().copied().filter(|c| (c.point(c.nearest(place)) - place).length() <= FAR);
            if let Some(exact) = meeting_near(&near.collect::<Vec<_>>(), &[], place, &next) {
                run.samples[at] = exact;
                if ring && at == 0 {
                    let last = run.samples.len() - 1;
                    run.samples[last] = exact;
                }
            }
        }
    } else {
        // Such a place becomes a corner, which lies on all surfaces
        for &kink in &kinks {
            let at = kink * run.stride;
            if let Some(exact) = settle(surfaces, run.samples[at], 0.0) {
                run.samples[at] = exact.point;
                if ring && at == 0 {
                    let last = run.samples.len() - 1;
                    run.samples[last] = exact.point;
                }
            }
        }
    }
    // A curve that was only guessed leaves a step beside a corner that turns too little for a kink, or a straight side
    // that runs smoothly into a round one. The ends of such a step are new corners, and at last each step is a line.
    loop {
        let (found, straight) = run.divided(&kinks, ends, borders)?;
        let new: Vec<usize> = straight.into_iter().flat_map(|step| run.corners_of(step, ring, &kinks)).collect();
        if new.is_empty() {
            return Ok(found);
        }
        kinks.extend(new);
        kinks.sort_unstable();
        kinks.dedup();
    }
}

/// The stored curve that is the whole edge between two surfaces: it goes through all points of the mesh, and its places
/// between them lie on both surfaces. Then nothing has to be moved, which takes long on two spline surfaces.
fn held(
    points: &[Vec3],
    ends: Option<[Vec3; 2]>,
    surfaces: &[&Ground],
    borders: &[&Curve],
) -> Result<Option<(Segment, Vec<Vec3>)>> {
    // Too few points do not tell a curve, and between simple surfaces the settled points are had at once
    let free = |ground: &&Ground| matches!(ground.surface, Surface::Spline(_));
    if surfaces.len() != 2 || points.len() < 5 || !surfaces.iter().any(free) {
        return Ok(None);
    }
    let mut samples = points.to_vec();
    if let Some([start, end]) = ends {
        let last = samples.len() - 1;
        (samples[0], samples[last]) = (start, end);
    }
    let run = Run { surfaces, ways: Vec::new(), samples: Vec::new(), stride: 1 };
    for curve in borders {
        let Some(fit) = run.fit((*curve).clone(), &samples, ends.is_none(), SAME).filter(|fit| !fit.open) else {
            continue;
        };
        let around = match curve {
            Curve::Spline(spline) if spline.is_closed() => Some(spline.domain()),
            _ => None,
        };
        let on_both = |t: &[f64]| {
            // The parameters can lead over the end of a closed spline
            let t = (t[0] + t[1]) / 2.0;
            let inside = |(first, last): (f64, f64)| first + (t - first).rem_euclid(last - first);
            let p = curve.point(around.map_or(t, inside));
            surfaces.iter().all(|ground| ground.nearest(p).distance.abs() <= SAME)
        };
        if fit.at.windows(2).all(on_both) {
            return fit.finish(ends, 1).map(Some);
        }
    }
    Ok(None)
}

/// Where one stored curve goes on into another without a kink, as numbers of points: a side of a sheet into its round
/// corner. No surface tells that there are two. Between two faces it is the border of a free surface that has taken the
/// place of several faces: it follows a row of edges, with small bends or none between them.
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
            // Surfaces that touch all along the line have hardly a place, and looking for all of them takes long. Where
            // they touch at its ends only, its inner part has places enough to follow it from there.
            let places = [1, 2, 3].map(|part| points[(part * last / 4).max(1).min(last)]);
            if last > 4 && places.iter().filter(|&&p| on_both(p, 0.0).is_some()).count() < 2 {
                return None;
            }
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
                if found[0].is_none() || last <= 4 && found.iter().rev().take_while(|stand| stand.is_none()).count() > 3
                {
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
            None => {
                let samples: Vec<Vec3> = if let Some(circle) = touching(surfaces).filter(|_| ends.is_some()) {
                    // Points beside it are on both surfaces, too, as far as that can be told. The corners at its ends lie
                    // on it. A whole circle has none, and there the mesh counts where no border is stored
                    points.iter().map(|&p| circle.point(circle.nearest(p))).collect()
                } else if surfaces.len() == 2 {
                    points.iter().map(|&p| amid(surfaces, p).unwrap_or(p)).collect()
                } else {
                    points
                };
                Run { surfaces, ways: vec![Vec3::ZERO; samples.len()], samples, stride: 1 }
            }
        }
    }

    /// The edges between the kinks, and the steps between two mesh points that a guessed curve swings away from.
    fn divided(
        &self,
        kinks: &[usize],
        ends: Option<[Vec3; 2]>,
        borders: &[&Curve],
    ) -> Result<(Vec<Traced>, Vec<usize>)> {
        let ring = ends.is_none();
        if kinks.is_empty() {
            let ((segment, places, length), straight) = self.any(&self.samples, &self.ways, ends, borders)?;
            return Ok((vec![Traced { from: 0, ring, length, segment, places }], straight));
        }
        // A ring begins at its first kink.
        let steps = (self.samples.len() - 1) / self.stride;
        let (mut samples, mut ways) = (self.samples.clone(), self.ways.clone());
        let first = if ring { kinks[0] } else { 0 };
        if ring {
            for row in [&mut samples, &mut ways] {
                row.pop();
                row.rotate_left(first * self.stride);
                row.push(row[0]);
            }
        }
        let mut stops: Vec<usize> = kinks.iter().map(|kink| kink - first).collect();
        if !ring {
            stops.insert(0, 0);
        }
        stops.push(steps);
        let (mut found, mut straight) = (Vec::new(), Vec::new());
        for stop in stops.windows(2) {
            let [part, ways] = [&samples, &ways].map(|row| &row[stop[0] * self.stride..=stop[1] * self.stride]);
            let own = [part[0], part[part.len() - 1]];
            let mut ways = ways.to_vec();
            if self.stride == 2 {
                // On both sides of a kink the edge has a direction of its own, and the kink itself tells one of them at most
                let last = part.len() - 1;
                for (end, next, is_kink) in [(0, 1, ring || stop[0] > 0), (last, last - 1, ring || stop[1] < steps)] {
                    if is_kink {
                        ways[end] = out_of_tip(self.surfaces, part[end], part[next]).unwrap_or(Vec3::ZERO);
                    }
                }
            }
            let ((segment, places, length), swings) = match self.known(part, Some(own), borders, SAME)? {
                Some(known) => (measured(known), Vec::new()),
                None => self.any(part, &ways, Some(own), borders)?,
            };
            straight.extend(swings.into_iter().map(|step| first + stop[0] + step));
            found.push(Traced { from: (first + stop[0]) % steps, ring: false, segment, length, places });
        }
        Ok((found, straight))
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
            // A circle goes through any three points
            let fits = fits.filter(|fit| self.on_faces(fit, samples));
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
                let near = |fit: &Fit| fit.at.windows(2).all(|t| beside(&fit.curve, t[0], t[1]) < FEW);
                let bends = |fit: &Fit| self.stride == 2 || fit.at.len() != 3 || near(fit);
                best(&mut line(samples).into_iter().chain(round.into_iter().flatten()), tolerance).filter(bends)
            })
            .or_else(|| best(&mut self.across(samples).into_iter().flatten(), SAME));
        found.map(|fit| fit.finish(ends, self.stride)).transpose()
    }

    /// The curve through the samples in any case, with its places and its length, and the steps that it swings away from.
    fn any(
        &self,
        samples: &[Vec3],
        ways: &[Vec3],
        ends: Option<[Vec3; 2]>,
        borders: &[&Curve],
    ) -> Result<(Measured, Vec<usize>)> {
        let loose = self.stride == 1 && !self.exact(samples);
        let loose = if loose { self.known(samples, ends, borders, LOOSE)? } else { None };
        if loose.is_none()
            && let Some(fit) = self.own_line(samples, ends.is_none())
        {
            return Ok((measured(fit.finish(ends, self.stride)?), Vec::new()));
        }
        let more = if self.stride == 2 { finer(self.surfaces, samples, ways) } else { None };
        if let Some((more, ways)) = more {
            // The curve goes through all of them, and the chords between the samples do not tell its length any more
            let (segment, _) = spline(&more, &ways, self.stride, ends.is_none());
            let Curve::Spline(curve) = &segment.curve else { return Err(Error::broken("places that are all one")) };
            let length = curve.length(segment.start, segment.end);
            return Ok(((segment, samples.to_vec(), length), Vec::new()));
        }
        if let Some(loose) = loose {
            return Ok((measured(loose), Vec::new()));
        }
        let guess = measured(spline(samples, ways, self.stride, ends.is_none()));
        let places = if self.stride == 1 { guess.1.as_slice() } else { &[] };
        // A place of the mesh, one between, and the next one of the mesh
        let most = if samples.len() == 3 { FEW } else { SWING };
        let swings = |p: &[Vec3]| from_chord(p[1], p[0], p[2]) > most;
        let straight = places.windows(3).step_by(2).enumerate().filter(|(_, p)| swings(p)).map(|(step, _)| step);
        let straight: Vec<usize> = straight.collect();
        if straight.is_empty()
            && let Some(found) = self.denser(samples, ends.is_none())
        {
            return Ok((measured(found), straight));
        }
        Ok((guess, straight))
    }

    /// The two lines of a spline surface that go through the middle of its free border: along one of them runs a side
    /// that the surface has by itself. A long straight end of it is no edge of its own.
    fn across(&self, samples: &[Vec3]) -> [Option<Curve>; 2] {
        let [ground] = self.surfaces else { return [None, None] };
        let Surface::Spline(spline) = ground.surface else { return [None, None] };
        let foot = ground.nearest(samples[samples.len() / 2]);
        [spline.line_at_u(foot.u), spline.line_at_v(foot.v)].map(|line| Some(Curve::Spline(Arc::new(line))))
    }

    /// A line of a spline surface that is the edge: it goes through all samples, and between them it lies on all surfaces.
    fn own_line(&self, samples: &[Vec3], ring: bool) -> Option<Fit> {
        if samples.len() < 3 {
            return None;
        }
        let on_all = |fit: &Fit| {
            let between = fit.at.windows(2).flat_map(|t| [0.25, 0.75].map(|part| t[0] + (t[1] - t[0]) * part));
            // The last step of a ring can lead over the place where the curve begins
            let period = comes_back(&fit.curve);
            let inside = |t: f64| match (&fit.curve, period) {
                (Curve::Spline(spline), Some(period)) => spline.domain().0 + (t - spline.domain().0).rem_euclid(period),
                _ => t,
            };
            between
                .map(|t| fit.curve.point(inside(t)))
                .all(|p| self.surfaces.iter().all(|ground| ground.nearest(p).distance.abs() <= 2.0 * SAME))
        };
        let mut fits = own_lines(self.surfaces, samples).into_iter().filter_map(|c| self.fit(c, samples, ring, SAME));
        let mut fit = fits.find(|fit| !fit.open && on_all(fit))?;
        // An edge runs along its curve, so the curve of the surface is turned round where it runs the other way
        if let Curve::Spline(spline) = &fit.curve
            && fit.at[0] > fit.at[fit.at.len() - 1]
        {
            let (first, last) = spline.domain();
            fit.at.iter_mut().for_each(|t| *t = first + last - *t);
            fit.curve = Curve::Spline(Arc::new(spline.reversed()));
        }
        Some(fit)
    }

    /// The spline along two surfaces that nearly touch, with more places where one through the samples alone would leave
    /// them. `None` where it does not.
    fn denser(&self, samples: &[Vec3], ring: bool) -> Option<(Segment, Vec<Vec3>)> {
        if self.stride != 1 || self.surfaces.len() != 2 {
            return None;
        }
        let far = |p: Vec3| self.surfaces.iter().fold(0.0f64, |far, ground| far.max(ground.nearest(p).distance.abs()));
        let most = samples.iter().fold(BARELY, |most, &p| most.max(2.0 * far(p)));
        let through = |row: &[Vec3]| spline(row, &vec![Vec3::ZERO; row.len()], 1, ring);
        let mut row = samples.to_vec();
        for level in 0..4 {
            let (segment, places) = through(&row);
            if places.iter().all(|&p| far(p) <= most) {
                // One place for each sample and one between each two
                let step = 1 << level >> 1;
                return (level > 0).then(|| (segment, row.iter().copied().step_by(step).collect()));
            }
            let middles: Vec<Vec3> =
                row.windows(2).map(|ends| amid(self.surfaces, (ends[0] + ends[1]) * 0.5)).collect::<Option<_>>()?;
            row = row.iter().zip(middles).flat_map(|(&p, middle)| [p, middle]).chain(row.last().copied()).collect();
        }
        None
    }

    /// Whether the samples of a free border lie on their curved surface. Points that a cut has left on facets do not.
    /// These do, so a circle that misses them is not their edge. On a plane the points tell nothing about it.
    fn exact(&self, samples: &[Vec3]) -> bool {
        let [ground] = self.surfaces else { return false };
        !matches!(ground.surface, Surface::Plane { .. })
            && samples.iter().all(|&p| ground.nearest(p).distance.abs() <= SAME)
    }

    /// Whether a curve that passes the samples at some distance still lies on the two faces beside it, about as well as the
    /// samples do.
    fn on_faces(&self, fit: &Fit, samples: &[Vec3]) -> bool {
        if self.surfaces.len() != 2 {
            return true;
        }
        let far = |p: Vec3| self.surfaces.iter().fold(0.0f64, |far, ground| far.max(ground.nearest(p).distance.abs()));
        let most = samples.iter().fold(BARELY, |most, &p| most.max(2.0 * far(p)));
        let middles = fit.at.windows(2).map(|t| (t[0] + t[1]) / 2.0);
        fit.at.iter().copied().chain(middles).all(|t| far(fit.curve.point(t)) <= most)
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
                if self.stride == 1 && ((t - last).abs() > KINK || beside(&curve, last, t) > ROUND) {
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
    from_chord(middle, a, b)
}

/// How far a place lies from the straight line between two others.
fn from_chord(place: Vec3, a: Vec3, b: Vec3) -> f64 {
    let foot = (b - a).unit().map_or(a, |way| a + way * (place - a).dot(way).clamp(0.0, (b - a).length()));
    (place - foot).length()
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
    // A cut a hair beside a knot would leave a piece in which the points hold no direction any more
    let snap = |t: f64| spline.knots.iter().copied().find(|knot| (knot - t).abs() < 1e-10 * period).unwrap_or(t);
    let (from, to) = (snap(low), snap((high - period).min(last)));
    at.iter_mut().for_each(|t| *t = t.clamp(from, to + period));
    let mut longer = spline.piece(from, last);
    let rest = spline.piece(first, to);
    longer.knots.pop();
    longer.knots.extend(rest.knots[spline.degree + 1..].iter().map(|knot| knot + period));
    longer.points.extend(&rest.points[1..]);
    if let (Some(&end), Some(&start)) = (longer.weights.last(), rest.weights.first()) {
        longer.weights.extend(rest.weights[1..].iter().map(|weight| weight * end / start));
    }
    Some(longer)
}

/// With the length, which the places tell where the curve does not.
fn measured((segment, places): (Segment, Vec<Vec3>)) -> Measured {
    let length = length(&segment, &places);
    (segment, places, length)
}

fn length(segment: &Segment, places: &[Vec3]) -> f64 {
    match &segment.curve {
        Curve::Line { .. } => segment.end - segment.start,
        Curve::Circle { radius, .. } => radius * (segment.end - segment.start),
        Curve::Ellipse { .. } => segment.length(),
        // Chords over whole and half steps; together they leave an error in the fourth power of the step only.
        _ => places
            .windows(3)
            .step_by(2)
            .map(|p| (4.0 * ((p[1] - p[0]).length() + (p[2] - p[1]).length()) - (p[2] - p[0]).length()) / 3.0)
            .sum(),
    }
}

mod kinks;
#[cfg(test)]
mod tests;
