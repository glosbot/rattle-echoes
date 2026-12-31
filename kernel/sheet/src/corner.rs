// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners: between two flanges that stand beside each other, and those of the outline.

use crate::flange::{Edge, Flange};
use crate::flat::{Axes, NEAR, circle, down, left, less, line, more, polygon, up};
use crate::part::{Sheet, way_of};
use crate::rule::TEAR;
use area2d::Border;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};

/// How two walls end at their common corner. Their ends are cut square to the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corner {
    /// Both end at the same distance from the corner, with this gap between their inner edges, in millimetres.
    Meet {
        /// Above 0: two walls that touch in a line are no solid.
        gap: f64,
    },
    /// The first wall goes on over the end of the second one.
    Overlap {
        /// Between the inner side of the first wall and the end of the second one, above 0.
        gap: f64,
        /// How much of the thickness of the second wall is covered: 1 reaches its outer side, 0 ends at its inner one.
        share: f64,
    },
}

/// What is cut out of the panel between two flanges, where their two bends would run into each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CornerRelief {
    /// Only what both bends take. The relief of the rule beside each bend is cut as ever when the bend begins in the edge.
    Plain,
    /// A square with this side, in millimetres, around the point where the two bends begin.
    Square(f64),
    /// A hole with this diameter around that point.
    Round(f64),
}

impl Sheet {
    /// Flanges at several edges of one panel at once. Where two of the edges meet in a corner that points outwards, both bends
    /// end before they run into each other, `corner` says how the two legs are closed there, and `relief` what is cut out of
    /// the panel. The new panels are the last ones, in the order of the edges.
    ///
    /// Refused: edges of several panels, a corner that points inwards (the two flanges would come from the same place of the
    /// flat sheet), and what [`Sheet::flange`] refuses.
    pub fn flanges(
        &self,
        edges: &[Edge],
        flange: &Flange,
        corner: Option<Corner>,
        relief: CornerRelief,
    ) -> Result<Sheet> {
        let Some(first) = edges.first() else { return Err(Error::refused("flanges need an edge")) };
        if edges.iter().any(|edge| edge.panel != first.panel) {
            return Err(Error::refused("the edges of flanges that are made together belong to one panel"));
        }
        edges.iter().try_for_each(|edge| self.is_free(edge))?;
        let chain = self.flange_chain(flange)?;
        let back = self.setback(&chain.legs[0], chain.position)?;
        let count = edges.len();
        // For each edge, in its axes: from where to where it reaches
        let mut ranges = Vec::new();
        for edge in edges {
            let length = edge.length();
            ranges.push(match flange.extent {
                crate::Extent::Full => [0.0, length],
                crate::Extent::Middle(width) => [(length - width) / 2.0, (length + width) / 2.0],
                crate::Extent::Offsets(start, end) => [end, length - start],
            });
        }
        let clear = (self.rule.gap / 2.0).max(TEAR);
        let mut meetings = Vec::new();
        let mut away: Vec<Border> = Vec::new();
        let mut holes: Vec<Border> = Vec::new();
        for i in 0..count {
            for j in 0..count {
                if i == j || (edges[i].end - edges[j].start).length() > NEAR {
                    continue;
                }
                let (one, two) = (edges[i].axes()?, edges[j].axes()?);
                let turn = -one.along;
                if turn.cross(-two.along) < 1e-9 {
                    return Err(Error::refused(
                        "two flanges at a corner that points inwards would come from one place of the flat sheet",
                    ));
                }
                let Some(at) = crossing(&one, -back, &two, -back) else { continue };
                let (u, v) = (one.local(at).x, two.local(at).x);
                let (low, high) = (ranges[i][0].max(u + clear), ranges[j][1].min(v - clear));
                if ranges[i][0] > u + clear || ranges[j][1] < v - clear {
                    continue; // One of them ends before the corner
                }
                let corners = [
                    edges[i].end,
                    one.point(low, 0.0),
                    one.point(low, -back),
                    at,
                    two.point(high, -back),
                    two.point(high, 0.0),
                ];
                if back > NEAR {
                    away.push(polygon(&corners)?);
                }
                (ranges[i][0], ranges[j][1]) = (low, high);
                match relief {
                    CornerRelief::Plain => {}
                    CornerRelief::Square(side) if side > NEAR && side.is_finite() => {
                        let own = Axes { at, ..one };
                        holes.push(own.rectangle([-side / 2.0, side / 2.0], [-side / 2.0, side / 2.0])?);
                    }
                    CornerRelief::Round(wide) if wide > NEAR && wide.is_finite() => holes.push(circle(at, wide / 2.0)),
                    _ => return Err(Error::refused("a corner relief needs a size")),
                }
                meetings.push((i, j));
            }
        }
        let mut sheet = self.clone();
        let own = &mut sheet.panels[first.panel].areas;
        *own = less(own, &away)?;
        let first_new = sheet.panels.len();
        for (edge, range) in edges.iter().zip(&ranges) {
            let axes = edge.axes()?;
            // The corners are gone, and the edges are as long as what is left of them
            let near = sheet.edges()?.into_iter().find(|other| {
                let ends = [other.end, other.start].map(|p| axes.local(p));
                other.panel == edge.panel
                    && ends.iter().all(|p| p.y.abs() < NEAR)
                    && ends[0].x < range[0] + NEAR
                    && ends[1].x > range[1] - NEAR
            });
            let near = near.ok_or_else(|| Error::refused("nothing of an edge is left between its corners"))?;
            let shift = axes.local(near.end).x;
            let range = [range[0] - shift, range[1] - shift];
            sheet = sheet.attached(&near, &chain, back, range)?;
        }
        if let Some(corner) = corner {
            let width = self.rule.width(chain.legs[0].angle, chain.legs[0].radius)?;
            let middle = width - back + chain.legs[0].length / 2.0;
            for (i, j) in meetings {
                let (one, two) = (edges[i].axes()?, edges[j].axes()?);
                let a = sheet.side_of(first_new + i, one.point(ranges[i][0], middle), one.along)?;
                let b = sheet.side_of(first_new + j, two.point(ranges[j][1], middle), two.along)?;
                sheet = sheet.close_corner(&a, &b, &corner)?;
            }
        }
        // At last, because a large relief reaches into the walls
        if !holes.is_empty() {
            sheet = sheet.cut(&holes)?;
        }
        Ok(sheet)
    }

