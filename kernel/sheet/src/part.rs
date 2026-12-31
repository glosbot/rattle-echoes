// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a sheet is: flat panels and the bends between them, all of them laid out in one plane.

use crate::flat::{Axes, Borders, Move, NEAR, both, in_reach, left, more, size, up};
use crate::form::Form;
use crate::roll::Roll;
use crate::rule::Rule;
use area2d::Border;
use geom::{Curve, Frame};
use num::{Error, Result, Vec2, Vec3};

/// A bent sheet. Its flat pattern is what counts: every panel and every bend is an area in one plane, and the folded body
/// is worked out from them. So folding, unfolding and cutting in either state never lose anything.
///
/// The flat pattern lies in x and y, in millimetres. Its underside is at height 0 and its upper side at the thickness.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub(crate) rule: Rule,
    /// Where the flat pattern lies in space, as seen from the panel that stands still.
    pub(crate) place: Frame,
    pub(crate) root: usize,
    pub(crate) panels: Vec<Panel>,
    pub(crate) bends: Vec<Bend>,
    pub(crate) forms: Vec<Form>,
}

/// A part of the sheet that stays flat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel {
    /// Its areas in the flat pattern, mostly one: the outer border counter-clockwise, then its holes clockwise. Two prongs
    /// that are bent along one line are one panel with two areas.
    pub areas: Vec<Vec<Border>>,
}

/// A strip of the sheet that is bent around a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// A point of the line in the flat pattern where the bend begins, on the side of `from`.
    pub at: Vec2,
    /// The direction of that line, with length 1. The strip and the panel `to` lie to its left.
    pub along: Vec2,
    /// How wide the flat strip is, in millimetres.
    pub width: f64,
    /// By how much the sheet turns, in radians: above 0 it bends up, to its upper side, below 0 down.
    pub angle: f64,
    /// On the inner side of the bend, in millimetres.
    pub radius: f64,
    /// The panel on the side of the one that stands still.
    pub from: usize,
    /// The panel behind it. None where the sheet ends in the bend, as in a rolled hem.
    pub to: Option<usize>,
    /// Its areas in the flat pattern, as those of a panel.
    pub areas: Vec<Vec<Border>>,
}

impl Bend {
    pub(crate) fn axes(&self) -> Axes {
        Axes { at: self.at, along: self.along }
    }
}

/// One of the two kinds of parts, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Panel(usize),
    Bend(usize),
}

impl Sheet {
    /// A flat sheet: a plate with this outline. `borders` lie in the plane z = 0 of `place`, the outer one counter-clockwise
    /// and holes clockwise, as `sketch::Area` has them; the sheet fills the space from there to its thickness along z.
    ///
    /// Refused: borders that are open or cross, several areas that do not hang together, a rule without a thickness.
    pub fn flat(rule: &Rule, place: &Frame, borders: &[Border]) -> Result<Sheet> {
        rule.check()?;
        let square = |a: Vec3, b: Vec3| a.dot(b).abs() < 1e-9;
        let Frame { origin, x, y, z } = *place;
        if !(origin.is_finite() && square(x, y) && square(y, z) && square(x, z) && x.cross(y).dot(z) > 0.0) {
            return Err(Error::argument("a sheet needs a place with three axes at right angles, right-handed"));
        }
        if borders.iter().flatten().any(|(_, p)| p.start_point().z.abs() > 1e-6 || p.end_point().z.abs() > 1e-6) {
            return Err(Error::refused("the outline of a sheet has to lie in the plane z = 0"));
        }
        in_reach(borders)?;
        let areas = more(&[], borders)?;
        if areas.len() != 1 {
            return Err(Error::refused(format!("an outline of one sheet encloses one area, not {}", areas.len())));
        }
        let panel = Panel { areas };
        let sheet =
            Sheet { rule: rule.clone(), place: *place, root: 0, panels: vec![panel], bends: vec![], forms: vec![] };
        sheet.checked()
    }

