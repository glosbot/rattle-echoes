// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies: from the records of shells, faces, edges and corners to the tables of `exact::Body`.

use super::Reader;
use super::chart::is_across;
use super::curve::{self, SAME};
use super::extra::{Spot, Thing, Trace};
use super::mend;
use super::spline;
use super::surface::{Ground, surface};
use super::text::{Part, Record};
use super::trace;
use super::twins;
use super::unit::Units;
use crate::Error;
use crate::exact::{Body, Color, Edge, Face, Loop, Shell, Side};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Kinds of record that are bodies.
pub const BODIES: [&str; 4] = ["MANIFOLD_SOLID_BREP", "FACETED_BREP", "BREP_WITH_VOIDS", "SHELL_BASED_SURFACE_MODEL"];

/// Records that are a skin alone: a file may name them without a body around them.
pub const SKINS: [&str; 9] = [
    "FACE_BASED_SURFACE_MODEL",
    "CONNECTED_FACE_SET",
    "CLOSED_SHELL",
    "OPEN_SHELL",
    "ORIENTED_CLOSED_SHELL",
    "ORIENTED_OPEN_SHELL",
    "ADVANCED_FACE",
    "FACE_SURFACE",
    "ORIENTED_FACE",
];

/// The bodies of one record: a solid is one, a surface model has one for each shell.
pub fn bodies(reader: &mut Reader, id: u64, units: &Units) -> Result<Vec<Found>, Error> {
    let record = reader.record(id)?;
    let color = reader.colors.get(&id).cloned();
    if let Some(kind) = SKINS.iter().find(|kind| record.part(kind).is_some()) {
        let part = record.part(kind).unwrap_or(&record.parts[0]);
        let skins = if *kind == "FACE_BASED_SURFACE_MODEL" { part.references(1)? } else { vec![id] };
        return sheets(reader, skins, units, part, &color);
    }
    if let Some(part) = record.part("SHELL_BASED_SURFACE_MODEL") {
        return sheets(reader, part.references(1)?, units, part, &color);
    }
    let mut builder = Builder::new(reader, units);
    let name = if let Some(part) = record.part("MANIFOLD_SOLID_BREP") {
        // As one of several kinds of the same record it has no name of its own
        let at = part.count() - 1;
        builder.shell(part.reference(at)?)?;
        if let Some(voids) = record.part("BREP_WITH_VOIDS") {
            for shell in voids.references(0)? {
                builder.shell(shell)?;
            }
        }
        if at == 0 {
            record.part("REPRESENTATION_ITEM").map_or(Ok(String::new()), |p| p.text(0))?
        } else {
            part.text(0)?
        }
    } else if let Some(part) = record.part("FACETED_BREP") {
        builder.shell(part.reference(1)?)?;
        part.text(0)?
    } else if let Some(part) = record.part("BREP_WITH_VOIDS") {
        builder.shell(part.reference(1)?)?;
        for shell in part.references(2)? {
            builder.shell(shell)?;
        }
        part.text(0)?
    } else {
        return Err(record.error(format!("{} is not a body", record.kind())));
    };
    // An OPEN_SHELL where a closed one belongs
    if let Some(shell) = builder.body.shells.iter().position(|s| !s.closed) {
        let error = record.error(format!("shell {} of this solid is open", shell + 1));
        if !builder.reader.strict {
            builder.reader.repairs.push(error);
            let found = builder.done(|body| (body.name, body.color, body.solid) = (name, color, true));
            promise(reader, id, units, &found.body);
            return Ok(vec![found]);
        }
        if !builder.reader.want.keep_going {
            return Err(error);
        }
        builder.reader.repairs.push(Error::new(error.place, format!("{}; it became a surface body", error.message)));
        let whole = builder.done(|body| (body.name, body.color) = (name, color));
        return Ok(single_shells(whole));
    }
    let mut found = builder.done(|body| (body.name, body.color, body.solid) = (name, color, true));
    if reader.strict && mend::turn_outwards(&mut found.body) {
        let text = "the faces of this solid looked into it; they were turned";
        reader.repairs.push(reader.file.error(id, text));
    }
    promise(reader, id, units, &found.body);
    Ok(vec![found])
}

