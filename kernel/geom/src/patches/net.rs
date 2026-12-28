// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface through a net of curves in two directions (W. J. Gordon, Spline-blended surface interpolation through curve
//! networks, 1969): the surfaces through the curves of either direction are added, and the one through the places where
//! they meet is taken away.

use super::mixed::Mixed;
use super::refit::{LEAST, check_within, near_curve, near_ring, parts_of, refused};
use crate::spline::make::{alike, through, through_around};
use crate::spline::net::{Rows, Weighted, join};
use crate::{Curve, Segment, Spline, SplineSurface};
use num::{Error, Result, Vec3};

/// Shares of a parameter that differ less mean the same place.
const SAME_PLACE: f64 = 1e-10;

/// A surface that was laid through or near something.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// The surface.
    pub surface: SplineSurface,
    /// The largest distance, in millimetres, from what was given, at the places that were looked at.
    pub gap: f64,
}

/// The surface through all curves of a net. Every curve of one list meets every curve of the other. Neither the order in a
/// list nor the directions matter: u runs along the first curve of `along_u`, and v goes in the direction of the first
/// curve of `along_v`. Both reach from 0 to 1.
///
/// The surface ends at the outermost curves; what juts out beyond them is left out. When all curves of one list are
/// closed, it goes around that way, smoothly where the curves are smooth; the other list then needs three curves.
///
/// `within` is how far, in millimetres, curves may miss each other, and how far the surface may lie beside them. Where
/// all curves are met at the same shares of their parameters and none has weights, the surface is exact; otherwise they are
/// written anew within that distance. Between the curves it bends evenly, as `Spline::through` does.
///
/// Refused: curves that miss each other, that are met in different orders, or that end inside of the net.
pub fn through_net(along_u: &[Segment], along_v: &[Segment], within: f64) -> Result<Laid> {
    check_within(within)?;
    if along_u.len() < 2 || along_v.len() < 2 {
        return Err(Error::refused("a net needs two curves in each direction"));
    }
    let mut us = along_u.iter().map(|curve| Thread::new(curve, within)).collect::<Result<Vec<_>>>()?;
    let mut vs = along_v.iter().map(|curve| Thread::new(curve, within)).collect::<Result<Vec<_>>>()?;
    for (i, one) in us.iter_mut().enumerate() {
        for (j, two) in vs.iter_mut().enumerate() {
            let (t, s, gap) = nearest(&one.spline, &two.spline);
            if gap.is_nan() || gap > within {
                return Err(Error::refused(format!(
                    "curve {} along u and curve {} along v miss each other by {gap:.6} mm",
                    i + 1,
                    j + 1
                )));
            }
            one.meets.push(t);
            two.meets.push(s);
        }
    }
    let ring_u = us.iter().all(|thread| thread.closed);
    let ring_v = vs.iter().all(|thread| thread.closed);
    // The order in which the first curve that was given meets the others is the order of all
    let (order_v, order_u) = (order(&us[0].meets, ring_u), order(&vs[0].meets, ring_v));
    let (mut us, mut vs) = (sorted(us, &order_u, &order_v), sorted(vs, &order_v, &order_u));
    let (places_u, places_v) = (settle(&mut us, ring_u, "u")?, settle(&mut vs, ring_v, "v")?);
    let rows_u = us.iter().map(|thread| thread.at_places(&places_u, ring_u, within)).collect::<Result<Vec<_>>>()?;
    let rows_v = vs.iter().map(|thread| thread.at_places(&places_v, ring_v, within)).collect::<Result<Vec<_>>>()?;

    let one = across(&alike(&rows_u).map_err(refused)?, &places_v, ring_v)?;
    let two = across(&alike(&rows_v).map_err(refused)?, &places_u, ring_u)?.swapped();
    // The places where they meet, one row for each curve along u
    let grid = places_v.iter().take(us.len()).flat_map(|&v| rows_v.iter().map(move |curve| curve.point(v)));
    let along_v = lofted(&join(&grid.collect::<Vec<_>>(), &[]), vs.len(), &places_v, ring_v)?;
    let along_u = lofted(&Rows::turned(&along_v.net, vs.len()), along_v.count(), &places_u, ring_u)?;
    let corners = Mixed::along_u(along_u, along_v.degree, along_v.knots);
    let surface = Mixed::sum(vec![(one, 1.0), (two, 1.0), (corners, -1.0)]).surface(false)?;

    let mut gap = 0.0f64;
    for (thread, &v) in us.iter().zip(&places_v) {
        gap = gap.max(thread.off(&places_u, ring_u, &|u| surface.point(u, v))?);
    }
    for (thread, &u) in vs.iter().zip(&places_u) {
        gap = gap.max(thread.off(&places_v, ring_v, &|v| surface.point(u, v))?);
    }
    if gap.is_nan() || gap > within {
        return Err(Error::refused(format!(
            "the surface would lie {gap:.3e} mm beside the curves, because they miss each other; {within:.3e} mm is allowed"
        )));
    }
    Ok(Laid { surface, gap })
}

