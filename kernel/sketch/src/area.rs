// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::Drawing;
use crate::order::{in_order, order};
use crate::plane::{flat, place_on, seen_from};
use crate::planes::planes;
use body::{Shapes, Topology};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// A flat part of a sketch with curves all around, also called a profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The plane in which it lies, in the coordinates of the sketch: `Frame::WORLD` for the plane of the sketch itself.
    /// The borders and the centre are in the coordinates of this plane, with z = 0.
    pub place: Frame,
    /// The outer border counter-clockwise, then the borders of its holes clockwise.
    pub borders: Vec<Border>,
    /// In square millimetres, without the holes.
    pub size: f64,
    /// Its centre of gravity. It can lie in a hole.
    pub centre: Vec3,
}

impl Area {
    /// The plane of the area in the space where `sketch` is the plane of the sketch.
    pub fn place_in(&self, sketch: &Frame) -> Frame {
        let Frame { origin, x, y, z } = self.place;
        if self.place == Frame::WORLD {
            return *sketch;
        }
        Frame { origin: sketch.point(origin), x: sketch.vector(x), y: sketch.vector(y), z: sketch.vector(z) }
    }
}

/// Pieces of curves in walking order, each with the number of the sketch curve it comes from. Around an area it is
/// closed; an open one makes surface bodies and is the path of a sweep.
pub type Border = Vec<(u32, Segment)>;

/// The smallest areas between the curves of a sketch: where curves cross, each part is an area of its own. An area
/// thinner than 1e-5 mm is none.
///
/// They come in the order in which Fusion lists them, as far as its files show it: the list is a walk through areas that
/// touch, written backwards, which begins in the largest one and goes on clockwise. A hole comes before the plate around
/// it, and the outer one of two rings around a disc before the inner one. Areas that do not touch come from small to
/// large, those whose sizes agree in 8 digits in the order of the curves around them; that is assumed.
/// [`in_known_order`](crate::in_known_order) says for which areas a file shows it.
///
/// Curves beside the plane of the sketch border areas in the planes in which they lie themselves, level or not. For such a
/// plane two of them have to meet at an end, or one has to bend. Its areas come after those in the plane of the sketch, one
/// plane after the other in the order of the curves. The plane looks to the side of +z of the sketch, or of +x when it
/// stands upright, or of +y when it lies along x too.
///
/// A curve up to 1e-5 mm off a plane is laid into it exactly. Construction curves count for nothing. No curves, or none that
/// close, make no areas; that is not an error.
pub fn areas(drawing: &Drawing) -> Result<Vec<Area>> {
    let mut areas = Vec::new();
    for (place, curves) in in_planes(drawing)? {
        areas.extend(in_order(enclosed(place, &curves)?));
    }
    Ok(areas)
}

/// What some areas of a sketch cover together, for a step that takes them all at once. `wanted` are their places in the
/// list of [`areas`]; the same one may come twice.
///
/// Areas that share a part of a border become one, those that only meet in points stay apart, and one that shares nothing
/// comes back as `areas` gives it. They come in the order of `wanted`, by the first one that each covers. Areas of
/// different planes stay apart.
///
/// The borders are those of the curves as they were drawn, as [`area2d::together`] says: a wall on which other curves end
/// is one piece, also where they miss it by 0.000005 mm. Refused: a place that the list does not have.
pub fn areas_together(drawing: &Drawing, wanted: &[usize]) -> Result<Vec<Area>> {
    let mut found = Vec::new();
    // How many areas the planes before have.
    let mut before = 0;
    for (place, curves) in in_planes(drawing)? {
        let areas = enclosed(place, &curves)?;
        let order = order(&areas);
        let here = |&number: &usize| Some(*order.get(number.checked_sub(before)?)?);
        let numbers: Vec<usize> = wanted.iter().filter_map(here).collect();
        // Most steps take one area.
        let together = match numbers[..] {
            [] => Vec::new(),
            [number] => vec![(number, areas[number].clone())],
            _ => {
                let together = area2d::together(&curves, &numbers)?.into_iter();
                together.map(|(number, area)| (number, Area { place, ..in_space(area) })).collect()
            }
        };
        let first = |number: usize| wanted.iter().position(|wanted| here(wanted) == Some(number));
        found.extend(together.into_iter().map(|(number, area)| (first(number), area)));
        before += areas.len();
    }
    if let Some(wrong) = wanted.iter().find(|&&number| number >= before) {
        return Err(Error::refused(format!("the sketch has no area {wrong}: its curves enclose {before}")));
    }
    found.sort_by_key(|(first, _)| *first);
    Ok(found.into_iter().map(|(_, area)| area).collect())
}

