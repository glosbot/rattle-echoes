// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a DXF document to sketch curves and areas, and from a sketch to a document.

use super::document::{Document, Entity, LayerStyle, Polyline, Shape, same_name};
use super::entities::{level, line};
use super::{pieces, place};
use crate::Error;
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec2, Vec3};
use sketch::{Area, Border, CurveKind, Drawing, areas, areas_together};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Ends that are nearer than this are one point, in millimetres, however small the pieces are: what is left of the same
/// number after it was written with six digits.
const ONE: f64 = 1e-6;
/// Two curves that are nowhere further apart than this were drawn twice, in millimetres.
const TWICE: f64 = 1e-6;

/// Which curves of a document are taken, and where they go.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice<'a> {
    /// Only what lies in these layers, `None` for all.
    pub layers: Option<&'a [&'a str]>,
    /// Also what is not shown: in layers that are off or frozen, and entities that are hidden themselves.
    pub hidden: bool,
    /// Also the borders of filled areas. Mostly the same curves are drawn beside them.
    pub hatches: bool,
    /// This point of the file, in millimetres, comes to the origin.
    pub origin: Vec2,
    /// How much larger everything gets, after the origin has moved.
    pub scale: f64,
    /// Loose ends up to this far apart are joined, in millimetres: files with few digits have such gaps. Lines are drawn
    /// a little longer for that, arcs and splines moved and turned by less than twice as much.
    pub gap: f64,
}

impl Default for Choice<'_> {
    fn default() -> Self {
        Choice { layers: None, hidden: false, hatches: false, origin: Vec2::ZERO, scale: 1.0, gap: 1e-3 }
    }
}

/// The curves of a document as a sketch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sketch {
    /// The curves, all in the plane of the sketch. Those that meet share a point. Single points of the file are points
    /// without a curve.
    pub drawing: Drawing,
    /// The layer of each curve of the drawing.
    pub layers: Vec<String>,
    /// Where a curve ends alone, so that no outline is closed there.
    pub loose: Vec<Vec3>,
    /// So many curves lay exactly on another one and were left out.
    pub twice: usize,
}

impl Document {
    /// The curves of the model with their layers, blocks taken apart, polylines and paths as their pieces, where they are
    /// in space. Words, dimensions, flat pieces and endless lines are no curves. Refused as [`Document::placed`], a layer
    /// that the document does not have, and a scale that is not above 0.
    pub fn curves(&self, choice: &Choice) -> Result<Vec<(String, Segment)>, Error> {
        let mut out = Vec::new();
        self.each(choice, |layer, piece| out.push((layer.to_string(), piece)), |_| {})?;
        Ok(out)
    }

    fn each(
        &self,
        choice: &Choice,
        mut found: impl FnMut(&str, Segment),
        mut single: impl FnMut(Vec3),
    ) -> Result<(), Error> {
        self.allowed(choice)?;
        let placed = self.placed()?;
        for wanted in choice.layers.unwrap_or_default() {
            let drawn = placed.iter().any(|entity| same_name(&entity.layer, wanted));
            if self.layer(wanted).is_none() && !drawn {
                return Err(Error::new("the choice", format!("the file has no layer {wanted:?}")));
            }
        }
        let even = |v: Vec3| v * choice.scale;
        let shift = Vec3::new(-choice.origin.x, -choice.origin.y, 0.0) * choice.scale;
        let matrix = Matrix { x: even(Vec3::X), y: even(Vec3::Y), z: even(Vec3::Z), origin: shift };
        let stays = matrix == Matrix::IDENTITY;
        for entity in &placed {
            if !self.takes(choice, entity) {
                continue;
            }
            let mut add = |piece: &Segment| -> Result<(), Error> {
                let moved = if stays { Some(piece.clone()) } else { place::stretched(piece, &matrix) };
                found(&entity.layer, moved.ok_or_else(|| Error::new("the choice", "the scale leaves nothing"))?);
                Ok(())
            };
            let lifted = |place: &Frame, piece: &Segment| {
                let Frame { origin, x, y, z } = *place;
                if *place == Frame::WORLD {
                    Some(piece.clone())
                } else {
                    piece.moved(&Matrix { x, y, z, origin }).map(level)
                }
            };
            let slanted = || Error::new(format!("the layer {:?}", entity.layer), "a plane without right angles");
            match &entity.shape {
                Shape::Curve(piece) => add(piece)?,
                Shape::Polyline(Polyline { place, corners, closed, .. }) => {
                    for piece in pieces(corners, *closed) {
                        add(&lifted(place, &piece).ok_or_else(slanted)?)?;
                    }
                }
                Shape::Path { points, closed } => {
                    let next = points.iter().skip(1).chain(points.first().filter(|_| *closed));
                    for piece in points.iter().zip(next).filter_map(|(&a, &b)| line(a, b)) {
                        add(&piece)?;
                    }
                }
                Shape::Hatch(hatch) if choice.hatches => {
                    for piece in hatch.borders.iter().flatten() {
                        add(&lifted(&hatch.place, piece).ok_or_else(slanted)?)?;
                    }
                }
                Shape::Point(p) => single(matrix.point(*p)),
                _ => {}
            }
        }
        Ok(())
    }

