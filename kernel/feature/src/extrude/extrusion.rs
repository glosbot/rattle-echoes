// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions with every start and end: at a distance, at faces, at bodies, through all; along any direction; with a
//! taper for all sides or for single ones; of whole areas or of walls along their borders.

use super::lean::{Rise, lean};
use super::limit::{Reach, covered, end_at};
use super::sheet::sheet;
use super::thin::{Band, Thin, bands};
use crate::extrude::{Extrude, extrude};
use crate::outline::{Outline, SAME, closed, joined};
use body::{Body, Shapes, Topology, join};
use geom::{Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use sketch::Border;
use std::f64::consts::FRAC_PI_2;

/// Where an extrusion begins.
#[derive(Clone, Copy, Debug)]
pub enum Start<'a> {
    /// In a plane beside that of the outlines, at this distance along the direction. 0 is their own plane.
    At(f64),
    /// At these faces of a body, which have to cover the outlines as one looks along the direction. The outlines have
    /// their own size in their own plane, not there. An end at a distance is then these faces, moved by that distance.
    Faces {
        /// The body, solid or not.
        body: &'a Body,
        /// Its faces and edges.
        topology: &'a Topology,
        /// The numbers of the faces in `topology`.
        faces: &'a [u32],
    },
}

/// Where one side of an extrusion ends. `beyond` is how much further it goes than what it ends at, in millimetres along
/// the direction, so the end keeps the shape of that; below 0 it stops earlier.
#[derive(Clone, Copy, Debug)]
pub enum Until<'a> {
    /// After this many millimetres along the direction, more than 0.
    At(f64),
    /// Where it first meets one of these faces. A single face goes on on its own surface where it is too small: a
    /// plane, a cylinder, a cone, a sphere or a torus. Faces on several surfaces have to cover the extrusion.
    Faces {
        /// The body, solid or not.
        body: &'a Body,
        /// Its faces and edges.
        topology: &'a Topology,
        /// The numbers of the faces in `topology`.
        faces: &'a [u32],
        /// See above.
        beyond: f64,
    },
    /// Where it first meets this surface, however far that goes. No spline surfaces.
    Surface {
        /// In the coordinates of the body.
        surface: &'a Surface,
        /// See above.
        beyond: f64,
    },
    /// Every part of it ends where it first meets one of these solids: at a chosen body, or at whatever comes next.
    /// They have to stop all of it. A body on which the extrusion begins stands behind it and does not stop it.
    Bodies {
        /// Solids.
        bodies: &'a [&'a Body],
        /// See above.
        beyond: f64,
    },
    /// Through all of these: 1 mm behind the last point of them, so that a cut leaves no skin.
    Through {
        /// Solids or surface bodies.
        bodies: &'a [&'a Body],
    },
}

/// Outlines pushed along a direction.
#[derive(Clone, Copy, Debug)]
pub struct Extrusion<'a> {
    /// Places the plane of the outlines, as in `Extrude`.
    pub place: Frame,
    /// Several areas, each with its outer border counter-clockwise and its holes clockwise, or outlines, which may be
    /// open: for a surface body and for walls along them.
    pub areas: &'a [Vec<Border>],
    /// The direction in the axes of `place`, of any length; the normal without it. Distances are measured along it.
    pub direction: Option<Vec3>,
    /// Where it begins.
    pub start: Start<'a>,
    /// Where it ends against the direction and along it. At least one of the two.
    pub ends: [Option<Until<'a>>; 2],
    /// How far the sides lean outwards on the way against the direction and along it, in radians below a quarter turn,
    /// measured against the straight side. The two walls of a `thin` one lean the same way and stay parallel.
    pub taper: [f64; 2],
    /// The same for single sides, by the number that their curve has in the border. These numbers come first.
    pub single: &'a [(u32, [f64; 2])],
    /// Only a wall along each border or outline.
    pub thin: Option<Thin>,
    /// False gives a surface body without ends.
    pub solid: bool,
    /// What happens when leaning walls meet so that nothing is left before the end: true ends the body there, in a tip
    /// or an edge; false refuses it.
    pub closes: bool,
}

/// One area with what belongs to its sides.
struct Area {
    borders: Vec<Border>,
    /// The taper of each piece, one border after the other.
    tapers: Vec<[f64; 2]>,
}