/// A curve of the net, from 0 to 1.
struct Thread {
    spline: Spline,
    closed: bool,
    /// How far the spline may lie beside what was given.
    beside: f64,
    /// Where the curves of the other direction meet it.
    meets: Vec<f64>,
}

impl Thread {
    fn new(segment: &Segment, within: f64) -> Result<Thread> {
        let (spline, beside) = match &segment.curve {
            // Even angles instead of weights: so circles of one ring stay met at the same shares, without a joint
            Curve::Circle { .. } | Curve::Ellipse { .. } if segment.start != segment.end => {
                let place = |t: f64| segment.curve.point(segment.start + (segment.end - segment.start) * t);
                let whole = (segment.start_point() - segment.end_point()).length() <= super::TOUCH;
                let beside = (within * 0.1).max(LEAST);
                let spline =
                    if whole { near_ring(&place, 0.0, 1.0, beside)? } else { near_curve(&place, &[0.0, 1.0], beside)? };
                (spline, beside)
            }
            _ => (segment.to_spline(), 0.0),
        };
        spline.check().map_err(refused)?;
        let (first, last) = spline.domain();
        let mut spline = spline.piece(first, last);
        for knot in &mut spline.knots {
            *knot = (*knot - first) / (last - first);
        }
        if spline.length(0.0, 1.0) <= super::TOUCH {
            return Err(Error::refused("a curve of the net has no length"));
        }
        Ok(Thread { closed: spline.is_closed(), spline, beside, meets: Vec::new() })
    }

    /// How far the parameter of the curve is where that of the surface is u. It passes the meeting places, evenly bent.
    fn way(&self, places: &[f64], ring: bool) -> Result<Way> {
        let points: Vec<Vec3> = self.meets.iter().zip(places).map(|(&t, &u)| Vec3::X * (t - u)).collect();
        if points.iter().all(|p| p.x.abs() <= SAME_PLACE) {
            return Ok(Way::Same);
        }
        let rows = lofted(&join(&points, &[]), 1, places, ring)?;
        let rises = (0..=2000).map(|i| f64::from(i) / 2000.0).all(|u| rows.at(u)[1][0].p.x > -0.95);
        if rises {
            return Ok(Way::Smooth(rows));
        }
        // With straight steps it always rises, and has a kink at every place
        let mut stops: Vec<(f64, f64)> = places.iter().copied().zip(self.meets.iter().copied()).collect();
        if ring {
            stops.push((1.0, 1.0));
        }
        Ok(Way::Steps(stops))
    }

    /// The curve with the parameter of the surface.
    fn at_places(&self, places: &[f64], ring: bool, within: f64) -> Result<Spline> {
        let way = self.way(places, ring)?;
        let (start, end) = (self.spline.derivatives(0.0)[1], self.spline.derivatives(1.0)[1]);
        // A closed curve that goes on at its end as it begins, and one that does so with the same speed
        let smooth = self.closed && start.unit().zip(end.unit()).is_some_and(|(a, b)| (a - b).length() < 1e-6);
        let even = (start - end).length() <= 1e-6 * start.length();
        if matches!(way, Way::Same) && self.spline.weights.is_empty() && !(ring && smooth && !even) {
            return Ok(self.spline.clone());
        }
        let place = |u: f64| self.spline.point(way.at(u));
        let whole = super::whole(self.spline.clone());
        let mut parts: Vec<f64> = parts_of(&whole).into_iter().map(|t| way.back(t)).collect();
        if let Way::Steps(stops) = &way {
            parts.extend(stops.iter().map(|stop| stop.0));
        }
        parts.sort_by(f64::total_cmp);
        parts.dedup_by(|b, a| *b - *a < 1e-9);
        if ring && smooth && parts.len() == 2 {
            return near_ring(&place, 0.0, 1.0, within * 0.25);
        }
        near_curve(&place, &parts, within * 0.25)
    }

    /// The largest distance of a line of the surface from the curve.
    fn off(&self, places: &[f64], ring: bool, line: &dyn Fn(f64) -> Vec3) -> Result<f64> {
        let way = self.way(places, ring)?;
        let steps = 20 * self.spline.points.len().max(places.len()).max(8);
        let at = |i: usize| i as f64 / steps as f64;
        let gaps = (0..=steps).map(|i| (line(at(i)) - self.spline.point(way.at(at(i)))).length());
        Ok(gaps.fold(0.0, f64::max) + self.beside)
    }
}

