// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a DXF file holds: layers, line types, text styles, blocks and entities, with all lengths in millimetres.

use super::Corner;
use geom::{Frame, Segment};
use num::Vec3;

/// The units in which the numbers of a file count. The kernel keeps millimetres; only the file has others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// The file names no units. Its numbers are taken for millimetres, unless [`read_in`](super::read_in) says something
    /// else.
    None,
    #[default]
    /// Millimetres.
    Millimetres,
    /// Centimetres.
    Centimetres,
    /// Metres.
    Metres,
    /// Inches of 25.4 mm.
    Inches,
    /// Feet of 12 inches.
    Feet,
    /// Another number of the table for `$INSUNITS`, from miles to parsecs.
    Other(u8),
}

impl Units {
    /// Millimetres in each unit, by the table of `$INSUNITS`, 1 to 21.
    const SIZES: [f64; 21] = [
        25.4,
        304.8,
        1_609_344.0,
        1.0,
        10.0,
        1000.0,
        1e6,
        25.4e-6,
        0.0254,
        914.4,
        1e-7,
        1e-6,
        1e-3,
        100.0,
        1e4,
        1e5,
        1e12,
        149_597_870_700_000.0,
        9_460_730_472_580_800_000.0,
        // 648000 / π astronomical units
        3.085_677_581_491_367_3e19,
        // A foot of the old survey of the United States
        1_200_000.0 / 3937.0,
    ];

    /// The units with this number in `$INSUNITS`.
    pub fn of_number(number: i64) -> Option<Units> {
        Some(match number {
            0 => Units::None,
            1 => Units::Inches,
            2 => Units::Feet,
            4 => Units::Millimetres,
            5 => Units::Centimetres,
            6 => Units::Metres,
            3 | 7..=21 => Units::Other(number as u8),
            _ => return None,
        })
    }

    /// The number of the units in `$INSUNITS`.
    pub fn number(self) -> u8 {
        match self {
            Units::None => 0,
            Units::Inches => 1,
            Units::Feet => 2,
            Units::Millimetres => 4,
            Units::Centimetres => 5,
            Units::Metres => 6,
            Units::Other(number) => number,
        }
    }

    /// How many millimetres one of them has: 1 when there are none, or when `Other` has a number that is not in the
    /// table.
    pub fn millimetres(self) -> f64 {
        match self.number() {
            0 => 1.0,
            number => Units::SIZES.get(usize::from(number) - 1).copied().unwrap_or(1.0),
        }
    }
}

/// The colour of a layer or an entity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colour {
    /// That of its layer.
    #[default]
    ByLayer,
    /// That of the insert that shows its block.
    ByBlock,
    /// A number of the table of colours, 1 to 255: 1 red, 2 yellow, 3 green, 4 cyan, 5 blue, 6 magenta, and 7 white or
    /// black, whichever is seen.
    Index(u8),
    /// Red, green and blue.
    Rgb([u8; 3]),
}

/// How wide a line is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Width {
    /// As its layer says.
    #[default]
    ByLayer,
    /// As the insert says that shows its block.
    ByBlock,
    /// What the program takes when nothing is said.
    Usual,
    /// In millimetres on paper, whatever the units are: 0 to 2.11.
    Of(f64),
}

/// A layer: a name under which entities belong together, and their look.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerStyle {
    /// Its name. DXF takes small and capital letters for the same.
    pub name: String,
    /// `ByLayer` and `ByBlock` have no meaning here and are written as 7.
    pub colour: Colour,
    /// The name of its line type; `Continuous` is a whole line.
    pub linetype: String,
    /// `ByLayer` and `ByBlock` have no meaning here and are written as `Usual`.
    pub width: Width,
    /// Whether one sees it: neither switched off nor frozen.
    pub shown: bool,
    /// Whether its entities are kept from changes.
    pub locked: bool,
    /// Whether it is printed.
    pub printed: bool,
}

