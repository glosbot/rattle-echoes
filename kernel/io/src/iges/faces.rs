// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces with borders of their own: trimmed (144) and bounded surfaces (143), and surfaces that stand alone.

use super::Reader;
use super::curves::Piece;
use super::surfaces::Skin;
use crate::Error;
use crate::brep::shared::stitch::Patch;
use crate::exact::{Edge, Side};
use crate::step::chart::{self, Chart};
use crate::step::scene::Pieces;
use geom::{Segment, Surface};
use num::{Matrix, Vec3};

/// Curves of a border that end this far from each other still follow each other, in millimetres.
const APART: f64 = 0.1;

/// A closed row of curves, and the area around which it runs in the u and v of the file, where it has curves there.
struct Ring {
    curves: Vec<Segment>,
    area: Option<f64>,
}

impl Reader<'_> {
    /// A face of one of the kinds that carry their borders with them.
    pub fn face(&mut self, number: i64, outer: &Matrix) -> Result<Patch, Error> {
        let record = self.record(number)?;
        let around = *outer;
        let outer = self.place(number)?.then(outer);
        let wrong = |what: String| self.file.error(number, what);
        let whole = |i: usize| record.whole(i).map_err(wrong);
        let mut rings = Vec::new();
        let mut borders = Vec::new();
        let skin;
        match record.kind {
            144 => {
                let (surface, has_outline) = (whole(0)?, whole(1)? != 0);
                let count = record.count(2).map_err(wrong)?;
                let mut list = if has_outline { vec![whole(3)?] } else { Vec::new() };
                list.extend((0..count).map(|i| whole(4 + i)).collect::<Result<Vec<_>, _>>()?);
                skin = self.surface(surface, &outer)?;
                if !has_outline {
                    borders = skin.sides().map_err(|what| self.file.error(number, what))?;
                }
                for border in list {
                    rings.push(self.curve_on(border, &skin, &outer)?);
                }
                self.settle(&skin, &mut rings, has_outline, number)?;
            }
            143 => {
                let surface = whole(1)?;
                let count = record.count(2).map_err(wrong)?;
                let list = (0..count).map(|i| whole(3 + i)).collect::<Result<Vec<_>, _>>()?;
                skin = self.surface(surface, &outer)?;
                for border in list {
                    rings.push(self.boundary(border, &skin, &outer)?);
                }
                self.settle(&skin, &mut rings, true, number)?;
            }
            // A plane with a curve around it
            108 => {
                let border = whole(4)?;
                skin = self.surface(number, &around)?;
                if border == 0 {
                    return Err(self.file.error(number, "a plane without a border"));
                }
                let curves = self.curve(border, &outer)?;
                rings.push(self.ring(border, &skin, &[], &curves)?);
                self.settle(&skin, &mut rings, true, number)?;
            }
            // A surface as a face of its own, which moves by its own place in `surface`
            _ => {
                skin = self.surface(number, &around)?;
                borders = skin.sides().map_err(|what| self.file.error(number, what))?;
            }
        }
        borders.extend(rings.into_iter().map(|ring| ring.curves));
        let (surface, against) = known(&skin, &borders).map_err(|what| self.file.error(number, what))?;
        let (name, color) = (self.name(number), self.color(number)?);
        Ok(Patch { name, color, surface, flipped: against, borders })
    }

    /// A border as a curve on a surface (142), which has it in space, in u and v, or both.
    fn curve_on(&mut self, number: i64, skin: &Skin, outer: &Matrix) -> Result<Ring, Error> {
        let record = self.record(number)?;
        if record.kind != 142 {
            return Err(self.file.error(number, "this should be a curve on a surface"));
        }
        let outer = self.place(number)?.then(outer);
        let whole = |i: usize| record.whole(i).map_err(|what| self.file.error(number, what));
        let (flat, space) = (whole(2)?, whole(3)?);
        let flat = if flat > 0 && skin.is_exact { self.curve(flat, &Matrix::IDENTITY)? } else { Vec::new() };
        let space = if space > 0 { self.curve(space, &outer)? } else { Vec::new() };
        self.ring(number, skin, &flat, &space)
    }

    /// The border of a bounded surface (141).
    fn boundary(&mut self, number: i64, skin: &Skin, outer: &Matrix) -> Result<Ring, Error> {
        let record = self.record(number)?;
        if record.kind != 141 {
            return Err(self.file.error(number, "this should be the border of a surface"));
        }
        let outer = self.place(number)?.then(outer);
        let (mut flat, mut space) = (Vec::new(), Vec::new());
        let mut at = 4;
        let wrong = |what: String| Error::new(format!("entry {number}, type 141"), what);
        for _ in 0..record.count(3).map_err(wrong)? {
            let (curve, sense) = (record.whole(at).map_err(wrong)?, record.whole(at + 1).map_err(wrong)?);
            let count = record.count(at + 2).map_err(wrong)?;
            let mut own = self.curve(curve, &outer)?;
            if sense == 2 {
                own.reverse();
                own.iter_mut().for_each(|piece| std::mem::swap(&mut piece.from, &mut piece.to));
            }
            space.extend(own);
            for i in 0..count {
                let curve = record.whole(at + 3 + i).map_err(wrong)?;
                if skin.is_exact {
                    flat.extend(self.curve(curve, &Matrix::IDENTITY)?);
                }
            }
            at += 3 + count;
        }
        self.ring(number, skin, &flat, &space)
    }

    fn ring(&mut self, number: i64, skin: &Skin, flat: &[Piece], space: &[Piece]) -> Result<Ring, Error> {
        let wrong = |what: String| self.file.error(number, what);
        let mut curves = Vec::new();
        for piece in space {
            curves.push(piece.segment().map_err(wrong)?);
        }
        if space.is_empty() {
            for piece in flat {
                let at = |t: f64| {
                    let p = piece.wave.at(t).0;
                    skin.base.at(p.x, p.y).p
                };
                // Along a pole there is no curve in space
                let part = |i: i32| at(piece.from + (piece.to - piece.from) * f64::from(i) / 8.0);
                if (1..=8).any(|i| (part(i) - part(0)).length() > 1e-6) {
                    curves.push(skin.base.curve(&piece.wave, piece.from, piece.to).map_err(wrong)?);
                }
            }
        }
        if curves.is_empty() {
            return Err(self.file.error(number, "a border without a curve that can be read"));
        }
        follow(&mut curves).map_err(|p| {
            self.file
                .error(number, format!("its curves do not follow each other near {:.4}, {:.4}, {:.4}", p.x, p.y, p.z))
        })?;
        let mut points: Vec<Vec3> = Vec::new();
        for piece in flat {
            points.extend((0..32).map(|i| piece.wave.at(piece.from + (piece.to - piece.from) * f64::from(i) / 32.0).0));
            points.push(piece.ends()[1]);
        }
        let mut area = None;
        // Curves in u and v that do not follow each other say nothing
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            let size = points.iter().map(|p| (*p - *first).length()).fold(0.0, f64::max);
            if (*first - *last).length() < 1e-3 * size {
                let twice = |i: usize| (points[i] - *first).cross(points[i + 1] - *first).z;
                let sum = (0..points.len() - 1).map(twice).sum::<f64>() / 2.0;
                area = (sum.abs() > 1e-9 * size * size).then_some(sum);
            }
        }
        Ok(Ring { curves, area })
    }

    /// Turns the borders so that the face lies on their left, seen from where u × v points. Files say that they do, and
    /// often they do not. Unless the border of the surface itself is the outline, that is the ring around the largest
    /// area: which one the file calls so is sometimes wrong. The others go around holes.
    fn settle(&mut self, skin: &Skin, rings: &mut [Ring], has_outline: bool, number: i64) -> Result<(), Error> {
        let borders: Vec<Vec<Segment>> = rings.iter().map(|ring| ring.curves.clone()).collect();
        let (surface, against) = known(skin, &borders).map_err(|what| self.file.error(number, what))?;
        let mut around = Vec::new();
        for (i, ring) in rings.iter_mut().enumerate() {
            ring.area = ring.area.or_else(|| match laid(&surface, &ring.curves) {
                Laid::Area(area) => Some(if against { -area } else { area }),
                Laid::Around(turns, height) => {
                    around.push((i, if against { -turns } else { turns }, height));
                    None
                }
                Laid::Nothing => None,
            });
        }
        let size = |i: usize| rings[i].area.unwrap_or(0.0).abs();
        // What runs around a tube is a border of the face as well, and then the others are holes
        let outline =
            (0..rings.len()).max_by(|&a, &b| size(a).total_cmp(&size(b))).filter(|_| has_outline && around.is_empty());
        for (i, ring) in rings.iter_mut().enumerate() {
            let wanted = if outline == Some(i) { 1.0 } else { -1.0 };
            if ring.area.is_some_and(|area| area * wanted < 0.0) {
                turn(&mut ring.curves);
            }
        }
        // Two that run around a tube: the lower one with u, the upper one against it
        if let [one, other] = around[..] {
            for (this, other) in [(one, other), (other, one)] {
                let wanted = if (this.2 < other.2) != against { 1.0 } else { -1.0 };
                if this.1 * wanted < 0.0 {
                    turn(&mut rings[this.0].curves);
                }
            }
        }
        Ok(())
    }
}

