// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a 3MF file can hold.

use crate::{Look, Unit};
use num::{Matrix, Vec2, Vec3};

/// A 3MF file with all that the core standard and its extensions for materials, production, slices and beam lattices say.
/// Lengths are in millimetres, whatever the unit of the file. Numbers in it say where something is in its list.
///
/// `Package::model` makes plain triangles of it, and `Package::of` makes a package of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    /// The unit in which the file counts.
    pub unit: Unit,
    /// Lines about the file, each with its name and text: Title, Designer, Application and others.
    pub facts: Vec<(String, String)>,
    /// Materials, colours and places on pictures, in groups.
    pub groups: Vec<Group>,
    /// Pictures that lie on surfaces.
    pub pictures: Vec<Wrap>,
    /// Objects that are cut into slices already.
    pub stacks: Vec<Stack>,
    /// Bodies, and assemblies of other objects.
    pub objects: Vec<Thing>,
    /// What is to be made.
    pub items: Vec<Placed>,
    /// A small picture of the whole, with its name: PNG or JPEG.
    pub thumbnail: Option<(String, Vec<u8>)>,
    /// What the file has and this package has not, one sentence for each kind of thing.
    pub left_out: Vec<String>,
}

/// Properties that a surface can have at a corner of a triangle.
#[derive(Clone, Debug, PartialEq)]
pub enum Group {
    /// Materials with a name and a colour. All corners of a triangle have the same one.
    Base(Vec<Look>),
    /// Colours of the screen, and how much covers what is behind. Between the corners they go over into each other.
    Colours(Vec<[u8; 4]>),
    /// Places on a picture, from 0 to 1 to the right and up.
    Places {
        /// Its number in `Package::pictures`.
        picture: usize,
        /// To the right, and up.
        places: Vec<[f64; 2]>,
    },
    /// Mixtures of materials.
    Mixed {
        /// The number of the group with the materials.
        base: usize,
        /// The materials that are mixed, by their numbers in that group.
        materials: Vec<usize>,
        /// How much of each one is in it, for every mixture.
        parts: Vec<Vec<f64>>,
    },
    /// Properties of several groups at once, one above the other.
    Several {
        /// The numbers of the groups, the lowest first.
        layers: Vec<usize>,
        /// How each layer behind the first one goes over what is below.
        blends: Vec<Blend>,
        /// For each entry its numbers in the layers.
        picks: Vec<Vec<usize>>,
    },
}

/// How a layer of colour goes over the one below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// As paint that covers as much as its colour says.
    #[default]
    Mix,
    /// The colours are multiplied, as with glass.
    Multiply,
}

/// One entry of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The number in `Package::groups`.
    pub group: usize,
    /// The numbers in that group: one for each corner of a triangle.
    pub entries: [usize; 3],
}

/// A picture for surfaces.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wrap {
    /// Its name in the file, with its folder: "3D/Textures/wood.png".
    pub name: String,
    /// The bytes of a PNG or JPEG file.
    pub data: Vec<u8>,
    /// What lies to the right and left of the picture, and above and below it.
    pub tiles: [Tile; 2],
}

/// What a picture shows beyond its border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tile {
    /// The same again.
    #[default]
    Wrap,
    /// The same as in a mirror.
    Mirror,
    /// The colour of the border.
    Clamp,
    /// Nothing.
    None,
}

/// An object of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// The name for people.
    pub name: String,
    /// The number of the part, as a company counts them; empty where it has none.
    pub number: String,
    /// What it is for.
    pub kind: Kind,
    /// Its look where a triangle has none of its own. All three entries are the same.
    pub pick: Option<Pick>,
    /// What it consists of.
    pub content: Content,
    /// A name that no other object of any file has (UUID), after the production extension.
    pub id: Option<String>,
    /// The file inside the package in which it stands, such as "3D/wheel.model"; `None` for the main one.
    pub file: Option<String>,
    /// Its slices: the number in `Package::stacks`.
    pub stack: Option<usize>,
    /// Its triangles only show it, and the slices are what is made.
    pub rough: bool,
}

