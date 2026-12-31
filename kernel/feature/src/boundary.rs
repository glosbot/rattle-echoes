// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spaces that surfaces enclose, and faces that lines, planes and sketches divide.

use crate::checks::{finite, in_reach, known, sound_place};
use crate::{Extrude, extrude};
use body::measure::{Place, Tree};
use body::partition::{Partition, split_faces};
use body::{Body, Mesh, Shapes, Topology};
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::Border;

/// Corners of planes farther away than this, in millimetres, are not looked for.
const FARTHEST: f64 = 1e6;

/// Something that can be a wall of a space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wall<'a> {
    /// The endless x-y plane of a frame.
    Plane(&'a Frame),
    /// A surface body with its faces, or a solid with its skin.
    Body(&'a Body),
}

/// The closed spaces between walls.
pub struct Spaces {
    parts: Partition,
    /// For each wall that is a solid its number among the walls.
    count: usize,
}

/// One closed space.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// What fills it.
    pub body: Body,
    /// The walls, by their places in the list, that are solids around it. Empty where only surfaces enclose it.
    pub inside: Vec<u32>,
}

/// Finds all closed spaces between surface bodies, solids and endless planes (boundary fill). Walls may reach further
/// than the space, end in others, touch or cross; whatever encloses nothing is no hindrance. A gap of more than
/// 0.000002 mm leaves a space open.
///
/// Refused without walls, and when three planes meet more than a kilometre away from the bodies: they enclose spaces of
/// that size, which nobody means.
pub fn spaces(shapes: &mut Shapes, walls: &[Wall]) -> Result<Spaces> {
    if walls.is_empty() {
        return Err(Error::refused("boundary fill: there are no walls"));
    }
    let planes: Vec<&Frame> =
        walls.iter().filter_map(|w| if let Wall::Plane(frame) = w { Some(*frame) } else { None }).collect();
    if planes.iter().any(|plane| !finite(plane.origin) || !finite(plane.z)) {
        return Err(Error::refused("boundary fill: a plane has a place that is no number"));
    }
    // Everything that can be a corner of a space
    let mut marks: Vec<Vec3> = Vec::new();
    for wall in walls {
        if let Wall::Body(body) = wall {
            marks.extend_from_slice(&body.mesh.points);
        }
    }
    let near = marks.first().copied().unwrap_or(planes.first().map_or(Vec3::ZERO, |plane| plane.origin));
    for (i, a) in planes.iter().enumerate() {
        for (j, b) in planes.iter().enumerate().skip(i + 1) {
            for c in &planes[j + 1..] {
                let volume = a.z.dot(b.z.cross(c.z));
                // Smaller angles than these are those of parallel planes with some rounding
                if volume.abs() < 1e-9 {
                    continue;
                }
                let [x, y, z] = [a, b, c].map(|plane| plane.z.dot(plane.origin - near));
                let corner = near + (b.z.cross(c.z) * x + c.z.cross(a.z) * y + a.z.cross(b.z) * z) / volume;
                if (corner - near).length() > FARTHEST {
                    return Err(Error::refused(format!(
                        "boundary fill: three planes meet at {} {} {}, too far away",
                        corner.x, corner.y, corner.z
                    )));
                }
                marks.push(corner);
            }
        }
    }
    let middle = marks.iter().fold(Vec3::ZERO, |sum, &p| sum + (p - near) / marks.len() as f64) + near;
    let reach = marks.iter().map(|&p| (p - middle).length()).fold(1.0, f64::max) * 1.25;
    let sheets: Vec<Body> = planes.iter().map(|plane| plate(shapes, plane, middle, reach)).collect();
    let mut plates = sheets.iter();
    let bodies: Vec<&Body> = walls
        .iter()
        .map(|wall| match wall {
            Wall::Body(body) => body,
            Wall::Plane(_) => plates.next().expect("one plate for each plane"),
        })
        .collect();
    Ok(Spaces { parts: Partition::new(shapes, &bodies)?, count: walls.len() })
}

