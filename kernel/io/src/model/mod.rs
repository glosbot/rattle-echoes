// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What files of triangles hold, whatever their format is: the readers of STL, OBJ, PLY, OFF, AMF, 3MF and glTF give a
//! [`Model`], and the writers of these formats take one. A [`Scene`] of exact bodies becomes one with [`Scene::model`].

mod corners;
mod fine;
mod scene;
mod weld;

pub(crate) use corners::Corners;
pub use fine::Fineness;
pub(crate) use weld::{Welder, settled};

use crate::exact::Color;
use crate::{Error, Look};
use body::{Body, Mesh};
use num::{Matrix, Vec3};

/// The most places at which parts of one file can stand, so that a small file whose parts hold each other many times over
/// does not fill the memory.
pub(crate) const MOST_PLACES: usize = 1 << 20;

/// From a file with y up, as glTF has it and many OBJ files, to z up.
pub const Y_UP: Matrix = Matrix { x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0), origin: Vec3::ZERO };

/// The unit of the lengths in a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    /// 0.001 mm
    Micron,
    /// What the kernel counts in, and most programs for printing.
    #[default]
    Millimeter,
    /// 10 mm
    Centimeter,
    /// 1000 mm
    Meter,
    /// 25.4 mm
    Inch,
    /// 304.8 mm
    Foot,
}

impl Unit {
    /// All of them, the smallest first.
    pub const ALL: [Unit; 6] = [Unit::Micron, Unit::Millimeter, Unit::Centimeter, Unit::Inch, Unit::Foot, Unit::Meter];

    /// Its length in millimetres.
    pub fn size(self) -> f64 {
        match self {
            Unit::Micron => 0.001,
            Unit::Millimeter => 1.0,
            Unit::Centimeter => 10.0,
            Unit::Meter => 1000.0,
            Unit::Inch => 25.4,
            Unit::Foot => 304.8,
        }
    }

    /// The short name: "um", "mm", "cm", "m", "in", "ft".
    pub fn short(self) -> &'static str {
        match self {
            Unit::Micron => "um",
            Unit::Millimeter => "mm",
            Unit::Centimeter => "cm",
            Unit::Meter => "m",
            Unit::Inch => "in",
            Unit::Foot => "ft",
        }
    }

    /// The name as 3MF and AMF files write it: "millimeter", "inch".
    pub fn name(self) -> &'static str {
        match self {
            Unit::Micron => "micron",
            Unit::Millimeter => "millimeter",
            Unit::Centimeter => "centimeter",
            Unit::Meter => "meter",
            Unit::Inch => "inch",
            Unit::Foot => "foot",
        }
    }

    /// The unit with this short or long name, in small or capital letters.
    pub fn named(name: &str) -> Option<Unit> {
        let name = name.trim().to_ascii_lowercase();
        match name.as_str() {
            "\u{b5}m" | "\u{3bc}m" => Some(Unit::Micron),
            "feet" => Some(Unit::Foot),
            _ => Unit::ALL.into_iter().find(|unit| {
                let long = unit.name();
                name == unit.short()
                    || name.strip_suffix('s').unwrap_or(&name) == long
                    || name == long.replace("meter", "metre")
            }),
        }
    }

    /// So many decimals tell places apart that are a millionth of a millimetre from each other.
    pub(crate) fn decimals(self) -> usize {
        match self {
            Unit::Micron => 3,
            Unit::Millimeter => 6,
            Unit::Centimeter => 7,
            Unit::Inch => 8,
            Unit::Meter | Unit::Foot => 9,
        }
    }
}

/// Finds the other files that a file names, such as the materials beside an OBJ file or a picture. It gets the name as it
/// stands in the file and gives the bytes, or `None` where there is no such file. The names come from outside: whoever
/// opens files by them makes sure that they do not lead out of the folder.
pub type Files<'a> = dyn Fn(&str) -> Option<Vec<u8>> + 'a;

