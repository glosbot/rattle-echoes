// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The pieces that are put on and taken away, as data. The plans of the parts are made of them; `build` turns one into a
//! body.

use crate::flat::{Ray, Rectangle, Span, Xy, Xyz, both_sides};
use crate::solids::{Bench, beyond};
use cad::python::hypot;
use cad::{BRepBody, Result, Stop};
use num::functions::tan;

/// A piece, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A box along a ray, see `block`. With `within`, only what lies between two radii.
    Block {
        /// The ray.
        ray: Ray,
        /// Along the ray.
        r: Span,
        /// To its left.
        s: Span,
        /// In height.
        z: Span,
        /// Between which radii around the pendant's axis.
        within: Option<Span>,
    },
    /// A box on any rectangle.
    OnRectangle(Rectangle, Span),
    /// An upright cylinder.
    Post {
        /// Where it stands.
        at: Xy,
        /// Its radius.
        radius: f64,
        /// In height.
        z: Span,
    },
    /// An upright cylinder that grows wider or narrower from its lower end to its upper one.
    Funnel {
        /// Where it stands.
        at: Xy,
        /// At the lower and at the upper end.
        radius: Span,
        /// In height.
        z: Span,
    },
    /// A whole ring around the axis: its two radii, and in height.
    Ring(Span, Span),
    /// A piece of a ring, see `sector`.
    Sector {
        /// Its inner and outer radius.
        r: Span,
        /// Between which rays.
        degrees: Span,
        /// In height.
        z: Span,
    },
    /// A cylinder that lies along a ray.
    Bore {
        /// The ray.
        ray: Ray,
        /// Along the ray.
        r: Span,
        /// How far to its left.
        s: f64,
        /// At which height.
        z: f64,
        /// Its radius.
        radius: f64,
    },
    /// The raised field around a button.
    Field(Field),
    /// The slot in which a button moves.
    Slot(Slot),
    /// A wire along some points.
    Wire(Vec<Xyz>, f64),
    /// The first piece without the others.
    Without(Box<Shape>, Vec<Shape>),
    /// All of them as one.
    Joined(Vec<Shape>),
    /// What of a piece lies on that side of a plane to which the second vector, of length 1, points. The first is a
    /// point of the plane.
    Beside(Box<Shape>, Xyz, Xyz),
}

impl Shape {
    /// A box along a ray: from where to where along it, to its left, and in height.
    #[track_caller]
    pub fn block(ray: Ray, r: Span, s: Span, z: Span) -> Result<Shape> {
        Shape::block_within(ray, r, s, z, None)
    }

    /// Such a box, of which only what lies between two radii is there.
    #[track_caller]
    pub fn block_within(ray: Ray, r: Span, s: Span, z: Span, within: Option<Span>) -> Result<Shape> {
        if r[1] > r[0] && s[1] > s[0] && z[1] > z[0] {
            return Ok(Shape::Block { ray, r, s, z, within });
        }
        Err(Stop::value(format!("BoxRS: empty {r:?} {s:?} {z:?}")))
    }

    /// A box on four corners.
    #[track_caller]
    pub fn on_corners(corners: &[Xy], z: Span) -> Result<Shape> {
        let base = Rectangle::from_corners(corners).map_err(|text| Stop::new("FxError", text))?;
        Ok(Shape::OnRectangle(base, z))
    }

    /// An upright cylinder.
    pub fn post(at: Xy, radius: f64, z: Span) -> Shape {
        Shape::Post { at, radius, z }
    }

    /// A ring around the axis.
    pub fn ring(r: Span, z: Span) -> Shape {
        Shape::Ring(r, z)
    }

    /// A piece of a ring between two rays less than 90° apart.
    #[track_caller]
    pub fn sector(r: Span, degrees: Span, z: Span) -> Result<Shape> {
        let wide = degrees[1] - degrees[0];
        if 0.0 < wide && wide < 90.0 {
            return Ok(Shape::Sector { r, degrees, z });
        }
        Err(Stop::value(format!("AnnSector: span {degrees:?}")))
    }