/// From the parameter of the surface to the one of a curve.
enum Way {
    Same,
    /// What the second is ahead of the first.
    Smooth(Rows),
    Steps(Vec<(f64, f64)>),
}

impl Way {
    fn at(&self, u: f64) -> f64 {
        match self {
            Way::Same => u,
            Way::Smooth(rows) => (u + rows.at(u)[0][0].p.x).clamp(0.0, 1.0),
            Way::Steps(stops) => {
                let k = stops.partition_point(|stop| stop.0 <= u).clamp(1, stops.len() - 1);
                let (a, b) = (stops[k - 1], stops[k]);
                a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0)
            }
        }
    }

    fn back(&self, t: f64) -> f64 {
        let (mut low, mut high) = (0.0f64, 1.0f64);
        if matches!(self, Way::Same) || t <= 0.0 || t >= 1.0 {
            return t;
        }
        for _ in 0..60 {
            let middle = (low + high) * 0.5;
            if self.at(middle) < t { low = middle } else { high = middle }
        }
        (low + high) * 0.5
    }
}

/// The numbers of the others in the order in which a curve meets them. Around a ring the first one given stays the first.
fn order(meets: &[f64], ring: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..meets.len()).collect();
    order.sort_by(|&a, &b| meets[a].total_cmp(&meets[b]));
    if ring && let Some(first) = order.iter().position(|&k| k == 0) {
        order.rotate_left(first);
    }
    order
}

/// The curves in a new order, and what they meet in the order of the others.
fn sorted(threads: Vec<Thread>, own: &[usize], others: &[usize]) -> Vec<Thread> {
    let mut threads: Vec<Option<Thread>> = threads.into_iter().map(Some).collect();
    let taken = own.iter().filter_map(|&k| threads[k].take());
    taken.map(|thread| Thread { meets: others.iter().map(|&k| thread.meets[k]).collect(), ..thread }).collect()
}

/// Turns and cuts all curves of one direction so that they begin and end at the same curves of the other. Returns the
/// parameters at which the surface meets those; a ring has one more, 1, where the first comes again.
fn settle(threads: &mut [Thread], ring: bool, name: &str) -> Result<Vec<f64>> {
    let count = threads[0].meets.len();
    if ring && count < 3 {
        return Err(Error::refused("closed curves need three curves across them"));
    }
    for (number, thread) in threads.iter_mut().enumerate() {
        if ring {
            let begin = thread.meets[0];
            thread.spline = begun_at(&thread.spline, begin)?;
            for t in &mut thread.meets {
                *t = (*t - begin).rem_euclid(1.0);
            }
            thread.meets[0] = 0.0;
            if thread.meets[1] > thread.meets[count - 1] {
                thread.spline = thread.spline.reversed();
                thread.meets[1..].iter_mut().for_each(|t| *t = 1.0 - *t);
            }
        } else {
            if thread.meets[0] > thread.meets[count - 1] {
                thread.spline = thread.spline.reversed();
                thread.meets.iter_mut().for_each(|t| *t = 1.0 - *t);
            }
            let (first, last) = (thread.meets[0], thread.meets[count - 1]);
            if last - first > 1e-9 && (first > 0.0 || last < 1.0) {
                thread.spline = thread.spline.piece(first, last);
                for t in thread.spline.knots.iter_mut().chain(&mut thread.meets) {
                    *t = (*t - first) / (last - first);
                }
                thread.closed = false;
            }
        }
        if thread.meets.windows(2).any(|pair| pair[1] - pair[0] <= 1e-9) {
            return Err(Error::refused(format!(
                "curve {} along {name} meets the curves across it in another order than the first one, or two at once",
                number + 1
            )));
        }
    }
    let mean = |j: usize| threads.iter().map(|thread| thread.meets[j]).sum::<f64>() / threads.len() as f64;
    let mut places: Vec<f64> = (0..count).map(mean).collect();
    places[0] = 0.0;
    if ring {
        places.push(1.0)
    } else {
        places[count - 1] = 1.0
    }
    Ok(places)
}