    /// What holds for its bends.
    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Its flat parts. A bend names them by their places in this list.
    pub fn panels(&self) -> &[Panel] {
        &self.panels
    }

    /// Its bends, in the order in which they came.
    pub fn bends(&self) -> &[Bend] {
        &self.bends
    }

    /// The panel that stays where it is when the others are folded.
    pub fn standing(&self) -> usize {
        self.root
    }

    /// Another panel stands still from now on. The folded sheet stays where it is.
    pub fn stand_on(&self, panel: usize) -> Result<Sheet> {
        if panel >= self.panels.len() {
            return Err(Error::refused(format!("the sheet has no panel {panel}")));
        }
        let place = self.frames(&self.folded())?[panel];
        let mut sheet = self.clone();
        sheet.hang_on(panel);
        sheet.place = place;
        Ok(sheet)
    }

    /// Makes another panel the root: the bends on the way there are seen from their other side.
    pub(crate) fn hang_on(&mut self, panel: usize) {
        let mut at = panel;
        // Each step goes to the panel before it, so there are no more of them than bends
        for _ in 0..self.bends.len() {
            let Some(i) = self.bends.iter().position(|bend| bend.to == Some(at)) else { break };
            at = self.bends[i].from;
        }
        let (mut at, mut before) = (panel, None);
        for _ in 0..self.bends.len() {
            let is_way = |(i, bend): &(usize, &Bend)| bend.to == Some(at) && Some(*i) != before;
            let Some((i, _)) = self.bends.iter().enumerate().find(is_way) else { break };
            let bend = &mut self.bends[i];
            let next = bend.from;
            let axes = bend.axes();
            (bend.at, bend.along) = (axes.point(0.0, bend.width), -bend.along);
            (bend.from, bend.to) = (at, Some(next));
            (at, before) = (next, Some(i));
        }
        self.root = panel;
    }

    /// The share 1 for every bend: all of them as they are folded.
    pub(crate) fn folded(&self) -> Vec<f64> {
        vec![1.0; self.bends.len()]
    }

    /// How a bend is rolled up when only a share of its angle is bent. `frame` is the place of the panel before it.
    pub(crate) fn roll(&self, bend: usize, frame: Frame, share: f64) -> Roll {
        let Bend { at, along, width, angle, radius, .. } = self.bends[bend];
        Roll::new(frame, Axes { at, along }, width, angle, radius, self.rule.thickness, share)
    }

    /// Where the flat pattern lies as seen from each panel, when each bend is folded by a share of its angle: a point of
    /// the panel lies at `frame.point(x, y, height)`.
    pub(crate) fn frames(&self, shares: &[f64]) -> Result<Vec<Frame>> {
        let mut frames: Vec<Option<Frame>> = vec![None; self.panels.len()];
        frames[self.root] = Some(self.place);
        for _ in 0..self.panels.len() {
            let mut all = true;
            for (i, bend) in self.bends.iter().enumerate() {
                let Some(to) = bend.to else { continue };
                if frames[to].is_none() {
                    all = false;
                    if let Some(frame) = frames[bend.from] {
                        frames[to] = Some(self.roll(i, frame, shares[i]).behind()?);
                    }
                }
            }
            if all {
                break;
            }
        }
        let found = frames.into_iter().collect::<Option<Vec<_>>>();
        found.ok_or_else(|| Error::broken("a panel of the sheet hangs on nothing"))
    }

    /// Where the panel is in the folded sheet: the point (x, y) of the flat pattern lies at `frame.point(x, y, 0)` on its
    /// underside, and z leads to its upper side.
    pub fn panel_frame(&self, panel: usize) -> Result<Frame> {
        let frames = self.frames(&self.folded())?;
        frames.get(panel).copied().ok_or_else(|| Error::refused(format!("the sheet has no panel {panel}")))
    }

