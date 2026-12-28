// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies without a history: boxes, cylinders and what comes out when they are joined and cut.
//!
//! Everything here takes millimetres. Fusion gets centimetres.

use crate::flat::{Ray, Rectangle, Span, Xy, Xyz};
use cad::python::hypot;
use cad::*;

/// So long are the sides of a box that stands for everything on one side of a plane.
const HALF_SPACE: f64 = 200.0;

/// The error of a step that came to nothing.
#[track_caller]
pub fn failed(text: impl Into<String>) -> Stop {
    Stop::new("FxError", text)
}

/// Makes temporary bodies. They stand in no component until `parts::add_bodies` puts them into one.
#[derive(Clone, Debug)]
pub struct Bench {
    near: Thing,
}

impl Bench {
    /// Any object of the open document will do.
    pub fn new(near: &Thing) -> Bench {
        Bench { near: near.clone() }
    }

    /// The original asks for the maker of temporary bodies before each step.
    #[track_caller]
    fn manager(&self) -> Result<TemporaryBRepManager> {
        TemporaryBRepManager::get(&self.near)
    }

    /// A box around its middle. The first two sizes are those along the two directions, the third one stands on both.
    #[track_caller]
    pub fn turned_box(&self, centre: Xyz, along: Xyz, across: Xyz, size: Xyz) -> Result<BRepBody> {
        let shape = OrientedBoundingBox3D::create(
            &at(centre),
            &vector(along[0], along[1], along[2]),
            &vector(across[0], across[1], across[2]),
            mm(size[0]),
            mm(size[1]),
            mm(size[2]),
        )?;
        self.manager()?.create_box(&shape)
    }

    /// A box along a ray: from where to where along it, to its left, and in height.
    #[track_caller]
    pub fn block(&self, ray: Ray, r: Span, s: Span, z: Span) -> Result<BRepBody> {
        if !(r[1] > r[0] && s[1] > s[0] && z[1] > z[0]) {
            return Err(failed(format!("box_rs: empty box {ray:?} {r:?} {s:?} {z:?}")));
        }
        let centre = ray.lift(0.5 * (r[0] + r[1]), 0.5 * (s[0] + s[1]), 0.5 * (z[0] + z[1]));
        self.turned_box(centre, flat(ray.along), flat(ray.left), [r[1] - r[0], s[1] - s[0], z[1] - z[0]])
    }

    /// A box on a rectangle.
    #[track_caller]
    pub fn on_rectangle(&self, base: &Rectangle, z: Span) -> Result<BRepBody> {
        let [x, y] = base.centre;
        let size = [base.length, base.width, z[1] - z[0]];
        self.turned_box([x, y, 0.5 * (z[0] + z[1])], flat(base.along), flat(base.across), size)
    }

    /// A round bar from one point to another, with a radius at each end.
    #[track_caller]
    pub fn cone(&self, from: Xyz, first: f64, to: Xyz, second: f64) -> Result<BRepBody> {
        self.manager()?.create_cylinder_or_cone(&at(from), mm(first), &at(to), mm(second))
    }

    /// A round bar of the same thickness everywhere.
    #[track_caller]
    pub fn cylinder(&self, from: Xyz, to: Xyz, radius: f64) -> Result<BRepBody> {
        self.cone(from, radius, to, radius)
    }

    /// An upright cylinder.
    #[track_caller]
    pub fn post(&self, [x, y]: Xy, radius: f64, [low, high]: Span) -> Result<BRepBody> {
        self.cylinder([x, y, low], [x, y, high], radius)
    }

    /// A bar whose section is an ellipse. Its long axis lies in the direction `wide`.
    #[track_caller]
    pub fn oval(&self, from: Xyz, to: Xyz, long: f64, short: f64, wide: Xy) -> Result<BRepBody> {
        let wide = vector(wide[0], wide[1], 0.0);
        let manager = self.manager()?;
        manager.create_elliptical_cylinder_or_cone(&at(from), mm(long), mm(short), &at(to), mm(long), &wide)
    }

    /// A ball.
    #[track_caller]
    pub fn ball(&self, centre: Xyz, radius: f64) -> Result<BRepBody> {
        self.manager()?.create_sphere(&at(centre), mm(radius))
    }

    /// Everything on that side of a plane to which `toward` points, a direction of length 1. In truth it is a big box.
    #[track_caller]
    pub fn half_space(&self, foot: Xyz, toward: Xyz) -> Result<BRepBody> {
        let slope = hypot(toward[0], toward[1]);
        let across = if slope > 1e-9 { [-toward[1] / slope, toward[0] / slope, 0.0] } else { [1.0, 0.0, 0.0] };
        let middle = |i: usize| foot[i] + toward[i] * HALF_SPACE / 2.0;
        self.turned_box([middle(0), middle(1), middle(2)], toward, across, [HALF_SPACE; 3])
    }

