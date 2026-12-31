// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curves and surfaces of a file.

use super::shared::base::Base;
use super::shared::wave::{Wave, around, unrolled};
use super::text::Words;
use crate::Error;
use crate::step::spline;
use geom::{Curve, Frame, Hyperbola, Parabola, Segment, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

/// Curves and surfaces can be made of others, but not deeper than this.
const DEEP: usize = 20;

/// A curve as the file has it.
#[derive(Clone, Debug)]
pub struct Path {
    pub wave: Wave,
    /// A closed spline that also goes on behind its end.
    pub ring: Option<Arc<Ring>>,
}

/// The knots, each with its count, and the points of such a spline.
#[derive(Debug)]
pub struct Ring {
    degree: usize,
    knots: Vec<(f64, usize)>,
    points: Vec<Vec3>,
    weights: Vec<f64>,
}

impl Path {
    /// The curve, long enough for this piece of it.
    pub fn over(&self, low: f64, high: f64) -> Result<Wave, String> {
        let Some(ring) = &self.ring else { return Ok(self.wave.clone()) };
        let (first, last) = (ring.knots[0].0, ring.knots[ring.knots.len() - 1].0);
        let slack = 1e-9 * (last - first);
        if low >= first - slack && high <= last + slack {
            return Ok(self.wave.clone());
        }
        // As often around as the piece needs, which is once or twice but for a damaged file
        let turns = [(low - first) / (last - first), (high - first) / (last - first)];
        if !(turns[0] > -1e6 && turns[1] < 1e6 && turns[1] - turns[0] < 10.0) {
            return Err("a piece of a closed spline that goes around too often".into());
        }
        let (from, to) = ((turns[0] + 1e-9).floor() as i32, (turns[1] - 1e-9).ceil() as i32);
        let mut knots: Vec<(f64, usize)> = Vec::new();
        for turn in from..to {
            let by = f64::from(turn) * (last - first);
            knots.extend(ring.knots[..ring.knots.len() - 1].iter().map(|knot| (knot.0 + by, knot.1)));
        }
        knots.push((last + f64::from(to - 1) * (last - first), ring.knots[0].1));
        let repeated = |all: &[Vec3]| all.repeat((to - from) as usize);
        let weights = ring.weights.repeat((to - from) as usize);
        let spline = unrolled(ring.degree, &knots, &repeated(&ring.points), &weights)?;
        Ok(Wave::Own(Curve::Spline(Arc::new(spline))))
    }
}

/// An axis and the two directions beside it. The three can turn to the left.
struct Axes {
    origin: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

fn unit(words: &Words, v: Vec3) -> Result<Vec3, Error> {
    v.unit().ok_or_else(|| words.error("a direction without a length"))
}

fn axes(words: &mut Words) -> Result<Axes, Error> {
    let origin = words.triple(false)?;
    let mut next = || {
        let v = words.triple(false)?;
        unit(words, v)
    };
    Ok(Axes { origin, z: next()?, x: next()?, y: next()? })
}

fn framed(words: &Words, origin: Vec3, x: Vec3, y: Vec3) -> Result<Frame, Error> {
    Frame::new(origin, x.cross(y), x).ok_or_else(|| words.error("the axes of this place are the same"))
}

/// Reads a curve; `flat` when it is one in u and v.
pub fn curve(words: &mut Words, flat: bool, depth: usize) -> Result<Path, Error> {
    if depth > DEEP {
        return Err(words.error("a curve that is made of too many others"));
    }
    let kind = words.count()?;
    let mut ring = None;
    let placed = |words: &mut Words| {
        let origin = words.triple(flat)?;
        if !flat {
            words.triple(false)?;
        }
        let (x, y) = (words.triple(flat)?, words.triple(flat)?);
        framed(words, origin, x, y)
    };
    let wave = match kind {
        1 => {
            let (origin, way) = (words.triple(flat)?, words.triple(flat)?);
            Wave::Own(Curve::Line { origin, direction: unit(words, way)? })
        }
        2 => Wave::Own(Curve::Circle { frame: placed(words)?, radius: words.number()? }),
        3 => {
            let frame = placed(words)?;
            Wave::Own(Curve::Ellipse { frame, major: words.number()?, minor: words.number()? })
        }
        4 => {
            let frame = placed(words)?;
            Wave::Parabola(Parabola::new(frame, words.number()?).map_err(|error| words.error(error.to_string()))?)
        }
        5 => {
            let frame = placed(words)?;
            let made = Hyperbola::new(frame, words.number()?, words.number()?);
            Wave::Hyperbola(made.map_err(|error| words.error(error.to_string()))?)
        }
        6 | 7 => {
            let rational = words.flag()?;
            let closed = kind == 7 && words.flag()?;
            let degree = words.count()?;
            let (count, different) =
                if kind == 7 { (words.count()?, words.count()?) } else { (degree.saturating_add(1), 0) };
            let (mut points, mut weights) = (Vec::new(), Vec::new());
            for _ in 0..count {
                points.push(words.triple(flat)?);
                if rational {
                    weights.push(words.number()?);
                }
            }
            if rational {
                weights = spline::weights(weights, count).map_err(|what| words.error(what))?;
            }
            let knots = if kind == 6 { bezier(degree) } else { knots(words, different)? };
            let made = if closed {
                let made = unrolled(degree, &knots, &points, &weights);
                ring = Some(Arc::new(Ring { degree, knots, points, weights }));
                made
            } else {
                let made = geom::Spline { degree, knots: flat_knots(words, &knots, count)?, points, weights };
                made.check().map(|()| made)
            };
            Wave::Own(Curve::Spline(Arc::new(made.map_err(|what| words.error(what))?)))
        }
        // The ends of a trimmed curve: the edges have their own
        8 => {
            let _ends = (words.number()?, words.number()?);
            let base = curve(words, flat, depth + 1)?;
            check(words, &base.wave)?;
            return Ok(base);
        }
        9 => {
            let by = words.number()?;
            let normal = if flat {
                Vec3::Z
            } else {
                let v = words.triple(false)?;
                unit(words, v)?
            };
            Wave::Beside(Box::new(curve(words, flat, depth + 1)?.wave), normal, by)
        }
        _ => return Err(words.error(format!("a kind of curve that is not known: {kind}"))),
    };
    check(words, &wave)?;
    Ok(Path { wave, ring })
}

fn check(words: &Words, wave: &Wave) -> Result<(), Error> {
    match wave {
        Wave::Own(curve) => {
            Segment { curve: curve.clone(), start: 0.0, end: 1.0 }.check().map_err(|what| words.error(what))
        }
        _ => Ok(()),
    }
}

fn bezier(degree: usize) -> Vec<(f64, usize)> {
    vec![(0.0, degree.saturating_add(1)), (1.0, degree.saturating_add(1))]
}

/// Knots, each with how often it counts.
fn knots(words: &mut Words, count: usize) -> Result<Vec<(f64, usize)>, Error> {
    let mut knots: Vec<(f64, usize)> = Vec::new();
    for _ in 0..count {
        let knot = (words.number()?, words.count()?);
        if knot.1 == 0 || knot.1 > 26 {
            return Err(words.error("a knot that counts too often, or not at all"));
        }
        knots.push(knot);
    }
    Ok(knots)
}

fn flat_knots(words: &Words, knots: &[(f64, usize)], points: usize) -> Result<Vec<f64>, Error> {
    // Not more than belong to so many points
    if knots.iter().map(|knot| knot.1.min(100)).sum::<usize>() > points + 27 {
        return Err(words.error("too many knots for so few points"));
    }
    Ok(knots.iter().flat_map(|&(t, times)| std::iter::repeat_n(t, times)).collect())
}

/// Reads a surface.
pub fn surface(words: &mut Words, depth: usize) -> Result<Base, Error> {
    if depth > DEEP {
        return Err(words.error("a surface that is made of too many others"));
    }
    let kind = words.count()?;
    let base = match kind {
        1 => {
            let axes = axes(words)?;
            Base::Own(Surface::Plane { frame: framed(words, axes.origin, axes.x, axes.y)? })
        }
        2..=5 => {
            let axes = axes(words)?;
            let frame = Frame::new(axes.origin, axes.z, axes.x)
                .ok_or_else(|| words.error("the axes of this place are the same"))?;
            let radius = words.number()?;
            // The height counts along the slant
            let mut v = [1.0, 0.0];
            let surface = match kind {
                2 => Surface::Cylinder { frame, radius },
                3 => {
                    let half_angle = words.number()?;
                    v[0] = half_angle.cos();
                    Surface::Cone { frame, radius, half_angle }
                }
                4 => Surface::Sphere { frame, radius },
                _ => Surface::Torus { frame, major: radius, minor: words.number()? },
            };
            // Axes that turn to the left let the angle run the other way
            let u = [if frame.y.dot(axes.y) < 0.0 { -1.0 } else { 1.0 }, 0.0];
            let own = Base::Own(surface);
            if u[0] == 1.0 && v[0] == 1.0 { own } else { Base::Mapped { base: Box::new(own), swap: false, u, v } }
        }
        6 => {
            let way = words.triple(false)?;
            Base::Pushed { way: unit(words, way)?, curve: curve(words, false, depth + 1)?.wave }
        }
        7 => {
            let (origin, z) = (words.triple(false)?, words.triple(false)?);
            let axis = Frame::around(origin, z).ok_or_else(|| words.error("an axis without a direction"))?;
            Base::Turned { curve: curve(words, false, depth + 1)?.wave, axis, turn: (0.0, TAU) }
        }
        8 | 9 => Base::Own(Surface::Spline(Arc::new(splined(words, kind == 8)?))),
        // The ends of a trimmed surface: the borders of the faces say it
        10 => {
            let _ends = [words.number()?, words.number()?, words.number()?, words.number()?];
            return surface(words, depth + 1);
        }
        11 => {
            let by = words.number()?;
            Base::Beside(Box::new(surface(words, depth + 1)?), by)
        }
        _ => return Err(words.error(format!("a kind of surface that is not known: {kind}"))),
    };
    let mut own = &base;
    while let Base::Mapped { base, .. } = own {
        own = base;
    }
    if let Base::Own(surface) = own {
        surface.check().map_err(|what| words.error(what))?;
    }
    Ok(base)
}

fn splined(words: &mut Words, is_bezier: bool) -> Result<SplineSurface, Error> {
    let rational = [words.flag()?, words.flag()?].contains(&true);
    let closed = if is_bezier { [false; 2] } else { [words.flag()?, words.flag()?] };
    let degrees = [words.count()?, words.count()?];
    let [mut rows, mut row] = degrees.map(|degree| degree.saturating_add(1));
    let mut different = [0; 2];
    if !is_bezier {
        (rows, row) = (words.count()?, words.count()?);
        different = [words.count()?, words.count()?];
    }
    let (mut points, mut weights) = (Vec::new(), Vec::new());
    for _ in 0..rows.saturating_mul(row) {
        points.push(words.triple(false)?);
        if rational {
            weights.push(words.number()?);
        }
    }
    let [knots_u, knots_v] =
        if is_bezier { degrees.map(bezier) } else { [knots(words, different[0])?, knots(words, different[1])?] };
    let [degree_u, degree_v] = degrees;
    // A closed way gets the knots first that it would have if its points ended, and loses them behind
    let ways = [(closed[0], degree_u, &knots_u, rows), (closed[1], degree_v, &knots_v, row)];
    let mut flat = [Vec::new(), Vec::new()];
    let mut counts = [rows, row];
    for (way, (closed, degree, knots, count)) in ways.into_iter().enumerate() {
        flat[way] = if closed {
            let all = around(degree, knots, count).map_err(|what| words.error(what))?;
            counts[way] = all.len() - degree - 1;
            all
        } else {
            flat_knots(words, knots, count)?
        };
    }
    if counts != [rows, row] {
        let at = |i: usize, j: usize| (i % rows) * row + j % row;
        let places: Vec<usize> = (0..counts[0]).flat_map(|i| (0..counts[1]).map(move |j| at(i, j))).collect();
        points = places.iter().map(|&at| points[at]).collect();
        if rational {
            weights = places.iter().map(|&at| weights[at]).collect();
        }
    }
    if rational {
        weights = spline::weights(weights, points.len()).map_err(|what| words.error(what))?;
    }
    let [flat_u, flat_v] = flat;
    let made = SplineSurface { degree_u, degree_v, knots_u: flat_u, knots_v: flat_v, points, weights };
    made.check().map_err(|what| words.error(what))?;
    if closed == [false; 2] {
        return Ok(made);
    }
    let ends = |knots: &[(f64, usize)]| (knots[0].0, knots[knots.len() - 1].0);
    Ok(made.piece(ends(&knots_u), ends(&knots_v)))
}
