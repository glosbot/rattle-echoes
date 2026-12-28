// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::corner::{End, Stop};
use super::cut::{Cut, crossing};
use super::ends::{behind, meets, slanted};
use super::path::Path;
use super::skin::{Piece, Skin, Strip};
use super::tool::{Row, Tool, fan, filled, finer};
use super::wall::clear;
use super::{MARGIN, SAME, SLIGHT, agree, missing};
use body::{Body, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Result, Vec2, Vec3};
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
            Stop::Square | Stop::Mitre(_) | Stop::Through(_) | Stop::At(_) => self.air,
            Stop::Face(face) => self.face_surface(face),
        }
    }

    pub fn tool(&self, cut: &Cut, stops: [Stop; 2]) -> Result<Body> {
        let site = &cut.site;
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
                self.fits(cut, section.edge, ends)?;
                let through = self.through(cut, stops)?;
                let ends = |q: Vec2| {
                    let own = ends(q);
                    [0, 1].map(|end| through[end].unwrap_or(own[end]))
                };
                self.straight(cut, &section, ends, caps)
            }
            Path::Circle(_) => {
                self.fits(cut, site.at, ends)?;
                let through = self.through(cut, stops)?;
                let mut ends = [0, 1].map(|end| through[end].unwrap_or(site.ends[end]));
                let mut blocks = Vec::new();
                for end in 0..2 {
                    let Some(plane) = &planes[end] else { continue };
                    if let Some((at, block)) = slanted(cut, end, plane, [caps[end], self.air])? {
                        ends[end] = at;
                        blocks.push(block);
                    }
                }
                let mut tool = self.round(cut, ends, caps)?;
                if !blocks.is_empty() {
                    tool = body::cut(self.shapes, &tool, &blocks.iter().collect::<Vec<&Body>>())?;
                }
                Ok(tool)
            }
        }
    }

    /// Refuses what does not end on the faces beside the edge, and what runs into something. `edge` is where their
    /// facets meet.
    fn fits(&self, cut: &Cut, edge: Vec2, ends: impl Fn(Vec2) -> [f64; 2]) -> Result<()> {
        let site = &cut.site;
        for side in 0..2 {
            let (face, q) = (site.faces[side], cut.contact[side]);
            let on = match site.path {
                // Its facets reach that far, or there would be no profile.
                Path::Line(_) if !site.flat(self.shapes, self.topology, side) => true,
                Path::Line(_) => {
                    let [low, high] = ends(q);
                    low < high && self.skin.touches(face, &[low, high].map(|at| site.path.point(at, q)))
                }
                // What goes on beside the arc ends on the face.
                Path::Circle(_) if q.x <= 0.0 => true,
                Path::Circle(_) if site.flat(self.shapes, self.topology, side) => {
                    let line: Vec<Vec3> = self.grid(site.ends, q.x)?.iter().map(|at| site.path.point(*at, q)).collect();
                    self.skin.touches(face, &line) || self.beyond_another(cut, face, &line)
                }
                Path::Circle(_) => self.skin.level(face, &site.path, q.y).iter().any(|piece| {
                    let middle = (site.ends[0] + site.ends[1]) / 2.0;
                    let at = geom::angle_near((piece.at[0] + piece.at[1]) / 2.0, middle);
                    piece.own && at > site.ends[0] && at < site.ends[1]
                }),
            };
            if !on {
                return Err(cut.too_large());
            }
            if self.skin.blocked(site, side, Strip::new(edge, cut.contact[side]), &ends) {
                return Err(missing("a bevel or rounding that runs into something on a face beside it"));
            }
        }
        Ok(())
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

    /// A tool along a line, between the lines of the two faces beside it.
    fn straight(
        &self,
        cut: &Cut,
        Section { edge, lines: [first, second] }: &Section,
        ends: impl Fn(Vec2) -> [f64; 2],
        caps: [u32; 2],
    ) -> Result<Body> {
        let site = &cut.site;
        let mut tool = Tool::new(site.path, site.ends, false);
        let mut between = cut.between.clone();
        for (side, line) in [first, second].into_iter().enumerate() {
            if !site.flat(self.shapes, self.topology, side) {
                between = clear(between, *edge, line, cut.contact[1 - side]);
            }
        }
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

    /// A tool around an axis. Beside a round face it stands out of the body a little, because the facets of the face
    /// need not be where the exact surface is.
    fn round(&self, cut: &Cut, ends: [f64; 2], caps: [u32; 2]) -> Result<Body> {
        let site = &cut.site;
        let ring = site.corners.is_none();
        let flat = [0, 1].map(|side| site.flat(self.shapes, self.topology, side));
        let line = cut.line();
        let known: [Vec<Piece>; 2] = [0, 1].map(|side| {
            let (face, q) = (site.faces[side], cut.contact[side]);
            if q.x <= 0.0 {
                Vec::new()
            } else if flat[side] {
                self.skin.rim(face, &site.path, q.x)
            } else {
                self.skin.level(face, &site.path, q.y)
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
        let grid = self.grid(ends, line[0].x.max(line[1].x))?;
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
        let beside = |side: usize| cut.contact[side] + Vec2::new(shift[side] / site.out[side].x, 0.0);
        let faces = site.faces.map(|face| self.face_surface(face));
        if let Some(q) = stand(1) {
            add(q, faces[1], &mut rows);
        }
        if !flat[1] {
            add(beside(1), self.air, &mut rows);
        }
        let middle = rows.len();
        add(hub, if flat[1] { faces[1] } else { self.air }, &mut rows);
        let mut last = if flat[0] { faces[0] } else { self.air };
        if !flat[0] {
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
        let endless =
            || missing("a bevel or rounding that ends almost along a round face, or before a gap in the body");
        if let Path::Line(_) = site.path {
            let limit = 3.0 * (cut.reach[0] + cut.reach[1]);
            let mut ends = [None; 2];
            for end in (0..2).filter(|end| matches!(stops[*end], Stop::Through(_))) {
                let way = if end == 0 { -1.0 } else { 1.0 };
                let found = behind(&self.body.mesh, &site.path, cut, site.ends[end], way, limit)?;
                ends[end] = Some(found.ok_or_else(endless)?);
            }
            return Ok(ends);
        }
        let section = cut.section(2.0 * MARGIN)?;
        let step = ((cut.reach[0] + cut.reach[1]) / 8.0 / site.at.x).min(0.05);
        let mut ends = [None; 2];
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
        let caps = [self.air; 2];
        match site.path {
            Path::Line(_) => self.straight(cut, &self.section(cut)?, |_| ends, caps),
            Path::Circle(_) => self.round(cut, ends, caps),
        }
    }
}
