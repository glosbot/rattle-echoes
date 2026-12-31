// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The folded lofted flange as a solid.

use super::chain::Chain;
use super::{LoftStyle, LoftedFlange, Part, Round, Ruling, raised};
use crate::flat::NEAR;
use body::faces::{Piece, sew};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::sync::Arc;

/// How far borders of neighbouring faces may lie apart, in millimetres: curves are followed to 5e-7.
const SEWN: f64 = 1e-5;

/// A side of the sheet, or its neutral layer: for each part the lines at its beginning and its end, from the lower plane to
/// the upper one, and the normal of a flat part or that at the beginning of a round one.
pub(super) struct Layer {
    pub over: f64,
    pub lines: Vec<[[Vec3; 2]; 2]>,
    pub normals: Vec<[Vec3; 2]>,
}

impl LoftedFlange {
    /// The layer that lies `over` outside of the outlines.
    pub(super) fn layer(&self, chain: &Chain, over: f64) -> Result<Layer> {
        let corner = |centre: Vec2| Round { centre, radius: 0.0 };
        let mut all: Vec<[Ruling; 2]> = Vec::new();
        for part in &chain.parts {
            all.push(match *part {
                Part::Flat { turn, lower, upper } => {
                    let at = |k: usize| self.ruling(turn, corner(lower[k]), corner(upper[k]), over);
                    [at(0)?, at(1)?]
                }
                Part::Round { turn, lower, upper } => {
                    [self.ruling(turn[0], lower, upper, over)?, self.ruling(turn[1], lower, upper, over)?]
                }
            });
        }
        let mut lines: Vec<_> = all.iter().map(|pair| pair.map(|ruling| ruling.ends)).collect();
        let normals: Vec<_> = all.iter().map(|pair| pair.map(|ruling| ruling.normal)).collect();
        if let LoftStyle::Facets(_) = self.style {
            // Two facets end where their planes cross
            let count = chain.parts.len();
            for i in 0..count {
                let next = (i + 1) % count;
                if next == 0 && !(chain.closed && self.gap == 0.0) {
                    break;
                }
                let (one, two) = (normals[i][1], normals[next][0]);
                let [p, q] = self.ends(chain, i, 1);
                let along = q - p;
                let shift = (one + two) * (over / (1.0 + one.dot(two)));
                let shift = shift - along * (shift.z / self.height);
                lines[i][1] = [p + shift, q + shift];
                lines[next][0] = lines[i][1];
            }
        }
        for (part, line) in chain.parts.iter().zip(&lines) {
            let [turn, ..] = match *part {
                Part::Flat { turn, .. } => [turn; 2],
                Part::Round { turn, .. } => turn,
            };
            let mut runs = true;
            if let Part::Round { turn, lower, upper } = *part {
                for i in 0..=32 {
                    let turn = turn[0] + (turn[1] - turn[0]) * f64::from(i) / 32.0;
                    let ways = self.ruling(turn, lower, upper, over)?.ways;
                    runs &= ways.iter().all(|way| way.dot(Part::way(turn)) > -1e-7);
                }
            } else {
                runs = (0..2).all(|k| (line[1][k] - line[0][k]).dot(Part::way(turn)) > -NEAR);
            }
            if let Part::Flat { lower, upper, .. } = *part
                && !runs
                && matches!(self.style, LoftStyle::Facets(_))
                && [lower, upper].iter().any(|ends| (ends[1] - ends[0]).length() < NEAR)
            {
                // Its inner side would end in a point below the plane of that outline
                return Err(Error::missing("a facet that ends in a point, in a sheet inside of its outlines", "sheet"));
            }
            if !runs {
                return Err(Error::refused(
                    "a corner of the outlines is too tight for the thickness of a sheet that lies inside of them: give it a \
                     larger radius, or let the sheet lie outside",
                ));
            }
        }
        Ok(Layer { over, lines, normals })
    }

    /// The two outlines at the beginning (0) or the end (1) of a part.
    fn ends(&self, chain: &Chain, part: usize, end: usize) -> [Vec3; 2] {
        let [p, q] = match chain.parts[part] {
            Part::Flat { lower, upper, .. } => [lower[end], upper[end]],
            Part::Round { turn, lower, upper } => [lower.at(turn[end]), upper.at(turn[end])],
        };
        [raised(p, 0.0), raised(q, self.height)]
    }