    /// Where a point of the flat pattern lies in the folded sheet. `height` counts from the underside, from 0 to the
    /// thickness. Refused for a point beside the sheet.
    pub fn folded_point(&self, flat: Vec2, height: f64) -> Result<Vec3> {
        let t = self.rule.thickness;
        if !(-1e-3..=t + 1e-3).contains(&height) {
            return Err(Error::refused(format!(
                "a height of {height} mm in a sheet of {t} mm: it counts from 0 to that"
            )));
        }
        let frames = self.frames(&self.folded())?;
        match self.part_at(flat)? {
            Part::Panel(i) => Ok(frames[i].point(Vec3::new(flat.x, flat.y, height))),
            Part::Bend(i) => Ok(self.roll(i, frames[self.bends[i].from], 1.0).point(flat, height)),
        }
    }

    /// Where a point on or in the folded sheet lies in the flat pattern, and its height above the underside. Of several
    /// parts it is the one that holds the point; a point more than 0.001 mm beside the sheet is refused.
    pub fn flat_point(&self, point: Vec3) -> Result<(Vec2, f64)> {
        let frames = self.frames(&self.folded())?;
        let t = self.rule.thickness;
        let is_in = |areas: &[Borders], flat: Vec2, height: f64| {
            Ok::<bool, Error>((-1e-3..=t + 1e-3).contains(&height) && holds(areas, flat, 1e-3)?)
        };
        for (panel, frame) in self.panels.iter().zip(&frames) {
            let p = frame.local(point);
            let flat = Vec2::new(p.x, p.y);
            if is_in(&panel.areas, flat, p.z)? {
                return Ok((flat, p.z));
            }
        }
        for (i, bend) in self.bends.iter().enumerate() {
            let (flat, height) = self.roll(i, frames[bend.from], 1.0).flat(point);
            if is_in(&bend.areas, flat, height)? {
                return Ok((flat, height));
            }
        }
        Err(Error::refused("the point does not lie on the sheet"))
    }

    pub(crate) fn part_at(&self, flat: Vec2) -> Result<Part> {
        for (i, panel) in self.panels.iter().enumerate() {
            if holds(&panel.areas, flat, 1e-3)? {
                return Ok(Part::Panel(i));
            }
        }
        for (i, bend) in self.bends.iter().enumerate() {
            if holds(&bend.areas, flat, 1e-3)? {
                return Ok(Part::Bend(i));
            }
        }
        Err(Error::refused(format!("the flat pattern has nothing at ({}, {})", flat.x, flat.y)))
    }

    pub(crate) fn parts(&self) -> impl Iterator<Item = (Part, &Vec<Borders>)> {
        let panels = self.panels.iter().enumerate().map(|(i, panel)| (Part::Panel(i), &panel.areas));
        panels.chain(self.bends.iter().enumerate().map(|(i, bend)| (Part::Bend(i), &bend.areas)))
    }

    /// The sheet if it can be made from one flat piece: no part lies on another one, and all hang together.
    pub(crate) fn checked(self) -> Result<Sheet> {
        let axes = Axes { at: Vec2::ZERO, along: Vec2::new(1.0, 0.0) };
        let parts: Vec<_> = self.parts().map(|(_, areas)| (areas, axes.span(areas.iter().flatten()))).collect();
        for (i, (areas, own)) in parts.iter().enumerate() {
            if areas.is_empty() {
                return Err(Error::refused("nothing is left of a part of the sheet"));
            }
            for (others, other) in &parts[i + 1..] {
                let apart = (0..2).any(|k| own[k][1] < other[k][0] + NEAR || other[k][1] < own[k][0] + NEAR);
                if apart {
                    continue;
                }
                let loops: Vec<Border> = others.iter().flatten().cloned().collect();
                let shared = size(&both(areas, &loops)?)?;
                if shared > 1e-4 {
                    return Err(Error::refused(format!(
                        "the flat pattern would lie on itself, on {shared:.4} mm²: such a sheet cannot be cut out of one piece"
                    )));
                }
            }
        }
        self.hangs_together()?;
        self.forms_fit()?;
        Ok(self)
    }

