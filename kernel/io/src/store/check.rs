// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What must hold in a file, so that everything that is read from it can be used without a further look.

use crate::{Assembly, Error, Scene};
use body::{Body, Edge, Face, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec3};

/// A scene without bodies is one as well, and so is a body without triangles.
pub(super) fn check(scene: &Scene, topologies: &[Option<&Topology>], assembly: Option<&Assembly>) -> Result<(), Error> {
    shapes(scene.shapes)?;
    if topologies.len() != scene.parts.len() {
        let message = format!("{} bodies, and faces for {}", scene.parts.len(), topologies.len());
        return Err(Error::new(scene.name, message));
    }
    for (number, look) in scene.looks.iter().enumerate() {
        let color = &look.color;
        if !color.rgb.iter().chain([&color.opacity, &look.metalness, &look.roughness]).all(|part| part.is_finite()) {
            return Err(Error::new(format!("look {number}"), "a part of it is not a number"));
        }
    }
    for (number, part) in scene.parts.iter().enumerate() {
        let place = || format!("body {number}, {}", part.name);
        let wrong = |message| Error::new(place(), message);
        body(part.body, scene.shapes.surfaces.len()).map_err(wrong)?;
        topologies[number].map_or(Ok(()), |found| topology(part.body, found)).map_err(wrong)?;
        if part.look.iter().chain(part.faces.iter().map(|(_, look)| look)).any(|look| *look >= scene.looks.len()) {
            return Err(Error::new(place(), "it names a look that is not there"));
        }
    }
    for (number, item) in scene.items.iter().enumerate() {
        let wrong = |message| Err(Error::new(format!("place {number}, {}", item.name), message));
        if item.part >= scene.parts.len() {
            return wrong("it names a body that is not there");
        }
        let Matrix { x, y, z, origin } = item.place.unwrap_or(Matrix::IDENTITY);
        if ![x, y, z, origin].iter().all(is_finite) {
            return wrong("it is not made of numbers");
        }
    }
    assembly.map_or(Ok(()), |assembly| assembly.check(scene))
}

fn body(Body { mesh, .. }: &Body, surfaces: usize) -> Result<(), &'static str> {
    if mesh.surfaces.len() != mesh.triangles.len() {
        return Err("not every triangle has a surface");
    }
    if mesh.surfaces.iter().any(|surface| *surface as usize >= surfaces) {
        return Err("a triangle names a surface that is not there");
    }
    if mesh.triangles.iter().flatten().any(|corner| *corner as usize >= mesh.points.len()) {
        return Err("a triangle names a point that is not there");
    }
    if mesh.points.iter().all(is_finite) { Ok(()) } else { Err("a point is not a number") }
}

/// `body` has passed its own check already.
fn topology(Body { mesh, .. }: &Body, Topology { faces, edges, corners }: &Topology) -> Result<(), &'static str> {
    let mut free = vec![true; mesh.triangles.len()];
    for Face { surface, triangles, loops, area, centre, .. } in faces {
        for &triangle in triangles {
            let Some(free) = free.get_mut(triangle as usize).filter(|free| **free) else {
                return Err("a face names a triangle that is not there or belongs to another one");
            };
            *free = false;
            if mesh.surfaces[triangle as usize] != *surface {
                return Err("a triangle of a face lies on another surface");
            }
        }
        if loops.iter().flat_map(|border| &border.edges).any(|(edge, _)| *edge as usize >= edges.len()) {
            return Err("a face names an edge that is not there");
        }
        if !(area.is_finite() && is_finite(centre)) {
            return Err("the size of a face is not a number");
        }
    }
    if free.contains(&true) {
        return Err("a triangle belongs to no face");
    }
    for Edge { curve: along, faces: beside, corners: ends, length } in edges {
        curve(along)?;
        if beside.iter().any(|face| *face as usize >= faces.len()) {
            return Err("an edge names a face that is not there");
        }
        if ends.iter().flatten().any(|corner| *corner as usize >= corners.len()) {
            return Err("an edge names a corner that is not there");
        }
        if !length.is_finite() {
            return Err("the length of an edge is not a number");
        }
    }
    if corners.iter().all(is_finite) { Ok(()) } else { Err("a corner is not a number") }
}

fn shapes(shapes: &Shapes) -> Result<(), Error> {
    for (number, one) in shapes.surfaces.iter().enumerate() {
        surface(one).map_err(|message| Error::new(format!("surface {number}"), message))?;
    }
    for (number, border) in shapes.borders.iter().enumerate() {
        let wrong = |message| Error::new(format!("border {number}"), message);
        if border.surfaces.iter().any(|surface| *surface as usize >= shapes.surfaces.len()) {
            return Err(wrong("it names a surface that is not there"));
        }
        curve(&border.curve).map_err(wrong)?;
    }
    Ok(())
}

fn surface(surface: &Surface) -> Result<(), &'static str> {
    match surface {
        Surface::Plane { frame } => sound(frame, &[], &[]),
        Surface::Cylinder { frame, radius } | Surface::Sphere { frame, radius } => sound(frame, &[*radius], &[]),
        Surface::Cone { frame, radius, half_angle } => sound(frame, &[], &[*radius, *half_angle]),
        Surface::Torus { frame, major, minor } => sound(frame, &[*minor], &[*major]),
        Surface::Spline(spline) => spline.check(),
    }
}

fn curve(Segment { curve, start, end }: &Segment) -> Result<(), &'static str> {
    if !(start.is_finite() && end.is_finite()) {
        return Err("it does not begin or end at a number");
    }
    match curve {
        Curve::Line { origin, direction } if [origin, direction].into_iter().all(is_finite) => Ok(()),
        Curve::Line { .. } => Err("a part of its line is not a number"),
        Curve::Circle { frame, radius } => sound(frame, &[*radius], &[]),
        Curve::Ellipse { frame, major, minor } => sound(frame, &[*major, *minor], &[]),
        Curve::Spline(spline) => spline.check(),
    }
}

/// The frame and two kinds of sizes: those that must be above 0, and others.
fn sound(frame: &Frame, radii: &[f64], sizes: &[f64]) -> Result<(), &'static str> {
    if ![frame.origin, frame.x, frame.y, frame.z].iter().all(is_finite) {
        return Err("a part of its frame is not a number");
    }
    if !radii.iter().chain(sizes).all(|size| size.is_finite()) {
        return Err("a size of it is not a number");
    }
    if radii.iter().all(|radius| *radius > 0.0) { Ok(()) } else { Err("a radius of it is not above 0") }
}

fn is_finite(p: &Vec3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}