/// The surface bodies of some shells.
fn sheets(
    reader: &mut Reader,
    skins: Vec<u64>,
    units: &Units,
    part: &Part,
    color: &Option<Color>,
) -> Result<Vec<Found>, Error> {
    let mut result = Vec::new();
    for skin in skins {
        let mut found = sheet(reader, skin, units, part, color)?;
        if !reader.strict {
            result.push(found);
            continue;
        }
        let shells: Vec<Shell> = found.body.shells.iter().flat_map(|shell| mend::apart(&found.body, shell)).collect();
        if shells.len() > found.body.shells.len() {
            let text =
                format!("edges of this shell have more than two faces: it was read as {} surface bodies", shells.len());
            reader.repairs.push(reader.file.error(skin, text));
            found.body.shells = shells;
            result.extend(single_shells(found));
        } else {
            result.push(found);
        }
    }
    Ok(result)
}

/// A surface body from a shell or a single face.
fn sheet(reader: &mut Reader, skin: u64, units: &Units, part: &Part, color: &Option<Color>) -> Result<Found, Error> {
    let own = reader.colors.get(&skin).cloned();
    let mut builder = Builder::new(reader, units);
    builder.shell(skin)?;
    let name = if part.kind.starts_with("ORIENTED") { String::new() } else { part.text(0)? };
    let found = builder.done(|body| (body.name, body.color) = (name, color.clone().or(own)));
    promise(reader, skin, units, &found.body);
    Ok(found)
}

/// A body for each shell.
fn single_shells(whole: Found) -> Vec<Found> {
    if whole.body.shells.len() == 1 {
        return vec![whole];
    }
    let one = |shell: &Shell| {
        let number: BTreeMap<u32, u32> = shell.faces.iter().enumerate().map(|(i, &face)| (face, i as u32)).collect();
        let faces = shell.faces.iter().map(|&face| whole.body.faces[face as usize].clone()).collect();
        let shells = vec![Shell { closed: shell.closed, faces: (0..shell.faces.len() as u32).collect() }];
        let body = Body { faces, shells, ..whole.body.clone() };
        let moved = |trace: &Trace| {
            let Thing::Face(_, face) = trace.spot.thing else { return None };
            let spot = Spot { thing: Thing::Face(0, *number.get(&face)?), ..trace.spot };
            Some(Trace { spot, ..trace.clone() })
        };
        let mut found = Found {
            body,
            faces: shell.faces.iter().map(|&face| whole.faces[face as usize]).collect(),
            edges: whole.edges.clone(),
            corners: whole.corners.clone(),
            traces: whole.traces.iter().filter_map(moved).collect(),
        };
        twins::without_unused(&mut found);
        found
    };
    whole.body.shells.iter().map(one).collect()
}

/// Tells when the edges of a body end farther from its corners than the file says that it is exact.
fn promise(reader: &mut Reader, id: u64, units: &Units, body: &Body) {
    if units.accuracy > 0.0 && body.gap > units.accuracy + SAME {
        let [gap, promised] =
            [body.gap, units.accuracy].map(|size| format!("{size:.2e}").parse::<f64>().unwrap_or(size));
        let message = format!(
            "edges of this body end up to {gap} mm beside their corners, and the file promises {promised} mm; they were \
             left so"
        );
        reader.repairs.push(reader.file.error(id, message));
    }
}

/// How many more walks along an edge go forwards than back. 0 where the shell is closed.
fn balance(walks: &[(u32, bool)]) -> isize {
    walks.iter().map(|&(_, forward)| if forward { 1 } else { -1 }).sum()
}

struct Builder<'r, 'a> {
    reader: &'r mut Reader<'a>,
    units: &'r Units,
    body: Body,
    /// Records of edges and corners that are in the tables already.
    edges: BTreeMap<u64, u32>,
    corners: BTreeMap<u64, u32>,
    /// The records of the faces, in the order of the table.
    faces: Vec<u64>,
    /// Of each edge, its curves on surfaces and the records of these surfaces.
    drawn: BTreeMap<u32, Vec<(u64, u64)>>,
    traces: Vec<Trace>,
    /// The straight edges of borders that are given by their corners.
    lines: BTreeMap<[u32; 2], u32>,
}

/// A body with the records from which its pieces came.
pub struct Found {
    pub body: Body,
    pub faces: Vec<u64>,
    pub edges: BTreeMap<u64, u32>,
    pub corners: BTreeMap<u64, u32>,
    /// Their product and body are not known yet.
    pub traces: Vec<Trace>,
}

