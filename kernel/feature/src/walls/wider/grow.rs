// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that become larger on their own surfaces.

use super::super::base::{Base, Needs, longer};
use super::super::face::{Face, faces};
use super::super::{Rail, SAME, SMOOTH, at, fit, missing, shells};
use super::STEP;
use super::front::{Front, fronts};
use super::until::Reach;
use super::walk::walk;
use body::exact::{self, Loop, Side};
use body::{Body, Edge, Shapes, Topology};
use geom::{Curve, Segment, Surface};
use num::{Error, Fault, Result, Vec3};
use std::f64::consts::TAU;

/// The free edges in `chosen` go on, each place on the surface and square to the edge.
pub(crate) fn grow(
    shapes: &mut Shapes,
    sheet: &Body,
    topology: &Topology,
    chosen: &[u32],
    reach: Reach,
) -> Result<Body> {
    let none = vec![0.0; topology.faces.len()];
    // How far a spline has to go on to reach something is only known when it is there
    let more = match reach {
        Reach::Far(_) => &[1.0][..],
        Reach::To(_) => &[1.2, 2.0, 4.0],
    };
    let mut result = Err(Error::broken("a surface body that goes on nowhere"));
    for more in more {
        let splines = splines(shapes, sheet, topology, chosen, reach, *more)?;
        let none_longer = splines.iter().all(Option::is_none);
        result = grown(shapes, topology, chosen, reach, &splines, sheet, &none);
        if none_longer || !result.as_ref().is_err_and(|error| error.fault == Fault::Missing) {
            break;
        }
    }
    body::faces::body(shapes, &result?)
}

/// The surfaces of the spline faces, longer where they have to go on; `more` times as far as a straight way goes.
fn splines(
    shapes: &Shapes,
    sheet: &Body,
    topology: &Topology,
    chosen: &[u32],
    reach: Reach,
    more: f64,
) -> Result<Vec<Option<Base>>> {
    let faces = faces(shapes, sheet, topology, &vec![0.0; topology.faces.len()], &[])?;
    let mut reaches = Vec::new();
    for front in fronts(topology, &faces, chosen, reach, true)? {
        if !matches!(front.face.surface(), Surface::Spline(_)) {
            continue;
        }
        let mut widest = 0.0f64;
        for t in front.rail.looks() {
            let (from, way) = front.start(t)?;
            let far = more * front.far(t)?;
            widest = widest.max(far);
            reaches.push(Needs { face: front.beside, from, way: way * far });
        }
        // Where the edges beside a front lean outwards it goes on beyond its ends
        if front.edge.corners.is_some() {
            // An edge can run against its curve, and `way` always goes with the curve
            let Segment { start, end, .. } = *front.rail.curve;
            for (t, other) in [(start, end), (end, start)] {
                let (from, way) = front.rail.at(t).ok_or_else(|| Error::broken("an edge stands still"))?;
                let sign = if t < other { -1.0 } else { 1.0 };
                reaches.push(Needs { face: front.beside, from, way: way * (sign * widest) });
            }
        }
    }
    longer(shapes, sheet, topology, &reaches)
}

/// The larger faces.
fn grown(
    shapes: &Shapes,
    topology: &Topology,
    chosen: &[u32],
    reach: Reach,
    splines: &[Option<Base>],
    sheet: &Body,
    none: &[f64],
) -> Result<exact::Body> {
    let faces = faces(shapes, sheet, topology, none, splines)?;
    let fronts = fronts(topology, &faces, chosen, reach, false)?;
    for front in &fronts {
        let loops = &topology.faces[front.beside].loops;
        let edges = loops.iter().flat_map(|border| &border.edges).map(|side| side.0);
        let touches = |edge: &Edge| {
            let own = front.edge.corners.iter().flatten();
            edge.corners.iter().flatten().any(|corner| own.clone().any(|own| own == corner))
        };
        let others: Vec<&Edge> = edges
            .filter(|edge| *edge != front.number)
            .map(|edge| &topology.edges[edge as usize])
            .filter(|edge| !touches(edge))
            .collect();
        front.is_free(&others)?;
    }
    Plan::new(topology, &faces, fronts)?.exact()
}

/// How an edge goes on beyond one of its ends.
enum Onward<'a> {
    /// Its curve does by itself: from this parameter with so much of it for a millimetre.
    Itself(&'a Curve, f64, f64),
    /// Without turning on a face, from a place in a direction.
    Ahead(&'a Face<'a>, Vec3, Vec3),
}

