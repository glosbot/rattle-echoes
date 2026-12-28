// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::Shape;
use crate::Error;
use crate::json::Json;
use body::{Body, Coarse, Edge, Face, Shapes, Topology, light, topology};
use geom::{Curve, DISTANCE, Frame, Surface};
use num::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// How far the numbers of the topology can be from the true shape: `body::topology` traces an edge within a millionth,
/// and where it cannot, it lays a curve through points on the facets.
const WITHIN: f64 = 0.005;
/// Two faces that meet at a smaller angle, in degrees, run smoothly into each other.
const SMOOTH: f64 = 0.01;

/// A body with fewer triangles than it has itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighter {
    /// The body in the file.
    pub shape: Shape,
    /// The facts about faces and edges for `Mesh::topology`.
    pub topology: Json,
    /// How far the triangles can be from the exact surface, in millimetres.
    pub distance: f64,
}

impl Shape {
    /// The points of a body with the normals of its exact surfaces, its edges, and the facts about both for
    /// `Mesh::topology`. `looks` holds the names of the looks that single faces have, under the number of the face in
    /// `body::Topology`.
    ///
    /// An error when the faces cannot be told apart, or `looks` names one that is not there.
    pub fn new(shapes: &Shapes, body: &Body, looks: &BTreeMap<u32, &str>) -> Result<(Shape, Json), Error> {
        let found = topology(shapes, body).map_err(unclear)?;
        let facts = all_facts(shapes, body, &found, looks)?;
        let mut shape = Shape::default();
        for (i, face) in found.faces.iter().enumerate() {
            shape.add_face(i, face, &shapes.surfaces[face.surface as usize], body);
        }
        for (i, edge) in found.edges.iter().enumerate() {
            shape.add_edge(i, edge)?;
        }
        Ok((shape, facts))
    }

    /// The same body with fewer triangles, for a picture; see `body::light`. `topology` is that of the body, and the
    /// answer is `None` when it is an old one. The facts are the same as those of `new`: they come from the exact
    /// surfaces and from the facets of the body itself.
    pub fn light(
        shapes: &Shapes,
        body: &Body,
        topology: &Topology,
        looks: &BTreeMap<u32, &str>,
        coarse: &Coarse,
    ) -> Result<Option<Lighter>, Error> {
        let Some(light) = light(shapes, body, topology, coarse).map_err(unclear)? else {
            return Ok(None);
        };
        let mut shape = Shape::default();
        for seen in &light.points {
            shape.add_point(body.mesh.points[seen.point as usize], seen.normal, seen.face as usize);
        }
        shape.triangles = light.triangles.into_flattened();
        for (i, line) in light.lines.iter().enumerate() {
            for point in line.windows(2).flatten() {
                shape.lines.push(short(body.mesh.points[*point as usize]));
                shape.edges.push(i as f32);
            }
        }
        let topology = all_facts(shapes, body, topology, looks)?;
        Ok(Some(Lighter { shape, topology, distance: light.distance.max(DISTANCE) }))
    }

    /// A body as mere triangles, for one whose faces cannot be told apart. It has one face and no edges.
    pub fn facets(body: &Body) -> (Shape, Json) {
        let mut shape = Shape::default();
        let mut area = 0.0;
        for triangle in &body.mesh.triangles {
            let corners = triangle.map(|corner| body.mesh.points[corner as usize]);
            let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            area += across.length() / 2.0;
            for corner in corners {
                let place = shape.add_point(corner, across.unit().unwrap_or(Vec3::Z), 0);
                shape.triangles.push(place);
            }
        }
        let kind = Json::text("freeform");
        let face = [("id", whole(0)), ("surface", Json::Null), ("kind", kind), ("area", length(area))];
        (shape, facts("facets", DISTANCE, vec![Json::object(face)], Vec::new()))
    }

    fn add_point(&mut self, point: Vec3, normal: Vec3, face: usize) -> u32 {
        self.points.push(short(point));
        self.normals.push(short(normal));
        self.faces.push(face as f32);
        self.points.len() as u32 - 1
    }

