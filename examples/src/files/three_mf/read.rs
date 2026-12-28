// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a slicer reads out of a 3MF file: it is a zip archive, and its model is XML with one element on each line.

use crate::draw::{at, polygon, raise};
use echoes_kernel::{Body, Error, Frame, Matrix, Result, Shapes, Vec3, file};
use std::collections::BTreeSet;

/// Everything that the model in the file says.
#[derive(Debug, Default)]
pub(super) struct Model {
    /// Name and colour of each material.
    pub colours: Vec<(String, String)>,
    pub objects: Vec<Object>,
    /// The number of the object in `objects`, and where it stands.
    pub items: Vec<(usize, Matrix)>,
}

/// One body of the file with its mesh.
#[derive(Debug, Default)]
pub(super) struct Object {
    id: usize,
    pub name: String,
    pub look: Option<usize>,
    pub points: Vec<Vec3>,
    /// The corners, and the material of this one triangle when it has its own.
    pub triangles: Vec<([usize; 3], Option<usize>)>,
}

/// Takes the archive apart and reads the model line by line.
pub(super) fn read(data: &[u8]) -> Result<Model> {
    let bytes = file::zip::Archive::open(data)?.read("3D/3dmodel.model", 50_000_000)?;
    let text = String::from_utf8(bytes).map_err(|_| Error::argument("the model is not text"))?;
    let mut model = Model::default();
    for line in text.lines().map(str::trim) {
        let text = |key: &str| {
            let start = line.find(&format!(" {key}=\""))? + key.len() + 3;
            Some(&line[start..start + line[start..].find('"')?])
        };
        let number = |key: &str| text(key).and_then(|value| value.parse::<f64>().ok());
        let whole = |key: &str| number(key).map(|value| value as usize);
        let wrong = || Error::argument(format!("cannot read this line: {line}"));
        if line.starts_with("<base ") {
            let (name, colour) = (text("name").ok_or_else(wrong)?, text("displaycolor").ok_or_else(wrong)?);
            model.colours.push((name.to_string(), colour.to_string()));
        } else if line.starts_with("<object ") {
            let id = whole("id").ok_or_else(wrong)?;
            let name = text("name").unwrap_or_default().to_string();
            model.objects.push(Object { id, name, look: whole("pindex"), ..Object::default() });
        } else if line.starts_with("<vertex ") {
            let point = |key| number(key).ok_or_else(wrong);
            let point = Vec3::new(point("x")?, point("y")?, point("z")?);
            model.objects.last_mut().ok_or_else(wrong)?.points.push(point);
        } else if line.starts_with("<triangle ") {
            let corner = |key| whole(key).ok_or_else(wrong);
            let triangle = ([corner("v1")?, corner("v2")?, corner("v3")?], whole("p1"));
            model.objects.last_mut().ok_or_else(wrong)?.triangles.push(triangle);
        } else if line.starts_with("<item ") {
            let id = whole("objectid").ok_or_else(wrong)?;
            let object = model.objects.iter().position(|object| object.id == id).ok_or_else(wrong)?;
            let mut place = Matrix::IDENTITY;
            if let Some(list) = text("transform") {
                let n: Vec<f64> = list.split(' ').filter_map(|value| value.parse().ok()).collect();
                let column = |i: usize| Vec3::new(n[i], n[i + 1], n[i + 2]);
                if n.len() != 12 {
                    return Err(wrong());
                }
                place = Matrix { x: column(0), y: column(3), z: column(6), origin: column(9) };
            }
            model.items.push((object, place));
        }
    }
    Ok(model)
}

impl Model {
    /// The object with this name.
    pub(super) fn named(&self, name: &str) -> Result<&Object> {
        let found = self.objects.iter().find(|object| object.name == name);
        found.ok_or_else(|| Error::argument(format!("the file has no object called {name}")))
    }

    /// How many triangles all objects have.
    pub(super) fn triangles(&self) -> usize {
        self.objects.iter().map(|object| object.triangles.len()).sum()
    }
}

impl Object {
    /// The volume inside the triangles: each one with the origin makes a tetrahedron, counted with its sign.
    pub(super) fn volume(&self) -> f64 {
        let six = |[a, b, c]: [usize; 3]| self.points[a].dot(self.points[b].cross(self.points[c]));
        self.triangles.iter().map(|triangle| six(triangle.0)).sum::<f64>() / 6.0
    }

    /// The area of the triangles with a material of their own.
    pub(super) fn painted_area(&self) -> f64 {
        let area = |[a, b, c]: [usize; 3]| {
            (self.points[b] - self.points[a]).cross(self.points[c] - self.points[a]).length() / 2.0
        };
        self.triangles.iter().filter(|triangle| triangle.1.is_some()).map(|triangle| area(triangle.0)).sum()
    }

    /// The painted triangles of a level face as a thin sheet on top of it, moved to `place`. Its outlines are the sides
    /// that belong to one painted triangle only.
    pub(super) fn paint(&self, shapes: &mut Shapes, place: &Matrix, thick: f64) -> Result<Body> {
        let painted = self.triangles.iter().filter(|triangle| triangle.1.is_some());
        let mut sides = BTreeSet::new();
        for ([a, b, c], _) in painted {
            sides.extend([(*a, *b), (*b, *c), (*c, *a)]);
        }
        let mut rim: Vec<(usize, usize)> = sides.iter().filter(|(a, b)| !sides.contains(&(*b, *a))).copied().collect();
        let height = rim.first().map_or(0.0, |side| place.point(self.points[side.0]).z);
        let mut borders = Vec::new();
        while let Some((first, mut next)) = rim.pop() {
            let mut corners = vec![first];
            while next != first {
                let found = rim.iter().position(|side| side.0 == next);
                let found = found.ok_or_else(|| Error::argument("a painted face without a closed outline"))?;
                corners.push(next);
                next = rim.swap_remove(found).1;
            }
            let corners: Vec<Vec3> = corners.iter().map(|corner| place.point(self.points[*corner])).collect();
            let corners: Vec<Vec3> = corners.iter().map(|p| at(p.x, p.y)).collect();
            borders.push(polygon(&corners)?);
        }
        // The outline around everything goes counter-clockwise and comes first.
        borders.sort_by_key(|border| {
            let twice: f64 = border.iter().map(|(_, s)| s.start_point().cross(s.end_point()).z).sum();
            (-twice) as i64
        });
        let borders: Vec<_> = (0..)
            .zip(borders)
            .map(|(k, border)| border.into_iter().map(|(number, piece)| (number + 1000 * k, piece)).collect())
            .collect();
        raise(shapes, &Frame { origin: Vec3::Z * height, ..Frame::WORLD }, &borders, thick)
    }
}