impl<'a> Onward<'a> {
    fn new(edge: &'a Edge, end: usize, front: &Front<'a>, far: f64, faces: &'a [Face<'a>]) -> Result<Onward<'a>> {
        let Segment { curve, start, end: last } = &edge.curve;
        // An edge can run against its curve
        let from = if end == 1 { *last } else { *start };
        let sign = if (end == 1) == (last >= start) { 1.0 } else { -1.0 };
        let [place, way, _] = curve.derivatives(from);
        let itself = Onward::Itself(curve, from, sign / way.length());
        let stays = |share: f64| {
            let place = itself.place(share * far).ok();
            edge.faces.iter().all(|face| {
                let look = place.and_then(|place| faces[*face as usize].look(place, 0.0, None));
                look.is_some_and(|look| look.above.abs() < 0.1 * SAME)
            })
        };
        if !matches!(curve, Curve::Spline(_)) && [0.25, 0.5, 1.0].into_iter().all(stays) {
            return Ok(itself);
        }
        let way = way.unit().ok_or_else(|| Error::broken("an edge stands still"))?;
        Ok(Onward::Ahead(front.face, place, way * sign))
    }

    /// The place after so many millimetres.
    fn place(&self, distance: f64) -> Result<Vec3> {
        match self {
            Onward::Itself(curve, from, speed) => Ok(curve.point(from + distance * speed)),
            Onward::Ahead(face, from, way) => {
                let places = walk(face.surface(), face.foot(*from), *way, distance);
                places.and_then(|places| places.last().copied()).ok_or_else(|| {
                    let (name, near) = (&face.name, at(*from));
                    missing(&format!("{name} going on by {distance} mm: its surface ends before, near {near}"))
                })
            }
        }
    }
}

/// An edge that goes on without turning on a face, beside the straight line in which it begins.
struct Bent<'a> {
    line: Segment,
    onward: &'a Onward<'a>,
}

impl fit::Trace for Bent<'_> {
    fn rail(&self) -> Rail<'_> {
        Rail { curve: &self.line }
    }

    fn place(&self, distance: f64) -> Result<Vec3> {
        self.onward.place(distance)
    }
}

/// An edge that ends at a growing one, and goes on to its new corner.
struct Longer<'a> {
    edge: u32,
    end: usize,
    onward: Onward<'a>,
    /// As far as this, in millimetres.
    distance: f64,
    /// The number of the new corner.
    corner: u32,
    /// How many of the faces beside it use this part.
    uses: usize,
    /// The edge of its own for this part and whether it leads to the new corner; none when the old edge became longer.
    apart: Option<(u32, bool)>,
}

struct Plan<'a> {
    topology: &'a Topology,
    faces: &'a [Face<'a>],
    fronts: Vec<Front<'a>>,
    /// For each front the parameters at which it ends, and the numbers of these corners.
    ends: Vec<[Option<(f64, u32)>; 2]>,
    longer: Vec<Longer<'a>>,
    corners: Vec<Vec3>,
}

impl<'a> Plan<'a> {
    fn new(topology: &'a Topology, faces: &'a [Face<'a>], fronts: Vec<Front<'a>>) -> Result<Plan<'a>> {
        let ends = vec![[None; 2]; fronts.len()];
        let mut plan = Plan { topology, faces, fronts, ends, longer: Vec::new(), corners: topology.corners.clone() };
        for border in topology.faces.iter().flat_map(|face| &face.loops) {
            for (i, &side) in border.edges.iter().enumerate() {
                plan.corner(side, border.edges[(i + 1) % border.edges.len()])?;
            }
        }
        Ok(plan)
    }

    fn front(&self, edge: u32) -> Option<usize> {
        self.fronts.iter().position(|front| front.number == edge)
    }

    /// The new corner between two edges that a face walks one after the other.
    fn corner(&mut self, (one, back): (u32, bool), (two, turned): (u32, bool)) -> Result<()> {
        if self.topology.edges[one as usize].corners.is_none() {
            return Ok(());
        }
        // The end of the first one and the beginning of the second one
        let (end, begin) = (usize::from(!back), usize::from(turned));
        match (self.front(one), self.front(two)) {
            (None, None) => Ok(()),
            (Some(a), Some(b)) => {
                let (first, second) = (&self.fronts[a], &self.fronts[b]);
                let (s, t) = (parameter(first, end), parameter(second, begin));
                let steps = [STEP * first.speed(s), STEP * second.speed(t)];
                let [s, t] = meet([&|s| first.place(s), &|t| second.place(t)], [s, t], steps, first)?;
                self.corners.push(first.place(s)?);
                let corner = self.corners.len() as u32 - 1;
                self.ends[a][end] = Some((s, corner));
                self.ends[b][begin] = Some((t, corner));
                Ok(())
            }
            (Some(front), None) => self.onward(front, end, two, begin),
            (None, Some(front)) => self.onward(front, begin, one, end),
        }
    }