impl Look {
    /// A colour of the screen, with 255 for its parts and for a full cover, on a dull plastic.
    pub fn plain(name: &str, [r, g, b, cover]: [u8; 4]) -> Look {
        let part = |byte: u8| f64::from(byte) / 255.0;
        let color = Color { name: name.to_string(), rgb: [part(r), part(g), part(b)], opacity: part(cover) };
        Look { color, metalness: 0.0, roughness: 0.5 }
    }

    /// Its colour with 255 for each part, and how much it covers what is behind.
    pub(crate) fn bytes(&self) -> [u8; 4] {
        let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
        let [r, g, b] = self.color.rgb.map(byte);
        [r, g, b, byte(self.color.opacity)]
    }
}

/// Everything that a file of triangles holds, in millimetres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// The title; empty where the file has none.
    pub name: String,
    /// The program that made the file, with its version.
    pub program: String,
    /// Other lines about the file, each with its name and text: author, copyright, date.
    pub facts: Vec<(String, String)>,
    /// The looks that parts and triangles name by their number.
    pub looks: Vec<Look>,
    /// Pictures that lie on the surfaces.
    pub pictures: Vec<Picture>,
    /// Each part once, also when it stands in many places.
    pub parts: Vec<Triangles>,
    /// What stands in the model; a part that no place names is not there.
    pub items: Vec<Placed>,
    /// What the file has and this model has not, one sentence for each kind of thing.
    pub left_out: Vec<String>,
}

/// A picture for the surfaces with a look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The number in `Model::looks` that it belongs to. Its dots are multiplied with the colour of the look.
    pub look: usize,
    /// The name of its file.
    pub name: String,
    /// The bytes of its file, usually PNG or JPEG; empty where they are not at hand.
    pub data: Vec<u8>,
}

/// Triangles with what is known about them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Triangles {
    /// The name of the part.
    pub name: String,
    /// In millimetres, in the coordinates of the part.
    pub points: Vec<Vec3>,
    /// The numbers of their points, counter-clockwise when seen from outside.
    pub triangles: Vec<[u32; 3]>,
    /// The number in `Model::looks` for all triangles without a look of their own.
    pub look: Option<usize>,
    /// One for each triangle, or none at all.
    pub looks: Vec<Option<u32>>,
    /// The normals at the three corners of each triangle, or none at all.
    pub normals: Vec<[[f32; 3]; 3]>,
    /// The colours at the three corners of each triangle, or none at all: red, green and blue as on a screen (sRGB), and
    /// how much covers what is behind.
    pub colours: Vec<[[u8; 4]; 3]>,
    /// The places on the picture for the three corners of each triangle, or none at all: from 0 to 1, to the right and up.
    pub places: Vec<[[f32; 2]; 3]>,
    /// Lines beside the triangles, each through two or more points.
    pub lines: Vec<Vec<u32>>,
}

/// A part at its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// The name of the part at this place.
    pub name: String,
    /// Its number in `Model::parts`.
    pub part: usize,
    /// Where it goes; `None` where it stays.
    pub place: Option<Matrix>,
}

impl Triangles {
    /// As the kernel holds a mesh. The triangles name no exact surface: their numbers are `u32::MAX`.
    pub fn mesh(&self) -> Mesh {
        Mesh {
            points: self.points.clone(),
            triangles: self.triangles.clone(),
            surfaces: vec![u32::MAX; self.triangles.len()],
        }
    }

    /// A body of flat triangles: a solid when they are closed, a surface body otherwise.
    pub fn body(&self) -> Body {
        let mesh = self.mesh();
        let solid = !mesh.triangles.is_empty() && mesh.check().is_ok();
        Body { mesh, solid }
    }

