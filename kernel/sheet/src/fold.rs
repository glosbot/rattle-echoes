// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bends inside of a panel: along a line, and in pairs as a jog.

use crate::flat::{Axes, Borders, NEAR, both, left, less};
use crate::part::{Bend, Panel, Sheet};
use num::{Error, Result, Vec2};
use std::f64::consts::PI;

/// Where the bend lies, as seen from the line that was drawn for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldLine {
    /// The line is the middle of the flat strip.
    Middle,
    /// The strip begins at the line and lies on its left, on the side that moves.
    Start,
    /// The strip ends at the line and lies on its right, on the side that stays.
    End,
}

/// A bend along a line across a panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    /// The panel, as a place in [`Sheet::panels`].
    pub panel: usize,
    /// A point of the line in the flat pattern.
    pub at: Vec2,
    /// Where the line leads. What lies to its left becomes a panel of its own.
    pub along: Vec2,
    /// By how much the sheet turns, in radians: above 0 up, below 0 down.
    pub angle: f64,
    /// The inner radius; the one of the rule when there is none.
    pub radius: Option<f64>,
    /// Where the strip lies.
    pub line: FoldLine,
}

/// Two bends side by side, one up and one down: a step in the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jog {
    /// The panel, as a place in [`Sheet::panels`].
    pub panel: usize,
    /// A point of the line at which the first bend begins, in the flat pattern.
    pub at: Vec2,
    /// Where the line leads. What lies to its left is lifted.
    pub along: Vec2,
    /// By how much the part to the left is lifted, in millimetres; below 0 it is lowered.
    pub height: f64,
    /// How steep the step is, in radians: above 0 and up to half a turn less.
    pub angle: f64,
    /// The inner radius of both bends; the one of the rule when there is none.
    pub radius: Option<f64>,
}

impl Sheet {
    /// The sheet bent along a line. Nothing is added to it and nothing taken away: the flat pattern stays the same. The line
    /// has no ends, so all parts of the panel that it crosses are bent. The side of the panel that hangs on the rest of the
    /// sheet stays, whichever side of the line it is; the new panel is the last one of [`Sheet::panels`].
    ///
    /// Refused: a strip that does not cross the panel or reaches over its end, a line across another bend.
    pub fn fold(&self, fold: &Fold) -> Result<Sheet> {
        let radius = fold.radius.unwrap_or(self.rule.radius);
        let width = self.rule.width(fold.angle, radius)?;
        let Some(panel) = self.panels.get(fold.panel) else {
            return Err(Error::refused(format!("the sheet has no panel {}", fold.panel)));
        };
        let line = Axes::new(fold.at, fold.along)?;
        let begins = match fold.line {
            FoldLine::Middle => -width / 2.0,
            FoldLine::Start => 0.0,
            FoldLine::End => -width,
        };
        let mut axes = Axes { at: line.point(0.0, begins), ..line };
        // The bend that leads to this panel is not turned round
        let parent = self.bends.iter().find(|bend| bend.to == Some(fold.panel));
        if let Some(parent) = parent {
            let [_, v] = axes.span(parent.areas.iter().flatten());
            if v[0] > 0.0 {
                axes = Axes { at: axes.point(0.0, width), along: -axes.along };
            }
        }
        let [[u0, u1], [v0, v1]] = axes.span(panel.areas.iter().flatten());
        let u = [u0 - 1.0, u1 + 1.0];
        if v0 >= -NEAR || v1 <= width + NEAR {
            return Err(Error::refused("the bend does not lie within the panel: nothing is left on one of its sides"));
        }
        let strip = axes.rectangle(u, [0.0, width])?;
        let beyond = axes.rectangle(u, [width, v1 + 1.0])?;
        let areas = both(&panel.areas, std::slice::from_ref(&strip))?;
        let moving = both(&panel.areas, std::slice::from_ref(&beyond))?;
        let standing = less(&panel.areas, &[axes.rectangle(u, [0.0, v1 + 1.0])?])?;
        if areas.is_empty() || moving.is_empty() || standing.is_empty() {
            return Err(Error::refused("the line does not cross the panel"));
        }
        let mut sheet = self.clone();
        let next = sheet.panels.len();
        for bend in &mut sheet.bends {
            if bend.from != fold.panel {
                continue;
            }
            let [_, v] = axes.span(bend.areas.iter().flatten());
            if v[0] >= width - NEAR && beside(&axes, bend, width) {
                bend.from = next;
            } else if v[1] > NEAR && !beside_standing(&axes, bend) {
                return Err(Error::refused("the line runs across another bend"));
            }
        }
        for form in sheet.forms.iter_mut().filter(|form| form.panel == fold.panel) {
            let v = axes.local(form.at).y;
            if v > width {
                form.panel = next;
            } else if v > 0.0 {
                return Err(Error::refused("a louvre or a dimple lies on the bend"));
            }
        }
        sheet.panels[fold.panel] = Panel { areas: standing };
        sheet.panels.push(Panel { areas: moving });
        sheet.bends.push(Bend {
            at: axes.at,
            along: axes.along,
            width,
            angle: fold.angle,
            radius,
            from: fold.panel,
            to: Some(next),
            areas,
        });
        sheet.checked()
    }