    /// A ring around the axis, or a disc when its inner radius is 0.
    #[track_caller]
    pub fn ring(&self, r: Span, z: Span) -> Result<BRepBody> {
        let ring = self.post([0.0, 0.0], r[1], z)?;
        if r[0] > 0.0 {
            self.cut(&ring, &self.post([0.0, 0.0], r[0], beyond(z))?)?;
        }
        Ok(ring)
    }

    /// A wire along some points, with a ball at every bend.
    #[track_caller]
    pub fn wire(&self, points: &[Xyz], radius: f64) -> Result<BRepBody> {
        if points.len() < 2 {
            return Err(failed("rod: need >= 2 points"));
        }
        let mut wire = None;
        for (i, ends) in points.windows(2).enumerate() {
            let [from, to] = [ends[0], ends[1]];
            if hypot(hypot(to[0] - from[0], to[1] - from[1]), to[2] - from[2]) < 1e-6 {
                continue;
            }
            let piece = self.cylinder(from, to, radius)?;
            let whole = match wire.take() {
                None => piece,
                Some(whole) => {
                    self.join(&whole, &piece)?;
                    whole
                }
            };
            if i + 2 < points.len() {
                self.join(&whole, &self.ball(to, radius)?)?;
            }
            wire = Some(whole);
        }
        wire.ok_or_else(|| failed("rod: all segments degenerate"))
    }

    /// Adds the second body to the first one.
    #[track_caller]
    pub fn join(&self, body: &BRepBody, more: &BRepBody) -> Result<()> {
        self.change(body, more, BooleanTypes::UnionBooleanType, "union")
    }

    /// Takes the second body away from the first one.
    #[track_caller]
    pub fn cut(&self, body: &BRepBody, tool: &BRepBody) -> Result<()> {
        self.change(body, tool, BooleanTypes::DifferenceBooleanType, "difference")
    }

    /// Leaves of the first body what lies in the second one.
    #[track_caller]
    pub fn keep(&self, body: &BRepBody, within: &BRepBody) -> Result<()> {
        self.change(body, within, BooleanTypes::IntersectionBooleanType, "intersection")
    }

    #[track_caller]
    fn change(&self, body: &BRepBody, tool: &BRepBody, how: BooleanTypes, name: &str) -> Result<()> {
        match self.manager()?.boolean_operation(body, tool, how)? {
            true => Ok(()),
            false => Err(failed(format!("temporary {name} failed"))),
        }
    }

    /// The same body once more, without history.
    #[track_caller]
    pub fn copy(&self, body: &BRepBody) -> Result<BRepBody> {
        self.manager()?.copy(body)
    }

    /// The body of a component, not as it is seen through an occurrence, as a temporary body.
    #[track_caller]
    pub fn copy_native(&self, body: &BRepBody) -> Result<BRepBody> {
        let manager = self.manager()?;
        let native = body.native_object()?;
        manager.copy(native.as_ref().unwrap_or(body))
    }

    /// Moves a temporary body.
    #[track_caller]
    pub fn place(&self, body: &BRepBody, matrix: &Matrix3D) -> Result<()> {
        match self.manager()?.transform(body, matrix)? {
            true => Ok(()),
            false => Err(failed("TemporaryBRepManager.transform failed")),
        }
    }

    /// Moves a temporary body without turning it.
    #[track_caller]
    pub fn shift(&self, body: &BRepBody, way: Xyz) -> Result<()> {
        let matrix = unmoved()?;
        matrix.set_translation(&vector(mm(way[0]), mm(way[1]), mm(way[2])))?;
        self.place(body, &matrix)
    }
}

/// Reaches 1 mm further to both ends, so that a tool goes through.
pub fn beyond([low, high]: Span) -> Span {
    [low - 1.0, high + 1.0]
}

fn at([x, y, z]: Xyz) -> Point3D {
    point(mm(x), mm(y), mm(z))
}

fn flat([x, y]: Xy) -> Xyz {
    [x, y, 0.0]
}

/// In cubic millimetres.
#[track_caller]
pub fn volume(body: &BRepBody) -> Result<f64> {
    Ok(body.volume()? * 1000.0)
}

/// The height of a body, from its lowest to its highest point.
#[track_caller]
pub fn height(body: &BRepBody) -> Result<Span> {
    let bounds = body.bounding_box()?;
    Ok([bounds.min_point()?.z()? * 10.0, bounds.max_point()?.z()? * 10.0])
}
