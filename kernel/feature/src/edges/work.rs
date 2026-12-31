// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::clipped::{self, clipped};
use super::corner::{End, Stop};
use super::cut::{Cut, crossing};
use super::ending::Walls;
use super::ends::{behind, meets, slanted};
use super::path::Path;
use super::skin::{Piece, Skin, Strip};
use super::tool::{Row, Tool, between, fan, filled, finer};
use super::wall::clear;
use super::wide::Spare;
use super::{MARGIN, SAME, SLIGHT, agree, missing};
use body::{Body, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Fault, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// How near the points along a rounding around an axis follow their circles; the points across it use up the rest.
const AROUND: f64 = 0.6 * DISTANCE;

/// What is needed to make the tools.
pub(crate) struct Work<'a> {
    pub shapes: &'a Shapes,
    pub body: &'a Body,
    pub topology: &'a Topology,
    /// All edges of the step.
    pub cuts: &'a [Cut],
    pub skin: Skin<'a>,
    /// The surface of what stands in the air.
    pub air: u32,
    /// Those of `Stop::Walls`.
    pub walls: &'a [Walls],
    /// Straight edges whose tools stand clear of round walls beside them, because the facets of these change where
    /// another tool of the step ends there.
    pub clear: Vec<u32>,
}

/// What a tool along a line covers of the facets beside it, in the cross-section.
struct Section {
    /// Where the facets of both faces meet.
    edge: Vec2,
    /// The line of each face from there to its contact. A flat face has no points between.
    lines: [Vec<Vec2>; 2],
}

