// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The border around all of the plane that bodies or faces cover: their shadow.
//!
//! For solids `body::shadow` follows the line around the faces that look to the light. A surface body has no inside, so
//! faces that look away count too. There all edges and all curves on which a face turns away divide the plane, and of each
//! area between them one place is asked whether a face lies above it.

use super::once::once;
use super::{FLAT, Light, Model, Part, Piece, Taken, project_faces};
use crate::offset::a_place_inside;
use area2d::{Area, Border};
use body::{Look, Trimmed};
use geom::crossing::curve_and_surface;
use geom::{DISTANCE, Frame, Segment};
use num::{Error, Result, Vec3};

/// A place that is this far inside of an area, in millimetres, is told right by the triangles: they lie within
/// `DISTANCE` beside the faces. Nearer to a border the exact faces are asked.
const CLEAR: f64 = 4.0 * DISTANCE;

/// Borders of areas whose numbers are places in a list of what they come from.
#[derive(Default)]
struct Borders {
    all: Vec<Border>,
    of: Vec<Vec<Part>>,
}

/// The outline of one or more bodies on the plane of a sketch: the closed borders of what they cover together, with the
/// holes through which light falls. Where shadows overlap or share a side, there is no curve between them. The bodies are
/// solids or surface bodies, and it does not matter on which side of the plane they lie.
///
/// Lines are exact, and in light of one direction so are circles and ellipses; other curves are as exact as the edge or
/// the line on a face that throws them, see [`body::shadow`]. The curves come border after border, in walking order: the
/// outer ones counter-clockwise, holes clockwise. For solids they name the surface that ends there ([`Part::Surface`]), for
/// surface bodies the edges and faces.
///
/// Nothing for a surface that is seen from its side. Refused for light along the plane, and for light from a point that is
/// not on one side of all bodies, seen across the plane.
pub fn project_outline(models: &[Model], place: &Frame, look: Look) -> Result<Taken> {
    let mut found = Borders::default();
    let light = Light::new(place, look)?;
    for model in models {
        if model.body.solid {
            let areas = body::shadow(model.shapes, model.body, model.topology, light.look, place)?;
            found.add(areas, |surface| vec![Part::Surface(surface)]);
        } else {
            found.of_faces(model, &model.all_faces(), &light)?;
        }
    }
    found.together(models.len() > 1)
}

/// The outline of some faces of a body, by their numbers: the border of what they cover together, as [`project_outline`]
/// gives it for whole bodies. Refused too for a face that the body does not have.
pub fn project_outline_of_faces(model: &Model, faces: &[u32], place: &Frame, look: Look) -> Result<Taken> {
    let mut found = Borders::default();
    found.of_faces(model, faces, &Light::new(place, look)?)?;
    found.together(false)
}

impl Borders {
    fn add(&mut self, areas: Vec<Area>, of: impl Fn(u32) -> Vec<Part>) {
        for border in areas.into_iter().flat_map(|area| area.borders) {
            let mut own = Border::with_capacity(border.len());
            for (number, piece) in border {
                own.push((self.of.len() as u32, piece));
                self.of.push(of(number));
            }
            self.all.push(own);
        }
    }

    fn of_faces(&mut self, model: &Model, faces: &[u32], light: &Light) -> Result<()> {
        let taken = project_faces(model, faces, &light.place, light.look)?;
        let curves: Vec<(u32, Segment)> = (0..).zip(taken.curves.iter().map(|piece| piece.shape.clone())).collect();
        if curves.is_empty() {
            return Ok(());
        }
        let cover = Cover::new(model, faces, light)?;
        let mut wanted = Vec::new();
        for (number, area) in area2d::enclosed(&curves)?.iter().enumerate() {
            if cover.has(area)? {
                wanted.push(number);
            }
        }
        if !wanted.is_empty() {
            let areas = area2d::together(&curves, &wanted)?.into_iter().map(|(_, area)| area).collect();
            self.add(areas, |number| taken.curves[number as usize].of.clone());
        }
        Ok(())
    }