/// Curves of one plane as they lie there, each with its number.
type Numbered = Vec<(u32, Segment)>;

/// The planes in which curves of a drawing can enclose areas, the one of the sketch first, each with the curves in it as
/// they lie there.
fn in_planes(drawing: &Drawing) -> Result<Vec<(Frame, Numbered)>> {
    let drawn = drawing.numbers().filter(|&number| !drawing.curves[number as usize].construction);
    let curves = drawn.map(|number| Ok((number, drawing.segment(number)?))).collect::<Result<Vec<_>>>()?;
    let seen = |place: Option<&Frame>| {
        let seen = |curve: &Segment| flat(&place.map_or_else(|| curve.clone(), |place| seen_from(place, curve)));
        curves.iter().filter_map(|(number, curve)| Some((*number, seen(curve)?))).collect()
    };
    let others = planes(&curves).into_iter().map(|place| (place, seen(Some(&place))));
    Ok([(Frame::WORLD, seen(None))].into_iter().chain(others).collect())
}

/// The areas between curves of one plane, in the order of `area2d`.
fn enclosed(place: Frame, curves: &[(u32, Segment)]) -> Result<Vec<Area>> {
    let areas = area2d::enclosed(curves)?.into_iter().map(in_space);
    Ok(areas.map(|area| Area { place, ..area }).collect())
}

/// An area of `area2d`, which knows no space.
pub(crate) fn in_space(area: area2d::Area) -> Area {
    let centre = Vec3::new(area.centre.x, area.centre.y, 0.0);
    Area { place: Frame::WORLD, borders: area.borders, size: area.size, centre }
}

/// A flat face as an area, for steps that start from a face instead of a sketch: where it lies, with z out of the body,
/// and its borders there. Their numbers are those of the edges in `topology`, which has to belong to `shapes`.
///
/// The frame begins in the point of the plane that is nearest to the origin. Its x axis runs level, along x or against
/// it on a level face, and the frame is [`upright`](crate::upright). A sketch on the face lies in the same place. The
/// borders are as exact as the edges of the body: ends that do not meet there do not meet here either. A face that is
/// not flat is refused.
pub fn area_of_face(shapes: &Shapes, topology: &Topology, face: u32) -> Result<(Frame, Area)> {
    let Some(face) = topology.faces.get(face as usize) else {
        return Err(Error::broken(format!("the body has no face {face}")));
    };
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(face.surface as usize) else {
        return Err(Error::refused("the face is not flat"));
    };
    let place = place_on(frame.origin, if face.reversed { -frame.z } else { frame.z })?;
    let mut borders = Vec::new();
    for ring in &face.loops {
        let mut border = Vec::new();
        for &(edge, backwards) in &ring.edges {
            let Some(own) = topology.edges.get(edge as usize) else {
                return Err(Error::broken(format!("the body has no edge {edge}")));
            };
            let piece = flat(&seen_from(&place, &own.curve));
            let piece =
                piece.ok_or_else(|| Error::broken(format!("edge {edge} leaves the flat face that it borders")))?;
            border.push((edge, if backwards { piece.reversed() } else { piece }));
        }
        borders.push(border);
    }
    let centre = Vec3 { z: 0.0, ..place.local(face.centre) };
    Ok((place, Area { place: Frame::WORLD, borders, size: face.area, centre }))
}