    /// The curves as a sketch in the plane of x and y. Curves that lie level above or below this plane are laid into it.
    ///
    /// Ends that meet get one point; loose ends get one when they are at most [`Choice::gap`] apart, and what stays loose
    /// is listed in [`Sketch::loose`]. Curves that were drawn twice come once.
    ///
    /// Refused as [`Document::curves`], and a curve that does not run level.
    pub fn sketch(&self, choice: &Choice) -> Result<Sketch, Error> {
        if !(choice.gap >= 0.0 && choice.gap.is_finite()) {
            return Err(Error::new("the choice", "the gap has to be 0 or more"));
        }
        let mut curves: Vec<(String, Segment)> = Vec::new();
        let mut points = Vec::new();
        let mut leaning = None;
        let keep = |layer: &str, piece: Segment| match laid(&piece) {
            Some(piece) => curves.push((layer.to_string(), piece)),
            None => leaning = Some((layer.to_string(), piece.start_point())),
        };
        self.each(choice, keep, |p| points.push(Vec3 { z: 0.0, ..p }))?;
        if let Some((layer, p)) = leaning {
            let what =
                format!("the curve from {} {} {} does not run level: it is none of a flat sketch", p.x, p.y, p.z);
            return Err(Error::new(format!("the layer {layer:?}"), what));
        }
        let mut sketch = Sketch::default();
        Net::new(&mut curves, choice.gap).draw(&curves, &mut sketch)?;
        points.into_iter().for_each(|p| {
            sketch.drawing.point(p);
        });
        Ok(sketch)
    }

    /// The curves of a sketch as entities of one layer, for a new file: lines, circles, arcs, ellipses and splines, each as
    /// it is. Construction curves come into the layer `CONSTRUCTION`, when there are any.
    pub fn of_sketch(drawing: &Drawing, layer: &str) -> Result<Document, Error> {
        let mut document = Document::default();
        document.layers.push(LayerStyle::new(layer));
        for (number, curve) in drawing.curves.iter().enumerate() {
            if curve.kind == CurveKind::Gone {
                continue;
            }
            let wrong = |error: num::Error| Error::new(format!("the curve {number} of the sketch"), error.to_string());
            let piece = drawing.segment(number as u32).map_err(wrong)?;
            let name = if curve.construction { "CONSTRUCTION" } else { layer };
            if document.layer(name).is_none() {
                document.layers.push(LayerStyle::new(name));
            }
            document.entities.push(Entity::new(name, Shape::Curve(level(piece))));
        }
        Ok(document)
    }

    /// Closed borders in the plane of x and y as entities of one layer, for instance those of a flat face
    /// (`sketch::area_of_face`). One of lines and arcs is one polyline; one with other curves comes as its single curves, so
    /// that each stays exact. Refused: a border that is not closed.
    pub fn of_borders(borders: &[Border], layer: &str) -> Result<Document, Error> {
        let mut document = Document::default();
        document.layers.push(LayerStyle::new(layer));
        for border in borders {
            let round = |piece: &Segment| matches!(piece.curve, Curve::Line { .. } | Curve::Circle { .. });
            let corners = super::outline(border.iter().map(|(_, piece)| piece))?;
            if border.iter().all(|(_, piece)| round(piece)) {
                let polyline = Polyline { place: Frame::WORLD, corners, closed: true, width: 0.0 };
                document.entities.push(Entity::new(layer, Shape::Polyline(polyline)));
            } else {
                let curves = border.iter().map(|(_, piece)| Entity::new(layer, Shape::Curve(level(piece.clone()))));
                document.entities.extend(curves);
            }
        }
        Ok(document)
    }
}

