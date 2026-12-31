// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A spline that follows a function of its parameter.

use super::beside::{DEGREE, LOOKS, between, through};
use super::net::part;
use crate::Spline;
use num::{Error, Result, Vec3};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The pieces that are tried first.
const FIRST: usize = 8;
/// A curve that needs more pieces has a kink.
const MOST: usize = 2048;
/// A knot where the places go on, but the speed or the curvature may jump, is there so many times.
const BENT: usize = DEGREE;
/// A piece that is a smaller share of the curve and still too far away holds a jump.
const SHORT: f64 = 1e-9;

impl Spline {
    /// The spline of degree 5 from 0 to `last` whose places lie within `limit` millimetres of those that a function
    /// gives for the same parameters. That is measured at five places in each piece, and pieces that are too far away
    /// are halved.
    ///
    /// The function has to be smooth but for the parameters in `stops`: there its speed and its curvature may jump. A piece
    /// that is too far away and holds or touches one of them is divided there.
    ///
    /// Refused when more than 2048 pieces do not suffice, and where the function jumps.
    pub fn along(last: f64, stops: &[f64], limit: f64, place: &dyn Fn(f64) -> Result<Vec3>) -> Result<Spline> {
        if !(last.is_finite() && last > 0.0 && limit > 0.0) {
            return Err(Error::argument("a spline along a function needs a length and a limit above 0"));
        }
        if !stops.iter().all(|t| t.is_finite()) {
            return Err(Error::argument("a stop of a spline along a function is infinite or not a number"));
        }
        // The same places are asked for again after every division
        let known: RefCell<BTreeMap<u64, Vec3>> = RefCell::default();
        let row = |t: f64| {
            let there = known.borrow().get(&t.to_bits()).copied();
            let point = match there {
                Some(point) => point,
                None => place(t)?,
            };
            known.borrow_mut().insert(t.to_bits(), point);
            Ok(vec![point])
        };
        let mut knots = vec![0.0; DEGREE + 1];
        knots.extend((1..FIRST).map(|i| last * i as f64 / FIRST as f64));
        knots.extend([last; DEGREE + 1]);
        loop {
            let rows = through(&knots, &row)?;
            let spans = rows.spans();
            let mut new: Vec<f64> = Vec::new();
            for &span in &spans {
                let (from, to) = (knots[span], knots[span + 1]);
                for look in LOOKS {
                    let t = between(from, to, look);
                    // Written so that a number that is not finite counts as too far away
                    if (row(t)?[0] - rows.at(t)[0][0].p).length() <= limit {
                        continue;
                    }
                    let (middle, edge) = (between(from, to, 0.5), 1e-6 * (to - from));
                    // A stop at an end of the piece is a knot already, but a smooth one until it is there often enough
                    let mut nearest: Option<(f64, usize)> = None;
                    for stop in stops.iter().copied().filter(|stop| *stop >= from - edge && *stop <= to + edge) {
                        let stop = [from, to].into_iter().find(|end| (stop - end).abs() <= edge).unwrap_or(stop);
                        let there = knots.iter().chain(&new).filter(|knot| **knot == stop).count();
                        if there < BENT && nearest.is_none_or(|(old, _)| (stop - middle).abs() < (old - middle).abs()) {
                            nearest = Some((stop, BENT - there));
                        }
                    }
                    match nearest {
                        Some((stop, missing)) => new.extend(std::iter::repeat_n(stop, missing)),
                        None if to - from < SHORT * last => {
                            return Err(Error::refused(format!(
                                "a curve that jumps near its parameter {middle}: no piece follows it within {limit} mm"
                            )));
                        }
                        None => new.push(middle),
                    }
                    break;
                }
            }
            if new.is_empty() {
                return Ok(Spline { degree: DEGREE, knots, points: part(&rows.net, false).0, weights: Vec::new() });
            }
            if spans.len() + new.len() > MOST {
                return Err(Error::refused(format!("{MOST} pieces do not follow a curve within {limit} mm")));
            }
            knots.extend(new);
            knots.sort_unstable_by(f64::total_cmp);
        }
    }
}