/// The surface of a skin as one of ours, see `Base::known`.
fn known(skin: &Skin, borders: &[Vec<Segment>]) -> Result<(Surface, bool), String> {
    let mut near = Vec::new();
    for curves in borders {
        let place = |curve: &Segment, s: f64| curve.curve.point(curve.start + (curve.end - curve.start) * s);
        near.extend(curves.iter().flat_map(|curve| [0.0, 0.25, 0.5, 0.75].map(|s| place(curve, s))));
    }
    skin.base.known(&near, &[])
}

fn turn(curves: &mut [Segment]) {
    curves.reverse();
    curves.iter_mut().for_each(|curve| *curve = curve.reversed());
}

/// Turns curves that lie the wrong way round in their row. The error is a place where nothing goes on.
fn follow(curves: &mut [Segment]) -> Result<(), Vec3> {
    let far = |a: Vec3, b: Vec3| (a - b).length();
    if curves.len() > 1 {
        let next = [curves[1].start_point(), curves[1].end_point()];
        let near = |p: Vec3| far(p, next[0]).min(far(p, next[1]));
        if near(curves[0].start_point()) < near(curves[0].end_point()) - APART {
            curves[0] = curves[0].reversed();
        }
    }
    for i in 1..curves.len() {
        let here = curves[i - 1].end_point();
        if far(curves[i].end_point(), here) < far(curves[i].start_point(), here) - 1e-9
            && far(curves[i].start_point(), here) > 1e-3
        {
            curves[i] = curves[i].reversed();
        }
        if far(curves[i].start_point(), here) > APART {
            return Err(here);
        }
    }
    let (first, last) = (curves[0].start_point(), curves[curves.len() - 1].end_point());
    if far(first, last) > APART { Err(last) } else { Ok(()) }
}