impl Sketch {
    /// What closed outlines hold: an area lies in an odd number of them, so an outline in another one is a hole, and one
    /// in the hole is filled again. This is how cutting machines and OpenSCAD take a drawing. [`sketch::areas`] gives
    /// every single area between the curves instead.
    ///
    /// Curves with a loose end hold nothing; [`Sketch::loose`] tells whether there are any. Refused: outlines that branch,
    /// because there it is not clear which way they go.
    pub fn filled(&self) -> Result<Vec<Area>, Error> {
        let wrong = |error: num::Error| Error::new("the outlines", error.to_string());
        let mut loops: Vec<Vec<Vec2>> = Vec::new();
        for chain in self.loops()? {
            let mut corners = Vec::new();
            for (curve, backwards) in chain {
                let piece = self.drawing.segment(curve).map_err(wrong)?;
                let piece = if backwards { piece.reversed() } else { piece };
                let stops = piece.facets(2.0 * geom::DISTANCE, &[]).map_err(wrong)?;
                let way = stops[..stops.len() - 1].iter().map(|&t| piece.curve.point(t));
                corners.extend(way.map(|p| Vec2::new(p.x, p.y)));
            }
            loops.push(corners);
        }
        let all = areas(&self.drawing).map_err(wrong)?;
        let mut wanted = Vec::new();
        for (number, area) in all.iter().enumerate() {
            let inside = inside(area).map_err(wrong)?;
            if loops.iter().filter(|corners| holds(corners, inside)).count() % 2 == 1 {
                wanted.push(number);
            }
        }
        areas_together(&self.drawing, &wanted).map_err(wrong)
    }

    /// The closed chains of curves, each curve with "walked backwards".
    fn loops(&self) -> Result<Vec<Vec<(u32, bool)>>, Error> {
        let curves = &self.drawing.curves;
        let mut at: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
        let mut out = Vec::new();
        let mut used = vec![false; curves.len()];
        for (number, curve) in curves.iter().enumerate() {
            match ends_of(&curve.kind) {
                Some([start, end]) if start != end => {
                    at.entry(start).or_default().push((number as u32, false));
                    at.entry(end).or_default().push((number as u32, true));
                }
                _ => {
                    used[number] = true;
                    out.push(vec![(number as u32, false)]);
                }
            }
        }
        // Loose curves, and what hangs on them alone, are taken off first
        let mut waiting: Vec<u32> = at.iter().filter(|(_, here)| here.len() == 1).map(|(&point, _)| point).collect();
        while let Some(point) = waiting.pop() {
            let Some((curve, _)) = at.get_mut(&point).and_then(Vec::pop) else { continue };
            used[curve as usize] = true;
            for other in ends_of(&curves[curve as usize].kind).into_iter().flatten().filter(|&other| other != point) {
                let here = at.entry(other).or_default();
                here.retain(|(number, _)| *number != curve);
                if here.len() == 1 {
                    waiting.push(other);
                }
            }
        }
        if let Some((&point, _)) = at.iter().find(|(_, here)| here.len() > 2) {
            let p = self.drawing.points[point as usize];
            return Err(Error::new("the outlines", format!("more than two curves meet at {} {}", p.x, p.y)));
        }
        for first in 0..curves.len() {
            if used[first] {
                continue;
            }
            let (mut chain, mut next) = (Vec::new(), (first as u32, false));
            while !used[next.0 as usize] {
                used[next.0 as usize] = true;
                chain.push(next);
                let Some([start, end]) = ends_of(&curves[next.0 as usize].kind) else { break };
                let here = &at[if next.1 { &start } else { &end }];
                let Some(&other) = here.iter().find(|(number, _)| *number != next.0) else { break };
                next = other;
            }
            out.push(chain);
        }
        Ok(out)
    }
}

/// The points at both ends of a drawn curve; none for a whole circle or ellipse.
fn ends_of(kind: &CurveKind) -> Option<[u32; 2]> {
    match kind {
        CurveKind::Line { start, end } | CurveKind::Arc { start, end, .. } | CurveKind::Exact { start, end, .. } => {
            Some([*start, *end])
        }
        CurveKind::Ellipse { ends, .. } => *ends,
        _ => None,
    }
}

