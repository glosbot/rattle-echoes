// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces that bring their own borders, or need none: they stand for themselves, without a face around them.

use super::Reader;
use super::curve::{self, SAME};
use super::surface::{Ground, surface};
use super::text::{Part, Record};
use super::unit::Units;
use crate::Error;
use crate::exact::{Body, Edge, Face, Loop, Shell, Side};
use geom::{Curve, Segment, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Whether a record is a surface that can be a body by itself.
pub fn is_bounded(record: &Record) -> bool {
    const KINDS: [&str; 10] = [
        "RECTANGULAR_TRIMMED_SURFACE",
        "CURVE_BOUNDED_SURFACE",
        "B_SPLINE_SURFACE_WITH_KNOTS",
        "B_SPLINE_SURFACE",
        "BEZIER_SURFACE",
        "UNIFORM_SURFACE",
        "QUASI_UNIFORM_SURFACE",
        "SPHERICAL_SURFACE",
        "TOROIDAL_SURFACE",
        "RECTANGULAR_COMPOSITE_SURFACE",
    ];
    KINDS.iter().any(|kind| record.part(kind).is_some())
}

/// A surface body with one face.
pub fn read(reader: &mut Reader, id: u64, units: &Units) -> Result<Body, Error> {
    let record = reader.record(id)?;
    let part = &record.parts[0];
    let color = reader.colors.get(&id).cloned();
    let name = record.part("REPRESENTATION_ITEM").unwrap_or(part).text(0).unwrap_or_default();
    let mut body = Body { name, color, ..Body::default() };
    let around = match part.kind {
        "RECTANGULAR_TRIMMED_SURFACE" => reach(reader, part, units)?,
        "CURVE_BOUNDED_SURFACE" => borders(reader, part, units, &mut body)?,
        "RECTANGULAR_COMPOSITE_SURFACE" => {
            return Err(part.error("a surface that is put together of others cannot be read"));
        }
        _ => Vec::new(),
    };
    let ground = surface(reader, id, units, &around, 0)?;
    let loops = match part.kind {
        "RECTANGULAR_TRIMMED_SURFACE" => {
            // The range belongs to the surface below, whose directions the trimmed one can turn round
            let below = surface(reader, part.reference(1)?, units, &around, 1)?;
            let range = window(part, &below)?;
            frame_of(&ground.surface, range, &mut body).map_err(|text| part.error(text))?
        }
        "CURVE_BOUNDED_SURFACE" => {
            let whole = body.edges.is_empty();
            if whole { all_of(&ground.surface, &mut body).map_err(|text| part.error(text))? } else { loops_of(&body) }
        }
        _ => all_of(&ground.surface, &mut body).map_err(|text| part.error(text))?,
    };
    let mut face = Face { name: String::new(), color: None, surface: ground.surface, flipped: ground.turned, loops };
    if ground.turned && part.kind != "CURVE_BOUNDED_SURFACE" {
        // `frame_of` walks for one who looks against the normal
        turn(&mut face.loops);
    }
    let mut walks = vec![0; body.edges.len()];
    for border in &face.loops {
        if let Loop::Edges(sides) = border {
            sides.iter().for_each(|side| walks[side.edge as usize] += if side.forward { 1 } else { -1 });
        }
    }
    body.shells = vec![Shell { closed: walks.iter().all(|walk| *walk == 0), faces: vec![0] }];
    body.faces = vec![face];
    Ok(body)
}

fn turn(loops: &mut [Loop]) {
    for border in loops {
        if let Loop::Edges(sides) = border {
            sides.reverse();
            sides.iter_mut().for_each(|side| side.forward = !side.forward);
        }
    }
}

/// Points around the piece of a swept surface that a trimmed surface needs. Empty for other surfaces.
fn reach(reader: &mut Reader, part: &Part, units: &Units) -> Result<Vec<Vec3>, Error> {
    let below = reader.record(part.reference(1)?)?;
    let own = &below.parts[0];
    let [u, v] = [[part.number(2)?, part.number(3)?], [part.number(4)?, part.number(5)?]];
    let range = match own.kind {
        "SURFACE_OF_LINEAR_EXTRUSION" => u,
        "SURFACE_OF_REVOLUTION" => v,
        _ => return Ok(Vec::new()),
    };
    let whole = curve::whole(reader, own.reference(1)?, units, 1)?;
    let at = |i: u32| whole.shift + whole.scale * (range[0] + (range[1] - range[0]) * f64::from(i) / 16.0);
    let points: Vec<Vec3> = (0..=16).map(|i| whole.point(at(i))).collect();
    if own.kind == "SURFACE_OF_REVOLUTION" {
        return Ok(points);
    }
    let (way, size) = curve::vector(reader, own.reference(2)?, units)?;
    Ok(v.iter().flat_map(|v| points.iter().map(move |p| *p + way * (size * v))).collect())
}

/// The range of a trimmed surface in the parameters of the surface here: u and v, each from low to high.
fn window(part: &Part, below: &Ground) -> Result<[[f64; 2]; 2], Error> {
    let Some(ways) = below.ways else {
        return Err(part.error("how the range of this piece lies on its surface is not known"));
    };
    let mut result = [[0.0; 2]; 2];
    for (i, range) in result.iter_mut().enumerate() {
        let (a, b) = (part.number(2 + 2 * i)?, part.number(3 + 2 * i)?);
        // Where the piece runs against the parameter, its first value is the higher one
        let along = part.flag(6 + i)?;
        let (from, mut to) = if along { (a, b) } else { (b, a) };
        let turns = match &below.surface {
            Surface::Plane { .. } => false,
            Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => i == 0,
            Surface::Torus { .. } => true,
            Surface::Spline(spline) => {
                if i == 0 {
                    spline.is_closed_u()
                } else {
                    spline.is_closed_v()
                }
            }
        };
        if turns && to <= from {
            // Over the place where the surface begins again
            let once = match &below.surface {
                Surface::Spline(spline) => {
                    let (low, high) = if i == 0 { spline.domain_u() } else { spline.domain_v() };
                    ways[i].back(high) - ways[i].back(low)
                }
                _ => ways[i].back(TAU) - ways[i].back(0.0),
            };
            to += once.abs();
        }
        let (from, to) = (ways[i].at(from), ways[i].at(to));
        *range = [from.min(to), from.max(to)];
        if !(range[0] < range[1]) {
            return Err(part.error("this piece of a surface has no width"));
        }
    }
    Ok(result)
}

/// The curve on a surface where one of its parameters stays.
fn line(surface: &Surface, along_u: bool, at: f64, [from, to]: [f64; 2]) -> Result<Segment, String> {
    let (start, end) = (if along_u { [from, at] } else { [at, from] }, if along_u { [to, at] } else { [at, to] });
    let [a, b] = [start, end].map(|[u, v]| surface.point(u, v));
    if let Surface::Spline(spline) = surface {
        let own = if along_u { spline.line_at_v(at) } else { spline.line_at_u(at) };
        return Ok(Segment { curve: Curve::Spline(Arc::new(own)), start: from, end: to });
    }
    let is_round = match surface {
        Surface::Plane { .. } => false,
        Surface::Cylinder { .. } | Surface::Cone { .. } => along_u,
        _ => true,
    };
    if !is_round {
        let direction = (b - a).unit().ok_or("a border of this piece has no length")?;
        return Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() });
    }
    // Three points of a quarter give the middle and the directions
    let place = |t: f64| if along_u { surface.point(t, at) } else { surface.point(at, t) };
    let (one, half, three) = (place(0.0), place(FRAC_PI_2), place(TAU / 2.0));
    let origin = (one + three) / 2.0;
    let (x, y) = (one - origin, half - origin);
    let radius = x.length();
    let frame = geom::Frame::new(origin, x.cross(y), x).ok_or("a border of this piece has no length")?;
    Ok(Segment { curve: Curve::Circle { frame, radius }, start: from, end: to })
}

