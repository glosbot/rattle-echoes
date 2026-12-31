// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat map of a face and its borders on it, for faces of every kind: the maps are those of `faces`.

use super::lines::Lines;
use crate::faces::outline::{Outline, Ring, outline};
use crate::faces::sheet::Sheet;
use crate::faces::{tips, tips_of_tube};
use geom::{Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::PI;

/// A closed border of a face with the face on its left, seen from the side to which the normal of the surface points.
pub(super) struct Border {
    pub numbers: Vec<u32>,
    pub points: Vec<Vec3>,
    /// The place on the exact edge between each point and the next.
    pub between: Vec<Vec3>,
    /// The edge of each step, and which of its steps it is, counted from its start.
    pub steps: Vec<(u32, u32)>,
}

impl Border {
    /// `sides` are the edges, each with "walked from its end to its start".
    pub fn new(lines: &Lines, sides: impl Iterator<Item = (u32, bool)>) -> Border {
        let mut border = Border { numbers: Vec::new(), points: Vec::new(), between: Vec::new(), steps: Vec::new() };
        for (edge, backwards) in sides {
            let (of, middles) = (&lines.of[edge as usize], &lines.middles[edge as usize]);
            let count = middles.len();
            for i in 0..count {
                let step = if backwards { count - 1 - i } else { i };
                let number = of[if backwards { step + 1 } else { step }];
                border.numbers.push(number);
                border.points.push(lines.points[number as usize]);
                border.between.push(middles[step]);
                border.steps.push((edge, step as u32));
            }
        }
        border
    }

    /// The border on a map.
    fn ring(&self, sheet: &Sheet) -> Ring {
        let mut at: Vec<Vec2> = Vec::with_capacity(self.points.len());
        let mut last = None;
        let period = sheet.period();
        let round = period != [0.0; 2];
        for (p, middle) in self.points.iter().zip(&self.between) {
            let place = sheet.place(*p, last);
            at.push(place);
            // On the way to the next point, so that no step goes around half of the surface
            last = Some(if round { sheet.place(*middle, Some(place)) } else { place });
        }
        if let Sheet::Fan(_) = sheet {
            // The search for the parameters of the tip can end a little beside it
            let tip = sheet.foot(Vec2::ZERO);
            for (at, p) in at.iter_mut().zip(&self.points) {
                if (*p - tip).length() < 1e-6 && at.length() < 1e-2 {
                    *at = Vec2::ZERO;
                }
            }
        }
        let end = sheet.place(self.points[0], last);
        let turns = |d: f64, period: f64| if period > 0.0 { (d / period).round() * period } else { 0.0 };
        let turn = Vec2::new(turns(end.x - at[0].x, period[0]), turns(end.y - at[0].y, period[1]));
        Ring { at, points: self.numbers.clone(), turn }
    }
}

/// The map of a face, the area that its borders enclose there, and the tip of the surface that lies inside of it.
pub(super) struct Chart<'a> {
    pub sheet: Sheet<'a>,
    pub outline: Outline,
    pub tip: Option<Vec3>,
}

/// The map for a face with these borders, at least one.
pub(super) fn chart<'a>(surface: &'a Surface, borders: &[Border]) -> Result<Chart<'a>> {
    let rings = |sheet: &Sheet| borders.iter().map(|border| border.ring(sheet)).collect::<Vec<Ring>>();
    let (sheet, tip) = match surface {
        Surface::Plane { frame } => (Sheet::Flat(*frame), None),
        Surface::Sphere { frame, radius } => (ball(frame, *radius, borders)?, None),
        _ => {
            let near = |p: Vec3| borders.iter().flat_map(|b| &b.points).any(|q| (p - *q).length() < 1e-4);
            let tips = if let Surface::Torus { .. } = surface { tips_of_tube(surface) } else { tips(surface) };
            let places: Vec<Vec3> = borders.iter().flat_map(|border| border.points.iter().copied()).collect();
            let rolled = Sheet::rolled(surface, &places);
            let alone = || borders.iter().filter(|border| border.ring(&rolled).runs_around()).count() == 1;
            let both =
                matches!(surface, Surface::Torus { .. }) && !tips.is_empty() && tips.iter().all(|tip| near(tip.point));
            if both {
                slice(surface, borders).ok_or_else(|| Error::missing("a slice of a tube over both tips", "body"))?
            } else if tips.iter().any(|tip| near(tip.point)) || (!tips.is_empty() && alone()) {
                let found = tips.iter().find_map(|tip| {
                    let sheet = Sheet::fan(surface, *tip, false).with_true_angle();
                    let rings = rings(&sheet);
                    let area: f64 = rings.iter().map(Ring::area).sum();
                    let touches = rings.iter().flat_map(|ring| &ring.at).filter(|at| **at == Vec2::ZERO).count();
                    let around = rings.iter().any(|ring| ring.holds(Vec2::ZERO));
                    let fits = area > 0.0 && touches < 2 && (touches == 1 || around);
                    fits.then_some((sheet, (touches == 0).then_some(tip.point)))
                });
                found.ok_or_else(|| Error::missing("a face whose border comes to a tip more than once", "body"))?
            } else {
                (rolled, None)
            }
        }
    };
    let outline = outline(rings(&sheet), &sheet)?;
    Ok(Chart { sheet, outline, tip })
}

/// The map of a face that reaches from one tip of a tube to the other. The borders say only whether they run around the
/// slice or around the rest of the turn, so both middles are tried.
fn slice<'a>(surface: &'a Surface, borders: &[Border]) -> Option<(Sheet<'a>, Option<Vec3>)> {
    let Surface::Torus { frame, .. } = surface else { return None };
    let all = borders.iter().flat_map(|border| &border.points);
    let sum = all.fold(Vec3::ZERO, |sum, p| sum + frame.local(*p));
    let middle = sum.y.atan2(sum.x);
    [middle, middle + PI].into_iter().find_map(|middle| {
        let sheet = Sheet::slice(surface, middle)?;
        let area: f64 = borders.iter().map(|border| border.ring(&sheet).area()).sum();
        (area > 0.0).then_some((sheet, None))
    })
}

/// The map of a ball from a middle that leaves out a point outside of the face, as far from its borders as can be.
fn ball<'a>(frame: &Frame, radius: f64, borders: &[Border]) -> Result<Sheet<'a>> {
    let mut ways = Vec::new();
    for i in 0..27 {
        ways.extend(Vec3::new((i % 3) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i / 9) as f64 - 1.0).unit());
    }
    for border in borders {
        let sum = border.points.iter().fold(Vec3::ZERO, |sum, p| sum + (*p - frame.origin));
        if let Some(way) = sum.unit() {
            ways.extend([way, -way]);
        }
    }
    let far = |way: Vec3| {
        let points = borders.iter().flat_map(|border| border.points.iter().chain(&border.between));
        points.map(|p| (*p - (frame.origin + way * radius)).length()).fold(f64::INFINITY, f64::min)
    };
    let mut ways: Vec<(f64, Vec3)> = ways.into_iter().map(|way| (far(way), way)).collect();
    ways.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (distance, way) in ways {
        let sheet = Sheet::ball(frame, radius, -way)?;
        if distance < 1e-6 * radius {
            break;
        }
        // The point is outside when the borders enclose an area to their left that does not reach it
        let area: f64 = borders.iter().map(|border| border.ring(&sheet).area()).sum();
        if area > 0.0 {
            return Ok(sheet);
        }
    }
    Err(Error::missing("a face that covers almost all of a sphere", "body"))
}