/// A point well inside an area: the middle of its largest triangle.
fn inside(area: &Area) -> num::Result<Vec2> {
    let (mut points, mut loops) = (Vec::new(), Vec::new());
    for border in &area.borders {
        let first = points.len() as u32;
        for (_, piece) in border {
            let stops = piece.facets(2.0 * geom::DISTANCE, &[])?;
            let way = stops[..stops.len() - 1].iter().map(|&t| piece.curve.point(t));
            points.extend(way.map(|p| Vec2::new(p.x, p.y)));
        }
        loops.push((first..points.len() as u32).collect::<Vec<u32>>());
    }
    let made = area2d::triangulate(&points, &loops)?;
    let size = |[a, b, c]: [Vec2; 3]| (b - a).cross(c - a).abs();
    let corners = made.triangles.iter().map(|corners| corners.map(|i| points[i as usize]));
    let largest = corners.max_by(|a, b| size(*a).total_cmp(&size(*b)));
    let [a, b, c] = largest.ok_or_else(|| num::Error::broken("an area without a triangle"))?;
    Ok((a + b + c) / 3.0)
}

/// Whether a closed line goes around a point: a ray to the right meets it an odd number of times.
fn holds(corners: &[Vec2], p: Vec2) -> bool {
    let next = corners.iter().skip(1).chain(corners.first());
    let crossed = corners.iter().zip(next).filter(|&(&a, &b)| {
        (a.y > p.y) != (b.y > p.y) && {
            let side = (b - a).cross(p - a);
            if b.y > a.y { side > 0.0 } else { side < 0.0 }
        }
    });
    crossed.count() % 2 == 1
}

/// A level curve in the plane z = 0; `None` when it leaves its height.
fn laid(piece: &Segment) -> Option<Segment> {
    let piece = level(piece.clone());
    let down = |p: Vec3| Vec3 { z: 0.0, ..p };
    let even = |a: f64, b: f64| (a - b).abs() <= ONE;
    let upright = |frame: &Frame| frame.z.z > 1.0 - 1e-12;
    let laid = |frame: &Frame| Frame::new(down(frame.origin), Vec3::Z, down(frame.x));
    let curve = match &piece.curve {
        Curve::Line { .. } => {
            let (from, to) = (piece.start_point(), piece.end_point());
            return if even(from.z, to.z) { line(down(from), down(to)) } else { None };
        }
        Curve::Circle { frame, radius } if upright(frame) => Curve::Circle { frame: laid(frame)?, radius: *radius },
        Curve::Ellipse { frame, major, minor } if upright(frame) => {
            Curve::Ellipse { frame: laid(frame)?, major: *major, minor: *minor }
        }
        Curve::Spline(spline) if spline.points.iter().all(|p| even(p.z, spline.points[0].z)) => {
            let mut spline = (**spline).clone();
            spline.points.iter_mut().for_each(|p| p.z = 0.0);
            Curve::Spline(spline.into())
        }
        _ => return None,
    };
    Some(Segment { curve, ..piece })
}

/// Which ends of curves are one point. End `2 i` is the start of curve `i`, `2 i + 1` its end.
struct Net {
    /// The group of each end.
    of: Vec<usize>,
    /// Where each group is.
    at: Vec<Vec3>,
}