    /// Moves the whole flat pattern, and mirrors it when `by` does. The folded sheet stays where it is, but for a mirror:
    /// then its upper side becomes its underside.
    pub(crate) fn laid(&self, by: &Move) -> Result<Sheet> {
        let mut sheet = self.clone();
        let mirrored = by.x.cross(by.y) < 0.0;
        let areas = |areas: &[Borders]| {
            areas.iter().map(|borders| borders.iter().map(|b| by.border(b)).collect()).collect::<Result<Vec<Borders>>>()
        };
        for panel in &mut sheet.panels {
            panel.areas = areas(&panel.areas)?;
        }
        for bend in &mut sheet.bends {
            bend.areas = areas(&bend.areas)?;
            // The strip lies to the left of its line. After a mirror the line has to run the other way for that
            let sign = if mirrored { -1.0 } else { 1.0 };
            (bend.at, bend.along) = (by.point(bend.at), by.way(bend.along) * sign);
            bend.angle *= sign;
        }
        for form in &mut sheet.forms {
            // A louvre lies to the left of its slit, as a strip does
            let sign = if mirrored { -1.0 } else { 1.0 };
            (form.at, form.along) = (by.point(form.at), by.way(form.along) * sign);
            form.up = form.up != mirrored;
        }
        // The new x and y axes in space, so that every point stays where it is
        let (x, y) = (Vec2::new(by.x.x, by.y.x), Vec2::new(by.x.y, by.y.y));
        let Frame { origin, z, .. } = self.place;
        let flat = |v: Vec2| self.place.x * v.x + self.place.y * v.y;
        let z = if mirrored { -z } else { z };
        let raised = if mirrored { origin - z * self.rule.thickness } else { origin };
        let frame = Frame { origin: raised, x: flat(x), y: flat(y), z };
        sheet.place = Frame { origin: frame.point(-up(by.by)), ..frame };
        Ok(sheet)
    }

    /// The bends that begin at this panel, and the one that leads to it.
    pub(crate) fn bends_of(&self, panel: usize) -> impl Iterator<Item = usize> + '_ {
        let is_there = move |bend: &Bend| bend.from == panel || bend.to == Some(panel);
        self.bends.iter().enumerate().filter(move |(_, bend)| is_there(bend)).map(|(i, _)| i)
    }
}

/// Whether the areas hold a point, or it lies no further than `near` beside them.
pub(crate) fn holds(areas: &[Borders], p: Vec2, near: f64) -> Result<bool> {
    let mut rounds = 0.0;
    for (_, piece) in areas.iter().flatten().flatten() {
        let t = piece.nearest(up(p));
        if (piece.curve.point(t) - up(p)).length() <= near {
            return Ok(true);
        }
        rounds += winding(piece, p);
    }
    Ok(rounds.abs() > std::f64::consts::PI)
}

/// The angle by which one turns who looks from a point along a piece.
fn winding(piece: &geom::Segment, p: Vec2) -> f64 {
    let steps = match &piece.curve {
        Curve::Line { .. } => 1,
        Curve::Spline(spline) => 16 * spline.points.len(),
        _ => 64,
    };
    let at = |i: usize| {
        let q = piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / steps as f64);
        Vec2::new(q.x, q.y) - p
    };
    (0..steps).map(|i| (at(i).cross(at(i + 1))).atan2(at(i).dot(at(i + 1)))).sum()
}

/// The direction to the left of a border piece's way, for a straight one.
pub(crate) fn way_of(piece: &geom::Segment) -> Option<(Vec2, Vec2)> {
    let Curve::Line { .. } = piece.curve else { return None };
    let (a, b) = (piece.start_point(), piece.end_point());
    let along = (Vec2::new(b.x, b.y) - Vec2::new(a.x, a.y)).unit()?;
    Some((along, left(along)))
}