impl<'r, 'a> Builder<'r, 'a> {
    fn new(reader: &'r mut Reader<'a>, units: &'r Units) -> Builder<'r, 'a> {
        Builder {
            reader,
            units,
            body: Body::default(),
            edges: BTreeMap::new(),
            corners: BTreeMap::new(),
            faces: Vec::new(),
            drawn: BTreeMap::new(),
            traces: Vec::new(),
            lines: BTreeMap::new(),
        }
    }

    fn done(self, change: impl FnOnce(&mut Body)) -> Found {
        let Builder { mut body, edges, corners, faces, traces, .. } = self;
        change(&mut body);
        Found { body, faces, edges, corners, traces }
    }

    fn record(&mut self, id: u64) -> Result<Record<'a>, Error> {
        self.reader.record(id)
    }

    fn shell(&mut self, id: u64) -> Result<(), Error> {
        let oriented = |record: &Record<'a>| {
            record.parts.iter().position(|p| matches!(p.kind, "ORIENTED_CLOSED_SHELL" | "ORIENTED_OPEN_SHELL"))
        };
        let (mut id, mut turned, mut record) = (id, false, self.record(id)?);
        if let Some(part) = oriented(&record).map(|i| &record.parts[i]) {
            (id, turned) = (part.reference(2)?, !part.flag(3)?);
            record = self.record(id)?;
            // One more of them could lead back to the first
            if oriented(&record).is_some() {
                return Err(record.error("this should be a shell, not one that turns another one"));
            }
        }
        let list = if ["ADVANCED_FACE", "FACE_SURFACE", "ORIENTED_FACE"].iter().any(|kind| record.part(kind).is_some())
        {
            vec![id]
        } else {
            let kinds = ["CLOSED_SHELL", "OPEN_SHELL", "CONNECTED_FACE_SET"];
            let Some(part) = kinds.iter().find_map(|kind| record.part(kind)) else {
                return Err(record.error(format!("{} is not a shell", record.kind())));
            };
            part.references(1)?
        };
        let part = record.part("CLOSED_SHELL").or(record.part("OPEN_SHELL")).unwrap_or(&record.parts[0]);
        let mut shell = Shell::default();
        let mut seen = BTreeSet::new();
        let first = self.body.faces.len();
        for face in list {
            let (record, face) = match self.face(face, turned) {
                Ok(read) => read,
                Err(error) if self.reader.want.keep_going => {
                    self.reader.leave_out("face that cannot be read");
                    self.reader.repairs.push(error);
                    continue;
                }
                Err(error) => return Err(error),
            };
            if !seen.insert(record) && self.reader.strict {
                return Err(part.error(format!("this shell names the face #{record} twice")));
            }
            shell.faces.push(self.body.faces.len() as u32);
            self.body.faces.push(face);
            self.faces.push(record);
        }
        if shell.faces.is_empty() {
            return Err(part.error("a shell without faces"));
        }
        let is_open = |builder: &Self| builder.walks(&shell).values().any(|walks| balance(walks) != 0);
        if !self.reader.strict {
            shell.closed = !is_open(self);
        } else if part.kind == "CLOSED_SHELL" {
            if is_open(self) {
                self.join_twins(id, first)?;
            }
            shell.closed = match self.agree(id, &shell) {
                Ok(()) => true,
                Err(error) if self.reader.want.keep_going => {
                    self.reader.repairs.push(error);
                    false
                }
                Err(error) => return Err(error),
            };
        } else {
            for face in mend::agree_sheet(&mut self.body, &shell) {
                let message =
                    "the borders of this face ran the wrong way round, against its neighbours; they were turned";
                self.reader.repairs.push(self.reader.file.error(self.faces[face as usize], message));
            }
            shell.closed = !is_open(self);
        }
        self.body.shells.push(shell);
        Ok(())
    }

    /// Edges that two faces have one each of, side by side, become one.
    fn join_twins(&mut self, id: u64, first: usize) -> Result<(), Error> {
        let limit = self.units.accuracy.clamp(SAME, twins::MOST);
        let joined = twins::join(&mut self.body, first, limit);
        if joined.count > 0 {
            self.edges.values_mut().for_each(|edge| *edge = joined.edges[*edge as usize]);
            self.corners.values_mut().for_each(|corner| *corner = joined.corners[*corner as usize]);
            let drawn = std::mem::take(&mut self.drawn);
            for (edge, own) in drawn {
                self.drawn.entry(joined.edges[edge as usize]).or_default().extend(own);
            }
            self.traces.iter_mut().for_each(|trace| trace.edge = joined.edges[trace.edge as usize]);
            let text = format!(
                "{} edges of this shell were there twice, once for each face, up to {:.2e} mm apart; they became one",
                joined.count, joined.gap
            );
            self.reader.repairs.push(self.reader.file.error(id, text));
        }
        Ok(())
    }

    /// Which faces walk along each edge, and whether forwards.
    fn walks(&self, shell: &Shell) -> BTreeMap<u32, Vec<(u32, bool)>> {
        let mut result: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
        for &face in &shell.faces {
            for border in &self.body.faces[face as usize].loops {
                if let Loop::Edges(sides) = border {
                    for side in sides {
                        result.entry(side.edge).or_default().push((face, side.forward));
                    }
                }
            }
        }
        result
    }

    /// Makes sure that every edge of a closed shell is walked as often forwards as back.
    ///
    /// OpenCascade writes some faces with all their borders the wrong way round, those on a torus with mirrored axes for
    /// example. Neighbours show which ones: these are turned, and `Step::repairs` names them. Only a minority of the
    /// connected faces can be wrong; with as many on each side nothing tells which half it is.
    fn agree(&mut self, id: u64, shell: &Shell) -> Result<(), Error> {
        let mut neighbours: BTreeMap<u32, Vec<(u32, bool)>> =
            shell.faces.iter().map(|&face| (face, Vec::new())).collect();
        for walks in self.walks(shell).values() {
            // Four and more walks are two solids that touch along an edge: that says nothing about who is whose neighbour
            let [(a, a_forward), (b, b_forward)] = walks[..] else {
                continue;
            };
            let same = a_forward != b_forward;
            neighbours.entry(a).or_default().push((b, same));
            neighbours.entry(b).or_default().push((a, same));
        }
        let mut side: BTreeMap<u32, bool> = BTreeMap::new();
        for &first in &shell.faces {
            if side.contains_key(&first) {
                continue;
            }
            side.insert(first, false);
            let mut group = vec![first];
            let mut next = 0;
            while next < group.len() {
                let face = group[next];
                next += 1;
                for &(other, same) in &neighbours[&face] {
                    let expected = side[&face] == same;
                    match side.get(&other) {
                        None => {
                            side.insert(other, expected);
                            group.push(other);
                        }
                        Some(&known) if known != expected => {
                            return Err(self.reader.file.error(id, "the faces of this shell have no common outside"));
                        }
                        Some(_) => {}
                    }
                }
            }
            let turned = group.iter().filter(|face| side[*face]).count();
            if turned * 2 == group.len() {
                return Err(self
                    .reader
                    .file
                    .error(id, "half of the faces of this shell have borders in the wrong direction"));
            }
            let wrong = turned * 2 < group.len();
            for face in group.into_iter().filter(|face| side[face] == wrong) {
                for border in &mut self.body.faces[face as usize].loops {
                    if let Loop::Edges(sides) = border {
                        sides.reverse();
                        sides.iter_mut().for_each(|side| side.forward = !side.forward);
                    }
                }
                let record = self.faces[face as usize];
                let message =
                    "the borders of this face ran the wrong way round, against its neighbours; they were turned";
                self.reader.repairs.push(self.reader.file.error(record, message));
            }
        }
        let Some((open, _)) = self.walks(shell).into_iter().find(|(_, walks)| balance(walks) != 0) else {
            return Ok(());
        };
        let record = self.edges.iter().find(|(_, index)| **index == open).map_or(0, |(id, _)| *id);
        Err(self.reader.file.error(id, format!("this shell is not closed: edge #{record} has no face on one side")))
    }

    /// A face and the record that holds it.
    fn face(&mut self, id: u64, turned: bool) -> Result<(u64, Face), Error> {
        let (mut id, mut turned, mut record) = (id, turned, self.record(id)?);
        if let Some(part) = record.part("ORIENTED_FACE") {
            (id, turned) = (part.reference(2)?, turned != !part.flag(3)?);
            let inner = self.record(id)?;
            if inner.part("ORIENTED_FACE").is_some() {
                return Err(record.error("an ORIENTED_FACE inside another one"));
            }
            record = inner;
        }
        let mut depth = 0;
        let mut inner = None;
        while let Some(part) = record.part("SUBFACE") {
            // A piece of another face, on the same surface
            inner = inner.or(Some(part.references(1)?));
            depth += 1;
            if depth > curve::DEPTH {
                return Err(record.error("faces are made from each other too often"));
            }
            let parent = part.reference(2)?;
            record = self.record(parent)?;
        }
        let Some(part) = record.part("ADVANCED_FACE").or(record.part("FACE_SURFACE")) else {
            return Err(record.error(format!("{} is not a face that can be read", record.kind())));
        };
        let mut loops = Vec::new();
        for bound in inner.map_or_else(|| part.references(1), Ok)? {
            loops.push(self.border(bound, turned)?);
        }
        let around = self.hull(&loops);
        let ground = part.reference(2)?;
        let read = surface(self.reader, ground, self.units, &around, 0)?;
        let Ground { surface, turned: against, .. } = &read;
        let (surface, against) = (surface.clone(), *against);
        if loops.is_empty()
            && matches!(surface, Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. })
        {
            return Err(record.error("this face has no border, and its surface no end"));
        }
        let color = self.reader.colors.get(&id).cloned();
        let mut face =
            Face { name: part.text(0)?, color, surface, flipped: turned != (part.flag(3)? == against), loops };
        face.flipped ^= is_across(&face, &self.body.edges);
        if self.reader.want.curves_on_surfaces {
            self.traces(&face, ground, &read)?;
        }
        Ok((id, face))
    }

    /// Finds how the edges of the next face lie on its surface. What cannot be read is a fault of the file, but its edges
    /// in space are there all the same.
    fn traces(&mut self, face: &Face, record: u64, ground: &Ground) -> Result<(), Error> {
        let number = self.body.faces.len() as u32;
        let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let own = self.drawn.get(&side.edge).into_iter().flatten().filter(|one| one.1 == record);
                // The two sides of a seam have a curve each
                let count = seen.entry(side.edge).or_default();
                let Some(&(id, _)) = own.clone().nth(*count).or(own.clone().next()) else { continue };
                *count += 1;
                let edge = self.body.edges[side.edge as usize].curve.clone();
                let spot = Spot { product: 0, thing: Thing::Face(0, number) };
                match trace::trace(self.reader, id, self.units, ground, &edge, spot) {
                    Ok(one) => self.traces.push(Trace { edge: side.edge, ..one }),
                    Err(error) => self.reader.repairs.push(error),
                }
            }
        }
        Ok(())
    }

    fn border(&mut self, id: u64, turned: bool) -> Result<Loop, Error> {
        let record = self.record(id)?;
        let Some(part) = record.part("FACE_BOUND").or(record.part("FACE_OUTER_BOUND")) else {
            return Err(record.error(format!("{} is not the border of a face", record.kind())));
        };
        let turned = turned != !part.flag(2)?;
        let record = self.record(part.reference(1)?)?;
        if let Some(part) = record.part("VERTEX_LOOP") {
            return Ok(Loop::Corner(self.corner(part.reference(1)?)?));
        }
        if let Some(part) = record.part("POLY_LOOP") {
            return self.polygon(part, turned);
        }
        let Some(part) = record.part("EDGE_LOOP") else {
            return Err(record.error(format!("{} is not a border that can be read", record.kind())));
        };
        let mut sides = Vec::new();
        for id in part.references(1)? {
            let oriented = self.record(id)?;
            let Some(part) = oriented.part("ORIENTED_EDGE") else {
                return Err(oriented.error(format!("{} is not an ORIENTED_EDGE", oriented.kind())));
            };
            sides.push(Side { edge: self.edge(part.reference(3)?)?, forward: part.flag(4)? != turned });
        }
        if turned {
            sides.reverse();
        }
        if sides.is_empty() {
            return Err(part.error("a border without edges"));
        }
        for i in 0..sides.len() {
            let (end, start) = (self.ends(sides[i])[1], self.ends(sides[(i + 1) % sides.len()])[0]);
            if end != start && self.reader.strict {
                return Err(part.error(format!(
                    "edge {} of this border does not begin where the one before it ends",
                    (i + 1) % sides.len() + 1
                )));
            }
        }
        Ok(Loop::Edges(sides))
    }

    /// A border that is given by its corners alone: straight edges, one for each pair of points.
    fn polygon(&mut self, part: &Part, turned: bool) -> Result<Loop, Error> {
        let mut corners = Vec::new();
        for id in part.references(1)? {
            corners.push(self.point_corner(id)?);
        }
        corners.dedup();
        if corners.len() > 1 && corners[0] == corners[corners.len() - 1] {
            corners.pop();
        }
        if corners.len() < 3 {
            return Err(part.error("a border with fewer than three corners"));
        }
        if turned {
            corners.reverse();
        }
        let mut sides = Vec::with_capacity(corners.len());
        for (i, &start) in corners.iter().enumerate() {
            let end = corners[(i + 1) % corners.len()];
            sides.push(self.straight(start, end).ok_or_else(|| part.error("two corners of this border are the same"))?);
        }
        Ok(Loop::Edges(sides))
    }

    /// The straight edge between two corners, which may be there already.
    fn straight(&mut self, start: u32, end: u32) -> Option<Side> {
        let key = [start.min(end), start.max(end)];
        if let Some(&edge) = self.lines.get(&key) {
            return Some(Side { edge, forward: self.body.edges[edge as usize].start == start });
        }
        let (a, b) = (self.body.corners[start as usize], self.body.corners[end as usize]);
        let curve = Curve::Line { origin: a, direction: (b - a).unit()? };
        let edge = self.body.edges.len() as u32;
        let curve = Segment { curve, start: 0.0, end: (b - a).length() };
        self.body.edges.push(Edge { curve, start, end });
        self.lines.insert(key, edge);
        Some(Side { edge, forward: true })
    }

    /// The corner at a point that stands in a border itself.
    fn point_corner(&mut self, id: u64) -> Result<u32, Error> {
        if let Some(&corner) = self.corners.get(&id) {
            return Ok(corner);
        }
        let point = self.point(id)?;
        self.body.corners.push(point);
        let corner = self.body.corners.len() as u32 - 1;
        self.corners.insert(id, corner);
        Ok(corner)
    }

    /// The corners between which a side runs.
    fn ends(&self, side: Side) -> [u32; 2] {
        let edge = &self.body.edges[side.edge as usize];
        if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
    }

    fn corner(&mut self, id: u64) -> Result<u32, Error> {
        if let Some(&corner) = self.corners.get(&id) {
            return Ok(corner);
        }
        let record = self.record(id)?;
        let Some(part) = record.part("VERTEX_POINT") else {
            return Err(record.error(format!("{} is not a VERTEX_POINT", record.kind())));
        };
        let point = self.point(part.reference(1)?)?;
        let corner = self.body.corners.len() as u32;
        self.body.corners.push(point);
        self.corners.insert(id, corner);
        Ok(corner)
    }

    fn edge(&mut self, id: u64) -> Result<u32, Error> {
        if let Some(&edge) = self.edges.get(&id) {
            return Ok(edge);
        }
        let record = self.record(id)?;
        if let Some(part) = record.part("SUBEDGE") {
            // A piece of another edge between two corners of its own
            let ends = [self.corner(part.reference(1)?)?, self.corner(part.reference(2)?)?];
            let parent = self.edge(part.reference(3)?)?;
            return self.part_of(id, parent, ends, part);
        }
        if let Some(part) = record.part("EDGE") {
            let ends = [self.corner(part.reference(1)?)?, self.corner(part.reference(2)?)?];
            let side = self.straight(ends[0], ends[1]);
            let side = side.ok_or_else(|| part.error("an edge without a curve and without a length"))?;
            if !side.forward {
                return Err(part.error("two edges without a curve run against each other"));
            }
            self.edges.insert(id, side.edge);
            return Ok(side.edge);
        }
        if let Some(part) = record.part("ORIENTED_EDGE") {
            return Err(part.error("an ORIENTED_EDGE inside another one"));
        }
        let Some(part) = record.part("EDGE_CURVE") else {
            return Err(record.error(format!("{} is not an EDGE_CURVE", record.kind())));
        };
        let (start, end) = (self.corner(part.reference(1)?)?, self.corner(part.reference(2)?)?);
        let (a, b) = (self.body.corners[start as usize], self.body.corners[end as usize]);
        let curve = self.segment(part, a, b, start == end)?;
        if self.reader.want.curves_on_surfaces {
            let record = self.record(part.reference(3)?)?;
            let named = trace::named(self.reader, &record)?;
            self.drawn.insert(self.body.edges.len() as u32, named);
        }
        let gap = |t: f64, corner: Vec3| {
            let p = if let Curve::Spline(spline) = &curve.curve {
                spline::point(spline, t).0
            } else {
                curve.curve.point(t)
            };
            (p - corner).length()
        };
        let gaps = [gap(curve.start, a), gap(curve.end, b)];
        if !gaps.iter().all(|gap| gap.is_finite()) {
            return Err(record.error("the numbers of this edge are too large or too small to compute with"));
        }
        self.body.gap = gaps.iter().fold(self.body.gap, |most, &gap| most.max(gap));
        let edge = self.body.edges.len() as u32;
        self.body.edges.push(Edge { curve, start, end });
        self.edges.insert(id, edge);
        Ok(edge)
    }

    /// A new edge along a piece of another one.
    fn part_of(&mut self, id: u64, parent: u32, [start, end]: [u32; 2], part: &Part) -> Result<u32, Error> {
        let whole = self.body.edges[parent as usize].curve.clone();
        let [from, to] = [start, end].map(|corner| whole.nearest(self.body.corners[corner as usize]));
        if start == end || (from < to) != (whole.start < whole.end) || from == to {
            return Err(part.error("this piece does not run along its edge"));
        }
        let curve = Segment { start: from, end: to, ..whole };
        let ends = [(curve.start_point(), start), (curve.end_point(), end)];
        let gap = ends.map(|(p, corner)| (p - self.body.corners[corner as usize]).length());
        self.body.gap = self.body.gap.max(gap[0]).max(gap[1]);
        self.body.edges.push(Edge { curve, start, end });
        let edge = self.body.edges.len() as u32 - 1;
        self.edges.insert(id, edge);
        Ok(edge)
    }

    /// The piece of the curve of an edge from the point a to the point b.
    fn segment(&mut self, edge: &Part, a: Vec3, b: Vec3, round: bool) -> Result<Segment, Error> {
        let (forward, id) = (edge.flag(4)?, edge.reference(3)?);
        let record = self.record(id)?;
        // The curve in space is the one that counts; the same curve on the surfaces is left out. Few files have only that
        if record.part("PCURVE").is_some() {
            return trace::edge(self.reader, id, self.units, [a, b], forward);
        }
        let whole = curve::whole(self.reader, id, self.units, 0)?;
        let piece = whole.between(a, b, forward, round);
        // A damaged file may say the wrong direction: the corners tell the right one
        let other = if self.reader.strict { None } else { whole.between(a, b, !forward, round).ok() };
        piece.or_else(|text| other.ok_or(text)).map_err(|text| edge.error(text))
    }

    /// Points whose hull holds the borders of a face. Some of them lie on the borders themselves.
    fn hull(&self, loops: &[Loop]) -> Vec<Vec3> {
        let mut result = Vec::new();
        for border in loops {
            let sides = match border {
                Loop::Edges(sides) => sides,
                Loop::Corner(corner) => {
                    result.push(self.body.corners[*corner as usize]);
                    continue;
                }
            };
            for side in sides {
                let edge = &self.body.edges[side.edge as usize];
                result.extend([edge.start, edge.end].map(|corner| self.body.corners[corner as usize]));
                let Segment { curve, start, end } = &edge.curve;
                result.extend([0.25, 0.5, 0.75].map(|part| curve.point(start + (end - start) * part)));
                match &edge.curve.curve {
                    Curve::Line { .. } => {}
                    Curve::Circle { frame, radius: size } | Curve::Ellipse { frame, major: size, .. } => {
                        let Frame { origin, x, y, .. } = *frame;
                        result.extend([x + y, x - y, y - x, -x - y].map(|way| origin + way * *size));
                    }
                    Curve::Spline(spline) => result.extend(&spline.points),
                }
            }
        }
        result
    }

    fn point(&mut self, id: u64) -> Result<Vec3, Error> {
        self.reader.point(id, self.units)
    }
}