/// The border of a rectangle on a surface: at the bottom along u, up, back and down. Sides without a length are left out,
/// and two that lie on each other are one edge.
fn frame_of(surface: &Surface, [u, v]: [[f64; 2]; 2], body: &mut Body) -> Result<Vec<Loop>, String> {
    let point = |i: usize, j: usize| surface.point(u[i], v[j]);
    let is_same = |a: Vec3, b: Vec3| (a - b).length() <= SAME;
    let mut number = [[0u32; 2]; 2];
    let mut corners: Vec<Vec3> = Vec::new();
    for (i, row) in number.iter_mut().enumerate() {
        for (j, own) in row.iter_mut().enumerate() {
            let p = point(i, j);
            let known = corners.iter().position(|q| is_same(*q, p));
            *own = known.unwrap_or(corners.len()) as u32;
            if known.is_none() {
                corners.push(p);
            }
        }
    }
    let mut walk = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    // Along u at the bottom, along v at the end, along u at the top, along v at the beginning
    for (along_u, at, forward) in [(true, 0, true), (false, 1, true), (true, 1, false), (false, 0, false)] {
        let (start, end) = if along_u { (number[0][at], number[1][at]) } else { (number[at][0], number[at][1]) };
        let (fixed, range) = if along_u { (v[at], u) } else { (u[at], v) };
        let middle = (range[0] + range[1]) / 2.0;
        let mid = if along_u { surface.point(middle, fixed) } else { surface.point(fixed, middle) };
        if start == end && is_same(mid, corners[start as usize]) {
            // The pole of a sphere or the tip of a cone
            continue;
        }
        let curve = line(surface, along_u, fixed, range)?;
        // The two sides of a whole turn are the same curve
        let twin = edges.iter().position(|edge| {
            edge.start == start && edge.end == end && is_same(edge.curve.curve.point(middle_of(&edge.curve)), mid)
        });
        let edge = twin.unwrap_or(edges.len()) as u32;
        if twin.is_none() {
            edges.push(Edge { curve, start, end });
        }
        walk.push(Side { edge, forward });
    }
    // A seam that is walked in both directions says nothing where the surface knows itself that it is closed
    let is_seam = |edge: u32| walk.iter().filter(|side| side.edge == edge).count() == 2;
    let rest: Vec<Side> = walk.iter().copied().filter(|side| !is_seam(side.edge)).collect();
    let is_whole = |side: &Side| edges[side.edge as usize].start == edges[side.edge as usize].end;
    let loops = if rest.len() < walk.len() && rest.iter().all(is_whole) {
        rest.iter().map(|side| vec![*side]).collect()
    } else {
        vec![walk]
    };
    // Only what is still used
    let mut kept: Vec<Option<u32>> = vec![None; edges.len()];
    let mut place = vec![None; corners.len()];
    let mut result = Vec::new();
    for sides in loops {
        let mut own = Vec::new();
        for Side { edge, forward } in sides {
            let number = match kept[edge as usize] {
                Some(number) => number,
                None => {
                    let mut one = edges[edge as usize].clone();
                    for end in [&mut one.start, &mut one.end] {
                        let next = body.corners.len() as u32;
                        let new = *place[*end as usize].get_or_insert(next);
                        if new == next {
                            body.corners.push(corners[*end as usize]);
                        }
                        *end = new;
                    }
                    body.edges.push(one);
                    *kept[edge as usize].insert(body.edges.len() as u32 - 1)
                }
            };
            own.push(Side { edge: number, forward });
        }
        result.push(Loop::Edges(own));
    }
    Ok(result)
}

