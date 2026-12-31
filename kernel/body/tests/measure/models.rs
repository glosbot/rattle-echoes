// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with their exact surfaces, whose faces, edges and measures can be written down by hand, and a check that
//! holds for every body.

use crate::exact::{exact_face, exact_solid};
use crate::shapes::{block, circle, drilled, turn, v};
use body::{Body, Border, Edge, Measure, Mesh, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec2, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub struct Model {
    pub shapes: Shapes,
    pub body: Body,
}

impl Model {
    pub fn new(surfaces: Vec<Surface>, mesh: Mesh) -> Model {
        Model { shapes: Shapes { surfaces, borders: Vec::new() }, body: Body { mesh, solid: true } }
    }

    pub fn open(mut self) -> Model {
        self.body.solid = false;
        self
    }

    pub fn with_border(mut self, surfaces: [u32; 2], curve: Curve) -> Model {
        let curve = Segment { curve, start: 0.0, end: TAU };
        self.shapes.borders.push(Border { surfaces, curve });
        self
    }

    /// Moved, turned and enlarged, with its surfaces.
    pub fn at(mut self, by: &Matrix) -> Model {
        for surface in &mut self.shapes.surfaces {
            *surface = match &*surface {
                Surface::Spline(spline) => Surface::Spline(Arc::new(spline.moved(by))),
                other => other.moved(by).unwrap(),
            }
        }
        assert!(self.shapes.borders.is_empty());
        self.body.mesh.points.iter_mut().for_each(|p| *p = by.point(*p));
        self
    }

    /// A copy as `at` makes it.
    pub fn at_place(&self, by: &Matrix) -> Model {
        Model { shapes: self.shapes.clone(), body: self.body.clone() }.at(by)
    }

    pub fn measure(&self) -> Measure {
        body::measure(&self.shapes, &self.body).unwrap()
    }

    /// The faces and edges, after the check that holds for every body.
    pub fn topology(&self) -> Topology {
        let topology = body::topology(&self.shapes, &self.body).unwrap();
        let measure = body::measure(&self.shapes, &self.body);
        assert_eq!(body::examine(&self.shapes, &self.body).unwrap(), (topology.clone(), measure), "both at once");
        sound(&self.shapes, &self.body, &topology);
        topology
    }
}

/// Whether faces, loops, edges and corners fit each other and the mesh.
pub fn sound(shapes: &Shapes, body: &Body, t: &Topology) {
    assert!(t.faces.iter().all(|face| face.triangles.is_sorted()), "a face keeps its triangles in rising order");
    // Every triangle belongs to one face, and that lies on its surface.
    let mut face_of = vec![usize::MAX; body.mesh.triangles.len()];
    for (i, face) in t.faces.iter().enumerate() {
        for &triangle in &face.triangles {
            assert_eq!(face_of[triangle as usize], usize::MAX);
            face_of[triangle as usize] = i;
            assert_eq!(body.mesh.surfaces[triangle as usize], face.surface);
        }
    }
    assert!(!face_of.contains(&usize::MAX));
    // Faces come in the order of their first triangles.
    let firsts: Vec<usize> = (0..t.faces.len()).map(|i| face_of.iter().position(|&face| face == i).unwrap()).collect();
    assert!(firsts.windows(2).all(|pair| pair[0] < pair[1]), "{firsts:?}");

    // Every edge is used by its faces, by the first of them forwards and by the second backwards.
    let mut uses = vec![Vec::new(); t.edges.len()];
    let mut met = Vec::new();
    for (i, face) in t.faces.iter().enumerate() {
        assert!(face.loops.is_empty() || face.loops[0].outer);
        assert!(face.loops.windows(2).all(|pair| pair[0].outer || !pair[1].outer), "outer loops come first");
        for own in &face.loops {
            for (k, &(edge, back)) in own.edges.iter().enumerate() {
                uses[edge as usize].push((i as u32, back));
                if !met.contains(&edge) {
                    met.push(edge);
                }
                let (next, next_back) = own.edges[(k + 1) % own.edges.len()];
                match (t.edges[edge as usize].corners, t.edges[next as usize].corners) {
                    (Some(ends), Some(next)) => {
                        assert_eq!(ends[usize::from(!back)], next[usize::from(next_back)], "a loop hangs together")
                    }
                    ends => assert!(ends == (None, None) && own.edges.len() == 1, "a ring is a loop by itself"),
                }
            }
        }
    }
    assert!(met.iter().enumerate().all(|(i, &edge)| i == edge as usize), "edges are numbered as they are met");
    for (edge, mut uses) in t.edges.iter().zip(uses) {
        uses.sort_by_key(|&(_, back)| back);
        let wanted: Vec<(u32, bool)> = edge.faces.iter().zip([false, true]).map(|(&face, back)| (face, back)).collect();
        assert_eq!(uses, wanted);
        assert!(edge.faces.len() == 2 || !body.solid && edge.faces.len() == 1);
        along(shapes, body, t, edge);
    }
    let area: f64 = t.faces.iter().map(|face| face.area).sum();
    let m = body::measure(shapes, body).unwrap();
    assert!((area / m.area - 1.0).abs() < 1e-12, "{area} {}", m.area);

    // The sums along the exact edges say the same as those over the triangles. Where the mesh lies beside its surface,
    // its centre may, too.
    let numbered = body.mesh.triangles.iter().zip(&body.mesh.surfaces);
    let corners: BTreeSet<(u32, u32)> = numbered.flat_map(|(t, &surface)| t.map(|corner| (surface, corner))).collect();
    let beside = corners.into_iter().map(|(surface, corner)| {
        shapes.surfaces[surface as usize].nearest(body.mesh.points[corner as usize]).distance.abs()
    });
    let place = beside.fold(1e-6 * (m.high - m.low).length(), f64::max);
    for i in 0..t.faces.len() {
        let (face, exact) = (&t.faces[i], exact_face(shapes, t, i).unwrap());
        assert!((face.area / exact.area - 1.0).abs() < 2e-6, "{face:?} {exact:?}");
        assert!((face.centre - exact.centre).length() < place, "{face:?} {exact:?}");
    }
    if body.solid {
        let exact = exact_solid(shapes, t).unwrap();
        assert!(
            (m.volume / exact.volume - 1.0).abs() < 2e-6 && (m.area / exact.area - 1.0).abs() < 2e-6,
            "{m:?} {exact:?}"
        );
        assert!((m.centre - exact.centre).length() < place, "{m:?} {exact:?}");
    }
}

/// Whether an edge runs between its corners, is as long as it says, lies on its surfaces and has its faces on the
/// right sides.
fn along(shapes: &Shapes, body: &Body, t: &Topology, edge: &Edge) {
    let Segment { curve, start, end } = &edge.curve;
    // An ellipse has no simple formula for its length, so that is not right to the last digit. A spline only passes
    // close to the true edge between its nodes.
    let size = match curve {
        Curve::Ellipse { .. } => 1e-7,
        Curve::Spline(_) => 1e-6,
        _ => 1e-9,
    };
    let size = size * (1.0 + place(curve, *start)[0].length() / 1e3 + edge.length);
    assert!(start < end, "{edge:?}");
    match edge.corners {
        Some(corners) => {
            for (corner, end) in corners.into_iter().zip([start, end]) {
                assert!((t.corners[corner as usize] - place(curve, *end)[0]).length() < size, "{edge:?}");
            }
        }
        None if matches!(curve, Curve::Spline(_)) => {
            assert!((place(curve, *start)[0] - place(curve, *end)[0]).length() < 1e-9, "{edge:?}")
        }
        None => assert!((end - start - TAU).abs() < 1e-12, "{edge:?}"),
    }
    let count = 720;
    let step = (end - start) / count as f64;
    // Gauss's rule with one place per step, and the error in the square of the step taken out.
    let part = |count: usize| {
        let step = (end - start) / count as f64;
        (0..count).map(|i| place(curve, start + step * (i as f64 + 0.5))[1].length() * step).sum::<f64>()
    };
    let length = (4.0 * part(count) - part(count / 2)) / 3.0;
    assert!((edge.length - length).abs() < size, "{} instead of {length}", edge.length);
    for i in [count / 8, count / 2 + 1, count - count / 8] {
        let [here, way] = place(curve, start + step * i as f64);
        let way = way.unit().unwrap();
        for (&face, back) in edge.faces.iter().zip([false, true]) {
            let face = &t.faces[face as usize];
            let foot = shapes.surfaces[face.surface as usize].nearest(here);
            assert!(foot.distance.abs() < 1e-6, "{edge:?} lies {} beside surface {}", foot.distance, face.surface);
            // A step to the left, seen from outside, leads into the face; a step to the right leads out of it.
            let up = shapes.surfaces[face.surface as usize].normal(foot.u, foot.v).unwrap();
            let left = up.cross(way) * if face.reversed != back { -1.0 } else { 1.0 };
            let step = (0.02 * edge.length).min(0.1 * face.area / edge.length);
            let far = |p: Vec3| {
                let own = face.triangles.iter().map(|&t| body.mesh.triangles[t as usize]);
                own.map(|t| from_triangle(p, t.map(|p| body.mesh.points[p as usize]))).fold(f64::INFINITY, f64::min)
            };
            assert!(far(here + left * step) < 0.5 * step, "the face lies on the left");
            assert!(far(here - left * step) > 0.5 * step, "nothing of the face lies on the right");
        }
    }
}

/// The place at a parameter of a curve and the first derivative there. Splines are computed here by de Boor's rule, for
/// an edge on a line of a spline surface has the degree of that surface.
fn place(curve: &Curve, t: f64) -> [Vec3; 2] {
    let Curve::Spline(spline) = curve else {
        let [point, first, ..] = curve.derivatives(t);
        return [point, first];
    };
    let (degree, knots, count) = (spline.degree, &spline.knots, spline.points.len());
    assert!(spline.weights.is_empty() && knots.len() == count + degree + 1);
    let span = knots.partition_point(|&knot| knot <= t).clamp(degree + 1, count) - 1;
    let mut row = spline.points[span - degree..=span].to_vec();
    let mut first = Vec3::ZERO;
    for level in 1..=degree {
        if level == degree {
            first = (row[degree] - row[degree - 1]) * (degree as f64 / (knots[span + 1] - knots[span]));
        }
        for i in (level..=degree).rev() {
            let (low, high) = (knots[span - degree + i], knots[span + 1 + i - level]);
            let part = (t - low) / (high - low);
            row[i] = row[i - 1] * (1.0 - part) + row[i] * part;
        }
    }
    [row[degree], first]
}

/// The distance from a point to a triangle, slowly: to its plane when the foot lies in it, otherwise to its sides.
fn from_triangle(p: Vec3, corners: [Vec3; 3]) -> f64 {
    let [a, b, c] = corners;
    let Some(normal) = (b - a).cross(c - a).unit() else { return f64::INFINITY };
    let sides = [(a, b), (b, c), (c, a)];
    if sides.iter().all(|&(from, to)| (to - from).cross(p - from).dot(normal) >= 0.0) {
        return (p - a).dot(normal).abs();
    }
    let side = |(from, to): (Vec3, Vec3)| {
        let way = to - from;
        (from + way * ((p - from).dot(way) / way.dot(way)).clamp(0.0, 1.0) - p).length()
    };
    sides.into_iter().map(side).fold(f64::INFINITY, f64::min)
}

/// How many faces, edges and corners there are.
pub fn counts(t: &Topology) -> [usize; 3] {
    [t.faces.len(), t.edges.len(), t.corners.len()]
}

/// The number of the only face on a surface.
pub fn face_on(t: &Topology, surface: u32) -> u32 {
    let faces: Vec<usize> = (0..t.faces.len()).filter(|&i| t.faces[i].surface == surface).collect();
    assert_eq!(faces.len(), 1);
    faces[0] as u32
}

/// The edges between the faces on two surfaces.
pub fn between(t: &Topology, a: u32, b: u32) -> Vec<&Edge> {
    let on = |edge: &Edge| edge.faces.iter().map(|&face| t.faces[face as usize].surface).collect::<Vec<u32>>();
    t.edges.iter().filter(|edge| on(edge) == [a, b] || on(edge) == [b, a]).collect()
}

pub fn close(a: Vec3, b: Vec3, tolerance: f64) -> bool {
    (a - b).length() < tolerance
}

/// Areas come from three places on each facet, which leaves less than a millionth.
pub fn about(area: f64, wanted: f64) {
    assert!((area / wanted - 1.0).abs() < 1e-6, "{area} instead of {wanted}");
}

pub fn circle_of(edge: &Edge) -> (Vec3, Vec3, f64) {
    match &edge.curve.curve {
        Curve::Circle { frame, radius } => (frame.origin, frame.z, *radius),
        curve => panic!("{curve:?} is not a circle"),
    }
}

/// Turned, far from the origin, or both.
pub fn places() -> [Matrix; 3] {
    let turned = turn(v(1.0, 2.0, 3.0), 2.0);
    [Matrix::IDENTITY, turned, Matrix { origin: v(5e3, -2e3, 1e3), ..turn(v(-1.0, 0.4, 0.3), 1.2) }]
}

pub fn plane(through: Vec3, normal: Vec3) -> Surface {
    Surface::Plane { frame: Frame::around(through, normal).unwrap() }
}

pub fn cylinder(on_axis: Vec3, axis: Vec3, radius: f64) -> Surface {
    Surface::Cylinder { frame: Frame::around(on_axis, axis).unwrap(), radius }
}

fn upright(height: f64) -> Frame {
    Frame { origin: v(0.0, 0.0, height), ..Frame::WORLD }
}

/// How many sides a circle needs so that they stay within 0.0019 mm of it; a multiple of 8.
pub fn sides(radius: f64) -> usize {
    let angle = (1.0 - (0.0019 / radius).min(0.05)).acos();
    (PI / angle / 8.0).ceil() as usize * 8
}

/// Surfaces 0 to 5 as in `shapes::block`, with normals that point outwards.
pub fn planes(min: Vec3, max: Vec3) -> Vec<Surface> {
    let sides = [(min, -Vec3::Y), (max, Vec3::X), (max, Vec3::Y), (min, -Vec3::X), (min, -Vec3::Z), (max, Vec3::Z)];
    sides.into_iter().map(|(through, normal)| plane(through, normal)).collect()
}

pub fn box_model(min: Vec3, max: Vec3) -> Model {
    Model::new(planes(min, max), block(min, max))
}

/// What a profile of distances from the z axis and heights sweeps when it is turned around the axis, with the outside
/// on the right of the profile. `number` tells the surface for each piece of the profile and each side.
pub fn turned(profile: &[(f64, f64)], outline: &[Vec2], number: impl Fn(usize, usize) -> u32) -> Mesh {
    let mut mesh = Mesh::default();
    let closed = profile.first() == profile.last();
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for (k, &(out, height)) in profile.iter().enumerate() {
        if closed && k + 1 == profile.len() {
            rings.push(rings[0].clone());
            continue;
        }
        let first = mesh.points.len() as u32;
        if out == 0.0 {
            mesh.points.push(v(0.0, 0.0, height));
            rings.push(vec![first; outline.len()]);
        } else {
            mesh.points.extend(outline.iter().map(|p| v(p.x * out, p.y * out, height)));
            rings.push((0..outline.len() as u32).map(|i| first + i).collect());
        }
    }
    for (k, pair) in rings.windows(2).enumerate() {
        for i in 0..outline.len() {
            let j = (i + 1) % outline.len();
            let [a, b, c, d] = [pair[0][i], pair[0][j], pair[1][j], pair[1][i]];
            for triangle in [[a, b, c], [a, c, d]] {
                if triangle[0] != triangle[1] && triangle[1] != triangle[2] && triangle[2] != triangle[0] {
                    mesh.triangles.push(triangle);
                    mesh.surfaces.push(number(k, i));
                }
            }
        }
    }
    mesh
}

/// A round bar along z. Surface 0 is the round one, 1 the bottom, 2 the top.
pub fn round_bar(radius: f64, low: f64, high: f64) -> Model {
    let mesh =
        turned(&[(0.0, low), (radius, low), (radius, high), (0.0, high)], &circle(1.0, sides(radius), 0.0), |k, _| {
            [1, 0, 2][k]
        });
    Model::new(
        vec![
            cylinder(Vec3::ZERO, Vec3::Z, radius),
            plane(v(0.0, 0.0, low), -Vec3::Z),
            plane(v(0.0, 0.0, high), Vec3::Z),
        ],
        mesh,
    )
}

/// A block around the z axis with a round hole. Surfaces 0 to 3 are the sides, 4 is the hole, 5 the bottom, 6 the top.
/// All planes at the top and bottom have the normal z.
pub fn drilled_block(half: f64, radius: f64, low: f64, high: f64) -> Model {
    let mut surfaces = planes(v(-half, -half, low), v(half, half, high));
    surfaces.truncate(4);
    surfaces.push(cylinder(Vec3::ZERO, -Vec3::Z, radius));
    surfaces.extend([low, high].map(|height| plane(v(0.0, 0.0, height), Vec3::Z)));
    Model::new(surfaces, drilled(half, radius, sides(radius) / 4, low, high))
}

/// Between two radii, from height 0 on. Surface 0 is the cone, 1 the bottom and 2 the top, which a tip does not have.
pub fn cone(low: f64, high: f64, height: f64) -> Model {
    let mut profile = vec![(0.0, 0.0), (low, 0.0), (high, height)];
    let half_angle = ((high - low) / height).atan();
    let mut surfaces =
        vec![Surface::Cone { frame: Frame::WORLD, radius: low, half_angle }, plane(Vec3::ZERO, -Vec3::Z)];
    if high > 0.0 {
        profile.push((0.0, height));
        surfaces.push(plane(v(0.0, 0.0, height), Vec3::Z));
    }
    Model::new(surfaces, turned(&profile, &circle(1.0, sides(low.max(high)), 0.0), |k, _| [1, 0, 2][k]))
}

/// The places on an arc around (out, height), from one angle to the other.
pub fn arc(out: f64, height: f64, radius: f64, from: f64, to: f64) -> Vec<(f64, f64)> {
    let steps = (sides(radius) as f64 * (to - from).abs() / TAU).ceil() as usize;
    let at = |i: usize| (from + (to - from) * i as f64 / steps as f64).sin_cos();
    (0..=steps).map(at).map(|(sin, cos)| (out + radius * cos, height + radius * sin)).collect()
}

/// A ball around the origin whose surface is cut into zones at these heights; all zones lie on the same sphere, but
/// each has a number of its own.
pub fn zones(radius: f64, heights: &[f64]) -> Model {
    let mut angles = vec![-FRAC_PI_2];
    angles.extend(heights.iter().map(|height| (height / radius).asin()));
    angles.push(FRAC_PI_2);
    let (mut profile, mut numbers) = (vec![(0.0, -radius)], Vec::new());
    for (zone, pair) in angles.windows(2).enumerate() {
        let own = arc(0.0, 0.0, radius, pair[0], pair[1]);
        numbers.extend(vec![zone as u32; own.len() - 1]);
        profile.extend(&own[1..]);
    }
    *profile.last_mut().unwrap() = (0.0, radius);
    let sphere = Surface::Sphere { frame: Frame::WORLD, radius };
    let mesh = turned(&profile, &circle(1.0, sides(radius), 0.0), |k, _| numbers[k]);
    Model::new(vec![sphere; heights.len() + 1], mesh)
}

/// A ring around the z axis.
pub fn ring(major: f64, minor: f64) -> Model {
    let mut profile = arc(major, 0.0, minor, 0.0, TAU);
    *profile.last_mut().unwrap() = profile[0];
    let mesh = turned(&profile, &circle(1.0, sides(major + minor), 0.0), |_, _| 0);
    Model::new(vec![Surface::Torus { frame: Frame::WORLD, major, minor }], mesh)
}

/// A round bar whose upper rim is rounded with `round`. Surfaces: 0 the side, 1 the bottom, 2 the top, 3 the rounding,
/// which only touches the side and the top. The mesh points where it touches the top lie `beside` its true border.
pub fn rounded_bar(radius: f64, height: f64, round: f64, beside: f64) -> Model {
    let mut profile = vec![(0.0, 0.0), (radius, 0.0)];
    let mut numbers = vec![1, 0];
    let mut own = arc(radius - round, height - round, round, 0.0, FRAC_PI_2);
    *own.last_mut().unwrap() = (radius - round + beside, height);
    numbers.extend(vec![3; own.len() - 1]);
    profile.extend(own);
    profile.push((0.0, height));
    numbers.push(2);
    let mut model = round_bar(radius, 0.0, height);
    model.shapes.surfaces.push(Surface::Torus { frame: upright(height - round), major: radius - round, minor: round });
    model.body.mesh = turned(&profile, &circle(1.0, sides(radius), 0.0), |k, _| numbers[k]);
    model
}

/// A round bar from height 0 whose top is cut at a slope along x; the top is at `height` on the axis.
pub fn slanted_bar(radius: f64, height: f64, slope: f64) -> Model {
    let mut model = round_bar(radius, 0.0, height);
    for p in &mut model.body.mesh.points {
        if p.z == height {
            p.z += slope * p.x;
        }
    }
    model.shapes.surfaces[2] = plane(v(0.0, 0.0, height), v(-slope, 0.0, 1.0));
    model
}

/// What two bars of the same radius along x and y have in common. Surface 0 is the cylinder along x, 1 the one along y.
pub fn crossing(radius: f64) -> Model {
    let mut profile = arc(0.0, 0.0, radius, -FRAC_PI_2, FRAC_PI_2);
    let last = profile.len() - 1;
    (profile[0].0, profile[last].0) = (0.0, 0.0);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Vec2::new(x, y));
    let mesh = turned(&profile, &corners, |_, side| side as u32 % 2);
    Model::new([Vec3::X, Vec3::Y].map(|axis| cylinder(Vec3::ZERO, axis, radius)).to_vec(), mesh)
}

/// A round bar along z from height 0 up to a larger cylinder along y. Surface 0 is the side, 1 the bottom, 2 the top.
pub fn post(radius: f64, large: f64) -> Model {
    let rings = sides(large) / 8;
    let mut profile = vec![(0.0, 0.0), (radius, 0.0), (radius, large)];
    profile.extend((0..rings).rev().map(|i| (radius * i as f64 / rings as f64, large)));
    let mut mesh = turned(&profile, &circle(1.0, sides(radius), 0.0), |k, _| if k < 2 { 1 - k as u32 } else { 2 });
    for p in &mut mesh.points {
        if p.z == large {
            p.z = (large * large - p.x * p.x).sqrt();
        }
    }
    let surfaces =
        vec![cylinder(Vec3::ZERO, Vec3::Z, radius), plane(Vec3::ZERO, -Vec3::Z), cylinder(Vec3::ZERO, Vec3::Y, large)];
    Model::new(surfaces, mesh)
}

/// The integral over a whole turn of something smooth. With equal steps, the error is smaller than any power of them.
pub fn around(f: impl Fn(f64) -> f64) -> f64 {
    let count = 4096;
    (0..count).map(|i| f(TAU * i as f64 / count as f64)).sum::<f64>() * TAU / count as f64
}
