// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::check::check;
use super::{BEGIN, CHECKSUM, HEAD, VERSION};
use crate::{Assembly, Error, Scene, Sha256, Use};
use body::{Body, Border, Edge, Face, Loop, Topology};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};

/// The file of a scene; the module says how it is built. The same scene gives the same bytes.
///
/// `topologies` are the faces and edges of each part, from `body::topology`, and `None` where they are not known.
/// `assembly` is the tree of the document, for a STEP file with its components.
///
/// An error, and no file, when the scene does not hold together: a triangle names a point or a surface that is not there,
/// or a coordinate is not a number. A scene without bodies is a file as well.
pub fn write(scene: &Scene, topologies: &[Option<&Topology>], assembly: Option<&Assembly>) -> Result<Vec<u8>, Error> {
    check(scene, topologies, assembly)?;
    let size = |body: &Body| 24 * body.mesh.points.len() + 20 * body.mesh.triangles.len();
    let mut out = Vec::with_capacity(4096 + scene.parts.iter().map(|part| size(part.body)).sum::<usize>());
    out.extend(BEGIN);
    out.extend(VERSION.to_le_bytes());
    // The length comes here at the end.
    out.resize(HEAD, 0);

    let mut file = File { out, is_too_long: false };
    file.text(scene.name);
    file.text(scene.program);
    file.list(&scene.shapes.surfaces, File::surface);
    file.list(&scene.shapes.borders, |file, Border { surfaces, curve }| {
        surfaces.iter().for_each(|number| file.whole(*number));
        file.segment(curve);
    });
    file.list(&scene.looks, |file, look| {
        file.text(&look.color.name);
        file.numbers(&look.color.rgb);
        file.numbers(&[look.color.opacity, look.metalness, look.roughness]);
    });
    let parts: Vec<_> = scene.parts.iter().zip(topologies).collect();
    file.list(&parts, |file, (part, topology)| {
        file.text(part.name);
        file.out.push(part.body.solid.into());
        file.points(&part.body.mesh.points);
        file.list(&part.body.mesh.triangles, |file, corners| corners.iter().for_each(|corner| file.whole(*corner)));
        file.wholes(&part.body.mesh.surfaces);
        file.option(topology, |file, topology| file.topology(topology));
        file.option(&part.look, |file, look| file.count(*look));
        file.list(&part.faces, |file, (face, look)| {
            file.whole(*face);
            file.count(*look);
        });
    });
    file.list(&scene.items, |file, item| {
        file.text(item.name);
        file.count(item.part);
        file.option(&item.place, File::matrix);
    });
    file.option(&assembly, |file, Assembly { components, uses, items }| {
        file.list(components, |file, name| file.text(name));
        file.list(uses, |file, Use { name, component, around, place }| {
            file.text(name);
            file.count(*component);
            file.option(around, |file, around| file.count(*around));
            file.matrix(place);
        });
        file.list(items, |file, component| file.count(*component));
    });
    let File { mut out, is_too_long } = file;
    if is_too_long {
        return Err(Error::new(scene.name, "a list has more than 4294967295 entries"));
    }

    let length = (out.len() + CHECKSUM) as u64;
    out[HEAD - 8..HEAD].copy_from_slice(&length.to_le_bytes());
    let mut hash = Sha256::new();
    hash.update(&out);
    out.extend(hash.digest());
    Ok(out)
}

struct File {
    out: Vec<u8>,
    /// A count did not fit into 32 bits.
    is_too_long: bool,
}

impl File {
    fn whole(&mut self, number: u32) {
        self.out.extend(number.to_le_bytes());
    }

    fn count(&mut self, count: usize) {
        let whole = u32::try_from(count);
        self.is_too_long |= whole.is_err();
        self.whole(whole.unwrap_or(0));
    }

    fn numbers(&mut self, numbers: &[f64]) {
        numbers.iter().for_each(|number| self.out.extend(number.to_le_bytes()));
    }