/// A square piece of a plane around the foot of a point.
fn plate(shapes: &mut Shapes, plane: &Frame, middle: Vec3, reach: f64) -> Body {
    let foot = plane.local(middle);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let points = corners.map(|(x, y)| plane.point(Vec3::new(foot.x + x * reach, foot.y + y * reach, 0.0))).to_vec();
    let surface = shapes.number(Surface::Plane { frame: *plane });
    let mesh = Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] };
    Body { mesh, solid: false }
}

impl Spaces {
    /// How many there are.
    pub fn count(&self) -> usize {
        self.parts.rooms().len()
    }

    /// All spaces, each as a body of its own. Neighbours have the same triangles in the face between them.
    pub fn all(&self, shapes: &Shapes) -> Result<Vec<Space>> {
        let rooms = self.parts.rooms();
        let lists: Vec<Vec<u32>> = (0..rooms.len() as u32).map(|room| vec![room]).collect();
        let bodies = self.parts.solids(shapes, &lists)?;
        debug_assert!(rooms.iter().flat_map(|room| &room.inside).all(|&wall| (wall as usize) < self.count));
        Ok(bodies.into_iter().zip(rooms).map(|(body, room)| Space { body, inside: room.inside }).collect())
    }

    /// Some of the spaces as one body, without walls between them. The numbers are places in `all`.
    pub fn filled(&self, shapes: &Shapes, chosen: &[u32]) -> Result<Body> {
        if chosen.is_empty() {
            return Err(Error::refused("boundary fill: no space was chosen"));
        }
        Ok(self.parts.solids(shapes, &[chosen.to_vec()])?.remove(0))
    }

    /// The number of the space around a point. `None` when it lies outside of all, or within 1e-6 mm of a wall.
    pub fn around(&self, shapes: &Shapes, point: Vec3) -> Result<Option<u32>> {
        for (number, space) in self.all(shapes)?.iter().enumerate() {
            if Tree::new(&space.body.mesh)?.place(point, 1e-6) == Some(Place::Inside) {
                return Ok(Some(number as u32));
            }
        }
        Ok(None)
    }
}

