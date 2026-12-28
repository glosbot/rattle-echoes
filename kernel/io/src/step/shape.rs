// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies: from the records of shells, faces, edges and corners to the tables of `exact::Body`.

use super::chart::is_across;
use super::spline;
use super::text::{Part, Record, reference};
use super::unit::Units;
use super::{FAR, Reader};
use crate::Error;
use crate::exact::{Body, Edge, Face, Loop, Shell, Side};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Kinds of record that are bodies.
pub const BODIES: [&str; 4] = ["MANIFOLD_SOLID_BREP", "FACETED_BREP", "BREP_WITH_VOIDS", "SHELL_BASED_SURFACE_MODEL"];

/// Points that are closer than this are taken as the same place, in millimetres.
const SAME: f64 = 1e-6;

/// The bodies of one record: a solid is one, a surface model has one for each shell.
pub fn bodies(reader: &mut Reader, id: u64, units: &Units) -> Result<Vec<Body>, Error> {
    let record = reader.record(id)?;
    let color = reader.colors.get(&id).cloned();
    let mut result = Vec::new();
    if let Some(part) = record.part("SHELL_BASED_SURFACE_MODEL") {
        for shell in part.references(1)? {
            let mut builder = Builder::new(reader, units);
            builder.shell(shell)?;
            let body = Body { name: part.text(0)?, color: color.clone(), ..builder.body };
            promise(reader, shell, units, &body);
            result.push(body);
        }
        return Ok(result);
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
        return Err(record.error(format!("shell {} of this solid is open", shell + 1)));
    }
    let body = Body { name, color, solid: true, ..builder.body };
    promise(reader, id, units, &body);
    result.push(body);
    Ok(result)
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
}

impl<'r, 'a> Builder<'r, 'a> {
    fn new(reader: &'r mut Reader<'a>, units: &'r Units) -> Builder<'r, 'a> {
        Builder { reader, units, body: Body::default(), edges: BTreeMap::new(), corners: BTreeMap::new() }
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
        let Some(part) = record.part("CLOSED_SHELL").or(record.part("OPEN_SHELL")) else {
            return Err(record.error(format!("{} is not a shell", record.kind())));
        };
        let mut shell = Shell::default();
        let mut seen = BTreeSet::new();
        for face in part.references(1)? {
            shell.faces.push(self.body.faces.len() as u32);
            let (record, face) = self.face(face, turned)?;
            if !seen.insert(record) {
                return Err(part.error(format!("this shell names the face #{record} twice")));
            }
            self.body.faces.push(face);
        }
        if shell.faces.is_empty() {
            return Err(part.error("a shell without faces"));
        }
        if part.kind == "CLOSED_SHELL" {
            self.agree(id, &shell, &part.references(1)?)?;
            shell.closed = true;
        } else {
            shell.closed = self.walks(&shell).values().all(|walks| balance(walks) == 0);
        }
        self.body.shells.push(shell);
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
    fn agree(&mut self, id: u64, shell: &Shell, records: &[u64]) -> Result<(), Error> {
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
                let record = records[(face - shell.faces[0]) as usize];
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
        let Some(part) = record.part("ADVANCED_FACE").or(record.part("FACE_SURFACE")) else {
            return Err(record.error(format!("{} is not a face that can be read", record.kind())));
        };
        let mut loops = Vec::new();
        for bound in part.references(1)? {
            loops.push(self.border(bound, turned)?);
        }
        let surface = self.surface(part.reference(2)?, &loops)?;
        if loops.is_empty()
            && matches!(surface, Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. })
        {
            return Err(record.error("this face has no border, and its surface no end"));
        }
        let color = self.reader.colors.get(&id).cloned();
        let mut face = Face { name: part.text(0)?, color, surface, flipped: turned != !part.flag(3)?, loops };
        face.flipped ^= is_across(&face, &self.body.edges);
        Ok((id, face))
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
            if end != start {
                return Err(part.error(format!(
                    "edge {} of this border does not begin where the one before it ends",
                    (i + 1) % sides.len() + 1
                )));
            }
        }
        Ok(Loop::Edges(sides))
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
        let Some(part) = record.part("EDGE_CURVE") else {
            return Err(record.error(format!("{} is not an EDGE_CURVE", record.kind())));
        };
        let (start, end) = (self.corner(part.reference(1)?)?, self.corner(part.reference(2)?)?);
        let (a, b) = (self.body.corners[start as usize], self.body.corners[end as usize]);
        let curve = self.segment(part, a, b, start == end)?;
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