    fn vectors(&mut self, vectors: &[Vec3]) {
        vectors.iter().for_each(|v| self.numbers(&[v.x, v.y, v.z]));
    }

    fn list<T>(&mut self, entries: &[T], one: impl Fn(&mut File, &T)) {
        self.count(entries.len());
        entries.iter().for_each(|entry| one(self, entry));
    }

    fn option<T>(&mut self, value: &Option<T>, one: impl Fn(&mut File, &T)) {
        self.out.push(value.is_some().into());
        value.iter().for_each(|value| one(self, value));
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.out.extend(text.as_bytes());
    }

    fn wholes(&mut self, numbers: &[u32]) {
        self.list(numbers, |file, number| file.whole(*number));
    }

    fn list_of_numbers(&mut self, numbers: &[f64]) {
        self.count(numbers.len());
        self.numbers(numbers);
    }

    fn points(&mut self, points: &[Vec3]) {
        self.count(points.len());
        self.vectors(points);
    }

    fn matrix(&mut self, Matrix { x, y, z, origin }: &Matrix) {
        self.vectors(&[*x, *y, *z, *origin]);
    }

    fn frame(&mut self, Frame { origin, x, y, z }: &Frame) {
        self.vectors(&[*origin, *x, *y, *z]);
    }

    fn surface(&mut self, surface: &Surface) {
        let mut round = |kind: u8, frame: &Frame, sizes: &[f64]| {
            self.out.push(kind);
            self.frame(frame);
            self.numbers(sizes);
        };
        match surface {
            Surface::Plane { frame } => round(0, frame, &[]),
            Surface::Cylinder { frame, radius } => round(1, frame, &[*radius]),
            Surface::Cone { frame, radius, half_angle } => round(2, frame, &[*radius, *half_angle]),
            Surface::Sphere { frame, radius } => round(3, frame, &[*radius]),
            Surface::Torus { frame, major, minor } => round(4, frame, &[*major, *minor]),
            Surface::Spline(spline) => {
                let SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights } = &**spline;
                self.out.push(5);
                self.count(*degree_u);
                self.count(*degree_v);
                self.list_of_numbers(knots_u);
                self.list_of_numbers(knots_v);
                self.points(points);
                self.list_of_numbers(weights);
            }
        }
    }

    fn topology(&mut self, Topology { faces, edges, corners }: &Topology) {
        self.list(faces, |file, Face { surface, reversed, triangles, loops, area, centre }| {
            file.whole(*surface);
            file.out.push((*reversed).into());
            file.wholes(triangles);
            file.list(loops, |file, Loop { outer, edges }| {
                file.out.push((*outer).into());
                file.list(edges, |file, (edge, is_backward)| {
                    file.whole(*edge);
                    file.out.push((*is_backward).into());
                });
            });
            file.numbers(&[*area]);
            file.vectors(&[*centre]);
        });
        self.list(edges, |file, Edge { curve, faces, corners, length }| {
            file.segment(curve);
            file.wholes(faces);
            file.option(corners, |file, ends| ends.iter().for_each(|corner| file.whole(*corner)));
            file.numbers(&[*length]);
        });
        self.points(corners);
    }

    fn segment(&mut self, Segment { curve, start, end }: &Segment) {
        match curve {
            Curve::Line { origin, direction } => {
                self.out.push(0);
                self.vectors(&[*origin, *direction]);
            }
            Curve::Circle { frame, radius } => {
                self.out.push(1);
                self.frame(frame);
                self.numbers(&[*radius]);
            }
            Curve::Ellipse { frame, major, minor } => {
                self.out.push(2);
                self.frame(frame);
                self.numbers(&[*major, *minor]);
            }
            Curve::Spline(spline) => {
                let Spline { degree, knots, points, weights } = &**spline;
                self.out.push(3);
                self.count(*degree);
                self.list_of_numbers(knots);
                self.points(points);
                self.list_of_numbers(weights);
            }
        }
        self.numbers(&[*start, *end]);
    }
}