/// A closed curve that begins at another of its points, again from 0 to 1.
fn begun_at(curve: &Spline, t: f64) -> Result<Spline> {
    if t <= 1e-12 || t >= 1.0 - 1e-12 {
        return Ok(curve.clone());
    }
    let (before, behind) = curve.split(t);
    let p = curve.degree;
    let mut knots: Vec<f64> = behind.knots.iter().map(|k| k - t).collect();
    knots.pop();
    knots.extend(before.knots[p + 1..].iter().map(|k| k + 1.0 - t));
    let mut net = behind.rows().net;
    let second = before.rows().net;
    let factor = net[net.len() - 1].w / second[0].w;
    net.extend(second[1..].iter().map(|q| Weighted::ZERO.add(*q, factor)));
    knots[..=p].iter_mut().for_each(|knot| *knot = 0.0);
    let count = knots.len();
    knots[count - p - 1..].iter_mut().for_each(|knot| *knot = 1.0);
    let (points, weights) = crate::spline::net::part(&net, !curve.weights.is_empty());
    let turned = Spline { degree: p, knots, points, weights };
    turned.check().map_err(refused)?;
    Ok(turned)
}

/// The splines through rows of points at the places, or around a ring.
fn lofted(net: &[Weighted], width: usize, places: &[f64], ring: bool) -> Result<Rows> {
    if ring { through_around(net, width, places) } else { through(net, width, places, None, None) }.map_err(refused)
}

/// The surface through curves with the same knots: u along them, v across.
fn across(curves: &[Rows], places: &[f64], ring: bool) -> Result<Mixed> {
    let net: Vec<Weighted> = curves.iter().flat_map(|rows| rows.net.iter().copied()).collect();
    let rows = lofted(&net, curves[0].net.len(), places, ring)?;
    Ok(Mixed::along_u(rows, curves[0].degree, curves[0].knots.clone()).swapped())
}

/// Where two curves from 0 to 1 are nearest to each other, and how near.
fn nearest(one: &Spline, two: &Spline) -> (f64, f64, f64) {
    let steps = 16 * one.points.len().max(4);
    let at = |i: usize| i as f64 / steps as f64;
    let mut feet: Vec<(f64, f64, f64)> = (0..=steps)
        .map(|i| {
            let p = one.point(at(i));
            let s = two.nearest(p);
            (at(i), s, (two.point(s) - p).length())
        })
        .collect();
    let low = |i: usize| (i == 0 || feet[i].2 <= feet[i - 1].2) && (i == steps || feet[i].2 <= feet[i + 1].2);
    let mut starts: Vec<_> = (0..=steps).filter(|&i| low(i)).map(|i| feet[i]).collect();
    starts.sort_by(|a, b| a.2.total_cmp(&b.2));
    starts.truncate(8);
    feet.clear();
    for (mut t, mut s, mut gap) in starts {
        for _ in 0..50 {
            let ([p, a, _], [q, b, _]) = (one.derivatives(t), two.derivatives(s));
            let away = q - p;
            let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b));
            let det = aa * bb - ab * ab;
            let (dt, ds) = if det > 1e-12 * aa * bb {
                ((away.dot(a) * bb - away.dot(b) * ab) / det, (away.dot(a) * ab - away.dot(b) * aa) / det)
            } else {
                (away.dot(a) / aa.max(1e-300), 0.0)
            };
            let mut share = 1.0;
            let mut better = None;
            while share > 1e-3 {
                let next = ((t + dt * share).clamp(0.0, 1.0), (s + ds * share).clamp(0.0, 1.0));
                let there = (one.point(next.0) - two.point(next.1)).length();
                if there < gap {
                    better = Some((next.0, next.1, there));
                    break;
                }
                share *= 0.5;
            }
            let Some(next) = better else { break };
            let still = (next.0 - t).abs() + (next.1 - s).abs() < 1e-15;
            (t, s, gap) = next;
            if still {
                break;
            }
        }
        // An end that is as near is the end itself
        for (from, own) in [(0.0, t), (1.0, t)] {
            if (own - from).abs() < 1e-9 && (one.point(from) - two.point(s)).length() <= gap + 1e-9 {
                t = from;
            }
        }
        for (from, own) in [(0.0, s), (1.0, s)] {
            if (own - from).abs() < 1e-9 && (one.point(t) - two.point(from)).length() <= gap + 1e-9 {
                s = from;
            }
        }
        feet.push((t, s, (one.point(t) - two.point(s)).length()));
    }
    // Of equally near places the first, so that a closed curve is met at 0 and not at 1
    let least = feet.iter().map(|foot| foot.2).fold(f64::INFINITY, f64::min);
    let near = feet.into_iter().filter(|foot| foot.2 <= least + 1e-9);
    near.reduce(|a, b| if (b.0, b.1) < (a.0, a.1) { b } else { a }).unwrap_or((0.0, 0.0, f64::INFINITY))
}
