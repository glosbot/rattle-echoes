// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One picture of some bodies, each in its colour.

use body::{Body, Mesh, Shapes};
use material::{Colour, Library, Look};
use num::{Error, Matrix, Result, Vec3};
use picture::{Camera, Item, Lens, Scene, Style, draw};

/// A body and how it looks in a picture.
#[derive(Clone, Copy, Debug)]
pub struct Painted<'a> {
    /// In millimetres.
    pub body: &'a Body,
    /// Red, green and blue, as a picture file has them.
    pub colour: [u8; 3],
    /// From 1 for a common body down to 0 for one that nobody sees.
    pub opacity: f64,
}

/// A PNG file with these bodies before a white background. `from` is the direction from the bodies to the eye, not straight
/// along z; `size` is the width and the height in dots. The bodies fill the picture up to a small border.
pub fn drawing(shapes: &Shapes, bodies: &[Painted], from: Vec3, size: (usize, usize)) -> Result<Vec<u8>> {
    let (scene, camera) = sight(shapes, bodies, from, size)?;
    let style = Style { background: Colour([255; 3]), floor: None, edges: true, corners: true };
    let picture = draw(&scene, &camera, size.0, size.1, &style)?;
    Ok(io::png::write(&picture)?)
}

/// What `drawing` draws, and from where it looks at it, for a picture in another style.
pub fn sight<'a>(
    shapes: &'a Shapes,
    bodies: &[Painted<'a>],
    from: Vec3,
    size: (usize, usize),
) -> Result<(Scene<'a>, Camera)> {
    let items = bodies.iter().enumerate().map(|(number, painted)| Item {
        body: painted.body,
        place: Matrix::IDENTITY,
        look: number,
        own: Vec::new(),
        opacity: painted.opacity,
    });
    let looks = looks(bodies.iter().map(|painted| painted.colour))?;
    let scene = Scene { shapes, looks, items: items.collect() };
    let camera = camera(bodies.iter().map(|painted| &painted.body.mesh), from, size)?;
    Ok((scene, camera))
}

/// The same plain surface in all these colours.
fn looks(colours: impl Iterator<Item = [u8; 3]>) -> Result<Vec<Look>> {
    let text = r##"{ "format": "materials-1", "materials": [], "looks": [
  { "id": "none", "name": "Plain", "category": "other", "colour": "#ffffff", "roughness": 0.55, "metalness": 0,
    "ior": 1.45, "transmission": 0, "absorption": null, "coat": 0, "sheen": 0, "anisotropy": 0, "emission": null,
    "textures": { "colour": null, "normal": null, "roughness": null, "widthMm": null, "rotationDeg": 0 }, "layers": null,
    "pattern": null, "status": "provisional" } ] }"##;
    let refused = |error: material::Error| Error::refused(format!("the looks of the pictures: {error}"));
    let library = Library::read(&[("show".to_string(), text.to_string())], None, None).map_err(refused)?;
    let plain = library.looks.find("none").map_err(refused)?;
    let coloured = colours.map(|colour| {
        let mut look = plain.clone();
        look.set_colour(Colour(colour));
        look
    });
    Ok(coloured.collect())
}

/// A flat lens that shows all points with a small border around them.
fn camera<'a>(meshes: impl Iterator<Item = &'a Mesh>, from: Vec3, size: (usize, usize)) -> Result<Camera> {
    let points: Vec<Vec3> = meshes.flat_map(|mesh| mesh.points.iter().copied()).collect();
    let away = from.unit().ok_or_else(|| Error::argument("a direction without length"))?;
    let right = Vec3::Z.cross(away).unit().ok_or_else(|| Error::argument("a picture straight from above"))?;
    let up = away.cross(right);
    let reach = |along: Vec3| {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for point in &points {
            (low, high) = (low.min(point.dot(along)), high.max(point.dot(along)));
        }
        (low, high)
    };
    if points.is_empty() {
        return Err(Error::argument("nothing to show"));
    }
    let ((left, end), (low, top), (back, front)) = (reach(right), reach(up), reach(away));
    let target = right * ((left + end) / 2.0) + up * ((low + top) / 2.0) + away * ((back + front) / 2.0);
    let height = (top - low).max((end - left) * size.1 as f64 / size.0 as f64) * 1.12;
    let eye = target + away * ((front - back) + height);
    Ok(Camera { eye, target, up: Vec3::Z, lens: Lens::Flat { height } })
}