/// How a border lies in the u and v of our own surface.
enum Laid {
    Area(f64),
    /// It runs around so often, at this height.
    Around(f64, f64),
    Nothing,
}

fn laid(surface: &Surface, curves: &[Segment]) -> Laid {
    if let Surface::Plane { frame } = surface {
        let point =
            |curve: &Segment, s: f64| frame.local(curve.curve.point(curve.start + (curve.end - curve.start) * s));
        let points: Vec<Vec3> =
            curves.iter().flat_map(|curve| (0..32).map(|i| point(curve, f64::from(i) / 32.0))).collect();
        let twice = |i: usize| (points[i] - points[0]).cross(points[(i + 1) % points.len()] - points[0]).z;
        return Laid::Area((0..points.len()).map(twice).sum::<f64>() / 2.0);
    }
    let near = curves[0].curve.point((curves[0].start + curves[0].end) / 2.0);
    let Some(chart) = Chart::new(surface, near).or_else(|| Chart::of_spline(surface)) else { return Laid::Nothing };
    let edges = curves.iter().map(|curve| Edge { curve: curve.clone(), start: 0, end: 0 }).collect();
    let pieces = Pieces { edges, ..Pieces::default() };
    let sides: Vec<Side> = (0..curves.len() as u32).map(|edge| Side { edge, forward: true }).collect();
    let steps = chart.trace(&pieces, &sides, false);
    let turns = [chart.turns(0, &steps), chart.turns(1, &steps)];
    if turns[0] != 0 {
        let height = steps.iter().map(|step| step.at[1]).sum::<f64>() / steps.len() as f64;
        return Laid::Around(f64::from(turns[0]), height);
    }
    if turns[1] != 0 {
        let across = steps.iter().map(|step| step.at[0]).sum::<f64>() / steps.len() as f64;
        return Laid::Around(-f64::from(turns[1]), across);
    }
    let area = chart::area(&[steps]);
    let whole = [0, 1].map(|way| chart.turn(way)).iter().filter(|turn| turn.is_finite()).product::<f64>();
    if area.abs() > 1e-6 * whole { Laid::Area(area) } else { Laid::Nothing }
}