/// What an object is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// A closed body that is made.
    #[default]
    Model,
    /// A body that holds another one up while it is made, filled as the printer likes.
    Support,
    /// The same, filled as a model.
    SolidSupport,
    /// A skin that does not close.
    Surface,
    /// Something that is not made by itself.
    Other,
}

/// What an object consists of.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Triangles, and beams.
    Mesh {
        /// In the coordinates of the object.
        points: Vec<Vec3>,
        /// The numbers of their points, counter-clockwise when seen from outside.
        triangles: Vec<[u32; 3]>,
        /// The look of each triangle, or none at all.
        picks: Vec<Option<Pick>>,
        /// Triangles that belong together, with a name.
        sets: Vec<Set>,
        /// Beams and balls between the points.
        lattice: Option<Box<Lattice>>,
    },
    /// Other objects at their places.
    Parts(Vec<Use>),
}

/// An object as a part of another one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Use {
    /// Its number in `Package::objects`.
    pub object: usize,
    /// Where it goes; `None` where it stays.
    pub place: Option<Matrix>,
    /// A name that nothing else has (UUID).
    pub id: Option<String>,
}

/// An object that is to be made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// Its number in `Package::objects`.
    pub object: usize,
    /// Where it goes; `None` where it stays.
    pub place: Option<Matrix>,
    /// The number of the part; empty where it has none.
    pub number: String,
    /// A name that nothing else has (UUID).
    pub id: Option<String>,
}

/// Members that belong together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Set {
    /// The name for people.
    pub name: String,
    /// The name for programs.
    pub key: String,
    /// Numbers of triangles, or of beams.
    pub members: Vec<usize>,
    /// Numbers of balls; only in a set of a lattice.
    pub balls: Vec<usize>,
}

/// Beams between the points of an object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lattice {
    /// Round bars.
    pub beams: Vec<Beam>,
    /// Balls on points.
    pub balls: Vec<Ball>,
    /// Beams and balls that belong together.
    pub sets: Vec<Set>,
    /// Beams that are shorter than this may be left out.
    pub shortest: f64,
    /// Another object at whose skin the beams end.
    pub clip: Option<Clip>,
    /// The number of an object that shows the lattice with triangles.
    pub shown: Option<usize>,
    /// The look of beams and balls without one of their own.
    pub pick: Option<Pick>,
}

/// A round bar, a cone when its ends differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// The numbers of the points at its ends.
    pub ends: [u32; 2],
    /// The radius at each end.
    pub radii: [f64; 2],
    /// How each end is closed.
    pub caps: [Cap; 2],
    /// Its look: the first two entries belong to its ends.
    pub pick: Option<Pick>,
}

/// The end of a beam.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    /// A whole ball around the point.
    #[default]
    Ball,
    /// Half a ball beyond the end.
    Half,
    /// Flat.
    Flat,
}

/// A ball on a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    /// The number of the point in its middle.
    pub point: u32,
    /// Its radius.
    pub radius: f64,
    /// Its look: the first entry.
    pub pick: Option<Pick>,
}

/// Where a lattice ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    /// Only what is in the object with this number stays.
    Inside(usize),
    /// Only what is outside of it stays.
    Outside(usize),
}

/// Slices, one on the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    /// The height at which the first slice begins.
    pub bottom: f64,
    /// From the lowest to the highest.
    pub slices: Vec<Slice>,
    /// Instead of slices of its own, the numbers of other stacks that lie on each other.
    pub others: Vec<usize>,
    /// The file inside the package in which it stands; `None` for the main one.
    pub file: Option<String>,
}

/// One slice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slice {
    /// The height at which it ends.
    pub top: f64,
    /// Its closed outlines, counter-clockwise around material and clockwise around holes; open ones only in a surface.
    pub outlines: Vec<Outline>,
}

/// An outline of a slice: the first point is there again at the end when it is closed.
pub type Outline = Vec<Vec2>;