    /// The sheet as a solid, with a seam that is open by `gap`.
    ///
    /// Refused: outlines that turn both ways or do not run alike, and round parts too tight for a sheet inside of them.
    /// Missing: a sheet in facets inside of its outlines where a side of one outline faces a corner or an arc of the other.
    pub fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        let chain = self.chain()?;
        let layers = [self.layer(&chain, 0.0)?, self.layer(&chain, self.over())?];
        let mut pieces = Vec::new();
        // For each side of the sheet its curves in the two planes
        let mut curves: [[Vec<Segment>; 2]; 2] = Default::default();
        for (layer, curves) in layers.iter().zip(&mut curves) {
            for (i, part) in chain.parts.iter().enumerate() {
                let (piece, [low, high]) = match *part {
                    Part::Flat { .. } => flat(&layer.lines[i], layer.normals[i][0])?,
                    Part::Round { turn, lower, upper } => self.round(turn, lower, upper, layer.over)?,
                };
                pieces.extend(piece);
                curves[0].extend(low);
                curves[1].extend(high);
            }
        }
        let [given, other] = &curves;
        let (outer, inner) = if self.outside { (other, given) } else { (given, other) };
        let whole = chain.closed && self.gap == 0.0;
        for (k, z) in [(0, 0.0), (1, self.height)] {
            let back: Vec<Segment> = inner[k].iter().rev().map(Segment::reversed).collect();
            let borders = if whole {
                vec![outer[k].clone(), back]
            } else {
                let mut chain = outer[k].clone();
                chain.extend(joined(&chain, &back)?);
                chain.extend(back.iter().cloned());
                chain.extend(joined(&back, &outer[k])?);
                vec![chain]
            };
            pieces.push(Piece {
                surface: Surface::Plane { frame: Frame { origin: Vec3::Z * z, ..Frame::WORLD } },
                borders,
            });
        }
        if !whole {
            let last = chain.parts.len() - 1;
            for (part, end) in [(0, 0), (last, 1)] {
                let ([a, b], [d, c]) = (layers[0].lines[part][end], layers[1].lines[part][end]);
                let normal = (b - a).cross(c - a);
                pieces.push(polygon(&[a, b, c, d], normal)?);
            }
        }
        let body = sew(shapes, &pieces, SEWN)?.body;
        let Frame { origin, x, y, z } = self.place;
        if self.place == Frame::WORLD { Ok(body) } else { feature::moved(shapes, &body, &Matrix { x, y, z, origin }) }
    }

    /// The face of a round part, if there is one, with its curves in the two planes, where they have a length.
    fn round(
        &self,
        turn: [f64; 2],
        lower: Round,
        upper: Round,
        over: f64,
    ) -> Result<(Option<Piece>, [Option<Segment>; 2])> {
        if over == 0.0 && lower.radius == 0.0 && upper.radius == 0.0 {
            return Ok((None, [None, None]));
        }
        let ends = [self.ruling(turn[0], lower, upper, over)?, self.ruling(turn[1], lower, upper, over)?];
        let axis = raised(lower.centre, 0.0);
        if (lower.centre - upper.centre).length() < 1e-9 {
            // Around an upright axis everything stays a circle
            let radii = [0, 1].map(|k| (ends[0].ends[k] - axis - Vec3::Z * (self.height * k as f64)).length());
            let arc = |k: usize| {
                let frame = Frame { origin: axis + Vec3::Z * (self.height * k as f64), ..Frame::WORLD };
                // The place on the outline lies a quarter turn behind its direction
                let quarter = std::f64::consts::FRAC_PI_2;
                let curve = Curve::Circle { frame, radius: radii[k] };
                (radii[k] > NEAR).then_some(Segment { curve, start: turn[0] - quarter, end: turn[1] - quarter })
            };
            let curves = [arc(0), arc(1)];
            let frame = Frame { origin: axis, ..Frame::WORLD };
            let grows = radii[1] - radii[0];
            let surface = if grows.abs() < 1e-9 {
                Surface::Cylinder { frame, radius: radii[0] }
            } else {
                Surface::Cone {
                    frame,
                    radius: if radii[0] > NEAR { radii[0] } else { 0.0 },
                    half_angle: (grows / self.height).atan(),
                }
            };
            return Ok((Some(bordered(surface, &curves, &ends)?), curves));
        }
        let [low, high] = crate::roll::fitted(|s| {
            let turn_at = turn[0] + (turn[1] - turn[0]) * s;
            // The callers have tried the ruling at both ends; between them it exists as well
            let ruling = self.ruling(turn_at, lower, upper, over).unwrap_or(ends[0]);
            [0, 1].map(|k| (ruling.ends[k], ruling.ways[k] * (turn[1] - turn[0])))
        })?;
        let long = |curve: &Segment| {
            let Curve::Spline(spline) = &curve.curve else { return false };
            spline.points.iter().any(|p| (*p - spline.points[0]).length() > NEAR)
        };
        let curves = [long(&low).then_some(low.clone()), long(&high).then_some(high.clone())];
        if lower.radius == 0.0 && upper.radius == 0.0 {
            let (p, q) = (raised(lower.centre, 0.0), raised(upper.centre, self.height));
            let frame = Frame::around(p, q - p).ok_or_else(|| Error::broken("a corner without a line"))?;
            let surface = Surface::Cylinder { frame, radius: over.abs() };
            return Ok((Some(bordered(surface, &curves, &ends)?), curves));
        }
        let (Curve::Spline(one), Curve::Spline(two)) = (&low.curve, &high.curve) else {
            return Err(Error::broken("a fitted curve that is no spline"));
        };
        let surface = SplineSurface {
            degree_u: 3,
            degree_v: 1,
            knots_u: one.knots.clone(),
            knots_v: vec![0.0, 0.0, 1.0, 1.0],
            points: one.points.iter().zip(&two.points).flat_map(|(a, b)| [*a, *b]).collect(),
            weights: Vec::new(),
        };
        let surface = Surface::Spline(Arc::new(surface));
        Ok((Some(bordered(surface, &curves, &ends)?), curves))
    }
}