    /// The area of all triangles, in square millimetres.
    pub fn area(&self) -> f64 {
        self.corners().map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0).sum()
    }

    /// The volume inside, in cubic millimetres: below 0 where the triangles are inside out, and of no meaning where they
    /// are not closed.
    pub fn volume(&self) -> f64 {
        // Each triangle spans a pyramid to one common point; one of the mesh, so that the numbers stay small
        let apex = self.points.first().copied().unwrap_or(Vec3::ZERO);
        self.corners().map(|[a, b, c]| (a - apex).dot((b - apex).cross(c - apex)) / 6.0).sum()
    }

    /// The places of the corners of each triangle.
    pub fn corners(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.triangles.iter().map(|corners| corners.map(|corner| self.points[corner as usize]))
    }

    /// The look of a triangle: its own, or that of the part.
    pub(crate) fn look_at(&self, triangle: usize) -> Option<usize> {
        self.looks.get(triangle).copied().flatten().map_or(self.look, |look| Some(look as usize))
    }

    /// One colour for each point, where every triangle around it has the same one there.
    pub(crate) fn point_colours(&self) -> Option<Vec<[u8; 4]>> {
        let mut found: Vec<Option<[u8; 4]>> = vec![None; self.points.len()];
        for (corners, colours) in self.triangles.iter().zip(&self.colours) {
            for (corner, colour) in corners.iter().zip(colours) {
                if *found[*corner as usize].get_or_insert(*colour) != *colour {
                    return None;
                }
            }
        }
        (!self.colours.is_empty()).then(|| found.into_iter().map(|colour| colour.unwrap_or([255; 4])).collect())
    }

    /// Everything that the writers rely on; `looks` is the number of looks in the model.
    fn check(&self, looks: usize) -> Result<(), Error> {
        let wrong = |what: &str| Err(Error::new(&self.name, what));
        let count = self.points.len();
        if self.triangles.iter().flatten().chain(self.lines.iter().flatten()).any(|&corner| corner as usize >= count) {
            return wrong("a triangle or a line names a point that the part does not have");
        }
        if !self.points.iter().all(|p| p.is_finite()) {
            return wrong("a point is not a number");
        }
        let fits = |length: usize| length == 0 || length == self.triangles.len();
        if ![self.looks.len(), self.normals.len(), self.colours.len(), self.places.len()].into_iter().all(fits) {
            return wrong("not every triangle has a look, normals, colours or places on a picture, although some have");
        }
        let named = self.looks.iter().flatten().map(|&look| look as usize).chain(self.look);
        if named.into_iter().any(|look| look >= looks) {
            return wrong("the part names a look that is not in the list");
        }
        if !self.normals.iter().flatten().flatten().chain(self.places.iter().flatten().flatten()).all(|v| v.is_finite())
        {
            return wrong("a normal or a place on a picture is not a number");
        }
        Ok(())
    }

    /// Adds the triangles of another part at a place.
    fn add(&mut self, other: &Triangles, place: Option<&Matrix>) -> Result<(), Error> {
        let wrong = || Error::new(&other.name, "too many points for one mesh");
        let before = u32::try_from(self.points.len()).map_err(|_| wrong())?;
        if self.points.len() + other.points.len() > u32::MAX as usize {
            return Err(wrong());
        }
        let place = place.copied().unwrap_or(Matrix::IDENTITY);
        // A mirror would turn the triangles inside out
        let mirrored = place.determinant() < 0.0;
        let turned = |[a, b, c]: [u32; 3]| if mirrored { [a, c, b] } else { [a, b, c] };
        self.points.extend(other.points.iter().map(|p| place.point(*p)));
        self.triangles.extend(other.triangles.iter().map(|corners| turned(corners.map(|c| c + before))));
        self.lines.extend(other.lines.iter().map(|line| line.iter().map(|point| point + before).collect()));
        Ok(())
    }
}

impl Model {
    /// A model with one part that stands where it is.
    pub fn one(part: Triangles) -> Model {
        let name = part.name.clone();
        Model {
            name: name.clone(),
            items: vec![Placed { name, part: 0, place: None }],
            parts: vec![part],
            ..Model::default()
        }
    }

