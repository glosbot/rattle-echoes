// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Mocks: bodies that stand for what is bought, so that one sees whether everything has room. They are never printed.

use crate::base::Base;
use crate::contract::Entry;
use crate::flat::{DRAWER, Rectangle, Span, Xy, Xyz, both_sides, rectangle};
use crate::looks::{Look, paint};
use crate::parts::{add_bodies, add_body, new_component, plate};
use crate::shapes::Shape;
use crate::solids::Bench;
use cad::*;

/// The colour of a mock that has none of its own.
pub const ORANGE: [i64; 3] = [255, 128, 0];
/// Copper: coils, wires and antennas.
pub const COPPER: [i64; 3] = [200, 120, 50];
const PURPLE: [i64; 3] = [140, 60, 200];

/// The wire of the drawer's spring, 0.45 × 5 × 10.
const SPRING_WIRE: f64 = 0.45;

/// Something that is bought.
#[derive(Clone, Debug, PartialEq)]
pub struct Mock {
    /// The name of its body.
    pub name: String,
    /// What it looks like.
    pub form: Form,
    /// Its colour.
    pub rgb: [i64; 3],
}

/// The form of a mock.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Put together from pieces.
    Solid(Shape),
    /// A board of any outline with holes. It is drawn in a component of its own.
    Board {
        /// Its edge.
        outline: Vec<Xy>,
        /// In height.
        z: Span,
        /// What the holes take away.
        holes: Vec<Shape>,
    },
}

impl Mock {
    /// A mock that is put together from pieces.
    pub fn new(name: impl Into<String>, shape: Shape, rgb: [i64; 3]) -> Mock {
        Mock { name: name.into(), form: Form::Solid(shape), rgb }
    }

    /// Puts it into the document.
    pub fn build(&self, bench: &Bench, component: &Component) -> Result<()> {
        let name = &self.name;
        let body = match &self.form {
            Form::Solid(shape) => add_body(component, &shape.build(bench)?, name)?,
            Form::Board { outline, z, holes } => {
                let own = new_component(component, name)?.component()?;
                let board = plate(&own, outline, *z, name)?;
                if !holes.is_empty() {
                    drill(bench, &own, &board, holes, name)?;
                }
                board.set_name(name)?;
                board
            }
        };
        paint(&body, &Look::plain(self.rgb))?;
        // The original keeps the volume in its record of the build.
        body.volume()?;
        match body.is_solid()? {
            true => Ok(()),
            false => Err(Stop::runtime(format!("mock {name} is not solid"))),
        }
    }
}

fn drill(bench: &Bench, component: &Component, board: &BRepBody, holes: &[Shape], name: &str) -> Result<()> {
    let tools = holes.iter().map(|hole| hole.build(bench)).collect::<Result<Vec<_>>>()?;
    let tools = add_bodies(component, &tools, &format!("{name} holes"))?;
    let all = ObjectCollection::create(component)?;
    for tool in &tools {
        all.add(tool.thing())?;
    }
    let input = component.features()?.combine_features()?.create_input(board, &all)?;
    input.set_operation(FeatureOperations::CutFeatureOperation)?;
    input.set_is_keep_tool_bodies(false)?;
    component.features()?.combine_features()?.add(&input)?;
    Ok(())
}

/// The battery, 41.5 × 24.8 × 10.1, measured on one sample.
pub fn battery(centre: Xy, size: Xyz, degrees: f64, z: Span) -> Result<Mock> {
    Ok(Mock::new("MOCK_PACK_LIPO_1000", lying(centre, size, degrees, z)?, ORANGE))
}

/// A box that lies like the battery.
pub fn lying(centre: Xy, [length, width, _]: Xyz, degrees: f64, z: Span) -> Result<Shape> {
    let base = Rectangle::from_corners(&rectangle(centre, length, width, degrees));
    Ok(Shape::OnRectangle(base.map_err(|text| Stop::new("FxError", text))?, z))
}

/// The steel spring that pushes the drawer out. It is hollow, because the pins of the Lid and of the drawer reach into
/// it.
pub fn spring(base: &Base) -> Result<Mock> {
    let spring = base.at("drawer.spring")?;
    let [from, to] = spring.span("d")?;
    let radius = spring.number("od")? / 2.0;
    let (s, z) = (spring.number("t")?, spring.number("z")?);
    let coil = Shape::Bore { ray: DRAWER, r: [from, to], s, z, radius };
    let inside = Shape::Bore { ray: DRAWER, r: [from - 1.0, to + 1.0], s, z, radius: radius - SPRING_WIRE };
    Ok(Mock::new("MOCK_SPRING_STEEL", coil.without(vec![inside]), ORANGE))
}

/// What lies in the drawer: blocks that stand for a small pendant with its ribbon and its bail.
pub fn drawer_filling(base: &Base) -> Result<Mock> {
    let piece = |part: &Entry| match part.find("kind") {
        Some(_) => Ok(Shape::Bore {
            ray: DRAWER,
            r: part.span("d")?,
            s: part.number("t_c")?,
            z: part.number("z_ax")?,
            radius: part.number("r")?,
        }),
        None => Shape::block(DRAWER, part.span("d")?, part.span("t")?, part.span("z")?),
    };
    let parts = base.extra("drawer_fill_blocks")?.list("")?;
    let whole = Shape::joined(parts.iter().map(piece).collect::<Result<_>>()?)?;
    Ok(Mock::new("MOCK_DRAWER_FILL_PLACEHOLDER", whole, PURPLE))
}

/// A screw that stands upright: its head and its shank, each with a radius and in height.
pub fn screw(at: Xy, head: (f64, Span), shank: (f64, Span)) -> Result<Shape> {
    Shape::joined(vec![Shape::post(at, head.0, head.1), Shape::post(at, shank.0, shank.1)])
}

/// An upright sleeve with a hole through it.
pub fn sleeve(at: Xy, radius: f64, z: Span, hole: f64, through: Span) -> Shape {
    Shape::post(at, radius, z).without(vec![Shape::post(at, hole, through)])
}

/// A flat coil on the Lid, with its length along the drawer.
pub fn coil(name: &str, [d, t]: Xy, [length, width]: Xy, z: Span) -> Result<Mock> {
    let ([d0, d1], [t0, t1]) = (both_sides(length / 2.0), both_sides(width / 2.0));
    Ok(Mock::new(name, Shape::block(DRAWER, [d + d0, d + d1], [t + t0, t + t1], z)?, COPPER))
}