    /// The piece of the curve of an edge from the point a to the point b.
    fn segment(&mut self, edge: &Part, a: Vec3, b: Vec3, round: bool) -> Result<Segment, Error> {
        let forward = edge.flag(4)?;
        let mut record = self.record(edge.reference(3)?)?;
        // The curve in space is the one that counts; the same curve on the surfaces is left out
        if let Some(part) =
            record.part("SURFACE_CURVE").or(record.part("SEAM_CURVE")).or(record.part("INTERSECTION_CURVE"))
        {
            record = self.record(part.reference(1)?)?;
        }
        if let Some(part) = record.part("LINE") {
            let origin = self.point(part.reference(1)?)?;
            let vector = self.record(part.reference(2)?)?;
            let Some(vector) = vector.part("VECTOR") else {
                return Err(vector.error("this should be a VECTOR"));
            };
            let curve = Curve::Line { origin, direction: self.direction(vector.reference(1)?)? };
            let (start, end) = (curve.nearest(a), curve.nearest(b));
            if round || (start < end) != forward {
                return Err(edge.error("this straight edge does not run from its start to its end"));
            }
            return Ok(Segment { curve, start, end });
        }
        if let Some(part) = record.part("HYPERBOLA") {
            let (frame, major, minor) = (self.frame(part.reference(1)?)?, self.length(part, 2)?, self.length(part, 3)?);
            let at = |p: Vec3| (frame.local(p).y / minor).asinh();
            let (from, to) = if forward { (at(a), at(b)) } else { (at(b), at(a)) };
            // Not a number either, when the hyperbola is far too large or small
            if !(from < to && to - from <= 100.0) {
                return Err(edge.error("this edge does not run along its hyperbola"));
            }
            let spline = spline::hyperbola(&frame, major, minor, from, to);
            let (first, last) = spline::domain(&spline);
            let (start, end) = if forward { (first, last) } else { (last, first) };
            return Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end });
        }
        if let Some(curve) = self.conic(&record)? {
            let start = curve.nearest(a);
            let mut turn = if round { TAU } else { (curve.nearest(b) - start).rem_euclid(TAU) };
            if !forward && !round {
                turn = TAU - turn;
            }
            // Two corners in almost the same place: the edge between them is short, not a whole turn
            if !round && TAU - turn < 1e-9 {
                turn -= TAU;
            }
            return Ok(Segment { curve, start, end: if forward { start + turn } else { start - turn } });
        }
        let spline = self.spline(&record)?;
        let (first, last) = spline::domain(&spline);
        let (from, to) = if forward { (a, b) } else { (b, a) };
        let at = |p: Vec3, end: f64| {
            let distance = (spline::point(&spline, end).0 - p).length();
            if distance <= SAME {
                return end;
            }
            let t = spline::nearest(&spline, p);
            if distance <= (spline::point(&spline, t).0 - p).length() + SAME { end } else { t }
        };
        let (low, high) =
            if round && (spline::point(&spline, first).0 - spline::point(&spline, last).0).length() <= SAME {
                (first, last)
            } else {
                (at(from, first), at(to, last))
            };
        if !(low < high) {
            return Err(edge.error("this edge does not run along its spline"));
        }
        let (start, end) = if forward { (low, high) } else { (high, low) };
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
    }

    fn conic(&mut self, record: &Record) -> Result<Option<Curve>, Error> {
        if let Some(part) = record.part("CIRCLE") {
            return Ok(Some(Curve::Circle { frame: self.frame(part.reference(1)?)?, radius: self.length(part, 2)? }));
        }
        let Some(part) = record.part("ELLIPSE") else {
            return Ok(None);
        };
        let (frame, x, y) = (self.frame(part.reference(1)?)?, self.length(part, 2)?, self.length(part, 3)?);
        if x >= y {
            return Ok(Some(Curve::Ellipse { frame, major: x, minor: y }));
        }
        let frame = Frame { x: frame.y, y: -frame.x, ..frame };
        Ok(Some(Curve::Ellipse { frame, major: y, minor: x }))
    }

    fn spline(&mut self, record: &Record) -> Result<Spline, Error> {
        let Some(knots) = record.part("B_SPLINE_CURVE_WITH_KNOTS") else {
            return Err(record.error(format!("curves of the kind {} cannot be read", record.kind())));
        };
        // Alone it begins with a name and holds everything; together with weights each part has its own values
        let (base, first, rest) = match record.part("B_SPLINE_CURVE") {
            Some(base) => (base, 0, 0),
            None => (knots, 1, 6),
        };
        let degree = base.whole(first)?;
        let ids = base.references(first + 1)?;
        let points = self.points(&ids)?;
        let wrong = |message: &str| record.error(message);
        let knots =
            spline::knots(degree, points.len(), &knots.wholes(rest)?, &knots.numbers(rest + 1)?).map_err(wrong)?;
        let weights = match record.part("RATIONAL_B_SPLINE_CURVE") {
            Some(part) => spline::weights(part.numbers(0)?, points.len()).map_err(wrong)?,
            None => Vec::new(),
        };
        Ok(Spline { degree, knots, points, weights })
    }

    fn surface(&mut self, id: u64, loops: &[Loop]) -> Result<Surface, Error> {
        let record = self.record(id)?;
        let part = &record.parts[0];
        let simple = record.parts.len() == 1;
        Ok(match part.kind {
            "PLANE" if simple => Surface::Plane { frame: self.frame(part.reference(1)?)? },
            "CYLINDRICAL_SURFACE" if simple => {
                Surface::Cylinder { frame: self.frame(part.reference(1)?)?, radius: self.length(part, 2)? }
            }
            "CONICAL_SURFACE" if simple => {
                let radius = part.number(2)? * self.units.length;
                let half_angle =
                    part.number(3)? * self.units.angle.ok_or_else(|| part.error("the file has no unit for angles"))?;
                if !(0.0..FAR).contains(&radius) || !(half_angle.abs() > 0.0 && half_angle.abs() < TAU / 4.0) {
                    return Err(part.error("this cone has no possible size"));
                }
                Surface::Cone { frame: self.frame(part.reference(1)?)?, radius, half_angle }
            }
            "SPHERICAL_SURFACE" if simple => {
                Surface::Sphere { frame: self.frame(part.reference(1)?)?, radius: self.length(part, 2)? }
            }
            "TOROIDAL_SURFACE" if simple => {
                let (major, minor) = (self.length(part, 2)?, self.length(part, 3)?);
                Surface::Torus { frame: self.frame(part.reference(1)?)?, major, minor }
            }
            "SURFACE_OF_LINEAR_EXTRUSION" if simple => {
                let curve = self.swept(part)?;
                let vector = self.record(part.reference(2)?)?;
                let Some(vector) = vector.part("VECTOR") else {
                    return Err(vector.error("this should be a VECTOR"));
                };
                let direction = self.direction(vector.reference(1)?)?;
                let (low, high) = self
                    .reach(&curve, direction, loops)
                    .ok_or_else(|| part.error("a face on this surface has no border"))?;
                Surface::Spline(Arc::new(spline::extrusion(&curve, direction, low, high)))
            }
            "SURFACE_OF_REVOLUTION" if simple => {
                let curve = self.swept(part)?;
                let axis = self.record(part.reference(2)?)?;
                let Some(axis) = axis.part("AXIS1_PLACEMENT") else {
                    return Err(axis.error("this should be an AXIS1_PLACEMENT"));
                };
                let direction = if let Some(id) = reference(axis.value(2)) { self.direction(id)? } else { Vec3::Z };
                Surface::Spline(Arc::new(spline::revolution(&curve, self.point(axis.reference(1)?)?, direction)))
            }
            _ => Surface::Spline(Arc::new(self.spline_surface(&record)?)),
        })
    }

    /// The curve that a surface is made from by pushing or turning it.
    fn swept(&mut self, surface: &Part) -> Result<Spline, Error> {
        let record = self.record(surface.reference(1)?)?;
        match self.conic(&record)? {
            Some(Curve::Circle { frame, radius }) => Ok(spline::ellipse(&frame, radius, radius)),
            Some(Curve::Ellipse { frame, major, minor }) => Ok(spline::ellipse(&frame, major, minor)),
            _ => self.spline(&record),
        }
    }

    /// How far a pushed curve must go to hold a face with these borders. It may go further than needed.
    fn reach(&self, curve: &Spline, direction: Vec3, loops: &[Loop]) -> Option<(f64, f64)> {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for border in loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let edge = &self.body.edges[side.edge as usize];
                for corner in [edge.start, edge.end] {
                    let at = self.body.corners[corner as usize].dot(direction);
                    (low, high) = (low.min(at), high.max(at));
                }
                match &edge.curve.curve {
                    Curve::Line { .. } => {}
                    Curve::Circle { frame, radius: size } | Curve::Ellipse { frame, major: size, .. } => {
                        let at = frame.origin.dot(direction);
                        (low, high) = (low.min(at - size), high.max(at + size));
                    }
                    Curve::Spline(spline) => {
                        for p in &spline.points {
                            (low, high) = (low.min(p.dot(direction)), high.max(p.dot(direction)));
                        }
                    }
                }
            }
        }
        let on_curve = curve.points.iter().map(|p| p.dot(direction));
        let (least, most) = on_curve.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let (low, high) = (low - most, high - least);
        if low.is_finite() && high.is_finite() && low < high { Some((low, high)) } else { None }
    }

    fn spline_surface(&mut self, record: &Record) -> Result<SplineSurface, Error> {
        let Some(knots) = record.part("B_SPLINE_SURFACE_WITH_KNOTS") else {
            return Err(record.error(format!("surfaces of the kind {} cannot be read", record.kind())));
        };
        let (base, first, rest) = match record.part("B_SPLINE_SURFACE") {
            Some(base) => (base, 0, 0),
            None => (knots, 1, 8),
        };
        let (degree_u, degree_v) = (base.whole(first)?, base.whole(first + 1)?);
        let rows = base.rows(first + 2, reference)?;
        let wrong = |message: &str| record.error(message);
        let count_v = rows.first().map_or(0, Vec::len);
        if rows.iter().any(|row| row.len() != count_v) {
            return Err(wrong("the rows of points have different lengths"));
        }
        let points = self.points(&rows.concat())?;
        let one = |degree: usize, count: usize, at: usize| {
            spline::knots(degree, count, &knots.wholes(rest + at)?, &knots.numbers(rest + at + 2)?).map_err(wrong)
        };
        let (knots_u, knots_v) = (one(degree_u, rows.len(), 0)?, one(degree_v, count_v, 1)?);
        let weights = match record.part("RATIONAL_B_SPLINE_SURFACE") {
            Some(part) => {
                let weights = part.rows(0, super::text::number)?;
                if weights.len() != rows.len() || weights.iter().any(|row| row.len() != count_v) {
                    return Err(wrong("the weights do not fit the points"));
                }
                spline::weights(weights.concat(), points.len()).map_err(wrong)?
            }
            None => Vec::new(),
        };
        Ok(SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights })
    }

    /// A length more than 0, in millimetres.
    fn length(&self, part: &Part, index: usize) -> Result<f64, Error> {
        let length = part.number(index)? * self.units.length;
        if length > 0.0 && length < FAR {
            Ok(length)
        } else if length > 0.0 {
            Err(part.error(format!("value {} of {} is too large", index + 1, part.kind)))
        } else {
            Err(part.error(format!("value {} of {} should be more than 0", index + 1, part.kind)))
        }
    }

    fn points(&mut self, ids: &[u64]) -> Result<Vec<Vec3>, Error> {
        ids.iter().map(|&id| self.point(id)).collect()
    }

    fn point(&mut self, id: u64) -> Result<Vec3, Error> {
        self.reader.point(id, self.units)
    }

    fn direction(&mut self, id: u64) -> Result<Vec3, Error> {
        self.reader.direction(id)
    }

    fn frame(&mut self, id: u64) -> Result<Frame, Error> {
        self.reader.frame(id, self.units)
    }
}
