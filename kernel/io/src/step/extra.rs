// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a file holds beside its bodies: single curves and points, layers, materials, properties, dimensions and
//! tolerances, and to what each of them belongs.

use super::pmi::Pmi;
use crate::exact::Color;
use geom::Segment;
use num::Vec3;

/// A part of a model: a product, or a piece of one of its bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    /// Its number in `Model::products`.
    pub product: usize,
    /// What it is in there.
    pub thing: Thing,
}

/// What a `Spot` names in its product. All numbers count from 0 in the tables of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    /// The product itself.
    Product,
    /// A number in `Product::bodies`.
    Body(usize),
    /// The body, and the number of the face in it.
    Face(usize, u32),
    /// The body, and the number of the edge in it.
    Edge(usize, u32),
    /// The body, and the number of the corner in it.
    Corner(usize, u32),
    /// A number in `Extra::singles`.
    Single(usize),
}

/// Everything that a file holds beside products and bodies. Empty for a file that has nothing else.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    /// Curves and points that belong to no body.
    pub singles: Vec<Single>,
    /// How edges lie in the parameters of their surfaces; only when `Reading::curves_on_surfaces` asks for them.
    pub traces: Vec<Trace>,
    /// The layers, in the order of the file.
    pub layers: Vec<Layer>,
    /// What the parts are made of.
    pub materials: Vec<Material>,
    /// Numbers and texts that somebody gave to a part, and those by which a file can be checked, such as its volume.
    pub properties: Vec<Property>,
    /// Other files that this one names.
    pub documents: Vec<Document>,
    /// What the file says not to show.
    pub hidden: Vec<Spot>,
    /// Dimensions, tolerances and datums.
    pub pmi: Pmi,
}

/// A curve or a point that belongs to no body.
#[derive(Clone, Debug, PartialEq)]
pub struct Single {
    /// The number of its product.
    pub product: usize,
    /// Free text, mostly empty.
    pub name: String,
    /// `None` where the file has none.
    pub color: Option<Color>,
    /// Where it is, in the coordinates of the product.
    pub shape: Shape,
}

/// The place of a `Single`.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// In millimetres.
    Point(Vec3),
    /// The pieces of a curve, each beginning where the one before ends.
    Curve(Vec<Segment>),
}

/// An edge in the parameters of the surface of one of its faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// The face.
    pub spot: Spot,
    /// The number of the edge in the same body.
    pub edge: u32,
    /// u of the surface is its x and v its y; z is 0. It runs in the direction of the edge.
    pub path: Segment,
    /// How far it lies beside the edge in space, in millimetres, at 13 places.
    pub gap: f64,
}

/// A layer, by which things are shown and hidden together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    /// Often only a number.
    pub name: String,
    /// Free text.
    pub about: String,
    /// What lies on it.
    pub on: Vec<Spot>,
}

/// What a part is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    /// Such as "Steel".
    pub name: String,
    /// Free text.
    pub about: String,
    /// In grams per cubic centimetre. `None` where the file does not say it.
    pub density: Option<f64>,
    /// The products that are made of it.
    pub on: Vec<Spot>,
}

/// A number or a text that belongs to a part.
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// What the file calls it, such as "volume measure".
    pub name: String,
    /// What it is.
    pub value: Value,
    /// To what it belongs.
    pub on: Spot,
}

/// The value of a `Property`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Free text.
    Text(String),
    /// A number without a unit, or with one that is not known here.
    Number(f64),
    /// In millimetres.
    Length(f64),
    /// In square millimetres.
    Area(f64),
    /// In cubic millimetres.
    Volume(f64),
    /// A place, in millimetres.
    Place(Vec3),
}

/// Another file that this one names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    /// The name of the file.
    pub name: String,
    /// What the file says about it: its format, or where it lies.
    pub about: String,
    /// The products that are described there.
    pub on: Vec<Spot>,
}