/// What divides faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceKnife<'a> {
    /// Curves that lie on the faces, within 0.001 mm. They end on the edges of the face or meet each other.
    Curves(&'a [Segment]),
    /// The endless x-y plane of a frame.
    Plane(&'a Frame),
    /// A solid with its skin, a surface body with its faces.
    Body(&'a Body),
    /// Outlines in the x-y plane of a frame, thrown along its z axis in both directions through the whole body.
    Sketch(&'a Frame, &'a [Border]),
}

/// How far the wall that stands on a curve on a face reaches out of the face and into it, in millimetres: more than the
/// facets of both are off their true shape.
const STANDS: f64 = 0.02;

/// Divides faces of a body: the ones with the numbers `faces` in its topology, or all when that is empty. The body keeps
/// its shape; the parts of a face have numbers of their own in `Shapes`, all for the same surface.
///
/// Refused when nothing goes all the way through one of the faces, and when a curve does not lie on them.
pub fn split_face(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    knife: FaceKnife,
) -> Result<Body> {
    match knife {
        FaceKnife::Plane(plane) => sound_place("split_face: a knife plane", plane)?,
        FaceKnife::Sketch(place, _) => sound_place("split_face: a sketch", place)?,
        FaceKnife::Curves(curves) if !curves.iter().all(in_reach) => {
            return Err(Error::argument("split_face: a curve with numbers that are not finite or beyond 1e9 mm"));
        }
        FaceKnife::Curves(_) | FaceKnife::Body(_) => {}
    }
    known(shapes, Some(body), Some(topology))?;
    let Some(&first) = body.mesh.points.first() else {
        return Err(Error::refused("split_face: the body is empty"));
    };
    let far = body.mesh.points.iter().map(|&p| (p - first).length()).fold(1.0, f64::max);
    match knife {
        FaceKnife::Plane(plane) => {
            let sheet = plate(shapes, plane, first, 2.0 * far);
            split_faces(shapes, body, topology, faces, &[&sheet], &[])
        }
        FaceKnife::Body(knife) => split_faces(shapes, body, topology, faces, &[knife], &[]),
        FaceKnife::Sketch(place, borders) => {
            let height = place.local(first).z;
            let mut sheets = Vec::with_capacity(borders.len());
            for border in borders {
                let border = [border.clone()];
                let (start, end) = (height - 2.0 * far, height + 2.0 * far);
                let step = Extrude { place: *place, borders: &border, start, end, taper: [0.0; 2], solid: false };
                sheets.push(extrude(shapes, &step)?);
            }
            split_faces(shapes, body, topology, faces, &sheets.iter().collect::<Vec<_>>(), &[])
        }
        FaceKnife::Curves(curves) => {
            let all: Vec<u32> =
                if faces.is_empty() { (0..topology.faces.len() as u32).collect() } else { faces.to_vec() };
            let mut sheets = Vec::with_capacity(curves.len());
            for curve in curves {
                let on = all.iter().filter_map(|&face| {
                    let surface = &shapes.surfaces[topology.faces.get(face as usize)?.surface as usize];
                    let off = (0..=16)
                        .map(|i| curve.start + (curve.end - curve.start) * f64::from(i) / 16.0)
                        .map(|t| surface.nearest(curve.curve.point(t)).distance.abs())
                        .fold(0.0, f64::max);
                    Some((off, surface))
                });
                let Some((off, surface)) = on.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                    return Err(Error::argument("split_face: there is no such face"));
                };
                if !(off <= DISTANCE / 2.0) {
                    return Err(Error::refused(format!("split_face: a curve lies {off} mm beside the faces")));
                }
                sheets.push(standing(curve, surface)?);
            }
            split_faces(shapes, body, topology, faces, &sheets.iter().collect::<Vec<_>>(), curves)
        }
    }
}

/// A narrow wall square to a surface along a curve on it. An open curve gets a little more at both ends, so that it
/// passes the edge of the face at which it ends: the facets there are up to 0.002 mm beside the true edge.
fn standing(curve: &Segment, surface: &Surface) -> Result<Body> {
    let mut places: Vec<Vec3> = Vec::new();
    let ts = curve.facets(DISTANCE / 2.0, &[])?;
    // A line on a plane has two points, but one on a round surface has to follow it
    for pair in ts.windows(2) {
        let steps =
            if matches!(surface, Surface::Plane { .. }) || !matches!(curve.curve, Curve::Line { .. }) { 2 } else { 1 };
        places.extend(
            (0..steps).map(|i| curve.curve.point(pair[0] + (pair[1] - pair[0]) * f64::from(i) / f64::from(steps))),
        );
    }
    let last = curve.curve.point(ts[ts.len() - 1]);
    let closed = (last - places[0]).length() < 1e-6;
    if closed {
        places.push(places[0]);
    } else {
        places.push(last);
        let more = |from: Vec3, to: Vec3| to + (to - from).unit().unwrap_or(Vec3::ZERO) * STANDS;
        places.insert(0, more(places[1], places[0]));
        places.push(more(places[places.len() - 2], last));
    }
    let mut mesh = Mesh::default();
    for &p in &places {
        let foot = surface.nearest(p);
        let up = surface.normal(foot.u, foot.v);
        let up =
            up.ok_or_else(|| Error::refused("split_face: a curve runs through a tip, where the face has no normal"))?;
        mesh.points.extend([p - up * STANDS, p + up * STANDS]);
    }
    for i in 0..places.len() as u32 - 1 {
        let [a, b, c, d] = [2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3];
        mesh.triangles.extend([[a, c, d], [a, d, b]]);
    }
    if closed {
        let count = mesh.points.len() as u32;
        mesh.triangles.iter_mut().flatten().filter(|i| **i >= count - 2).for_each(|i| *i -= count - 2);
        mesh.points.truncate(count as usize - 2);
    }
    // It is only a tool: no surface of the design has this number
    mesh.surfaces = vec![u32::MAX >> 3; mesh.triangles.len()];
    Ok(Body { mesh, solid: false })
}