    /// All of them as one.
    #[track_caller]
    pub fn joined(pieces: Vec<Shape>) -> Result<Shape> {
        if pieces.is_empty() {
            return Err(Stop::value("Union: no parts"));
        }
        Ok(Shape::Joined(pieces))
    }

    /// This piece without some others.
    pub fn without(self, others: Vec<Shape>) -> Shape {
        Shape::Without(Box::new(self), others)
    }

    /// What of it lies on that side of a plane to which `toward` points.
    pub fn beside(self, foot: Xyz, toward: Xyz) -> Shape {
        Shape::Beside(Box::new(self), foot, toward)
    }

    /// Makes the body.
    pub fn build(&self, bench: &Bench) -> Result<BRepBody> {
        match self {
            Shape::Block { ray, r, s, z, within } => {
                let block = bench.block(*ray, *r, *s, *z)?;
                if let Some(within) = within {
                    bench.keep(&block, &bench.ring(*within, beyond(*z))?)?;
                }
                Ok(block)
            }
            Shape::OnRectangle(base, z) => bench.on_rectangle(base, *z),
            Shape::Post { at, radius, z } => bench.post(*at, *radius, *z),
            Shape::Funnel { at: [x, y], radius, z } => bench.cone([*x, *y, z[0]], radius[0], [*x, *y, z[1]], radius[1]),
            Shape::Ring(r, z) => bench.ring(*r, *z),
            Shape::Sector { r, degrees, z } => sector(bench, *r, *degrees, *z),
            Shape::Bore { ray, r, s, z, radius } => {
                bench.cylinder(ray.lift(r[0], *s, *z), ray.lift(r[1], *s, *z), *radius)
            }
            Shape::Field(field) => field.build(bench),
            Shape::Slot(slot) => slot.build(bench),
            Shape::Wire(points, radius) => bench.wire(points, *radius),
            Shape::Without(whole, tools) => {
                let body = whole.build(bench)?;
                for tool in tools {
                    bench.cut(&body, &tool.build(bench)?)?;
                }
                Ok(body)
            }
            Shape::Joined(pieces) => {
                let (first, others) = pieces.split_first().ok_or_else(|| Stop::value("Union: no parts"))?;
                let body = first.build(bench)?;
                for piece in others {
                    bench.join(&body, &piece.build(bench)?)?;
                }
                Ok(body)
            }
            Shape::Beside(whole, foot, toward) => {
                let body = whole.build(bench)?;
                bench.keep(&body, &bench.half_space(*foot, *toward)?)?;
                Ok(body)
            }
        }
    }
}

/// A ring, of which two large boxes leave what is to the left of the first ray and to the right of the second one.
fn sector(bench: &Bench, r: Span, degrees: Span, z: Span) -> Result<BRepBody> {
    let ring = bench.ring(r, z)?;
    let far = 2.0 * r[1] + 10.0;
    bench.keep(&ring, &bench.block(Ray::at(degrees[0]), [0.0, far], [0.0, far], beyond(z))?)?;
    bench.keep(&ring, &bench.block(Ray::at(degrees[1]), [0.0, far], [-far, 0.0], beyond(z))?)?;
    Ok(ring)
}

/// The raised field around a button on the outside of the shell. Seen from outside it is a D that lies on its back: flat
/// flanks from the rear of the shell up to a half circle. The shell is printed with its front side down, so the half
/// circle leans back to the shell.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Where the button is.
    pub ray: Ray,
    /// From inside the wall to the outer face of the field.
    pub r: Span,
    /// Half its width, which is also the radius of the half circle.
    pub radius: f64,
    /// The height of the half circle's centre at the outer face.
    pub centre: f64,
    /// Where it begins at the rear.
    pub foot: f64,
    /// How much it leans, in degrees; 45 is as steep as it can be printed.
    pub slope: f64,
    /// The rounding of the outer face at both flanks.
    pub rounding: f64,
}