    /// The new corner between a front and an edge that goes on.
    fn onward(&mut self, number: usize, end: usize, edge: u32, beside: usize) -> Result<()> {
        let front = &self.fronts[number];
        let t = parameter(front, end);
        let far = front.far(t)?;
        let onward = Onward::new(&self.topology.edges[edge as usize], beside, front, far, self.faces)?;
        let steps = [STEP * front.speed(t), STEP];
        let [t, distance] = meet([&|t| front.place(t), &|s| onward.place(s)], [t, far], steps, front)?;
        let place = onward.place(distance)?;
        if distance <= SAME {
            return Err(missing(&format!(
                "{} going on where its border turns back, near {}",
                front.face.name,
                at(place)
            )));
        }
        if let Some(known) = self.longer.iter_mut().find(|known| known.edge == edge && known.end == beside) {
            let same = |part: f64| -> Result<bool> {
                let [a, b] = [known.onward.place(known.distance * part)?, onward.place(distance * part)?];
                Ok((a - b).length() < SAME)
            };
            if !(same(1.0)? && same(0.5)?) {
                return Err(missing(&format!(
                    "two faces going on that would no longer meet in the edge between them, near {}",
                    at(place)
                )));
            }
            known.uses += 1;
            self.ends[number][end] = Some((t, known.corner));
            return Ok(());
        }
        self.corners.push(place);
        let corner = self.corners.len() as u32 - 1;
        self.ends[number][end] = Some((t, corner));
        self.longer.push(Longer { edge, end: beside, onward, distance, corner, uses: 1, apart: None });
        Ok(())
    }

    /// The larger body.
    fn exact(mut self) -> Result<exact::Body> {
        let mut result = exact::Body { corners: std::mem::take(&mut self.corners), ..exact::Body::default() };
        for (number, edge) in self.topology.edges.iter().enumerate() {
            let new = match self.front(number as u32) {
                Some(front) => self.ahead(front, &mut result.corners)?,
                None => self.still(number as u32, edge, &mut result.corners)?,
            };
            result.edges.push(new);
        }
        for longer in &mut self.longer {
            let edge = &self.topology.edges[longer.edge as usize];
            if longer.uses == edge.faces.len() && matches!(longer.onward, Onward::Itself(..)) {
                continue;
            }
            let old = edge.corners.ok_or_else(|| Error::broken("a closed edge has no end"))?[longer.end];
            let (new, leads) = match longer.onward {
                Onward::Itself(curve, from, speed) => {
                    let to = from + speed * longer.distance;
                    let leads = to > from;
                    let [start, end] = if leads { [from, to] } else { [to, from] };
                    let corners = if leads { [old, longer.corner] } else { [longer.corner, old] };
                    let curve = Segment { curve: curve.clone(), start, end };
                    (exact::Edge { curve, start: corners[0], end: corners[1] }, leads)
                }
                Onward::Ahead(_, from, way) => {
                    let ends = [old, longer.corner].map(|corner| result.corners[corner as usize]);
                    let line = Curve::Line { origin: from, direction: way };
                    let line = Segment { curve: line, start: 0.0, end: longer.distance };
                    let curve =
                        fit::curve(&Bent { line, onward: &longer.onward }, [0.0, longer.distance], ends, false)?;
                    (exact::Edge { curve, start: old, end: longer.corner }, true)
                }
            };
            result.edges.push(new);
            longer.apart = Some((result.edges.len() as u32 - 1, leads));
        }
        for (face, old) in self.faces.iter().zip(&self.topology.faces) {
            let loops = old.loops.iter().map(|border| Loop::Edges(self.border(&border.edges))).collect();
            result.faces.push(exact::Face {
                name: String::new(),
                color: None,
                surface: face.surface().clone(),
                flipped: old.reversed,
                loops,
            });
        }
        result.shells = shells(&result);
        Ok(result)
    }