/// The extruded body. Areas that touch each other become one body; `body::pieces` tells apart what does not hang
/// together. Outlines may touch each other in points and along curves. What each side does with a taper stands beside
/// `extrude`.
///
/// Refused besides what `extrude` refuses: a direction in the plane of the outlines, an end that does not stop all of
/// the extrusion, a start inside of a body at which it should end, and neighbours that pass smoothly into each other
/// but have different tapers.
pub fn extrusion(shapes: &mut Shapes, step: &Extrusion) -> Result<Body> {
    let way = step.direction.unwrap_or(Vec3::Z);
    let way = way.unit().ok_or_else(|| Error::refused("an extrusion needs a direction with a length"))?;
    if way.z.abs() < 1e-6 {
        return Err(Error::refused("the direction of an extrusion lies in the plane of its outlines"));
    }
    if step.ends.iter().all(Option::is_none) {
        return Err(Error::refused("an extrusion needs an end"));
    }
    let tapers = step.single.iter().map(|(_, taper)| taper).chain([&step.taper]);
    for taper in tapers {
        if taper.iter().any(|angle| angle.is_nan() || angle.abs() >= FRAC_PI_2) {
            return Err(Error::refused(format!("sides cannot lean by {taper:?} radians")));
        }
    }
    let only = |end: &Option<Until>| matches!(end, None | Some(Until::At(_) | Until::Through { .. }));
    if !step.solid && !(step.ends.iter().all(only) && matches!(step.start, Start::At(_))) {
        if step.thin.is_some() {
            return Err(Error::argument("a wall along an outline is a solid"));
        }
        return sheet(shapes, step, way);
    }
    let areas = areas(step)?;
    if areas.is_empty() {
        return Err(Error::refused("an extrusion needs an outline"));
    }
    let mut bodies = Vec::with_capacity(areas.len());
    for area in &areas {
        bodies.push(One { step, area, way }.body(shapes)?);
    }
    if bodies.len() == 1 {
        return Ok(bodies.swap_remove(0));
    }
    if step.solid {
        return join(shapes, &bodies.iter().collect::<Vec<_>>());
    }
    // Surface bodies are never joined: they lie side by side in one body
    let mut whole = bodies.swap_remove(0);
    for body in bodies {
        let first = whole.mesh.points.len() as u32;
        whole.mesh.points.extend(body.mesh.points);
        whole.mesh.triangles.extend(body.mesh.triangles.into_iter().map(|t| t.map(|i| i + first)));
        whole.mesh.surfaces.extend(body.mesh.surfaces);
    }
    Ok(whole)
}

/// The areas, or those of the walls along their borders, each side with its taper.
fn areas(step: &Extrusion) -> Result<Vec<Area>> {
    let taper = |number: u32| {
        let own = step.single.iter().find(|(curve, _)| *curve == number);
        own.map_or(step.taper, |(_, taper)| *taper)
    };
    let known = |number: u32| step.areas.iter().flatten().flatten().any(|(curve, _)| *curve == number);
    if let Some((number, _)) = step.single.iter().find(|(number, _)| !known(*number)) {
        return Err(Error::argument(format!("no curve of the outlines has the number {number}, which has a taper")));
    }
    let mut result = Vec::new();
    for borders in step.areas {
        let Some(thin) = step.thin else {
            let borders = if step.solid { closed(borders)? } else { joined(borders)? };
            let tapers = borders.iter().flatten().map(|(number, _)| taper(*number)).collect();
            result.push(Area { borders, tapers });
            continue;
        };
        if !step.solid {
            return Err(Error::argument("a wall along an outline is a solid"));
        }
        let is_area = borders.iter().all(|border| match (border.first(), border.last()) {
            (Some((_, first)), Some((_, last))) => (first.start_point() - last.end_point()).length() <= area2d::OPEN,
            _ => true,
        });
        for Band { borders, faces } in bands(borders, thin, is_area)? {
            let pieces = borders.iter().flatten().zip(&faces);
            let tapers = pieces.map(|((number, _), face)| match *face {
                0.0 => [0.0; 2],
                face => taper(*number).map(|angle| angle * face),
            });
            result.push(Area { tapers: tapers.collect(), borders });
        }
    }
    Ok(result)
}

/// One area on its way.
struct One<'a> {
    step: &'a Extrusion<'a>,
    area: &'a Area,
    /// With length 1, in the axes of the plane.
    way: Vec3,
}