    fn together(self, is_many: bool) -> Result<Taken> {
        let Borders { all, of } = self;
        let all = if is_many && !all.is_empty() {
            area2d::join(&all)?.into_iter().flat_map(|area| area.borders).collect()
        } else {
            all
        };
        let piece = |(number, shape): (u32, Segment)| Piece { shape, of: of[number as usize].clone() };
        // Outlines of areas that touch could share a side
        Ok(Taken { curves: once(all.into_iter().flatten().map(piece).collect()), points: Vec::new() })
    }
}

/// Faces above the plane, to be asked whether they cover a place.
struct Cover<'a> {
    light: &'a Light,
    /// The triangles as they fall onto the plane, each with its box.
    triangles: Vec<([Vec3; 3], [f64; 4])>,
    exact: Trimmed<'a>,
}

impl<'a> Cover<'a> {
    fn new(model: &Model<'a>, faces: &[u32], light: &'a Light) -> Result<Cover<'a>> {
        let mesh = &model.body.mesh;
        let foreign = || Error::argument("the topology does not belong to this body");
        let mut triangles = Vec::new();
        for &face in faces {
            for &number in &model.face(face)?.triangles {
                let corners = mesh.triangles.get(number as usize).ok_or_else(foreign)?;
                let mut fallen = [Vec3::ZERO; 3];
                for (to, &corner) in fallen.iter_mut().zip(corners) {
                    *to = light.point(*mesh.points.get(corner as usize).ok_or_else(foreign)?)?;
                }
                let [a, b, c] = fallen;
                let low = |pick: fn(Vec3) -> f64| pick(a).min(pick(b)).min(pick(c));
                let high = |pick: fn(Vec3) -> f64| pick(a).max(pick(b)).max(pick(c));
                triangles.push((fallen, [low(|p| p.x), low(|p| p.y), high(|p| p.x), high(|p| p.y)]));
            }
        }
        let exact = Trimmed::new(model.shapes, model.body, model.topology, Some(faces))?;
        Ok(Cover { light, triangles, exact })
    }

    /// Whether a face lies above an area. No curve goes through the area, so one place answers for all of it.
    fn has(&self, area: &Area) -> Result<bool> {
        let place = a_place_inside(area)?;
        let far = |piece: &Segment| (piece.curve.point(piece.nearest(place)) - place).length();
        let room = area.borders.iter().flatten().map(|(_, piece)| far(piece)).fold(f64::INFINITY, f64::min);
        if room > CLEAR { Ok(self.is_under(place)) } else { self.is_under_exactly(place) }
    }

    fn is_under(&self, p: Vec3) -> bool {
        self.triangles.iter().any(|(corners, [x0, y0, x1, y1])| {
            if p.x < *x0 || p.x > *x1 || p.y < *y0 || p.y > *y1 {
                return false;
            }
            let [a, b, c] = *corners;
            let sides = [(a, b), (b, c), (c, a)].map(|(a, b)| (b - a).cross(p - a).z);
            sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
        })
    }

    /// The same with a ray of light through the exact faces.
    fn is_under_exactly(&self, p: Vec3) -> Result<bool> {
        let there = self.light.place.point(p);
        let [low, high] = self.exact.reach();
        let ray = match self.light.look {
            Look::Along(way) => {
                let size = (high - low).length() + (low - there).length() + 1.0;
                crate::plane::line(there - way * size, there + way * size)?
            }
            Look::From(eye) => {
                let way = there - eye;
                let size = (high - eye).length() + (low - eye).length() + way.length();
                let way = way.unit().ok_or_else(|| Error::broken("the light stands in the plane"))?;
                crate::plane::line(eye + way * FLAT, eye + way * size)?
            }
        };
        for face in self.exact.numbers() {
            let met = curve_and_surface(&ray, self.exact.area(face)).map_err(Error::refused)?;
            if !met.places.is_empty() || !met.along.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
