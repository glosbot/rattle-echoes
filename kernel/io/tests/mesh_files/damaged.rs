// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random damage for the readers of triangles and outlines. What they do read holds together: every number has an end, no
//! triangle names a point that is not there, and it can be written again.

use crate::damage::{damage, hurt_bytes, hurt_text};
use crate::help::{corner, drilled, look, scene, turned};
use crate::{amf as hand_amf, gltf as hand_gltf, threemf as hand_threemf};
use body::Shapes;
use io::svg::{self, Way};
use io::{Error, Model, Unit, amf, glb, obj, off, ply, stl, threemf};

/// A plate with a hole, twice, and a corner with colours, places in a picture and normals.
fn model() -> Model {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    let mut model = scene(&shapes, &body, Some(turned())).model().unwrap();
    let mut extra = corner();
    extra.normals = vec![[[0.0, 0.0, 1.0]; 3]; 4];
    extra.colours = vec![[[1, 2, 3, 255], [4, 5, 6, 7], [1, 2, 3, 255]]; 4];
    extra.places = vec![[[0.0, 0.0], [1.0, 0.0], [0.0, 0.5]]; 4];
    model.looks.push(look("third", [0.5; 3], 1.0));
    model.items.push(io::Placed { name: "extra".into(), part: model.parts.len(), place: None });
    model.parts.push(extra);
    model
}

fn is_whole(read: Result<Model, Error>) -> bool {
    let Ok(model) = read else { return false };
    assert!(model.items.is_empty() || model.check().is_ok(), "{:?}", model.check());
    // It can be too large for 32 bits, or have nothing in it; it has to come back all the same
    _ = stl::write_model(&model, &stl::Options::default());
    _ = ply::write(&model, Unit::Millimeter, ply::Form::Binary);
    _ = threemf::write_model(&model, Unit::Millimeter);
    _ = glb::write_model(&model, glb::Form::Binary);
    true
}

#[test]
fn stl_files() {
    let write = |text| stl::write_model(&model(), &stl::Options { text, ..stl::Options::default() }).unwrap();
    damage("text STL", &[write(true)], hurt_text, |data| is_whole(stl::read(&data)));
    damage("STL", &[write(false)], hurt_bytes, |data| is_whole(stl::read(&data)));
}

#[test]
fn off_files() {
    let files = [off::write(&model(), Unit::Millimeter).unwrap()];
    damage("OFF", &files, hurt_text, |data| is_whole(off::read(&data, Unit::Millimeter)));
}

#[test]
fn ply_files() {
    let write = |form| ply::write(&model(), Unit::Millimeter, form).unwrap();
    let read = |data: Vec<u8>| is_whole(ply::read(&data, Unit::Millimeter));
    damage("text PLY", &[write(ply::Form::Text)], hurt_text, read);
    damage("PLY", &[write(ply::Form::Binary), write(ply::Form::BinaryHighest)], hurt_bytes, read);
}

#[test]
fn obj_files() {
    let whole = obj::write(&model(), Unit::Millimeter, "a.mtl").unwrap();
    let mtl = whole.materials.unwrap();
    damage("OBJ", &[whole.object.clone()], hurt_text, |data| {
        is_whole(obj::read(&data, Unit::Millimeter, &|_| Some(mtl.clone())))
    });
    damage("MTL", &[mtl.clone()], hurt_text, |data| {
        is_whole(obj::read(&whole.object, Unit::Millimeter, &|_| Some(data.clone())))
    });
}

#[test]
fn amf_files() {
    let files = [hand_amf::TEXT.as_bytes().to_vec(), amf::write(&model(), Unit::Inch, false).unwrap()];
    damage("AMF", &files, hurt_text, |data| is_whole(amf::read(&data)));
}

#[test]
fn threemf_files() {
    damage("3MF", &[hand_threemf::MODEL.as_bytes().to_vec()], hurt_text, |data| {
        let Ok(text) = std::str::from_utf8(&data) else { return false };
        let data = hand_threemf::archive(text);
        if let Ok(package) = threemf::read_package(&data, 1 << 20) {
            _ = package.write();
        }
        is_whole(threemf::read(&data))
    });
}

#[test]
fn gltf_files() {
    damage("glTF", &[hand_gltf::TEXT.as_bytes().to_vec()], hurt_text, |data| {
        is_whole(glb::read(&data, &hand_gltf::beside))
    });
    let files = [glb::write_model(&model(), glb::Form::Binary).unwrap()];
    damage("GLB", &files, hurt_bytes, |data| is_whole(glb::read(&data, &|_| None)));
}

#[test]
fn svg_files() {
    let text = "<svg xmlns='http://www.w3.org/2000/svg' width='90mm' height='50mm' viewBox='0 0 90 50'>
      <style>.a { fill: #123; stroke-width: 2 }</style><defs><g id='g'><circle r='4' cx='3'/></g></defs>
      <path class='a' d='M10 10h20a5 7 20 0 1 0 10q-10 5 -20 0zM20 13a1 1 0 1 0 2 0 1 1 0 1 0 -2 0z'/>
      <path fill-rule='evenodd' transform='rotate(3 4 5) scale(2 1.5)' d='M1 1C5 9 9 9 12 1S20 3 14 3T5 6L3 8Z'/>
      <rect x='40' y='5' width='20' height='9' rx='3'/><ellipse cx='50' cy='30' rx='9' ry='4'/>
      <polygon points='60,5 70,5 65,15'/><use href='#g' x='70' y='30' transform='skewX(10)'/></svg>";
    damage("SVG", &[text.as_bytes().to_vec()], hurt_text, |data| {
        let Ok(svg) = svg::read(&data, &Way::default()) else { return false };
        for shape in &svg.shapes {
            let ends = shape.paths.iter().flat_map(|path| &path.pieces);
            assert!(ends.flat_map(|piece| [piece.start_point(), piece.end_point()]).all(|p| p.is_finite()));
            // Curves that lie on each other may be refused
            _ = shape.areas();
        }
        _ = sketch::areas(&svg.drawing());
        if let Ok(bytes) = svg::write(&svg) {
            assert_eq!(svg::read(&bytes, &Way::default()).unwrap().shapes.len(), svg.shapes.len());
        }
        true
    });
}