impl LayerStyle {
    /// A layer with whole lines in colour 7 that is shown and printed.
    pub fn new(name: impl Into<String>) -> LayerStyle {
        LayerStyle {
            name: name.into(),
            colour: Colour::Index(7),
            linetype: "Continuous".into(),
            width: Width::Usual,
            shown: true,
            locked: false,
            printed: true,
        }
    }
}

/// A line type: dashes and gaps that repeat.
#[derive(Clone, Debug, PartialEq)]
pub struct LineType {
    /// Its name.
    pub name: String,
    /// What people read about it.
    pub about: String,
    /// In millimetres: above 0 a dash, below 0 a gap, 0 a dot. Empty for a whole line.
    pub dashes: Vec<f64>,
}

/// A text style.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Its name; `Standard` is always there.
    pub name: String,
    /// The file of its font, as the program that wrote it calls it: `arial.ttf`, `txt`.
    pub font: String,
    /// The width of the letters as a part of the usual one.
    pub stretch: f64,
    /// How far the letters lean to the right, in radians.
    pub lean: f64,
}

/// Entities under one name, to be shown at many places by [`Insert`].
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Its name. One that begins with `*` was named by a program: `*D1` is the picture of a dimension.
    pub name: String,
    /// The point that comes to lie where the insert says.
    pub base: Vec3,
    /// What it shows.
    pub entities: Vec<Entity>,
}

/// One thing that is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    /// The name of its layer. In a block, `0` stands for the layer of the insert.
    pub layer: String,
    /// Its colour.
    pub colour: Colour,
    /// The name of its line type; `ByLayer` and `ByBlock` as for the colour.
    pub linetype: String,
    /// The width of its lines.
    pub width: Width,
    /// Whether one sees it, when its layer is shown.
    pub shown: bool,
    /// How far it stands up from its plane, in millimetres: a line with a thickness is a wall. Mostly 0.
    pub thickness: f64,
    /// What it is.
    pub shape: Shape,
}

impl Entity {
    /// An entity that looks as its layer says.
    pub fn new(layer: impl Into<String>, shape: Shape) -> Entity {
        Entity {
            layer: layer.into(),
            colour: Colour::ByLayer,
            linetype: "ByLayer".into(),
            width: Width::ByLayer,
            shown: true,
            thickness: 0.0,
            shape,
        }
    }
}

/// The shape of an entity, in millimetres. Points are those of space, except where a `Frame` says in which plane they lie.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A single point.
    Point(Vec3),
    /// A line, a circle or an arc, an ellipse or a piece of one, or a spline.
    Curve(Segment),
    /// Lines and arcs in one plane, end to end.
    Polyline(Polyline),
    /// Straight lines through points in space, end to end.
    Path {
        /// The points in walking order.
        points: Vec<Vec3>,
        /// Whether it goes back to the first point.
        closed: bool,
    },
    /// A line without an end, or with one: `XLINE` and `RAY`.
    Endless {
        /// A point on it, or its beginning.
        origin: Vec3,
        /// Where it goes, with length 1.
        direction: Vec3,
        /// Whether it goes to the other side as well.
        both: bool,
    },
    /// Flat pieces with three corners or more: `3DFACE`, `SOLID`, `TRACE` and meshes.
    Facets {
        /// The corners.
        points: Vec<Vec3>,
        /// The numbers of the corners around each piece.
        faces: Vec<Vec<u32>>,
    },
    /// A filled area.
    Hatch(Hatch),
    /// Words.
    Text(Text),
    /// A size with its lines, arrows and words.
    Dimension(Dimension),
    /// A line with an arrow at its first point, which leads to a note.
    Leader {
        /// The corners of the line.
        points: Vec<Vec3>,
        /// Whether a curve goes through the points instead of straight lines.
        curved: bool,
    },
    /// A block at a place.
    Insert(Insert),
}