impl Net {
    /// Joins ends, and bends the curves by the little that lies between them.
    fn new(curves: &mut [(String, Segment)], gap: f64) -> Net {
        let ends: Vec<Vec3> = curves.iter().flat_map(|(_, piece)| [piece.start_point(), piece.end_point()]).collect();
        let round = |i: usize| (ends[2 * i] - ends[2 * i + 1]).length() <= ONE;
        let mut groups: Vec<Vec<usize>> = (0..ends.len()).map(|end| vec![end]).collect();
        let mut of: Vec<usize> = (0..ends.len()).collect();
        for i in (0..curves.len()).filter(|&i| round(i)) {
            groups[2 * i] = vec![2 * i, 2 * i + 1];
            groups[2 * i + 1].clear();
            of[2 * i + 1] = 2 * i;
        }
        for (distance, a, b) in pairs(&ends, gap.max(ONE)) {
            let (a, b) = (of[a].min(of[b]), of[a].max(of[b]));
            // Both ends of one curve stay apart, also of a very short one. Beyond the last digits only a loose end moves
            let apart = |a: usize, b: usize| groups[a].iter().all(|end| !groups[b].contains(&(end ^ 1)));
            let is_loose = groups[a].len() == 1 || groups[b].len() == 1;
            if a != b && (distance <= ONE || is_loose) && apart(a, b) {
                let moved = std::mem::take(&mut groups[b]);
                moved.iter().for_each(|&end| of[end] = a);
                groups[a].extend(moved);
            }
        }
        // Lines give way, then arcs; the others stay where they are
        let firm = |end: &usize| match curves[end / 2].1.curve {
            Curve::Line { .. } => 2,
            Curve::Circle { .. } => 1,
            _ => 0,
        };
        let mut at: Vec<Vec3> = ends.clone();
        for group in groups.iter().filter(|group| group.len() > 1) {
            if let Some(&first) = group.iter().min_by_key(|end| (firm(end), **end)) {
                group.iter().for_each(|&end| at[end] = ends[first]);
            }
        }
        let mut net = Net { of, at: Vec::new() };
        for i in 0..curves.len() {
            let wanted = [at[2 * i], at[2 * i + 1]];
            let piece = &mut curves[i].1;
            if let Some(bent) = between(piece, wanted, gap) {
                *piece = bent;
            } else {
                // It cannot follow, so its ends stay loose
                for end in [2 * i, 2 * i + 1] {
                    at[end] = ends[end];
                    net.of[end] = end;
                }
            }
        }
        net.at = at;
        net
    }

    /// Draws the curves with their points.
    fn draw(&self, curves: &[(String, Segment)], sketch: &mut Sketch) -> Result<(), Error> {
        let mut numbers: BTreeMap<usize, u32> = BTreeMap::new();
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        let mut seen: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
        let mut rings: BTreeMap<[i64; 2], Vec<usize>> = BTreeMap::new();
        for (i, (layer, piece)) in curves.iter().enumerate() {
            let [start, end] = [self.of[2 * i], self.of[2 * i + 1]];
            let whole = start == end;
            let twins = if whole {
                // Rings that lie on each other begin at the same place, or their boxes have the same middle
                rings.entry(middle_cell(piece)).or_default()
            } else {
                seen.entry([start.min(end), start.max(end)]).or_default()
            };
            if twins.iter().any(|&other| same_way(piece, &curves[other].1)) {
                sketch.twice += 1;
                continue;
            }
            twins.push(i);
            let mut number = |end: usize| {
                let group = self.of[end];
                *numbers.entry(group).or_insert_with(|| sketch.drawing.point(self.at[end]))
            };
            let kind = match &piece.curve {
                Curve::Circle { frame, radius } if whole => {
                    let centre = sketch.drawing.point(frame.origin);
                    CurveKind::Circle { centre, radius: *radius }
                }
                Curve::Ellipse { frame, major, minor } if whole => {
                    let centre = sketch.drawing.point(frame.origin);
                    CurveKind::Ellipse { centre, major: frame.x * *major, minor: *minor, ends: None }
                }
                curve => {
                    let ends = [number(2 * i), number(2 * i + 1)];
                    if !whole {
                        *count.entry(start).or_default() += 1;
                        *count.entry(end).or_default() += 1;
                    }
                    let [start, end] = ends;
                    // Both are drawn counter-clockwise
                    let turned = if piece.end < piece.start { [end, start] } else { ends };
                    match curve {
                        Curve::Line { .. } => CurveKind::Line { start, end },
                        Curve::Circle { frame, .. } => {
                            let centre = sketch.drawing.point(frame.origin);
                            CurveKind::Arc { centre, start: turned[0], end: turned[1] }
                        }
                        Curve::Ellipse { frame, major, minor } => {
                            let centre = sketch.drawing.point(frame.origin);
                            CurveKind::Ellipse { centre, major: frame.x * *major, minor: *minor, ends: Some(turned) }
                        }
                        Curve::Spline(_) => CurveKind::Exact { curve: piece.clone(), start, end },
                    }
                }
            };
            sketch.drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
            sketch.layers.push(layer.clone());
        }
        // The point of a group is that of any of its ends
        let mut places: BTreeMap<usize, Vec3> = BTreeMap::new();
        self.of.iter().zip(&self.at).for_each(|(&group, &p)| {
            places.entry(group).or_insert(p);
        });
        let loose = count.iter().filter(|(_, count)| **count == 1);
        sketch.loose = loose.filter_map(|(group, _)| places.get(group).copied()).collect();
        Ok(())
    }
}