impl Work<'_> {
    fn face_surface(&self, face: u32) -> u32 {
        self.topology.faces[face as usize].surface
    }

    fn plane(&self, face: u32) -> Result<Frame> {
        match &self.shapes.surfaces[self.face_surface(face) as usize] {
            Surface::Plane { frame } => Ok(*frame),
            _ => Err(missing("a bevel or rounding that ends in a round face")),
        }
    }

    fn cap(&self, stop: Stop) -> u32 {
        match stop {
            Stop::Square | Stop::Mitre(_) | Stop::Through(_) | Stop::Wall(_) | Stop::Walls(_) | Stop::At(_) => self.air,
            Stop::Face(face) => self.face_surface(face),
            Stop::Flat(surface) => surface,
        }
    }

    /// The tool of an edge, and on which sides it has to leave something alone that stands in its way.
    pub fn tool(&self, cut: &Cut, stops: [Stop; 2]) -> Result<(Body, [bool; 2])> {
        if stops.iter().any(|stop| matches!(stop, Stop::Walls(_))) {
            return self.walled(cut, stops);
        }
        let (mut tool, spared) = self.whole(cut, stops)?;
        for (end, stop) in stops.iter().enumerate() {
            if let Stop::Wall(face) = stop {
                tool = clipped(self.shapes, (self.body, self.topology), (cut, end, *face), &tool, self.air)?;
            }
        }
        Ok((tool, spared))
    }

    /// The tool before a round wall takes a part of it off.
    fn whole(&self, cut: &Cut, stops: [Stop; 2]) -> Result<(Body, [bool; 2])> {
        let site = &cut.site;
        let walls = stops.iter().any(|stop| matches!(stop, Stop::Wall(_)));
        let caps = stops.map(|stop| self.cap(stop));
        let mut planes = [None; 2];
        for end in 0..2 {
            planes[end] = match stops[end] {
                Stop::Face(face) => Some(self.plane(face)?),
                Stop::Mitre(plane) => Some(plane),
                _ => None,
            };
        }
        let ends = |q: Vec2| {
            [0, 1].map(|end| match (stops[end], &planes[end]) {
                (Stop::At(at), _) => at,
                (Stop::Wall(face), _) => clipped::meets(self.shapes, self.topology, cut, end, face, q),
                (_, Some(plane)) => meets(&site.path, q, plane, site.ends[end]).unwrap_or(site.ends[end]),
                _ => site.ends[end],
            })
        };
        match site.path {
            Path::Line(line) => {
                if planes.iter().flatten().any(|plane| plane.z.dot(line.z).abs() < 1e-3) {
                    return Err(missing("a bevel or rounding that ends in a face along its edge"));
                }
                let section = self.section(cut)?;
                let spared = self.fits(cut, section.edge, ends)?;
                let through = self.through(cut, stops)?;
                let ends = |q: Vec2| {
                    let own = ends(q);
                    [0, 1].map(|end| through[end].unwrap_or(own[end]))
                };
                if walls && (0..2).all(|side| cut.site.flat(self.shapes, self.topology, side)) {
                    return Ok((self.proud(cut, ends, caps)?, spared));
                }
                Ok((self.straight(cut, &section, ends, caps)?, spared))
            }
            Path::Circle(_) => {
                let spared = self.fits(cut, site.at, ends)?;
                let through = self.through(cut, stops)?;
                let mut ends = [0, 1].map(|end| match stops[end] {
                    Stop::At(at) => at,
                    _ => through[end].unwrap_or(site.ends[end]),
                });
                let mut blocks = Vec::new();
                let mut on = [false; 2];
                for end in 0..2 {
                    let Some(plane) = &planes[end] else { continue };
                    let taken = match slanted(cut, end, plane, [caps[end], self.air]) {
                        // Where one block would take too much, each half of the arc has its own.
                        Err(error) if error.fault == Fault::Missing => return self.walled(cut, stops),
                        other => other?,
                    };
                    if let Some((at, block)) = taken {
                        ends[end] = at;
                        blocks.push(block);
                        // A ball touches the face there, and so nothing is moved to where the two cross.
                        on[end] = cut.ball.is_none();
                    }
                }
                let mut tool = self.round(cut, ends, caps, on, false)?;
                if !blocks.is_empty() {
                    let all: Vec<&Body> = std::iter::once(&tool).chain(&blocks).collect();
                    tool = body::by_tools(self.shapes, body::Work::Cut, &all)?;
                }
                Ok((tool, spared))
            }
        }
    }

    /// Refuses what does not end on the faces beside the edge, and a bevel that runs into something. `edge` is where
    /// their facets meet. A rounding may do both on a flat face, if something is there to rest on: the result says on
    /// which sides.
    pub(super) fn fits(&self, cut: &Cut, edge: Vec2, ends: impl Fn(Vec2) -> [f64; 2]) -> Result<[bool; 2]> {
        let site = &cut.site;
        let mut spared = [false; 2];
        for side in 0..2 {
            let q = cut.contact[side];
            let line: Vec<Vec3> = match site.path {
                Path::Circle(_) if q.x > 0.0 && site.flat(self.shapes, self.topology, side) => {
                    self.grid(ends(q), q.x)?.iter().map(|at| site.path.point(*at, q)).collect()
                }
                _ => Vec::new(),
            };
            let on = site.all(side).any(|face| match site.path {
                // Its facets reach that far, or there would be no profile.
                Path::Line(_) if !site.flat(self.shapes, self.topology, side) => true,
                Path::Line(_) => {
                    let [low, high] = ends(q);
                    low < high && self.skin.touches(face, &[low, high].map(|at| site.path.point(at, q)))
                }
                // What goes on beside the arc ends on the face.
                Path::Circle(_) if q.x <= 0.0 => true,
                Path::Circle(_) if site.flat(self.shapes, self.topology, side) => {
                    self.skin.touches(face, &line) || self.beyond_another(cut, face, &line)
                }
                Path::Circle(_) => self.skin.level(face, &site.path, q.y).iter().any(|piece| {
                    let middle = (site.ends[0] + site.ends[1]) / 2.0;
                    let at = geom::angle_near((piece.at[0] + piece.at[1]) / 2.0, middle);
                    piece.own && at > site.ends[0] && at < site.ends[1]
                }),
            });
            if !on {
                let spare = Spare::new(self.shapes, self.body, self.topology);
                if cut.ball.is_none() || !spare.goes_on(cut, side, ends(q))? {
                    return Err(cut.too_large());
                }
                spared[side] = true;
            } else if self.skin.blocked(site, side, Strip::new(edge, cut.contact[side]), &ends) {
                if cut.ball.is_none() || !site.may_spare(self.shapes, self.topology, side) {
                    return Err(missing("a bevel or rounding that runs into something on a face beside it"));
                }
                spared[side] = true;
            }
        }
        Ok(spared)
    }

    /// Does all of a line in the plane of a flat face lie behind other edges of the step, which this one meets at an
    /// angle? That happens beside a very short arc: the ball leaves the face over the neighbouring edge before it is as
    /// far from the arc as it has to be. There the neighbour takes the face away, and both take away what is before it.
    fn beyond_another(&self, cut: &Cut, face: u32, line: &[Vec3]) -> bool {
        let site = &cut.site;
        let meets = |other: &Cut| {
            let mut ends = site.corners.iter().flatten().enumerate();
            ends.any(|(end, corner)| {
                let away = other.site.end_at(*corner).map(|other_end| other.site.away(other_end));
                away.is_some_and(|away| !agree(site.away(end), -away))
            })
        };
        let near: Vec<(&Path, Strip)> = (self.cuts.iter())
            .filter(|other| other.site.edge != site.edge && other.site.outer == site.outer && meets(other))
            .filter_map(|other| {
                let side = other.site.faces.iter().position(|own| *own == face)?;
                Some((&other.site.path, Strip::new(other.site.at, other.contact[side])))
            })
            .collect();
        line.iter().all(|p| near.iter().any(|(path, strip)| strip.depth(path.place(*p).1) < SAME))
    }

    /// The parameters that a circle of this radius needs between two ends.
    fn grid(&self, ends: [f64; 2], radius: f64) -> Result<Vec<f64>> {
        let curve = Curve::Circle { frame: Frame::WORLD, radius };
        Segment { curve, start: ends[0], end: ends[1] }.facets(DISTANCE, &[])
    }

    fn section(&self, cut: &Cut) -> Result<Section> {
        let site = &cut.site;
        let bent = [0, 1].map(|side| !site.flat(self.shapes, self.topology, side));
        let edge = if bent == [false; 2] { site.at } else { self.skin.edge(site)? };
        let mut lines = cut.contact.map(|q| vec![q]);
        for side in (0..2).filter(|side| bent[*side]) {
            let found = self.skin.profile(site.faces[side], site, edge, cut.contact[side])?;
            lines[side] = found.ok_or_else(|| cut.too_large())?;
        }
        Ok(Section { edge, lines })
    }

    /// A tool along a line between flat faces that stands out of both of them a little. At a round wall the points in
    /// which the wall takes a part off it then lie beside the faces, and not a little beside the points of the wall there.
    fn proud(&self, cut: &Cut, ends: impl Fn(Vec2) -> [f64; 2], caps: [u32; 2]) -> Result<Body> {
        let site = &cut.site;
        let shift = if site.outer { MARGIN } else { -MARGIN };
        let [first, second] = cut.contact;
        let hub = crossing(site, [shift; 2])?;
        let (from, to) = (first - site.at, second - site.at);
        // Larger from the edge, so that the line of the bevel stays where it is
        let way = (second - first).unit().ok_or_else(|| missing("a bevel without a width"))?;
        let more =
            [from, to].map(|side| shift.abs() * side.length() / (from.cross(to).abs() / (second - first).length()));
        let around = [first - way * more[0], second + way * more[1], hub];
        let mut tool = Tool::new(site.path, site.ends, false);
        let rows: Vec<Row> = around.iter().map(|q| tool.straight(*q, ends(*q))).collect();
        tool.finish(&rows, &[cut.surface, self.air, self.air], &fan(3, 2), caps)
    }

    /// The points between the two contacts that the tool of an edge has at its ends.
    pub fn between(&self, cut: &Cut) -> Result<Vec<Vec2>> {
        match cut.site.path {
            Path::Line(_) => {
                let Section { edge, lines: [first, second] } = &self.section(cut)?;
                Ok(self.standing(cut, *edge, [first, second]))
            }
            Path::Circle(_) => Ok(cut.between.clone()),
        }
    }

    /// Those that stand clear of the facets of both faces.
    fn standing(&self, cut: &Cut, edge: Vec2, lines: [&Vec<Vec2>; 2]) -> Vec<Vec2> {
        let mut between = cut.between.clone();
        for (side, line) in lines.into_iter().enumerate() {
            if !cut.site.flat(self.shapes, self.topology, side) {
                between = clear(between, edge, line, cut.contact[1 - side]);
            }
        }
        between
    }

    /// A tool along a line, between the lines of the two faces beside it.
    fn straight(
        &self,
        cut: &Cut,
        Section { edge, lines: [first, second] }: &Section,
        ends: impl Fn(Vec2) -> [f64; 2],
        caps: [u32; 2],
    ) -> Result<Body> {
        if self.clear.contains(&cut.site.edge) {
            return self.clear_of_walls(cut, &[first, second], ends, caps);
        }
        let site = &cut.site;
        let mut tool = Tool::new(site.path, site.ends, false);
        let between = self.standing(cut, *edge, [first, second]);
        // Around the cross-section: the new face, along the second face to the edge, and along the first one away.
        let mut around = vec![first[first.len() - 1]];
        around.extend(&between);
        around.extend(second.iter().rev());
        let hub = around.len();
        around.push(*edge);
        around.extend(&first[..first.len() - 1]);
        let rows: Vec<_> = around.iter().map(|q| tool.straight(*q, ends(*q))).collect();
        let faces = site.faces.map(|face| self.face_surface(face));
        let mut surfaces = vec![cut.surface; between.len() + 1];
        surfaces.extend(vec![faces[1]; second.len()]);
        surfaces.extend(vec![faces[0]; first.len()]);
        let inside = if first.len() + second.len() == 2 { fan(rows.len(), hub) } else { filled(&around)? };
        tool.finish(&rows, &surfaces, &inside, caps)
    }

    /// The same for an edge of a corner of roundings. Beside a round wall it begins at the exact contact, and from there it
    /// stands out of the body a little, as a tool around an axis does.
    fn clear_of_walls(
        &self,
        cut: &Cut,
        lines: &[&Vec<Vec2>; 2],
        ends: impl Fn(Vec2) -> [f64; 2],
        caps: [u32; 2],
    ) -> Result<Body> {
        let site = &cut.site;
        let bent = [0, 1].map(|side| !site.flat(self.shapes, self.topology, side));
        let shift = bent.map(|bent| match (bent, site.outer) {
            (false, _) => 0.0,
            (true, true) => MARGIN,
            (true, false) => -MARGIN,
        });
        let faces = site.faces.map(|face| self.face_surface(face));
        // From the contact towards the edge.
        let aside = |side: usize| -> Vec<Vec2> {
            let line = lines[side];
            let step = |k: usize| {
                let way = line[k] - if k == 0 { site.at } else { line[k - 1] };
                let out = Vec2::new(way.y, -way.x) * (1.0 / way.length());
                let out = if out.dot(site.out[side]) < 0.0 { -out } else { out };
                line[k] + out * shift[side]
            };
            let last = line.len() - 1;
            if bent[side] { (last.min(1)..=last).rev().map(step).collect() } else { Vec::new() }
        };
        let mut around = vec![cut.contact[0]];
        around.extend(self.standing(cut, site.at, *lines));
        around.push(cut.contact[1]);
        let mut surfaces = vec![cut.surface; around.len() - 1];
        let wall = |side: usize| if bent[side] { self.air } else { faces[side] };
        around.extend(aside(1));
        surfaces.resize(around.len(), wall(1));
        around.push(crossing(site, shift)?);
        let mut last = aside(0);
        last.reverse();
        around.extend(last);
        surfaces.resize(around.len(), wall(0));
        let mut tool = Tool::new(site.path, site.ends, false);
        let rows: Vec<_> = around.iter().map(|q| tool.straight(*q, ends(*q))).collect();
        tool.finish(&rows, &surfaces, &filled(&around)?, caps)
    }

    /// A tool around an axis. Beside a round face it stands out of the body a little, because the facets of the face
    /// need not be where the exact surface is. `on` says at which ends the facets of such a face are taken as longer than
    /// they are.
    ///
    /// With `through` a bevel goes on through the round faces beside it. Otherwise it ends on their facets, and these
    /// must not change any more. Where another face cuts across them, they do.
    fn round(&self, cut: &Cut, ends: [f64; 2], caps: [u32; 2], on: [bool; 2], through: bool) -> Result<Body> {
        let site = &cut.site;
        let ring = site.corners.is_none();
        let flat = [0, 1].map(|side| site.flat(self.shapes, self.topology, side));
        let mut line = cut.line();
        let through = [0, 1].map(|side| through && cut.ball.is_none() && !flat[side] && cut.contact[side].x > 0.0);
        for side in (0..2).filter(|side| through[*side]) {
            let way = cut.contact[side] - cut.contact[1 - side];
            line[side] = cut.contact[side] + way * (MARGIN / way.dot(site.out[side]).abs());
        }
        let known: [Vec<Piece>; 2] = [0, 1].map(|side| {
            let (face, q) = (site.faces[side], cut.contact[side]);
            if q.x <= 0.0 {
                Vec::new()
            } else if flat[side] {
                self.skin.rim(face, &site.path, q.x)
            } else {
                let mut level = longer(self.skin.level(face, &site.path, q.y), ends, on);
                if through[side] {
                    level.iter_mut().for_each(|piece| piece.q = [line[side]; 2]);
                }
                level
            }
        });
        // A ring begins where the body has a point on the exact line, if it has one.
        let begins =
            |side: usize| known[side].iter().map(move |piece| (piece.at[0], (piece.q[0] - line[side]).length()));
        let all = || begins(0).chain(begins(1));
        let start = all().find(|(_, off)| *off < SAME).or_else(|| all().next()).map(|(at, _)| at);
        let ends = if ring { start.map_or([0.0, TAU], |at| [at, at + TAU]) } else { ends };
        let mut tool = Tool::new(site.path, ends, ring);

        // The side whose points are given by the body comes first; the other one follows its points.
        let lead = usize::from(flat[0] && !flat[1] || known[0].is_empty() && !known[1].is_empty());
        let mut grid = self.grid(ends, line[0].x.max(line[1].x))?;
        if ring {
            // The points of a full turn begin at a place of their own, not where this ring begins.
            grid.iter_mut().for_each(|at| *at = ends[0] + (*at - ends[0]).rem_euclid(TAU));
        }
        let leading = tool.round(line[lead], &known[lead], &grid);
        let other = line[1 - lead];
        // Between the lines of a round face its facets lie inside of it. The points of a rounding stand on these lines
        // only, so that it sinks below the facets everywhere and not first beside the lines.
        let lines = if cut.ball.is_some() { tool.exact(&leading, line[lead]) } else { leading.at.clone() };
        let share = if cut.ball.is_some() { AROUND } else { DISTANCE };
        let between: Vec<Row> =
            (cut.between.iter()).map(|q| tool.round(*q, &[], &finer(&lines, ring, q.x, share))).collect();
        let following = if other.x > 0.0 {
            tool.round(other, &known[1 - lead], &finer(&lines, ring, other.x, share))
        } else {
            tool.round(other, &[], &[])
        };
        let grid = leading.at.clone();
        let (first, second) = if lead == 0 { (leading, following) } else { (following, leading) };

        // Around the cross-section: the new face, out of the second face, the outer corner, and back to the first face.
        let shift = [0, 1].map(|side| {
            if flat[side] {
                0.0
            } else if site.outer {
                MARGIN
            } else {
                -MARGIN
            }
        });
        let hub = crossing(site, shift)?;
        let mut surfaces = vec![cut.surface; between.len() + 1];
        let mut rows = vec![first];
        rows.extend(between);
        rows.push(second);
        let mut add = |q: Vec2, surface: u32, rows: &mut Vec<_>| {
            rows.push(tool.round(q, &[], &grid));
            surfaces.push(surface);
        };
        // On the axis: from the end of the bevel or rounding straight to the face.
        let stand = |side: usize| {
            let on_axis = Vec2::new(0.0, cut.contact[side].y);
            (cut.contact[side].x < 0.0 && (on_axis - line[side]).length() > SAME).then_some(on_axis)
        };
        // Along the axis beside a cone that hardly rises: there a small step off it is a long one outwards
        let beside = |side: usize| {
            let Vec2 { x, y } = site.out[side];
            cut.contact[side]
                + if x.abs() < 0.05 { Vec2::new(0.0, shift[side] / y) } else { Vec2::new(shift[side] / x, 0.0) }
        };
        let faces = site.faces.map(|face| self.face_surface(face));
        if let Some(q) = stand(1) {
            add(q, faces[1], &mut rows);
        }
        if !flat[1] && !through[1] {
            add(beside(1), self.air, &mut rows);
        }
        let middle = rows.len();
        add(hub, if flat[1] { faces[1] } else { self.air }, &mut rows);
        let mut last = if flat[0] { faces[0] } else { self.air };
        if !flat[0] && !through[0] {
            add(beside(0), self.air, &mut rows);
        }
        if let Some(q) = stand(0) {
            add(q, last, &mut rows);
            last = faces[0];
        }
        surfaces.push(last);
        tool.finish(&rows, &surfaces, &fan(rows.len(), middle), caps)
    }

    /// How far the tool goes on at its ends to get out of the body through a round face.
    fn through(&self, cut: &Cut, stops: [Stop; 2]) -> Result<[Option<f64>; 2]> {
        let site = &cut.site;
        let mut walls = [None; 2];
        for (end, stop) in stops.iter().enumerate() {
            if let Stop::Wall(face) = stop {
                walls[end] = Some(clipped::behind(self.shapes, self.topology, cut, end, *face)?);
            }
        }
        let endless =
            || missing("a bevel or rounding that ends almost along a round face, or before a gap in the body");
        if let Path::Line(_) = site.path {
            let limit = 3.0 * (cut.reach[0] + cut.reach[1]);
            let mut ends = walls;
            for end in (0..2).filter(|end| matches!(stops[*end], Stop::Through(_))) {
                let way = if end == 0 { -1.0 } else { 1.0 };
                let found = behind(&self.body.mesh, &site.path, cut, site.ends[end], way, limit)?;
                ends[end] = Some(found.ok_or_else(endless)?);
            }
            return Ok(ends);
        }
        let section = cut.section(2.0 * MARGIN)?;
        let step = ((cut.reach[0] + cut.reach[1]) / 8.0 / site.at.x).min(0.05);
        let mut ends = walls;
        for end in 0..2 {
            let Stop::Through(face) = stops[end] else { continue };
            let reversed = self.topology.faces[face as usize].reversed;
            let surface = &self.shapes.surfaces[self.face_surface(face) as usize];
            let outside = |at: f64, q: Vec2| {
                let off = surface.nearest(site.path.point(at, q)).distance;
                (if reversed { -off } else { off }) > MARGIN
            };
            let way = if end == 0 { -step } else { step };
            let mut far = (1..=24).map(|k| site.ends[end] + way * f64::from(k));
            let found = far.find(|at| section.iter().all(|q| outside(*at, *q)));
            ends[end] = Some(found.ok_or_else(endless)?);
        }
        Ok(ends)
    }

    /// The tool of an edge past its end, as far as the bevel of another edge there reaches.
    pub fn beyond(&self, cuts: &[Cut], (number, end): End, (other, other_end): End) -> Result<Body> {
        let (cut, second) = (&cuts[number], &cuts[other]);
        let site = &cut.site;
        let sine = site.away(end).cross(second.site.away(other_end)).length();
        if sine < SLIGHT {
            return Err(missing("bevels or roundings of edges that meet at less than 6 degrees"));
        }
        let far = 3.0 * (second.reach[0] + second.reach[1] + cut.reach[0] + cut.reach[1]) / sine;
        let step = match site.path {
            Path::Line(_) => far,
            Path::Circle(_) => far / site.at.x,
        };
        if matches!(site.path, Path::Circle(_)) && step > 1.0 {
            return Err(missing("a bevel or rounding along a small arc that ends in the corner of a pocket"));
        }
        let [low, high] = site.ends;
        let ends = if end == 0 { [low - step, high.min(low + step)] } else { [low.max(high - step), high + step] };
        self.open_tool(cut, ends, false)
    }

    /// The tool of an edge between two places on its way, square to it at both. `through` as in `round`.
    pub(super) fn open_tool(&self, cut: &Cut, ends: [f64; 2], through: bool) -> Result<Body> {
        let caps = [self.air; 2];
        match cut.site.path {
            Path::Line(_) => self.straight(cut, &self.section(cut)?, |_| ends, caps),
            Path::Circle(_) => self.round(cut, ends, caps, [false; 2], through),
        }
    }
}

/// Pieces of a round face of which the last one before an end goes straight on. The face ends there in a slanted plane,
/// and this plane then cuts the tool in the same point as the face, not in one beside it.
fn longer(mut pieces: Vec<Piece>, ends: [f64; 2], on: [bool; 2]) -> Vec<Piece> {
    let middle = (ends[0] + ends[1]) / 2.0;
    for end in (0..2).filter(|end| on[*end]) {
        let far = |piece: &Piece| {
            let begin = geom::angle_near(piece.at[0], middle);
            let at = [begin, begin + piece.at[1] - piece.at[0]];
            (at[0] > ends[0] && at[1] < ends[1]).then_some(if end == 0 { -at[0] } else { at[1] })
        };
        let known = pieces.iter().enumerate().filter_map(|(k, piece)| Some((k, far(piece)?)));
        let Some((last, _)) = known.max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
        let piece = &mut pieces[last];
        let more = (piece.at[1] - piece.at[0]).min(0.02) / 4.0;
        let at = if end == 0 { piece.at[0] - more } else { piece.at[1] + more };
        let q = between(piece, at);
        (piece.at[end], piece.q[end]) = (at, q);
    }
    pieces
}