/// Lines and arcs in one plane, end to end.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    /// The plane in which the corners lie.
    pub place: Frame,
    /// The corners, each with the way to the next one.
    pub corners: Vec<Corner>,
    /// Whether the last corner is joined to the first one.
    pub closed: bool,
    /// How wide the band is, in millimetres; 0 for a line.
    pub width: f64,
}

/// A filled area.
#[derive(Clone, Debug, PartialEq)]
pub struct Hatch {
    /// The plane in which it lies. The borders have the coordinates of this plane, with z = 0.
    pub place: Frame,
    /// Closed borders; what lies in an odd number of them is filled.
    pub borders: Vec<Vec<Segment>>,
    /// What it is filled with.
    pub fill: Fill,
}

/// What a hatch is filled with.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// One colour.
    Solid,
    /// Lines that repeat.
    Lines {
        /// The name of the pattern, such as `ANSI31`.
        name: String,
        /// The families of parallel lines.
        lines: Vec<HatchLine>,
    },
}

/// Parallel lines at equal distances.
#[derive(Clone, Debug, PartialEq)]
pub struct HatchLine {
    /// The angle of the lines, in radians.
    pub angle: f64,
    /// A point on the first of them.
    pub origin: num::Vec2,
    /// From one line to the next, as the file has it: a step in the plane, not along the line.
    pub step: num::Vec2,
    /// Dashes and gaps as in a [`LineType`]; empty for whole lines.
    pub dashes: Vec<f64>,
}

/// Where words lie across their insertion point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Across {
    /// They begin there.
    #[default]
    Left,
    /// Their middle is there.
    Middle,
    /// They end there.
    Right,
}

/// Where words lie above or below their insertion point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Up {
    /// They stand on it.
    #[default]
    Baseline,
    /// It is at the bottom of the deepest letters.
    Bottom,
    /// It is at half their height.
    Middle,
    /// It is at the top of the capital letters.
    Top,
}

/// Words: one line (`TEXT`) or several (`MTEXT`).
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// The insertion point, x along the words, y up the letters.
    pub place: Frame,
    /// The plain words; `\n` divides the lines.
    pub words: String,
    /// The height of the capital letters, in millimetres.
    pub height: f64,
    /// The width of the letters as a part of the usual one.
    pub stretch: f64,
    /// How far the letters lean to the right, in radians.
    pub lean: f64,
    /// Whether they are mirrored: backwards, upside down.
    pub mirrored: [bool; 2],
    /// Where the insertion point is.
    pub across: Across,
    /// Where the insertion point is.
    pub up: Up,
    /// The width of the box in which the lines break, in millimetres. `Some(0.0)` for several lines without one, `None`
    /// for a `TEXT`.
    pub box_width: Option<f64>,
    /// The name of its [`TextStyle`].
    pub style: String,
}

impl Text {
    /// One line of words that begins at the origin of its place.
    pub fn new(place: Frame, words: impl Into<String>, height: f64) -> Text {
        Text {
            place,
            words: words.into(),
            height,
            stretch: 1.0,
            lean: 0.0,
            mirrored: [false; 2],
            across: Across::Left,
            up: Up::Baseline,
            box_width: None,
            style: "Standard".into(),
        }
    }
}

/// A block at a place, once or in rows and columns.
#[derive(Clone, Debug, PartialEq)]
pub struct Insert {
    /// The name of the block.
    pub block: String,
    /// Where its base point goes, and its axes, already turned.
    pub place: Frame,
    /// How much larger it is along each axis. Below 0 it is mirrored.
    pub scale: Vec3,
    /// How many there are along x and along y, at least 1.
    pub count: [u32; 2],
    /// From one to the next along x and along y, in millimetres, not made larger by the scale.
    pub step: [f64; 2],
    /// Words that belong to this place, each with its name: `ATTRIB`.
    pub notes: Vec<(String, Text)>,
}

impl Insert {
    /// A block once, at its own size.
    pub fn new(block: impl Into<String>, place: Frame) -> Insert {
        Insert {
            block: block.into(),
            place,
            scale: Vec3::new(1.0, 1.0, 1.0),
            count: [1; 2],
            step: [0.0; 2],
            notes: Vec::new(),
        }
    }
}

