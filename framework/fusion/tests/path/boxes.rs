// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stand-in kernel that knows only solids whose faces lie along x, y and z. It lets the tests walk the whole path
//! before the real functions are there. What it is not asked for in these tests it leaves to the real ones.

use body::{Body, Face, Measure, Mesh, Shapes, Topology};
use design::Kernel;
use feature::Extrude;
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::{Area, CurveKind, Drawing};
use std::collections::BTreeMap;

pub struct Boxes;

impl Kernel for Boxes {
    /// One area per four lines that make a rectangle.
    fn areas(&self, drawing: &Drawing) -> Result<Vec<Area>> {
        let mut areas = Vec::new();
        for (first, lines) in drawing.curves.chunks(4).enumerate() {
            let mut border = Vec::new();
            let mut corners = Vec::new();
            for (i, line) in lines.iter().enumerate() {
                let CurveKind::Line { start, end } = line.kind else {
                    return Err(Error::refused("only lines"));
                };
                let (a, b) = (drawing.points[start as usize], drawing.points[end as usize]);
                let direction = (b - a).unit().ok_or_else(|| Error::refused("a line without length"))?;
                let curve = Curve::Line { origin: a, direction };
                border.push(((first * 4 + i) as u32, Segment { curve, start: 0.0, end: (b - a).length() }));
                corners.push(a);
            }
            let (low, high) = span(&corners);
            areas.push(Area {
                place: Frame::WORLD,
                borders: vec![border],
                size: (high.x - low.x) * (high.y - low.y),
                centre: (low + high) * 0.5,
            });
        }
        areas.sort_by(|a, b| a.size.total_cmp(&b.size));
        Ok(areas)
    }

    fn extrude(&self, shapes: &mut Shapes, step: &Extrude) -> Result<Body> {
        let mut corners = Vec::new();
        for (_, line) in &step.borders[0] {
            for height in [step.start, step.end] {
                corners.push(step.place.point(line.curve.point(line.start) + Vec3::Z * height));
            }
        }
        let (low, high) = span(&corners);
        let ends = [[low.x, high.x], [low.y, high.y], [low.z, high.z]];
        for (axis, ends) in ends.iter().enumerate() {
            for end in ends {
                shapes.number(plane(axis, *end));
            }
        }
        solid(shapes, ends.map(|e| e.to_vec()), &|p| (0..3).all(|i| ends[i][0] < p[i] && p[i] < ends[i][1]))
    }

    fn cut(&self, shapes: &Shapes, target: &Body, tools: &[&Body]) -> Result<Body> {
        let mut steps = [Vec::new(), Vec::new(), Vec::new()];
        for body in tools.iter().chain([&target]) {
            for p in &body.mesh.points {
                for (axis, step) in steps.iter_mut().enumerate() {
                    step.push(part(*p, axis));
                }
            }
        }
        solid(shapes, steps, &|p| inside(target, p) && !tools.iter().any(|tool| inside(tool, p)))
    }

    fn pieces(&self, body: &Body) -> Result<Vec<Body>> {
        Ok(groups(&body.mesh, |_, _| true).into_iter().map(|_| body.clone()).collect())
    }

    fn measure(&self, _shapes: &Shapes, body: &Body) -> Result<Measure> {
        let (low, high) = span(&body.mesh.points);
        let (mut volume, mut area, mut centre) = (0.0, 0.0, Vec3::ZERO);
        for [a, b, c] in corners(&body.mesh) {
            let part = a.dot(b.cross(c)) / 6.0;
            volume += part;
            centre = centre + (a + b + c) * (part / 4.0);
            area += (b - a).cross(c - a).length() / 2.0;
        }
        Ok(Measure { volume, area, centre: centre * (1.0 / volume), low, high })
    }

    /// Only the faces. Nothing in these tests asks for edges.
    fn topology(&self, _shapes: &Shapes, body: &Body) -> Result<Topology> {
        let mesh = &body.mesh;
        let all: Vec<[Vec3; 3]> = corners(mesh).collect();
        let mut faces = Vec::new();
        for triangles in groups(mesh, |a, b| mesh.surfaces[a] == mesh.surfaces[b]) {
            let (mut area, mut centre) = (0.0, Vec3::ZERO);
            for t in &triangles {
                let [a, b, c] = all[*t as usize];
                let part = (b - a).cross(c - a).length() / 2.0;
                area += part;
                centre = centre + (a + b + c) * (part / 3.0);
            }
            let [a, b, c] = all[triangles[0] as usize];
            let normal = (b - a).cross(c - a);
            faces.push(Face {
                surface: mesh.surfaces[triangles[0] as usize],
                reversed: normal.x + normal.y + normal.z < 0.0,
                triangles,
                loops: Vec::new(),
                area,
                centre: centre * (1.0 / area),
            });
        }
        Ok(Topology { faces, edges: Vec::new(), corners: Vec::new() })
    }
}