    /// The sheet with a step along a line. As with [`Sheet::fold`] the flat pattern stays the same, so the folded part becomes
    /// shorter. The height is that of each side of the sheet over itself.
    ///
    /// Refused: a height that the two bends pass already, and what [`Sheet::fold`] refuses.
    pub fn jog(&self, jog: &Jog) -> Result<Sheet> {
        let radius = jog.radius.unwrap_or(self.rule.radius);
        if !(jog.angle > 1e-6 && jog.angle < PI - 1e-6 && jog.height.is_finite()) {
            return Err(Error::refused("a jog needs an angle between 0 and half a turn"));
        }
        let rise = (2.0 * radius + self.rule.thickness) * (1.0 - jog.angle.cos());
        let between = (jog.height.abs() - rise) / jog.angle.sin();
        if !(between > NEAR) {
            return Err(Error::refused(format!(
                "a jog of {} mm: its two bends alone are {rise:.4} mm high",
                jog.height.abs()
            )));
        }
        let angle = jog.angle * jog.height.signum();
        let width = self.rule.width(angle, radius)?;
        let axes = Axes::new(jog.at, jog.along)?;
        let radius = Some(radius);
        let first = Fold { panel: jog.panel, at: jog.at, along: jog.along, angle, radius, line: FoldLine::Start };
        let sheet = self.fold(&first)?;
        // Where the panel hangs on the other side, the first bend has left it in place
        let at = axes.point(0.0, width + between);
        let panel = sheet.panel_with(&axes, width + between + width / 2.0, [jog.panel, sheet.panels.len() - 1])?;
        sheet.fold(&Fold { panel, at, along: jog.along, angle: -angle, radius, line: FoldLine::Start })
    }

    /// Which of the two panels lies at this height to the left of a line.
    fn panel_with(&self, axes: &Axes, v: f64, panels: [usize; 2]) -> Result<usize> {
        let is_there = |panel: &&usize| {
            let [_, own] = axes.span(self.panels[**panel].areas.iter().flatten());
            own[0] < v && v < own[1]
        };
        let found = panels.iter().find(is_there).copied();
        found.ok_or_else(|| Error::refused("the jog does not lie within the panel"))
    }

    /// Another angle and radius for a bend, with the same panels before and behind it. The flat strip gets the length that the
    /// rule gives it, and everything behind it moves in the flat pattern.
    pub fn bent_anew(&self, bend: usize, angle: f64, radius: f64) -> Result<Sheet> {
        let Some(old) = self.bends.get(bend).cloned() else {
            return Err(Error::refused(format!("the sheet has no bend {bend}")));
        };
        let width = self.rule.width(angle, radius)?;
        let axes = old.axes();
        let whole = old.areas.iter().flatten().all(|border| {
            border.iter().all(|(_, piece)| {
                crate::part::way_of(piece)
                    .is_some_and(|(way, _)| way.dot(old.along).abs() < 1e-9 || way.cross(old.along).abs() < 1e-9)
            })
        });
        if !whole {
            return Err(Error::missing("another length for a bend with a cut across it", "sheet"));
        }
        let mut sheet = self.clone();
        let stretch = |v: f64| {
            if v < NEAR {
                0.0
            } else if v > old.width - NEAR {
                width
            } else {
                v * width / old.width
            }
        };
        let areas = old.areas.iter().map(|borders| {
            let border = |border: &area2d::Border| {
                let corners = border.iter().map(|(_, piece)| {
                    let p = axes.local(crate::flat::down(piece.start_point()));
                    axes.point(p.x, stretch(p.y))
                });
                crate::flat::polygon(&corners.collect::<Vec<_>>())
            };
            borders.iter().map(border).collect::<Result<Borders>>()
        });
        let areas = areas.collect::<Result<Vec<_>>>()?;
        // A polygon runs counter-clockwise, a hole the other way
        let areas = crate::flat::more(&areas, &[])?;
        sheet.bends[bend] = Bend { width, angle, radius, areas, ..old.clone() };
        let by = left(old.along) * (width - old.width);
        let behind = sheet.behind(bend);
        let shift = crate::flat::Move { x: Vec2::new(1.0, 0.0), y: Vec2::new(0.0, 1.0), by };
        let moved = |areas: &[Borders]| {
            areas.iter().map(|b| b.iter().map(|b| shift.border(b)).collect()).collect::<Result<Vec<Borders>>>()
        };
        for panel in behind {
            sheet.panels[panel].areas = moved(&sheet.panels[panel].areas)?;
            for i in 0..sheet.bends.len() {
                if sheet.bends[i].from == panel {
                    sheet.bends[i].areas = moved(&sheet.bends[i].areas)?;
                    sheet.bends[i].at = sheet.bends[i].at + by;
                }
            }
            sheet.forms.iter_mut().filter(|form| form.panel == panel).for_each(|form| form.at = form.at + by);
        }
        sheet.checked()
    }

    /// The panels that hang on a bend, the nearest one first.
    pub(crate) fn behind(&self, bend: usize) -> Vec<usize> {
        let mut found: Vec<usize> = self.bends[bend].to.into_iter().collect();
        let mut next = 0;
        while let Some(&panel) = found.get(next) {
            found.extend(self.bends.iter().filter(|bend| bend.from == panel).filter_map(|bend| bend.to));
            next += 1;
        }
        found
    }
}

/// Whether the line at which a bend begins lies on the side that moves.
fn beside(axes: &Axes, bend: &Bend, width: f64) -> bool {
    line_of(axes, bend).iter().all(|v| *v > width - NEAR)
}

fn beside_standing(axes: &Axes, bend: &Bend) -> bool {
    line_of(axes, bend).iter().all(|v| *v < NEAR)
}

/// How far to the left of the axes the two ends of the line of a bend lie.
fn line_of(axes: &Axes, bend: &Bend) -> [f64; 2] {
    let [u, _] = bend.axes().span(bend.areas.iter().flatten());
    u.map(|u| axes.local(bend.axes().point(u, 0.0)).y)
}
