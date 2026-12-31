// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A lip along the rim of one half of a housing, and the groove for it in the other.

use super::bands::{bands, checked, grown};
use super::fill::{added, lean, least, raised, removed, size, solid};
use crate::checks::{known, missing};
use area2d::{Border, common, cut};
use body::{Body, Shapes, Topology};
use geom::{Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};

/// A strip of a rim that is raised on one half of a housing and sunk into the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Lip {
    /// It runs along the outer border of the rim. Otherwise along its largest opening.
    pub outside: bool,
    /// Only these edges of that border, by their numbers in the topology, and square at the ends. None is the whole
    /// border. The numbers are those of one body, so a lip and its groove need their own.
    pub edges: Option<Vec<u32>>,
    /// Of the strip, measured from the border, in millimetres. The rim has to be wider.
    pub width: f64,
    /// In millimetres.
    pub height: f64,
    /// How far the free side leans, as an angle in radians, so that the lip becomes thinner on its way up. The side along
    /// the border stays square. Missing for single edges.
    pub draft: f64,
}

/// The body with a lip on a flat face. Refused: a face that is not flat, a lip as wide as the rim or that leans to
/// nothing. Missing: a rim with ellipses and splines, and one with an arc at a sharp corner that points into the strip.
pub fn lip(shapes: &mut Shapes, body: &Body, topology: &Topology, face: u32, lip: &Lip) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    solid("lip", body)?;
    let (place, tools) = strip(shapes, topology, face, lip)?;
    let all = tools.solids(shapes, &place, lip.height, lip.draft)?;
    added(shapes, body, "lip", &all)
}

/// The body with the groove for a lip of the other half, sunk into its own flat rim, which has the same border.
/// `beside` is the room in millimetres between the free sides of both, square to the border, and `below` that above the
/// end of the lip. Both may be 0.
pub fn groove(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    face: u32,
    lip: &Lip,
    [beside, below]: [f64; 2],
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    solid("groove", body)?;
    let (beside, below) = (least("the room beside a lip", beside)?, least("the room above a lip", below)?);
    size("the width of a lip", lip.width)?;
    let wider = Lip { width: lip.width + beside / lean("the draft of a lip", lip.draft)?.cos(), ..lip.clone() };
    let (place, tools) = strip(shapes, topology, face, &wider)?;
    let place = Frame { y: -place.y, z: -place.z, ..place };
    let all = tools.turned_over().solids(shapes, &place, lip.height + below, lip.draft)?;
    removed(shapes, body, "groove", &all)
}

/// The strip as areas in the plane of the rim.
struct Strip {
    /// What a lip without draft stands on.
    areas: Vec<Vec<Border>>,
    /// For a lip with draft: the larger area and the one that is taken out of it, and which of them leans.
    between: [Vec<Vec<Border>>; 2],
    outside: bool,
}

fn borders(areas: Vec<area2d::Area>) -> Vec<Vec<Border>> {
    areas.into_iter().map(|area| area.borders).collect()
}

