// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A closed mesh, and the ways from it to a body and back.

use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::HashMap;

/// A closed mesh of flat triangles, counter-clockwise as seen from outside: every edge has two triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lattice {
    /// The corners, in millimetres.
    pub points: Vec<Vec3>,
    /// Three numbers of points each.
    pub triangles: Vec<[u32; 3]>,
}

impl Lattice {
    /// The triangles of a solid. What lies on round faces stays as flat as the triangles are.
    pub fn of(body: &Body) -> Result<Lattice> {
        if !body.solid {
            return Err(Error::argument("a lattice of a surface body: it has to be a solid"));
        }
        body.mesh.check().map_err(|text| Error::argument(format!("a lattice of a body: {text}")))?;
        Ok(Lattice { points: body.mesh.points.clone(), triangles: body.mesh.triangles.clone() })
    }

    /// The mesh at another place, turned or mirrored. For a body of very many flat surfaces this is much quicker than to move
    /// the body, whose surfaces are looked up one by one among all others.
    ///
    /// `Argument` for a matrix that presses the mesh flat or has a number that is none, and for a mesh that names points
    /// which it does not have.
    pub fn moved(&self, matrix: &Matrix) -> Result<Lattice> {
        let size = matrix.x.cross(matrix.y).dot(matrix.z);
        if !(size.is_finite() && size != 0.0 && matrix.origin.is_finite()) {
            return Err(Error::argument("a lattice at another place: the matrix makes no body of it"));
        }
        if !self.has_its_points() {
            return Err(Error::argument("a lattice at another place: a triangle names a point which is not there"));
        }
        let turned = |[a, b, c]: [u32; 3]| if size < 0.0 { [a, c, b] } else { [a, b, c] };
        Ok(Lattice {
            points: self.points.iter().map(|point| matrix.point(*point)).collect(),
            triangles: self.triangles.iter().map(|triangle| turned(*triangle)).collect(),
        })
    }

    /// The mesh as a solid whose triangles lie on planes, for `body::cut` and its kin and for all writers of files.
    /// Triangles in a plane along two axes, as on the sides of a box, share one surface for each plane; every other
    /// triangle has one of its own. So a face of the body is a flat side, or one triangle.
    pub fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        self.check().map_err(|text| Error::argument(format!("a lattice as a body: {text}")))?;
        let mut mesh = Mesh { points: self.points.clone(), triangles: self.triangles.clone(), surfaces: Vec::new() };
        mesh.surfaces = planes(&mesh, None, shapes)?;
        Ok(Body { mesh, solid: true })
    }

    /// Whether every corner of every triangle is there.
    fn has_its_points(&self) -> bool {
        self.triangles.iter().all(|t| t.iter().all(|&corner| (corner as usize) < self.points.len()))
    }

    /// The volume inside of the triangles, in mm³. NaN for a triangle that names a point which is not there.
    pub fn volume(&self) -> f64 {
        if !self.has_its_points() {
            return f64::NAN;
        }
        // From the first point, so that a lattice far away from the origin loses no digits.
        let Some(&from) = self.points.first() else { return 0.0 };
        let six = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|corner| self.points[corner as usize] - from);
            a.dot(b.cross(c))
        };
        self.triangles.iter().map(six).sum::<f64>() / 6.0
    }

    /// The area of all triangles, in mm². NaN for a triangle that names a point which is not there.
    pub fn area(&self) -> f64 {
        if !self.has_its_points() {
            return f64::NAN;
        }
        let two = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|corner| self.points[corner as usize]);
            (b - a).cross(c - a).length()
        };
        self.triangles.iter().map(two).sum::<f64>() / 2.0
    }

    /// Whether it is closed: every number names a point, every point is a place, and every edge is used once in each
    /// direction. If not, the text says what is wrong first.
    pub fn check(&self) -> std::result::Result<(), String> {
        let count = self.points.len();
        // Beyond 1e100 the volume has no end
        if let Some(i) = self.points.iter().position(|p| ![p.x, p.y, p.z].iter().all(|x| x.abs() < 1e100)) {
            return Err(format!("point {i} is no place"));
        }
        // The edges that begin at each point, one behind the other.
        let mut start = vec![0u32; count + 1];
        for (i, t) in self.triangles.iter().enumerate() {
            if t.iter().any(|&corner| corner as usize >= count) || t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
                return Err(format!("triangle {i} has not three points"));
            }
            t.iter().for_each(|&corner| start[corner as usize + 1] += 1);
        }
        for i in 0..count {
            start[i + 1] += start[i];
        }
        let mut ends = vec![0u32; self.triangles.len() * 3];
        let mut next = start.clone();
        for t in &self.triangles {
            for k in 0..3 {
                let place = &mut next[t[k] as usize];
                ends[*place as usize] = t[(k + 1) % 3];
                *place += 1;
            }
        }
        for a in 0..count {
            let own = &mut ends[start[a] as usize..start[a + 1] as usize];
            own.sort_unstable();
            if let Some(twice) = own.windows(2).find(|pair| pair[0] == pair[1]) {
                return Err(format!("the edge from point {a} to point {} has more than two triangles", twice[0]));
            }
        }
        let from = |a: u32| &ends[start[a as usize] as usize..start[a as usize + 1] as usize];
        for a in 0..count as u32 {
            if let Some(b) = from(a).iter().find(|&&b| from(b).binary_search(&a).is_err()) {
                return Err(format!("the mesh is open between point {a} and point {b}"));
            }
        }
        Ok(())
    }
}