impl Field {
    fn build(&self, bench: &Bench) -> Result<BRepBody> {
        let Field { ray, r: [inner, outer], radius, centre, foot, rounding, .. } = *self;
        let rise = tan(self.slope.to_radians());
        let steep = hypot(rise, 1.0);
        let top = centre + radius + rise * (outer - inner) + 1.0;

        let body = bench.block(ray, [inner, outer], both_sides(radius), [foot, top])?;
        let above = [rise * ray.along[0] / steep, rise * ray.along[1] / steep, 1.0 / steep];
        bench.cut(&body, &bench.half_space(ray.lift(outer, 0.0, centre), above)?)?;

        // The leaning half circle: a bar across the wall whose section is an ellipse, so that it looks round from
        // outside.
        let past = radius + 2.0;
        let front = ray.lift(outer + past, 0.0, centre - rise * past);
        let back = ray.lift(inner - past, 0.0, centre + rise * (outer - inner + past));
        let crown = bench.oval(front, back, radius, radius / steep, ray.left)?;
        bench.keep(&crown, &bench.block(ray, [inner, outer], both_sides(radius + 1.0), [foot, top])?)?;
        bench.join(&body, &crown)?;

        if rounding > 0.0 {
            bench.keep(&body, &self.rounded_plan(bench, beyond([foot, top]))?)?;
        }
        Ok(body)
    }

    /// The field as seen from the front, with its two rounded edges.
    fn rounded_plan(&self, bench: &Bench, z: Span) -> Result<BRepBody> {
        let Field { ray, r: [inner, outer], radius, rounding, .. } = *self;
        let plan = bench.block(ray, [inner - 1.0, outer], both_sides(radius - rounding), z)?;
        let behind = [inner - 1.0, outer - rounding];
        bench.join(&plan, &bench.block(ray, behind, both_sides(radius + 0.01), z)?)?;
        for side in [-1.0, 1.0] {
            let edge = ray.place(outer - rounding, side * (radius - rounding));
            bench.join(&plan, &bench.post(edge, rounding, z)?)?;
        }
        Ok(plan)
    }
}

/// The slot in which the button moves. It is open to the rear, so that the switch can come in from there, and round at
/// its other end. At the outer face it grows wider.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// Where the button is.
    pub ray: Ray,
    /// Through the wall.
    pub r: Span,
    /// Half its width.
    pub radius: f64,
    /// The height of the button's middle.
    pub centre: f64,
    /// Where it begins at the rear.
    pub foot: f64,
    /// The outer face of the field.
    pub face: f64,
    /// By how much it is wider at that face, at 45°.
    pub lead_in: f64,
}

impl Slot {
    fn build(&self, bench: &Bench) -> Result<BRepBody> {
        let Slot { ray, r, radius, centre, foot, .. } = *self;
        let slot = bench.block(ray, r, both_sides(radius), [foot, centre])?;
        bench.join(&slot, &bench.cylinder(ray.lift(r[0], 0.0, centre), ray.lift(r[1], 0.0, centre), radius)?)?;
        if self.lead_in > 0.0 {
            self.widen(bench, &slot)?;
        }
        Ok(slot)
    }

    /// Adds a cone around the round end and a wedge at each flank.
    fn widen(&self, bench: &Bench, slot: &BRepBody) -> Result<()> {
        let Slot { ray, r: [_, outer], radius, centre, foot, face, lead_in } = *self;
        let start = face - lead_in;
        if outer <= start {
            return Err(Stop::value(format!("USlot: rb {outer:.3} does not reach the lead-in start {start:.3}")));
        }
        let wider = radius + (outer - start);
        bench.join(slot, &bench.cone(ray.lift(start, 0.0, centre), radius, ray.lift(outer, 0.0, centre), wider)?)?;
        for side in [-1.0, 1.0] {
            let flank = [side * radius, side * (wider + 0.1)];
            let flank = [flank[0].min(flank[1]), flank[0].max(flank[1])];
            let wedge = bench.block(ray, [start - 0.01, outer], flank, [foot, centre])?;
            let outward = |i: usize| 0.5_f64.sqrt() * (ray.along[i] - side * ray.left[i]);
            let toward = [outward(0), outward(1), 0.0];
            bench.keep(&wedge, &bench.half_space(ray.lift(start, side * radius, centre), toward)?)?;
            bench.join(slot, &wedge)?;
        }
        Ok(())
    }
}