/// All pairs of ends that are at most `gap` apart, the nearest first.
fn pairs(ends: &[Vec3], gap: f64) -> Vec<(f64, usize, usize)> {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    order.sort_by(|&a, &b| ends[a].x.total_cmp(&ends[b].x).then(a.cmp(&b)));
    let cell = |p: Vec3| ((p.y / gap).floor(), p.x);
    // Rows as high as the gap, each sorted by x
    let mut rows: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    order.iter().for_each(|&end| rows.entry(cell(ends[end]).0 as i64).or_default().push(end));
    let mut out = Vec::new();
    for (&row, here) in &rows {
        for next in [row, row.saturating_add(1)] {
            let Some(there) = rows.get(&next) else { continue };
            let mut from = 0;
            for (place, &a) in here.iter().enumerate() {
                while from < there.len() && ends[there[from]].x < ends[a].x - gap {
                    from += 1;
                }
                let start = if next == row { place + 1 } else { from };
                for &b in there[start..].iter().take_while(|&&b| ends[b].x <= ends[a].x + gap) {
                    let distance = (ends[a] - ends[b]).length();
                    if distance <= gap {
                        out.push((distance, a.min(b), a.max(b)));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    out
}

/// The curve, turned, moved and made larger by as little as its new ends need. `None` when it would move by more than
/// twice the gap somewhere, as an arc of nearly a whole turn does.
fn between(piece: &Segment, [a, b]: [Vec3; 2], gap: f64) -> Option<Segment> {
    let (start, end) = (piece.start_point(), piece.end_point());
    let off = (a - start).length().max((b - end).length());
    // Rounding is no gap: a sketch takes an arc whose ends are so near
    if off <= 1e-12 * (1.0 + a.length() + b.length()) {
        return Some(piece.clone());
    }
    if let Curve::Line { .. } = piece.curve {
        return line(a, b);
    }
    let (old, new) = (end - start, b - a);
    let size = old.dot(old);
    if size <= ONE * ONE {
        return None;
    }
    // One complex number turns and stretches the old chord into the new one
    let (cos, sin) = (old.dot(new) / size, (old.x * new.y - old.y * new.x) / size);
    let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
    let z = Vec3::Z * x.length();
    let turn = Matrix { x, y, z, origin: Vec3::ZERO };
    let matrix = Matrix { origin: a - turn.vector(start), ..turn };
    let moved = piece.moved(&matrix)?;
    let most = (0..=16).map(|i| {
        let t = piece.start + (piece.end - piece.start) * f64::from(i) / 16.0;
        (moved.curve.point(t) - piece.curve.point(t)).length()
    });
    (most.fold(0.0, f64::max) <= 2.0 * gap.max(ONE)).then_some(moved)
}

/// The place of the middle of a closed curve in a net of coarse cells.
fn middle_cell(piece: &Segment) -> [i64; 2] {
    let p = match &piece.curve {
        Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => frame.origin,
        Curve::Spline(spline) => {
            let (low, high) = spline.bounds();
            (low + high) * 0.5
        }
        Curve::Line { origin, .. } => *origin,
    };
    [p.x, p.y].map(|x| (x * 1000.0).round() as i64)
}

/// Whether two curves with the same ends are nowhere apart.
fn same_way(a: &Segment, b: &Segment) -> bool {
    let whole = |piece: &Segment| (piece.end - piece.start).abs() >= TAU - 1e-9;
    match (&a.curve, &b.curve) {
        (Curve::Line { .. }, Curve::Line { .. }) => true,
        (Curve::Circle { frame: one, radius: r }, Curve::Circle { frame: other, radius: s })
            if whole(a) && whole(b) =>
        {
            (one.origin - other.origin).length() + (r - s).abs() <= TWICE
        }
        _ => {
            let share = |piece: &Segment, i: i32| {
                piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 7.0)
            };
            let near = |p: Vec3, piece: &Segment| (piece.curve.point(piece.nearest(p)) - p).length() <= TWICE;
            (1..7).all(|i| near(share(a, i), b) && near(share(b, i), a))
        }
    }
}