    /// All parts at their places as one mesh, without looks. What is mirrored keeps its outside.
    pub fn joined(&self) -> Result<Triangles, Error> {
        self.check()?;
        let mut all = Triangles { name: self.name.clone(), ..Triangles::default() };
        for item in &self.items {
            all.add(&self.parts[item.part], item.place.as_ref())?;
        }
        Ok(all)
    }

    /// The same with everything moved, turned or scaled: `model.placed(&Y_UP)`.
    pub fn placed(mut self, by: &Matrix) -> Model {
        for item in &mut self.items {
            item.place = Some(item.place.unwrap_or(Matrix::IDENTITY).then(by));
        }
        self
    }

    /// How many triangles stand at all places together.
    pub fn count(&self) -> usize {
        self.items.iter().filter_map(|item| self.parts.get(item.part)).map(|part| part.triangles.len()).sum()
    }

    /// The box around everything, `None` for nothing.
    pub fn bounds(&self) -> Option<[Vec3; 2]> {
        let mut found: Option<[Vec3; 2]> = None;
        for item in &self.items {
            let place = item.place.unwrap_or(Matrix::IDENTITY);
            let part = self.parts.get(item.part)?;
            for point in part.triangles.iter().flatten().chain(part.lines.iter().flatten()) {
                let p = place.point(*part.points.get(*point as usize)?);
                let [low, high] = found.unwrap_or([p, p]);
                found = Some([
                    Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
                    Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
                ]);
            }
        }
        found
    }

    /// Everything that the writers rely on.
    pub fn check(&self) -> Result<(), Error> {
        let wrong = |place: &str, what: &str| Err(Error::new(place, what));
        if self.items.is_empty() {
            return wrong(&self.name, "there is nothing in it");
        }
        for part in &self.parts {
            part.check(self.looks.len())?;
        }
        if self.pictures.iter().any(|picture| picture.look >= self.looks.len()) {
            return wrong(&self.name, "a picture belongs to a look that is not in the list");
        }
        for item in &self.items {
            if item.part >= self.parts.len() {
                return wrong(&item.name, "this part is not in the list");
            }
            let place = item.place.unwrap_or(Matrix::IDENTITY);
            if ![place.x, place.y, place.z, place.origin].iter().all(|v| v.is_finite()) || place.determinant() == 0.0 {
                return wrong(&item.name, "the place of the part is not a place");
            }
        }
        Ok(())
    }

    /// Adds a part that stands where it is, unless it has nothing in it, and tidies its points and triangles.
    pub(crate) fn add(&mut self, mut part: Triangles, place: Option<Matrix>) {
        let empty = settled(&mut part);
        self.left_out_empty(empty);
        if !part.triangles.is_empty() || !part.lines.is_empty() {
            self.items.push(Placed { name: part.name.clone(), part: self.parts.len(), place });
            self.parts.push(part);
        }
    }

    pub(crate) fn left_out_empty(&mut self, count: usize) {
        if count > 0 {
            self.leave_out(format!("{count} triangles with two corners at one place"));
        }
    }

    /// The number of a look with this colour alone, which is made where there is none.
    pub(crate) fn look_of(&mut self, rgba: [u8; 4]) -> usize {
        let [r, g, b, a] = rgba;
        let name = if a == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}{a:02X}") };
        let known = self.looks.iter().position(|look| look.color.name == name);
        known.unwrap_or_else(|| {
            self.looks.push(Look::plain(&name, rgba));
            self.looks.len() - 1
        })
    }

    /// Notes something that the file has and the model has not, once.
    pub(crate) fn leave_out(&mut self, what: impl Into<String>) {
        let what = what.into();
        if !self.left_out.contains(&what) {
            self.left_out.push(what);
        }
    }
}
