// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the judged tests of the roundings by faces and rules share: the input bodies, their place and their faces.

use crate::judged::{Case, Ours};
use crate::parts::{Part, outline, placed, polygon, v};
use body::measure::{Patch, Thing, apart};
use body::{Body, Shapes, topology};
use feature::{Axis, End, Revolve, cone, moved, revolve, turn};
use geom::{Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// The plane y = 0 with x along x and y along z.
pub fn upright() -> Frame {
    Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// A prism along y from `from` to `to`; the corners are (x, z), counter-clockwise.
pub fn along_y(shapes: &mut Shapes, corners: &[(f64, f64)], from: f64, to: f64) -> Body {
    placed(shapes, upright(), &[polygon(corners)], -to, -from)
}

/// The corners (radius, z) turned once around the z axis.
pub fn turned(shapes: &mut Shapes, corners: &[(f64, f64)]) -> Result<Body> {
    spun(shapes, polygon(corners))
}

/// A border in (radius, z) turned once around the z axis.
pub fn spun(shapes: &mut Shapes, side: Border) -> Result<Body> {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place: upright(), borders: &[side], axis, start: 0.0, end: TAU, solid: true })
}

/// A round pin from one place to another.
pub fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// A prism of one outline of lines and arcs, from z = `from` to z = `to`.
pub fn raised(shapes: &mut Shapes, pieces: Vec<Segment>, from: f64, to: f64) -> Body {
    placed(shapes, Frame::WORLD, &[outline(pieces)], from, to)
}

/// Turned by `turn` = [ax, ay, az, degrees] about an axis through the origin, then moved by `at`.
fn place(case: &Case) -> Result<Matrix> {
    let [x, y, z, degrees]: [f64; 4] = case.list("turn").try_into().expect("an axis and an angle");
    let direction = v(x, y, z) * (1.0 / v(x, y, z).length());
    let mut matrix = turn(&Axis { origin: Vec3::ZERO, direction }, degrees.to_radians())?;
    let [a, b, c] = case.three("at");
    matrix.origin = matrix.origin + v(a, b, c);
    Ok(matrix)
}

/// The body of a case where it stands, and where its places are.
pub struct Input {
    pub part: Part,
    matrix: Matrix,
}

impl Input {
    /// Builds the plain body and puts it in its place. A failure here is never a refusal of the operation.
    pub fn new(case: &Case, make: impl FnOnce(&mut Shapes) -> Result<Body>) -> Result<Input> {
        let built = || -> Result<Input> {
            let mut shapes = Shapes::default();
            let matrix = place(case)?;
            let body = make(&mut shapes)?;
            let body = moved(&mut shapes, &body, &matrix)?;
            topology(&shapes, &body)?;
            Ok(Input { part: Part::new(shapes, body), matrix })
        };
        built().map_err(|error| Error::broken(format!("building the input: {error}")))
    }

    /// The face that runs through a place, which is given as the body stands before turning.
    pub fn face(&self, x: f64, y: f64, z: f64) -> u32 {
        let Part { shapes, body, topology } = &self.part;
        let point = Thing::Point(self.matrix.point(v(x, y, z)));
        let mut gaps: Vec<(f64, u32)> = (0..topology.faces.len())
            .map(|face| {
                let thing = Thing::Face { shapes, mesh: &body.mesh, topology, face };
                (apart(&thing, &point, &Matrix::IDENTITY).expect("a distance").distance, face as u32)
            })
            .collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(gaps[0].0 < 0.01 && gaps[1].0 > 0.05, "no single face at ({x}, {y}, {z}): {:?}", &gaps[..2]);
        gaps[0].1
    }

    /// The edge that runs through a place, which is given as the body stands before turning.
    pub fn edge(&self, x: f64, y: f64, z: f64) -> u32 {
        let point = Thing::Point(self.matrix.point(v(x, y, z)));
        let mut gaps: Vec<(f64, u32)> = (0..)
            .zip(&self.part.topology.edges)
            .map(|(number, edge)| {
                let thing = Thing::Edge(edge.curve.clone());
                (apart(&thing, &point, &Matrix::IDENTITY).expect("a distance").distance, number)
            })
            .collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(gaps[0].0 < 0.01 && gaps[1].0 > 0.05, "no single edge at ({x}, {y}, {z}): {:?}", &gaps[..2]);
        gaps[0].1
    }
}

/// Gives the judges the box of the exact faces in place of the box of the mesh, which is short by up to the 0.002 mm
/// that facets may lie beside their surface.
pub fn exact_box(shapes: &Shapes, body: &Body, mut ours: Ours) -> Result<Ours> {
    let parts = topology(shapes, body)?;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for face in 0..parts.faces.len() {
        let bounds = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        for (i, (a, b)) in [bounds.min.x, bounds.min.y, bounds.min.z]
            .into_iter()
            .zip([bounds.max.x, bounds.max.y, bounds.max.z])
            .enumerate()
        {
            (low[i], high[i]) = (low[i].min(a), high[i].max(b));
        }
    }
    for (name, value) in &mut ours.values {
        if name == "box" {
            *value = [low, high].concat();
        }
    }
    Ok(ours)
}