    /// The new edge of a front.
    fn ahead(&self, number: usize, corners: &mut Vec<Vec3>) -> Result<exact::Edge> {
        let front = &self.fronts[number];
        let old = front.rail.curve;
        let (between, [start, end], closed) = match self.ends[number] {
            [Some((from, start)), Some((to, end))] => ([from, to], [start, end], false),
            _ => {
                corners.push(front.place(old.start)?);
                ([old.start, old.end], [corners.len() as u32 - 1; 2], true)
            }
        };
        front.is_ahead(between[0], between[1])?;
        let ends = [start, end].map(|corner| corners[corner as usize]);
        let curve = fit::curve(front, between, ends, closed)?;
        Ok(exact::Edge { curve, start, end })
    }

    /// An edge that does not go ahead; it becomes longer when all faces beside it do.
    fn still(&self, number: u32, edge: &Edge, corners: &mut Vec<Vec3>) -> Result<exact::Edge> {
        let mut curve = edge.curve.clone();
        let mut ends = edge.corners.unwrap_or_else(|| {
            corners.push(curve.curve.point(curve.start));
            [corners.len() as u32 - 1; 2]
        });
        for longer in self.longer.iter().filter(|longer| longer.edge == number && longer.uses == edge.faces.len()) {
            if let Onward::Itself(_, from, speed) = longer.onward {
                *(if longer.end == 1 { &mut curve.end } else { &mut curve.start }) = from + speed * longer.distance;
                ends[longer.end] = longer.corner;
            }
        }
        let round = !matches!(curve.curve, Curve::Line { .. } | Curve::Spline(_));
        // A closed edge does not go on
        if round && edge.corners.is_some() && (curve.end - curve.start).abs() >= TAU {
            return Err(missing(&format!(
                "a face going on until it has gone round and meets itself, near {}",
                at(corners[ends[0] as usize])
            )));
        }
        Ok(exact::Edge { curve, start: ends[0], end: ends[1] })
    }

    /// A border with the parts that have edges of their own put in.
    fn border(&self, old: &[(u32, bool)]) -> Vec<Side> {
        let part = |edge: u32, end: usize| {
            let known = self.longer.iter().find(|longer| longer.edge == edge && longer.end == end);
            known.and_then(|longer| longer.apart)
        };
        let mut result = Vec::with_capacity(old.len());
        for (i, &(edge, back)) in old.iter().enumerate() {
            result.push(Side { edge, forward: !back });
            let (next, turned) = old[(i + 1) % old.len()];
            match (self.front(edge), self.front(next)) {
                // Back from the new corner to where the next edge begins
                (Some(_), None) => {
                    let part = part(next, usize::from(turned));
                    result.extend(part.map(|(edge, leads)| Side { edge, forward: !leads }));
                }
                (None, Some(_)) => {
                    let part = part(edge, usize::from(!back));
                    result.extend(part.map(|(edge, leads)| Side { edge, forward: leads }));
                }
                _ => {}
            }
        }
        result
    }
}

/// The parameter at the beginning or the end of a front.
fn parameter(front: &Front, end: usize) -> f64 {
    [front.rail.curve.start, front.rail.curve.end][end]
}

type Way<'a> = &'a dyn Fn(f64) -> Result<Vec3>;

/// The parameters at which two curves on a face meet, near those at the start. `steps` are about a thousandth of a
/// millimetre long and tell their directions.
fn meet(curves: [Way; 2], start: [f64; 2], steps: [f64; 2], front: &Front) -> Result<[f64; 2]> {
    let [mut s, mut t] = start;
    let mut apart = f64::INFINITY;
    for _ in 0..40 {
        let gap = curves[1](t)? - curves[0](s)?;
        apart = gap.length();
        if apart < 1e-3 * SAME {
            return Ok([s, t]);
        }
        let way =
            |i: usize, at: f64| -> Result<Vec3> { Ok((curves[i](at + steps[i])? - curves[i](at - steps[i])?) / 2.0) };
        let (a, b): (Vec3, Vec3) = (way(0, s)?, way(1, t)?);
        // s a - t b = gap, as near as it gets
        let (e, f, g) = (a.dot(a), a.dot(b), b.dot(b));
        let square = e * g - f * f;
        if square <= SMOOTH * SMOOTH * e * g {
            break;
        }
        let (x, y) = (gap.dot(a), gap.dot(b));
        s += steps[0] * (x * g - y * f) / square;
        t += steps[1] * (x * f - y * e) / square;
    }
    if apart < 0.1 * SAME {
        return Ok([s, t]);
    }
    let (name, reach) = (&front.face.name, front.reach);
    Err(missing(&format!("{name} going on {reach}: its new border does not close")))
}