    fn add_face(&mut self, number: usize, face: &Face, surface: &Surface, body: &Body) {
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        let normal = |p: Vec3| {
            let foot = finder.as_ref().map_or_else(|| surface.nearest(p), |finder| finder.nearest(p));
            surface.normal(foot.u, foot.v).map(|normal| if face.reversed { -normal } else { normal })
        };
        let tip = tip(surface);
        let mut known: BTreeMap<u32, u32> = BTreeMap::new();
        for &triangle in &face.triangles {
            let corners = body.mesh.triangles[triangle as usize];
            let points = corners.map(|corner| body.mesh.points[corner as usize]);
            for (corner, point) in corners.into_iter().zip(points) {
                if let Some(&place) = known.get(&corner) {
                    self.triangles.push(place);
                    continue;
                }
                // At the tip of a cone every triangle has a normal of its own
                let own = tip.is_some_and(|tip| (point - tip).length() < DISTANCE);
                let middle = (points[0] + points[1] + points[2]) / 3.0;
                let flat = (points[1] - points[0]).cross(points[2] - points[0]).unit().unwrap_or(Vec3::Z);
                let place = self.add_point(point, normal(if own { middle } else { point }).unwrap_or(flat), number);
                if !own {
                    known.insert(corner, place);
                }
                self.triangles.push(place);
            }
        }
    }

    fn add_edge(&mut self, number: usize, edge: &Edge) -> Result<(), Error> {
        let curve = &edge.curve;
        let stops = if let Curve::Spline(spline) = &curve.curve {
            let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
            let inner = spline.facets(DISTANCE).into_iter().filter(|&t| low < t && t < high);
            std::iter::once(low).chain(inner).chain([high]).collect()
        } else {
            curve.facets(DISTANCE, &[]).map_err(|error| Error::new("an edge of the body", error.to_string()))?
        };
        for ends in stops.windows(2) {
            for &t in ends {
                self.lines.push(short(curve.curve.point(t)));
                self.edges.push(number as f32);
            }
        }
        Ok(())
    }
}

fn unclear(error: num::Error) -> Error {
    Error::new("the faces of the body", error.to_string())
}

/// The facts about all faces and edges, with the names of the looks.
fn all_facts(shapes: &Shapes, body: &Body, found: &Topology, looks: &BTreeMap<u32, &str>) -> Result<Json, Error> {
    if let Some(face) = looks.keys().find(|&&face| face as usize >= found.faces.len()) {
        return Err(Error::new("the looks of the faces", format!("the body has no face {face}")));
    }
    let of_face = |(i, face): (usize, &Face)| {
        let mut entry = vec![("id", whole(i)), ("surface", whole(face.surface as usize))];
        entry.extend(face_facts(face, &shapes.surfaces[face.surface as usize], body));
        entry.extend(looks.get(&(i as u32)).map(|&name| ("look", Json::text(name))));
        Json::object(entry)
    };
    let of_edge = |(i, edge): (usize, &Edge)| {
        let mut entry = vec![("id", whole(i))];
        entry.extend(edge_facts(edge, &found.faces, shapes));
        Json::object(entry)
    };
    let faces = found.faces.iter().enumerate().map(of_face).collect();
    let edges = found.edges.iter().enumerate().map(of_edge).collect();
    Ok(facts("surface", WITHIN, faces, edges))
}

fn facts(basis: &str, within: f64, faces: Vec<Json>, edges: Vec<Json>) -> Json {
    let within = ("withinMm", Json::Number(within));
    Json::object([("basis", Json::text(basis)), within, ("faces", Json::List(faces)), ("edges", Json::List(edges))])
}

fn tip(surface: &Surface) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else {
        return None;
    };
    Some(frame.origin - frame.z * (radius / half_angle.tan()))
}