fn middle_of(curve: &Segment) -> f64 {
    (curve.start + curve.end) / 2.0
}

/// The border of a surface that ends by itself: none for one that is closed all around.
fn all_of(surface: &Surface, body: &mut Body) -> Result<Vec<Loop>, String> {
    let range = match surface {
        Surface::Sphere { .. } | Surface::Torus { .. } => return Ok(Vec::new()),
        Surface::Spline(spline) => {
            let ([u, v], closed) =
                ([spline.domain_u(), spline.domain_v()], [spline.is_closed_u(), spline.is_closed_v()]);
            if closed == [true; 2] {
                return Ok(Vec::new());
            }
            [[u.0, u.1], [v.0, v.1]]
        }
        _ => return Err("this surface has no border and no end".into()),
    };
    frame_of(surface, range, body)
}

/// Reads the curves around a surface into the tables of a body, and gives points around them.
fn borders(reader: &mut Reader, part: &Part, units: &Units, body: &mut Body) -> Result<Vec<Vec3>, Error> {
    let mut around = Vec::new();
    for id in part.references(2)? {
        let pieces = curve::alone(reader, id, units, 0)?;
        let first = body.corners.len() as u32;
        let count = pieces.len() as u32;
        let gap = |a: &Segment, b: &Segment| (a.end_point() - b.start_point()).length();
        let last = pieces.last().zip(pieces.first()).map_or(0.0, |(a, b)| gap(a, b));
        if last > 0.01 {
            return Err(part.error(format!("a border of this surface is open: its ends are {last:.4} mm apart")));
        }
        for (i, curve) in pieces.into_iter().enumerate() {
            let i = i as u32;
            body.corners.push(curve.start_point());
            let turns =
                (0..=8).map(|k| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / 8.0));
            around.extend(turns);
            body.edges.push(Edge { curve, start: first + i, end: first + (i + 1) % count });
        }
        for edge in &body.edges[body.edges.len() - count as usize..] {
            body.gap = body.gap.max((edge.curve.end_point() - body.corners[edge.end as usize]).length());
        }
    }
    Ok(around)
}

/// The borders that `borders` has read: each begins where the ring of corners begins again.
fn loops_of(body: &Body) -> Vec<Loop> {
    let mut result = Vec::new();
    let mut sides = Vec::new();
    for (i, edge) in body.edges.iter().enumerate() {
        sides.push(Side { edge: i as u32, forward: true });
        if edge.end <= edge.start {
            result.push(Loop::Edges(std::mem::take(&mut sides)));
        }
    }
    result
}