fn strip(shapes: &Shapes, topology: &Topology, face: u32, lip: &Lip) -> Result<(Frame, Strip)> {
    let width = size("the width of a lip", lip.width)?;
    size("the height of a lip", lip.height)?;
    let draft = lean("the draft of a lip", lip.draft)?;
    let known = topology.faces.get(face as usize);
    let known = known.ok_or_else(|| Error::argument(format!("the body has no face {face}")))?;
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(known.surface as usize) else {
        return Err(Error::refused("a lip needs a flat rim"));
    };
    let place = if known.reversed { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame };

    // The borders of the rim in its plane
    let row = |v: Vec3| Vec3::new(v.dot(place.x), v.dot(place.y), v.dot(place.z));
    let flat = Matrix { x: row(Vec3::X), y: row(Vec3::Y), z: row(Vec3::Z), origin: place.local(Vec3::ZERO) };
    let (mut outer, mut holes) = (Vec::new(), Vec::new());
    for ring in &known.loops {
        let piece = |(edge, backwards): &(u32, bool)| -> Result<(u32, Segment)> {
            let piece = topology.edges[*edge as usize].curve.moved(&flat);
            let piece = piece.ok_or_else(|| Error::broken("an edge does not follow its face"))?;
            Ok((*edge, if *backwards { piece.reversed() } else { piece }))
        };
        let border = ring.edges.iter().map(piece).collect::<Result<Border>>()?;
        if ring.outer { outer.push(border) } else { holes.push(border) }
    }
    let [outer] = <[Border; 1]>::try_from(outer).map_err(|_| Error::broken("a flat face without one outer border"))?;
    let border = if lip.outside {
        outer.clone()
    } else {
        // An opening runs clockwise; its area comes from the join.
        let mut largest: Option<(f64, &Border)> = None;
        for hole in &holes {
            let area = area2d::join(std::slice::from_ref(hole))?.iter().map(|area| area.size).sum::<f64>();
            if largest.is_none_or(|(known, _)| area > known) {
                largest = Some((area, hole));
            }
        }
        largest.ok_or_else(|| Error::refused("the rim has no opening along which a lip could run"))?.1.clone()
    };
    let chosen: Border = match &lip.edges {
        None => border.clone(),
        Some(_) if draft > 0.0 => return Err(missing("a lip along single edges with a draft")),
        Some(edges) => {
            if let Some(edge) = edges.iter().find(|edge| !border.iter().any(|(own, _)| own == *edge)) {
                return Err(Error::refused(format!("edge {edge} does not belong to the border of the lip")));
            }
            border.iter().filter(|(own, _)| edges.contains(own)).cloned().collect()
        }
    };

    let band = bands(&checked(&chosen)?, width)?;
    let beyond = if lip.outside {
        if holes.is_empty() { Vec::new() } else { common(&band, &holes)? }
    } else {
        cut(&band, std::slice::from_ref(&outer))?
    };
    let rim = [&[outer], holes.as_slice()].concat();
    let areas = borders(common(&rim, &band)?);
    let own = std::slice::from_ref(&border);
    let whole = borders(area2d::join(own)?);
    let other = borders(grown(&whole.concat(), if lip.outside { -width } else { width })?);
    if !beyond.is_empty() || areas.is_empty() || (lip.edges.is_none() && other.is_empty()) {
        return Err(Error::refused(format!("the rim is not wider than {width} mm everywhere, as the lip needs")));
    }
    if draft > 0.0 && width - lip.height * draft.tan() <= crate::outline::SAME {
        return Err(Error::refused("the lip leans so much that nothing is left of it at its end"));
    }
    let between = if lip.outside { [whole, other] } else { [other, whole] };
    Ok((place, Strip { areas, between, outside: lip.outside }))
}

impl Strip {
    /// The same seen from the other side of the plane, with y turned around.
    fn turned_over(&self) -> Strip {
        let over = Frame { origin: Vec3::ZERO, x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
        let matrix = Matrix { x: over.x, y: over.y, z: over.z, origin: Vec3::ZERO };
        let border = |border: &Border| -> Border {
            // Half a turn around x never fails for a line or a circle.
            let piece = |(number, piece): &(u32, Segment)| piece.moved(&matrix).map(|p| (*number, p.reversed()));
            border.iter().rev().filter_map(piece).collect()
        };
        let all = |areas: &Vec<Vec<Border>>| -> Vec<Vec<Border>> {
            areas.iter().map(|borders| borders.iter().map(border).collect()).collect()
        };
        Strip { areas: all(&self.areas), between: self.between.each_ref().map(all), outside: self.outside }
    }

    fn solids(&self, shapes: &mut Shapes, place: &Frame, height: f64, draft: f64) -> Result<Vec<Body>> {
        let mut raise = |areas: &[Vec<Border>], lean: f64| -> Result<Vec<Body>> {
            areas.iter().map(|borders| raised(shapes, place, borders, [0.0, height], [0.0, lean])).collect()
        };
        if draft == 0.0 {
            return raise(&self.areas, 0.0);
        }
        // Along the outer border what is taken out grows on the way up; along an opening the outside shrinks.
        let [larger, inner] = &self.between;
        let larger = raise(larger, if self.outside { 0.0 } else { -draft })?;
        let inner = raise(inner, if self.outside { draft } else { 0.0 })?;
        larger.iter().map(|body| body::cut(shapes, body, &inner.iter().collect::<Vec<_>>())).collect()
    }
}