/// What a face is, with the names of those values under "exact" that are read from its surface. The others follow the
/// facets, and so does the place of an origin or an axis along the surface.
fn face_facts(face: &Face, surface: &Surface, body: &Body) -> Vec<(&'static str, Json)> {
    let start = |kind: &str| vec![("kind", Json::text(kind)), ("area", length(face.area))];
    let convex = ("convex", Json::Bool(!face.reversed));
    let exact = |names: &[&str]| ("exact", Json::List(names.iter().map(|name| Json::text(*name)).collect()));
    // The middle of the face along the axis, and how far it reaches
    let along = |frame: &Frame| {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for corner in face.triangles.iter().flat_map(|&t| body.mesh.triangles[t as usize]) {
            let height = (body.mesh.points[corner as usize] - frame.origin).dot(frame.z);
            low = low.min(height);
            high = high.max(height);
        }
        ((low + high) / 2.0, high - low)
    };
    let axis =
        |origin: Vec3, way: Vec3| ("axis", Json::object([("origin", place(origin)), ("direction", direction(way))]));
    match surface {
        Surface::Plane { frame } => {
            let normal = if face.reversed { -frame.z } else { frame.z };
            let centre = face.centre - frame.z * (face.centre - frame.origin).dot(frame.z);
            let mut entry = start("plane");
            entry.extend([("normal", direction(normal)), ("origin", place(centre)), exact(&["normal", "origin"])]);
            entry
        }
        Surface::Cylinder { frame, radius } => {
            let (middle, height) = along(frame);
            let mut entry = start("cylinder");
            entry.push(axis(frame.origin + frame.z * middle, frame.z));
            entry.extend([("radius", length(*radius)), ("height", length(height)), convex, exact(&["axis", "radius"])]);
            entry
        }
        Surface::Cone { frame, radius, half_angle } => {
            // The axis points to where the cone is wider
            let (middle, height) = along(frame);
            let wide = (radius + middle * half_angle.tan()).abs();
            let apex = tip(surface).unwrap_or(frame.origin);
            let centre = frame.origin + frame.z * middle;
            let way = if (centre - apex).dot(frame.z) < 0.0 { -frame.z } else { frame.z };
            let mut entry = start("cone");
            entry.push(axis(centre, way));
            entry.extend([("radius", length(wide)), ("height", length(height))]);
            entry.extend([("halfAngleDeg", length(half_angle.abs().to_degrees())), ("apex", place(apex)), convex]);
            entry.push(exact(&["axis", "halfAngleDeg", "apex"]));
            entry
        }
        Surface::Sphere { frame, radius } => {
            let mut entry = start("sphere");
            entry.extend([("center", place(frame.origin)), ("radius", length(*radius)), convex]);
            entry.push(exact(&["center", "radius"]));
            entry
        }
        Surface::Torus { frame, major, minor } => {
            let mut entry = start("torus");
            entry.push(axis(frame.origin, frame.z));
            entry.extend([("radius", length(*major)), ("tubeRadius", length(*minor)), convex]);
            entry.push(exact(&["axis", "radius", "tubeRadius"]));
            entry
        }
        Surface::Spline(_) => start("spline"),
    }
}

fn edge_facts(edge: &Edge, faces: &[Face], shapes: &Shapes) -> Vec<(&'static str, Json)> {
    let curve = &edge.curve;
    let closed = edge.corners.is_none_or(|[from, to]| from == to);
    let whole_turn = ((curve.end - curve.start).abs() - TAU).abs() < 1e-9;
    let (kind, more) = match &curve.curve {
        Curve::Line { .. } => ("line", Vec::new()),
        Curve::Circle { frame, radius } => {
            let round = [("center", place(frame.origin)), ("normal", direction(frame.z))];
            let kind = if whole_turn { "circle" } else { "arc" };
            (kind, [vec![("radius", length(*radius))], round.to_vec()].concat())
        }
        Curve::Ellipse { frame, major, minor } => {
            let round = [("center", place(frame.origin)), ("normal", direction(frame.z))];
            let radii = Json::List(vec![length(*major), length(*minor)]);
            ("ellipse", [vec![("radii", radii)], round.to_vec()].concat())
        }
        Curve::Spline(_) => ("spline", Vec::new()),
    };
    let middle = curve.curve.point((curve.start + curve.end) / 2.0);
    let outwards = |face: &u32| {
        let face = &faces[*face as usize];
        let surface = &shapes.surfaces[face.surface as usize];
        let foot = surface.nearest(middle);
        surface.normal(foot.u, foot.v).map(|normal| if face.reversed { -normal } else { normal })
    };
    let normals: Vec<Vec3> = edge.faces.iter().filter_map(outwards).collect();
    let angle = if let [a, b] = normals[..] {
        let angle = a.cross(b).length().atan2(a.dot(b)).to_degrees();
        length(if angle < SMOOTH { 0.0 } else { angle })
    } else {
        Json::Null
    };
    let faces = edge.faces.iter().map(|&face| whole(face as usize)).collect();
    let mut entry = vec![("kind", Json::text(kind)), ("length", length(edge.length)), ("closed", Json::Bool(closed))];
    entry.extend([("faces", Json::List(faces)), ("angleDeg", angle)]);
    entry.extend(more);
    entry
}

fn whole(number: usize) -> Json {
    Json::Number(number as f64)
}

/// To a millionth. `+ 0.0` turns -0 into 0.
fn length(value: f64) -> Json {
    Json::Number((value * 1e6).round() / 1e6 + 0.0)
}

fn place(p: Vec3) -> Json {
    Json::List([p.x, p.y, p.z].map(length).to_vec())
}

fn direction(v: Vec3) -> Json {
    Json::List([v.x, v.y, v.z].map(|x| Json::Number((x * 1e9).round() / 1e9 + 0.0)).to_vec())
}

fn short(p: Vec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}