impl One<'_> {
    fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        let step = self.step;
        // Distances first: they need no other body
        let mut lengths = [Some(0.0), Some(0.0)];
        for (length, end) in lengths.iter_mut().zip(&step.ends) {
            *length = match end {
                None => Some(0.0),
                Some(Until::At(length)) if *length > SAME && length.is_finite() => Some(*length),
                Some(Until::At(length)) => {
                    return Err(Error::refused(format!("an extrusion that goes {length} mm far has no height")));
                }
                _ => None,
            };
        }
        let start = match step.start {
            Start::At(start) if start.is_finite() => {
                crate::checks::sized("an extrusion", &[start, lengths[0].unwrap_or(0.0), lengths[1].unwrap_or(0.0)])?;
                start
            }
            Start::At(start) => return Err(Error::refused(format!("an extrusion cannot begin at {start}"))),
            Start::Faces { body, topology, faces } => {
                let reach = Reach::Faces { body, topology, faces, beyond: 0.0 };
                return self.behind_faces(shapes, &reach);
            }
        };
        for (side, end) in step.ends.iter().enumerate() {
            if let Some(Until::Through { bodies }) = end {
                let sign = [-1.0, 1.0][side];
                let far = self.farthest(bodies.iter().flat_map(|body| &body.mesh.points), sign)?;
                let length = far - start * sign + 1.0;
                if length <= 1.0 + SAME {
                    return Err(Error::refused("the extrusion begins behind all bodies through which it should go"));
                }
                lengths[side] = Some(length);
            }
        }
        if let [Some(down), Some(up)] = lengths {
            return self.straight(shapes, start, [down, up]);
        }
        // Each side by itself: what it ends at lies in its way only
        let mut parts = Vec::new();
        for side in 0..2 {
            let Some(end) = &step.ends[side] else { continue };
            let mut only = [0.0; 2];
            if let Some(length) = lengths[side] {
                only[side] = length;
                parts.push(self.straight(shapes, start, only)?);
                continue;
            }
            let sign = [-1.0, 1.0][side];
            let reach = Reach::of(end).ok_or_else(|| Error::broken("an end without a body"))?;
            let far = self.farthest(self.points(shapes, &reach, sign)?.iter(), sign)?;
            only[side] = (far - start * sign + reach.beyond().abs() + 1.0).max(1.0 + self.room());
            let long = self.straight(shapes, start, only)?;
            let place = |distance: f64| self.level(start + distance * sign);
            let ends = [place(0.0), place(only[side])];
            parts.push(end_at(shapes, &long, &reach, ends, step.place.vector(self.way) * sign)?);
        }
        if let [_, _] = parts[..] {
            return join(shapes, &parts.iter().collect::<Vec<_>>());
        }
        parts.pop().ok_or_else(|| Error::broken("an extrusion without a side"))
    }

    /// It begins at faces: a long body through them, of which the part between them and the end is kept.
    fn behind_faces(&self, shapes: &mut Shapes, from: &Reach) -> Result<Body> {
        let mut parts = Vec::new();
        for side in 0..2 {
            let Some(end) = &self.step.ends[side] else { continue };
            let sign = [-1.0, 1.0][side];
            let way = self.step.place.vector(self.way) * sign;
            // An end at a distance: the same faces once more
            let (through, reach) = match end {
                Until::At(length) if *length > SAME && length.is_finite() => (None, Some(from.moved(*length))),
                Until::At(length) => {
                    return Err(Error::refused(format!("an extrusion that goes {length} mm far has no height")));
                }
                Until::Through { bodies } => (Some(bodies), None),
                other => (None, Reach::of(other)),
            };
            let begin = self.points(shapes, from, sign)?;
            let low = -self.farthest(begin.iter(), -sign)? - 1.0;
            let mut high = self.farthest(begin.iter(), sign)?;
            if let Some(bodies) = through {
                high = high.max(self.farthest(bodies.iter().flat_map(|body| &body.mesh.points), sign)?);
            }
            if let Some(reach) = &reach {
                high = high.max(self.farthest(self.points(shapes, reach, sign)?.iter(), sign)?) + reach.beyond().abs();
            }
            // The plane of the outline is in it, because the outline has its own size there
            let (low, high) = (low.min(0.0), high.max(low + self.room()).max(0.0) + 1.0);
            let ends = if sign > 0.0 { [-low, high] } else { [high, -low] };
            let long = self.straight(shapes, 0.0, ends)?;
            let levels = [self.level(low * sign), self.level(high * sign)];
            let rest = covered(shapes, &long, from, levels, way)?;
            parts.push(match &reach {
                None => rest.body,
                Some(reach) => rest.end_at(shapes, reach, levels[1], way)?,
            });
        }
        if let [_, _] = parts[..] {
            return join(shapes, &parts.iter().collect::<Vec<_>>());
        }
        parts.pop().ok_or_else(|| Error::broken("an extrusion without a side"))
    }

    /// A plane across, at a distance from that of the outline along the direction.
    fn level(&self, distance: f64) -> Frame {
        Frame { origin: self.step.place.point(self.way * distance), ..self.step.place }
    }

    /// Points that show how far an end lies away: above a box twice as large as the outline.
    fn points(&self, shapes: &Shapes, reach: &Reach, sign: f64) -> Result<Vec<Vec3>> {
        let place = &self.step.place;
        let (mut low, mut high) =
            (Vec3::new(f64::INFINITY, f64::INFINITY, 0.0), Vec3::ZERO - Vec3::new(f64::INFINITY, f64::INFINITY, 0.0));
        for (_, piece) in self.area.borders.iter().flatten() {
            let (a, b) = piece.bounds();
            low = Vec3::new(low.x.min(a.x), low.y.min(a.y), 0.0);
            high = Vec3::new(high.x.max(b.x), high.y.max(b.y), 0.0);
        }
        let wide = (high - low) * 0.5;
        let (low, high) = (low - wide, high + wide);
        let corners = [(low.x, low.y), (high.x, low.y), (high.x, high.y), (low.x, high.y)];
        let corners = corners.map(|(x, y)| place.point(Vec3::new(x, y, 0.0)));
        reach.points(shapes, &corners, place.vector(self.way) * sign)
    }

    /// How far points lie along the direction, or against it.
    fn farthest<'p>(&self, points: impl Iterator<Item = &'p Vec3>, sign: f64) -> Result<f64> {
        let place = &self.step.place;
        let far = points.map(|p| place.local(*p).z / self.way.z * sign).fold(f64::NEG_INFINITY, f64::max);
        if far.is_finite() { Ok(far) } else { Err(Error::refused("the extrusion ends at nothing: a body is empty")) }
    }

    /// The size of the outline, so that a body is never much thinner than it is wide.
    fn room(&self) -> f64 {
        let boxes = self.area.borders.iter().flatten().map(|(_, piece)| piece.bounds());
        let far = boxes.map(|(low, high)| (high - low).length()).fold(0.0, f64::max);
        far * 1e-3
    }

    /// The body from a start, that far against the direction and along it.
    fn straight(&self, shapes: &mut Shapes, start: f64, lengths: [f64; 2]) -> Result<Body> {
        let (step, area) = (self.step, self.area);
        let [down, up] = lengths;
        let upright = self.way.x == 0.0 && self.way.y == 0.0;
        let first = area.tapers.first().copied().unwrap_or_default();
        let even = area.tapers.iter().all(|taper| *taper == first);
        let is_straight = area.tapers.iter().all(|taper| *taper == [0.0; 2]);
        let place = self.level(start);
        if upright && (is_straight || even && !step.closes) {
            // The simple case has a way of its own, with the same facets as every other step
            let sign = self.way.z;
            let (taper, ends) = if sign > 0.0 { (first, [-down, up]) } else { ([first[1], first[0]], [-up, down]) };
            let borders = &area.borders;
            return extrude(
                shapes,
                &Extrude { place, borders, start: ends[0], end: ends[1], taper, solid: step.solid },
            );
        }
        // Straight sides are one wall from end to end
        let (place, [down, up]) =
            if is_straight { (self.level(start - down), [0.0, down + up]) } else { (place, [down, up]) };
        let across = self.way.z.abs();
        let shift = Vec2::new(self.way.x / self.way.z, self.way.y / self.way.z);
        let turned = self.way.z < 0.0;
        let heights = if turned { [up * across, down * across] } else { [down * across, up * across] };
        let speeds = |number: usize| {
            let [down, up] = area.tapers[number].map(f64::tan);
            if turned { [up, down] } else { [down, up] }
        };
        let outline =
            if step.solid { Outline::new(&area.borders, &place)? } else { Outline::wall(&area.borders, &place)? };
        let rise = Rise { place: &place, shift, heights, speeds: &speeds, solid: step.solid, closes: step.closes };
        lean(shapes, &outline, &rise)
    }
}