/// A size that is written into a drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    /// The plane in which it is drawn; its origin has no meaning.
    pub plane: Frame,
    /// What it measures.
    pub kind: Measured,
    /// Other words than the size itself; `<>` in them stands for the size. Empty for the size alone.
    pub words: String,
    /// The middle of the words. `None` leaves the place to the writer.
    pub words_at: Option<Vec3>,
    /// The name of its dimension style.
    pub style: String,
    /// The block with its picture, where the file has one. When there is none the writer draws it.
    pub picture: Option<String>,
}

/// What a dimension measures. Angles are in radians.
#[derive(Clone, Debug, PartialEq)]
pub enum Measured {
    /// The distance of two points along a direction of the plane.
    Linear {
        /// The first point.
        from: Vec3,
        /// The second point.
        to: Vec3,
        /// A point on the line with the arrows.
        line: Vec3,
        /// The direction, from the x axis of the plane: 0 measures along x.
        angle: f64,
    },
    /// The distance of two points.
    Aligned {
        /// The first point.
        from: Vec3,
        /// The second point.
        to: Vec3,
        /// A point on the line with the arrows.
        line: Vec3,
    },
    /// The angle at a corner between the ways to two points.
    Angle {
        /// The corner.
        corner: Vec3,
        /// A point on the first side.
        from: Vec3,
        /// A point on the second side.
        to: Vec3,
        /// A point on the arc with the arrows; it also says on which side the angle is measured.
        arc: Vec3,
    },
    /// The angle between two lines.
    Between {
        /// Two points on the first line.
        first: [Vec3; 2],
        /// Two points on the second line.
        second: [Vec3; 2],
        /// A point on the arc with the arrows.
        arc: Vec3,
    },
    /// The radius of a circle.
    Radius {
        /// Its centre.
        centre: Vec3,
        /// The point at the arrow.
        on: Vec3,
    },
    /// The diameter of a circle.
    Diameter {
        /// The two ends, on opposite sides.
        ends: [Vec3; 2],
    },
    /// How far a point lies from a zero point, along x or along y of the plane.
    Ordinate {
        /// The zero point.
        zero: Vec3,
        /// The point that is measured.
        point: Vec3,
        /// Where the line to the words ends.
        end: Vec3,
        /// Along x, otherwise along y.
        along_x: bool,
    },
}

/// Something of a file that the [`Document`] does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// What it is: the name of the entity, or what is lost of it.
    pub what: String,
    /// Why, as a sentence.
    pub why: String,
    /// How often.
    pub count: usize,
    /// Where the first one is: a line, or a byte of a binary file.
    pub first: String,
}

/// A whole DXF file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    /// The units of the file. All lengths here are millimetres; reading and writing converts them.
    pub units: Units,
    /// The layers. One that an entity names although it is not here is written with the usual look.
    pub layers: Vec<LayerStyle>,
    /// The line types beside `Continuous`. One that is named although it is not here is written as a whole line.
    pub linetypes: Vec<LineType>,
    /// The text styles beside the usual one.
    pub styles: Vec<TextStyle>,
    /// The blocks.
    pub blocks: Vec<Block>,
    /// What is drawn in the model.
    pub entities: Vec<Entity>,
    /// What is drawn on the sheet of paper, such as a frame around views of the model.
    pub paper: Vec<Entity>,
    /// What was in the file and is not here. The writer does not look at it.
    pub left_out: Vec<LeftOut>,
}

/// Whether two names of layers, blocks or styles are the same: DXF does not tell small from capital letters.
pub fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

impl Document {
    /// The layer with this name.
    pub fn layer(&self, name: &str) -> Option<&LayerStyle> {
        self.layers.iter().find(|layer| same_name(&layer.name, name))
    }

    /// The block with this name.
    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| same_name(&block.name, name))
    }
}