    /// The free edge of a panel nearest to a point, of those that run across a direction.
    fn side_of(&self, panel: usize, near: Vec2, across: Vec2) -> Result<Edge> {
        let mut best: Option<(f64, Edge)> = None;
        for edge in self.edges()?.into_iter().filter(|edge| edge.panel == panel) {
            let axes = edge.axes()?;
            if axes.along.dot(across).abs() > 0.9 {
                continue;
            }
            let p = axes.local(near);
            let distance = Vec2::new(p.x - p.x.clamp(0.0, edge.length()), p.y).length();
            if best.is_none_or(|(least, _)| distance < least) {
                best = Some((distance, edge));
            }
        }
        best.map(|(_, edge)| edge).ok_or_else(|| Error::refused("a flange has no side at the corner"))
    }

    /// Two walls that stand beside each other, brought to their common corner: each side edge moves to where `corner` wants
    /// it, longer or shorter, and leans when the walls do. The neighbours of the edges go on in their own direction.
    ///
    /// Refused: walls in parallel planes, a gap of 0, an edge that would have to go back further than its neighbours are long.
    pub fn close_corner(&self, first: &Edge, second: &Edge, corner: &Corner) -> Result<Sheet> {
        self.is_free(first)?;
        self.is_free(second)?;
        if first.panel == second.panel {
            return Err(Error::refused("a corner lies between two panels"));
        }
        let t = self.rule.thickness;
        let frames = self.frames(&self.folded())?;
        let (one, two) = (frames[first.panel], frames[second.panel]);
        let middle = |edge: &Edge, frame: &Frame| -> Result<Vec3> {
            let axes = Axes::new(Vec2::ZERO, Vec2::new(1.0, 0.0))?;
            let [x, y] = axes.span(self.panels[edge.panel].areas.iter().flatten());
            Ok(frame.point(Vec3::new((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, t / 2.0)))
        };
        let (centre_one, centre_two) = (middle(first, &one)?, middle(second, &two)?);
        // The inner side of each wall is the one towards the other wall
        let inner = |frame: &Frame, other: Vec3| if frame.local(other).z > t / 2.0 { t } else { 0.0 };
        let (high_one, high_two) = (inner(&one, centre_two), inner(&two, centre_one));
        let out = |frame: &Frame, high: f64| if high > 0.0 { -frame.z } else { frame.z };
        let (out_one, out_two) = (out(&one, high_one), out(&two, high_two));
        let Some(along) = one.z.cross(two.z).unit().filter(|_| one.z.cross(two.z).length() > 1e-6) else {
            return Err(Error::refused("two walls in parallel planes have no corner"));
        };
        // A point of the line in which the two inner sides cross
        let (p, q) = (one.point(Vec3::Z * high_one), two.point(Vec3::Z * high_two));
        let across = along.cross(one.z);
        let at = p + across * ((q - p).dot(two.z) / across.dot(two.z));
        // From there into each of the walls
        let into = |frame: &Frame, centre: Vec3| {
            let way = along.cross(frame.z);
            if (centre - at).dot(way) < 0.0 { -way } else { way }
        };
        let (way_one, way_two) = (into(&one, centre_one), into(&two, centre_two));
        let (cos_out, sine) = (out_one.dot(out_two), way_one.cross(way_two).length());
        let half = ((1.0 - way_one.dot(way_two)) / 2.0).max(0.0).sqrt();
        let lean = (t * cos_out).max(0.0);
        let (from_one, from_two) = match *corner {
            Corner::Meet { gap } => {
                if !(gap > NEAR && gap.is_finite()) {
                    return Err(Error::refused("two walls that meet at a corner need a gap"));
                }
                (gap / (2.0 * half), gap / (2.0 * half))
            }
            Corner::Overlap { gap, share } => {
                if !(gap > NEAR && gap.is_finite() && (0.0..=1.0).contains(&share)) {
                    return Err(Error::refused("walls that overlap need a gap, and a share from 0 to 1"));
                }
                (-share * (t - lean) / sine, (gap + lean) / sine)
            }
        };
        let mut sheet = self.clone();
        for (edge, frame, way, from) in [(first, &one, way_one, from_one), (second, &two, way_two, from_two)] {
            let flat = |p: Vec3| down(frame.local(p));
            let line = Axes::new(flat(at + way * from), flat(at + along) - flat(at))?;
            sheet.move_edge(edge, &line)?;
        }
        sheet.checked()
    }

    /// Moves a free edge onto another line. What lies beside it goes on, or is cut off.
    pub(crate) fn move_edge(&mut self, edge: &Edge, to: &Axes) -> Result<()> {
        let areas = &self.panels[edge.panel].areas;
        let same = |a: Vec2, b: Vec2| (a - b).length() < 1e-4;
        let missing = || Error::refused("the side of a panel is gone");
        let mut found = None;
        for border in areas.iter().flatten() {
            let count = border.len();
            for i in 0..count {
                let piece = &border[i].1;
                if same(down(piece.start_point()), edge.start) && same(down(piece.end_point()), edge.end) {
                    found = Some((border[(i + count - 1) % count].1.clone(), border[(i + 1) % count].1.clone()));
                }
            }
        }
        let (before, after) = found.ok_or_else(missing)?;
        let mut ends = [edge.start, edge.end];
        for (end, beside, backwards) in [(0, &before, true), (1, &after, false)] {
            let Some((way, _)) = way_of(beside) else {
                return Err(Error::missing("a corner beside a curve", "sheet"));
            };
            let own = Axes { at: ends[end], along: way };
            let Some(place) = crossing(&own, 0.0, to, 0.0) else {
                return Err(Error::refused("a side of a panel runs along the line where it should end"));
            };
            let far = own.local(place).x * if backwards { -1.0 } else { 1.0 };
            if far > (beside.end - beside.start).abs() - NEAR {
                return Err(Error::refused("a side of a panel would have to go back further than the panel is wide"));
            }
            ends[end] = place;
        }
        let axes = edge.axes()?;
        let side = ends.map(|p| axes.local(p).y);
        let areas = &mut self.panels[edge.panel].areas;
        let mut put = |corners: &[Vec2], grows: bool| -> Result<()> {
            // A sliver without area changes nothing
            let Ok(part) = polygon(corners) else { return Ok(()) };
            *areas = if grows { more(areas, &[part])? } else { less(areas, &[part])? };
            Ok(())
        };
        let [start, end] = ends;
        if side[0] * side[1] < -NEAR * NEAR {
            let share = side[0] / (side[0] - side[1]);
            let middle = start + (end - start) * share;
            put(&[edge.start, start, middle], side[0] > 0.0)?;
            put(&[edge.end, end, middle], side[1] > 0.0)
        } else {
            let grows = side[0] + side[1] > 0.0;
            if side[0].abs().max(side[1].abs()) < NEAR {
                return Ok(());
            }
            put(&[edge.start, start, end, edge.end], grows)
        }
    }

    /// The corners of the panels that lie between two straight free edges, in the flat pattern: those that can be rounded and
    /// bevelled.
    pub fn corners(&self) -> Result<Vec<Vec2>> {
        let free = self.edges()?;
        let same = |a: Vec2, b: Vec2| (a - b).length() < NEAR;
        let mut found = Vec::new();
        for edge in &free {
            for other in &free {
                let is_next = other.panel == edge.panel && same(edge.end, other.start);
                let turn = (edge.end - edge.start).cross(other.end - other.start);
                if is_next && turn.abs() > 1e-9 * edge.length() * other.length() && !self.is_at_bend(edge.end) {
                    found.push(edge.end);
                }
            }
        }
        Ok(found)
    }

    fn is_at_bend(&self, p: Vec2) -> bool {
        self.bends.iter().any(|bend| {
            let ends = bend.areas.iter().flatten().flatten().flat_map(|(_, s)| [s.start_point(), s.end_point()]);
            ends.into_iter().any(|end| (down(end) - p).length() < NEAR)
        })
    }

    /// The sheet with some corners of its outline rounded with an arc that touches both sides, pointing outwards or inwards.
    /// Each corner is given by its place in the flat pattern, see [`Sheet::corners`].
    ///
    /// Refused: a place without a corner between two straight free edges, a radius that leaves nothing of an edge.
    pub fn round_corners(&self, corners: &[Vec2], radius: f64) -> Result<Sheet> {
        if !(radius > NEAR && radius.is_finite()) {
            return Err(Error::refused(format!("a corner cannot be rounded with a radius of {radius} mm")));
        }
        self.changed(corners, |at, before, after| {
            let turn = before.cross(after).atan2(before.dot(after));
            let back = radius * (turn.abs() / 2.0).tan();
            let (from, to) = (at - before * back, at + after * back);
            let centre = from + left(before) * (radius * turn.signum());
            let start = (from - centre).y.atan2((from - centre).x);
            let frame = Frame { origin: up(centre), ..Frame::WORLD };
            let arc = Segment { curve: Curve::Circle { frame, radius }, start, end: start + turn };
            Ok((from, to, arc))
        })
    }

    /// The same with a straight bevel. `back` says how much of the edge before the corner and of the one behind it goes, in
    /// millimetres; the outline runs with the sheet on its left.
    pub fn bevel_corners(&self, corners: &[Vec2], back: [f64; 2]) -> Result<Sheet> {
        if !back.iter().all(|x| *x > NEAR && x.is_finite()) {
            return Err(Error::refused("a bevel needs two lengths above 0"));
        }
        self.changed(corners, |at, before, after| {
            let (from, to) = (at - before * back[0], at + after * back[1]);
            Ok((from, to, line(up(from), up(to))?))
        })
    }

    /// Puts another piece in the place of each corner. `piece` gets the corner and the directions of the edges before and
    /// behind it, and tells where they end now.
    fn changed(
        &self,
        corners: &[Vec2],
        piece: impl Fn(Vec2, Vec2, Vec2) -> Result<(Vec2, Vec2, Segment)>,
    ) -> Result<Sheet> {
        let there = self.corners()?;
        let mut sheet = self.clone();
        for corner in corners {
            let near = there.iter().find(|p| (**p - *corner).length() < 1e-3);
            let at = *near.ok_or_else(|| {
                Error::refused(format!("no corner between two straight free edges at ({}, {})", corner.x, corner.y))
            })?;
            let mut done = false;
            for border in sheet.panels.iter_mut().flat_map(|panel| panel.areas.iter_mut().flatten()) {
                let count = border.len();
                let is_it = |i: &usize| (down(border[*i].1.end_point()) - at).length() < NEAR;
                let Some(i) = (0..count).find(is_it) else { continue };
                let next = (i + 1) % count;
                let ways = [i, next].map(|k| way_of(&border[k].1).map(|(way, _)| way));
                let [Some(before), Some(after)] = ways else { continue };
                let (from, to, new) = piece(at, before, after)?;
                let (start, end) = (down(border[i].1.start_point()), down(border[next].1.end_point()));
                if (from - start).dot(before) < NEAR || (end - to).dot(after) < NEAR {
                    return Err(Error::refused("nothing would be left of an edge beside a corner"));
                }
                border[i].1 = line(up(start), up(from))?;
                border[next].1 = line(up(to), up(end))?;
                border.insert(i + 1, (0, new));
                done = true;
                break;
            }
            if !done {
                return Err(Error::refused("two of the corners are the same one"));
            }
        }
        sheet.checked()
    }
}

/// Where two lines cross, each this far to the left of its axes. `None` when they run along each other.
pub(crate) fn crossing(one: &Axes, v: f64, two: &Axes, w: f64) -> Option<Vec2> {
    let (p, q) = (one.point(0.0, v), two.point(0.0, w));
    let sine = one.along.cross(two.along);
    (sine.abs() > 1e-9).then(|| p + one.along * ((q - p).cross(two.along) / sine))
}