fn part(p: Vec3, axis: usize) -> f64 {
    [p.x, p.y, p.z][axis]
}

fn vector(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// The plane across an axis. Its normal runs along the axis.
fn plane(axis: usize, at: f64) -> Surface {
    let normal = [Vec3::X, Vec3::Y, Vec3::Z][axis];
    let next = [Vec3::Y, Vec3::Z, Vec3::X][axis];
    Surface::Plane { frame: Frame::new(normal * at, normal, next).unwrap() }
}

fn span(points: &[Vec3]) -> (Vec3, Vec3) {
    let end =
        |axis: usize, pick: fn(f64, f64) -> f64| points.iter().map(|p| part(*p, axis)).reduce(pick).unwrap_or(0.0);
    (vector([0, 1, 2].map(|i| end(i, f64::min))), vector([0, 1, 2].map(|i| end(i, f64::max))))
}

fn corners(mesh: &Mesh) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    mesh.triangles.iter().map(|t| t.map(|i| mesh.points[i as usize]))
}

/// Is a point inside? It counts the triangles above it.
fn inside(body: &Body, p: [f64; 3]) -> bool {
    let above = corners(&body.mesh).filter(|[a, b, c]| {
        let side = |a: &Vec3, b: &Vec3| (b.x - a.x) * (p[1] - a.y) - (b.y - a.y) * (p[0] - a.x);
        let (u, v, w) = (side(a, b), side(b, c), side(c, a));
        a.z > p[2] && a.z == b.z && b.z == c.z && ((u > 0.0 && v > 0.0 && w >= 0.0) || (u < 0.0 && v < 0.0 && w <= 0.0))
    });
    above.count() % 2 == 1
}

/// The solid of all cells between the steps whose middle is wanted.
fn solid(shapes: &Shapes, mut steps: [Vec<f64>; 3], wanted: &dyn Fn([f64; 3]) -> bool) -> Result<Body> {
    for step in &mut steps {
        step.sort_by(f64::total_cmp);
        step.dedup();
    }
    let full = |cell: [usize; 3]| {
        let inside = (0..3).all(|i| cell[i] > 0 && cell[i] < steps[i].len());
        // Not the exact middle: there the ray would run along the diagonals of the triangles.
        inside && wanted([0, 1, 2].map(|i| steps[i][cell[i] - 1] * 0.47 + steps[i][cell[i]] * 0.53))
    };
    let mut mesh = Mesh::default();
    let mut known: BTreeMap<[usize; 3], u32> = BTreeMap::new();
    for x in 0..=steps[0].len() {
        for y in 0..=steps[1].len() {
            for z in 0..=steps[2].len() {
                for axis in 0..3 {
                    let here = [x, y, z];
                    let mut next = here;
                    next[axis] += 1;
                    let (a, b) = (full(here), full(next));
                    if a == b {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let mut square = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| {
                        let mut corner = here;
                        corner[u] = corner[u] - 1 + i;
                        corner[v] = corner[v] - 1 + j;
                        *known.entry(corner).or_insert_with(|| {
                            mesh.points.push(vector([0, 1, 2].map(|i| steps[i][corner[i]])));
                            (mesh.points.len() - 1) as u32
                        })
                    });
                    if b {
                        square.reverse();
                    }
                    let flat = plane(axis, steps[axis][here[axis]]);
                    let surface = shapes.surfaces.iter().position(|s| *s == flat);
                    let surface = surface.ok_or_else(|| Error::broken("a plane without a number"))? as u32;
                    mesh.triangles.push([square[0], square[1], square[2]]);
                    mesh.triangles.push([square[0], square[2], square[3]]);
                    mesh.surfaces.extend([surface, surface]);
                }
            }
        }
    }
    Ok(Body { mesh, solid: true })
}

/// Triangles that hang together over edges where `joined` says so.
fn groups(mesh: &Mesh, joined: impl Fn(usize, usize) -> bool) -> Vec<Vec<u32>> {
    let mut edges = BTreeMap::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            edges.insert((t[k], t[(k + 1) % 3]), i);
        }
    }
    let mut seen = vec![false; mesh.triangles.len()];
    let mut found = Vec::new();
    for first in 0..seen.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let mut group = vec![first as u32];
        let mut at = 0;
        while at < group.len() {
            let here = group[at] as usize;
            at += 1;
            let t = mesh.triangles[here];
            for k in 0..3 {
                let next = edges[&(t[(k + 1) % 3], t[k])];
                if !seen[next] && joined(here, next) {
                    seen[next] = true;
                    group.push(next as u32);
                }
            }
        }
        found.push(group);
    }
    found
}
