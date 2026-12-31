// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two sheets joined by a bend.

use crate::flange::Edge;
use crate::flat::{Axes, Move, NEAR, down};
use crate::part::{Bend, Sheet};
use crate::roll::Roll;
use crate::rule::to_corner;
use num::{Error, Result, Vec2, Vec3};

impl Sheet {
    /// This sheet and another one, joined by a bend between two free edges. The panels at both edges grow or shrink in their
    /// planes until the bend fits between them. Where one edge reaches further to the side than the other, the bend is as wide
    /// as what both have. The rule and the place of this sheet stay; the panels and bends of the other one follow behind its
    /// own, and the new bend is the last one.
    ///
    /// Refused: sheets of different thickness, edges that do not run along the line in which the two planes cross, planes that
    /// are parallel, edges that lie side by side without a common part, a turn of the panels that no bend can make.
    pub fn joined_by_bend(&self, edge: &Edge, other: &Sheet, other_edge: &Edge, radius: Option<f64>) -> Result<Sheet> {
        self.is_free(edge)?;
        other.is_free(other_edge)?;
        let t = self.rule.thickness;
        if (other.rule.thickness - t).abs() > 1e-6 {
            return Err(Error::refused(format!("a bend cannot join sheets of {t} mm and {} mm", other.rule.thickness)));
        }
        let radius = radius.unwrap_or(self.rule.radius);
        let one = self.frames(&self.folded())?[edge.panel];
        let two = other.frames(&other.folded())?[other_edge.panel];
        let axes = edge.axes()?;
        let far = other_edge.axes()?;
        let space = |frame: &geom::Frame, way: Vec2| frame.vector(crate::flat::up(way));
        let along = space(&one, axes.along);
        let (out, back) = (space(&one, crate::flat::left(axes.along)), -space(&two, crate::flat::left(far.along)));
        if one.z.cross(two.z).length() < 1e-6 {
            return Err(Error::refused("two sheets in parallel planes cannot be joined by one bend"));
        }
        if along.cross(space(&two, far.along)).length() > 1e-6 || back.dot(along).abs() > 1e-6 {
            return Err(Error::refused("the two edges do not run along the line in which their sheets cross"));
        }
        // Where the sheet leads behind the bend, seen from the first panel
        let angle = back.dot(one.z).atan2(back.dot(out));
        let normal = one.z * angle.cos() - out * angle.sin();
        // The other sheet may lie with its upper side down
        let is_turned = normal.dot(two.z) < 0.0;
        let height = if is_turned { t } else { 0.0 };
        let under = two.point(Vec3::Z * height);
        // The undersides cross this far from the edge
        let start = one.point(crate::flat::up(edge.end));
        let reach = (under - start).dot(normal) / out.dot(normal);
        let outer = if angle > 0.0 { radius + t } else { radius };
        let before = to_corner(angle, outer)?;
        let width = self.rule.width(angle, radius)?;
        let mut sheet = self.clone();
        sheet.move_edge(edge, &Axes { at: axes.point(0.0, reach - before), ..axes })?;
        let begin = Axes { at: axes.point(0.0, reach - before), ..axes };
        let behind = Roll::new(one, begin, width, angle, radius, t, 1.0).behind()?;
        // From the flat pattern of the other sheet into this one
        let way = |v: Vec3| Vec2::new(v.dot(behind.x), v.dot(behind.y));
        let by = Move { x: way(two.x), y: way(two.y), by: down(behind.local(two.origin)) };
        let mut other = other.clone();
        other.hang_on(other_edge.panel);
        let mut other = other.laid(&by)?;
        // Its edge runs the other way round after a mirror
        let (a, b) = (by.point(other_edge.start), by.point(other_edge.end));
        let moved = if is_turned { (b, a) } else { (a, b) };
        let moved = Edge { panel: other_edge.panel, start: moved.0, end: moved.1 };
        other.move_edge(&moved, &Axes { at: begin.point(0.0, width), ..begin })?;
        let range = |p: Vec2, q: Vec2| {
            let (p, q) = (axes.local(p).x, axes.local(q).x);
            [p.min(q), p.max(q)]
        };
        let (own, others) = (range(edge.start, edge.end), range(moved.start, moved.end));
        let range = [own[0].max(others[0]), own[1].min(others[1])];
        if range[1] - range[0] < NEAR {
            return Err(Error::refused("the two edges have no part side by side"));
        }
        let panels = sheet.panels.len();
        sheet.panels.append(&mut other.panels);
        for mut bend in other.bends {
            bend.from += panels;
            bend.to = bend.to.map(|to| to + panels);
            sheet.bends.push(bend);
        }
        for mut form in other.forms {
            form.panel += panels;
            sheet.forms.push(form);
        }
        sheet.bends.push(Bend {
            at: begin.at,
            along: begin.along,
            width,
            angle,
            radius,
            from: edge.panel,
            to: Some(panels + other_edge.panel),
            areas: vec![vec![begin.rectangle(range, [0.0, width])?]],
        });
        sheet.checked()
    }
}