/// The straight piece from the end of one chain to the beginning of the next.
fn joined(from: &[Segment], to: &[Segment]) -> Result<Option<Segment>> {
    let (Some(from), Some(to)) = (from.last(), to.first()) else { return Err(Error::broken("a side without curves")) };
    let (a, b) = (from.end_point(), to.start_point());
    if (a - b).length() < NEAR { Ok(None) } else { crate::flat::line(a, b).map(Some) }
}

/// The piece of a surface between two curves and two straight lines, its normal out of the outlines.
fn bordered(surface: Surface, curves: &[Option<Segment>; 2], ends: &[Ruling; 2]) -> Result<Piece> {
    let mut chain: Vec<Segment> = curves[0].iter().cloned().collect();
    chain.push(crate::flat::line(ends[1].ends[0], ends[1].ends[1])?);
    chain.extend(curves[1].as_ref().map(Segment::reversed));
    chain.push(crate::flat::line(ends[0].ends[1], ends[0].ends[0])?);
    let [p, q] = ends[0].ends;
    let foot = surface.nearest((p + q) / 2.0);
    let looks_out = surface.normal(foot.u, foot.v).is_some_and(|normal| normal.dot(ends[0].normal) > 0.0);
    if !looks_out {
        chain = chain.iter().rev().map(Segment::reversed).collect();
    }
    Ok(Piece { surface, borders: vec![chain] })
}

/// A flat face through these corners, counter-clockwise around the normal.
fn polygon(corners: &[Vec3], normal: Vec3) -> Result<Piece> {
    let mut chain = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        if (b - *a).length() > NEAR {
            chain.push(crate::flat::line(*a, b)?);
        }
    }
    let frame = Frame::around(corners[0], normal).ok_or_else(|| Error::broken("a flat part without a direction"))?;
    Ok(Piece { surface: Surface::Plane { frame }, borders: vec![chain] })
}

/// A flat part on one side of the sheet.
fn flat(lines: &[[Vec3; 2]; 2], normal: Vec3) -> Result<(Option<Piece>, [Option<Segment>; 2])> {
    let [[a, d], [b, c]] = *lines;
    let side = |from: Vec3, to: Vec3| {
        if (to - from).length() > NEAR { crate::flat::line(from, to).map(Some) } else { Ok(None) }
    };
    let curves = [side(a, b)?, side(d, c)?];
    if curves[0].is_none() && curves[1].is_none() {
        return Ok((None, curves));
    }
    Ok((Some(polygon(&[a, b, c, d], normal)?), curves))
}