/// The number of a surface for every triangle. Those on the surface `plain`, which stands for "none yet", get a plane;
/// without `plain` all of them do.
pub fn planes(mesh: &Mesh, plain: Option<u32>, shapes: &mut Shapes) -> Result<Vec<u32>> {
    let mut level: HashMap<(usize, u64, bool), u32> = HashMap::new();
    let mut numbers = Vec::with_capacity(mesh.triangles.len());
    for (i, t) in mesh.triangles.iter().enumerate() {
        if let Some(own) = plain.and_then(|plain| mesh.surfaces.get(i).filter(|&&own| own != plain)) {
            numbers.push(*own);
            continue;
        }
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        let normal = (b - a).cross(c - a);
        let along = [[a.x, b.x, c.x], [a.y, b.y, c.y], [a.z, b.z, c.z]].iter().position(|[a, b, c]| a == b && b == c);
        let mut add = |normal: Vec3| -> Result<u32> {
            // A triangle without an area has no plane of its own; any plane through it does.
            let frame = Frame::around(a, normal).or_else(|| Frame::around(a, any_across(b - a, c - a)));
            let frame = frame.ok_or_else(|| Error::broken("a triangle of a lattice without a plane"))?;
            shapes.surfaces.push(Surface::Plane { frame });
            Ok(shapes.surfaces.len() as u32 - 1)
        };
        numbers.push(match along {
            Some(axis) => {
                let out = [normal.x, normal.y, normal.z][axis] >= 0.0;
                let height = [a.x, a.y, a.z][axis] + 0.0;
                match level.get(&(axis, height.to_bits(), out)) {
                    Some(&number) => number,
                    None => {
                        let number = add([Vec3::X, Vec3::Y, Vec3::Z][axis] * if out { 1.0 } else { -1.0 })?;
                        level.insert((axis, height.to_bits(), out), number);
                        number
                    }
                }
            }
            None => add(normal)?,
        });
    }
    Ok(numbers)
}

/// A direction at a right angle to the longer one of two that run along one line.
fn any_across(a: Vec3, b: Vec3) -> Vec3 {
    let long = if a.length() >= b.length() { a } else { b };
    let axis = if long.x.abs() <= long.y.abs().min(long.z.abs()) {
        Vec3::X
    } else if long.y.abs() <= long.z.abs() {
        Vec3::Y
    } else {
        Vec3::Z
    };
    long.cross(axis).unit().unwrap_or(Vec3::Z)
}
