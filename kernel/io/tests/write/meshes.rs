// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! STL and 3MF: what the formats ask for, written down by hand for a corner cut from a cube.

use body::{Body, Mesh, Shapes};
use io::exact::Color;
use io::zip::Archive;
use io::{Item, Look, Part, Scene, stl, threemf};
use num::{Matrix, Vec3};

/// The corner at the origin of a cube with edges of 1 mm.
fn corner() -> Body {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    Body { mesh: Mesh { points, triangles, surfaces: vec![u32::MAX; 4] }, solid: true }
}

fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.0, roughness: 0.5 }
}

/// The corner twice: as it is, and at a place.
fn scene<'a>(shapes: &'a Shapes, body: &'a Body, place: Matrix) -> Scene<'a> {
    Scene {
        name: "A & \"B\"",
        program: "test 1",
        shapes,
        looks: vec![look("red <matte>", [1.0, 0.0, 0.5], 1.0), look("glass", [0.0, 0.2, 1.0], 0.5)],
        parts: vec![Part { name: "corner", body, look: Some(1), faces: Vec::new() }],
        items: vec![Item { name: "first", part: 0, place: None }, Item { name: "second", part: 0, place: Some(place) }],
    }
}

#[test]
fn an_stl_file_has_the_triangles_of_all_bodies_in_place() {
    let (shapes, body) = (Shapes::default(), corner());
    // The second one is mirrored, so its triangles have to run the other way round to keep their outside
    let mirror = Matrix { x: -Vec3::X, origin: Vec3::X * 10.0, ..Matrix::IDENTITY };
    let scene = scene(&shapes, &body, mirror);
    let file = stl::write(&scene).unwrap();
    assert_eq!(file, stl::write(&scene).unwrap());
    let mut header = b"test 1 A & \"B\" units=mm".to_vec();
    header.resize(80, 0);
    assert_eq!((&file[..80], &file[80..84], file.len()), (&header[..], &[8, 0, 0, 0][..], 84 + 8 * 50));
    // The normal and three corners of each
    let s = 1.0 / 3f32.sqrt();
    let wanted: [[f32; 12]; 8] = [
        [0., 0., -1., 0., 0., 0., 0., 1., 0., 1., 0., 0.],
        [0., -1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.],
        [-1., 0., 0., 0., 0., 0., 0., 0., 1., 0., 1., 0.],
        [s, s, s, 1., 0., 0., 0., 1., 0., 0., 0., 1.],
        [0., 0., -1., 10., 0., 0., 9., 0., 0., 10., 1., 0.],
        [0., -1., 0., 10., 0., 0., 10., 0., 1., 9., 0., 0.],
        [1., 0., 0., 10., 0., 0., 10., 1., 0., 10., 0., 1.],
        [-s, s, s, 9., 0., 0., 10., 0., 1., 10., 1., 0.],
    ];
    for (triangle, wanted) in file[84..].chunks(50).zip(wanted) {
        let numbers: Vec<f32> =
            triangle[..48].chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        assert!(numbers.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-7), "{numbers:?}, not {wanted:?}");
        assert_eq!(triangle[48..], [0, 0]);
    }
    // In centimetres the lengths are a tenth, and the normals stay as they are
    let small = stl::write_in(&scene, "cm", 10.0).unwrap();
    assert!(small[..80].starts_with(b"test 1 A & \"B\" units=cm\0"));
    let number = |file: &[u8], at: usize| f32::from_le_bytes(file[at..at + 4].try_into().unwrap());
    for at in (84..file.len()).step_by(50).flat_map(|start| (0..12).map(move |i| (start + 4 * i, i))) {
        let size = if at.1 < 3 { 1.0 } else { 10.0 };
        assert!((number(&small, at.0) * size - number(&file, at.0)).abs() < 1e-6);
    }
    let error = stl::write_in(&scene, "nothing", 0.0).unwrap_err().to_string();
    assert!(error.ends_with("the unit nothing of an STL file has no size"), "{error}");
}

const MODEL: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <metadata name="Title">A &amp; &quot;B&quot;</metadata>
  <metadata name="Designer">somebody</metadata>
  <metadata name="Application">test 1</metadata>
  <metadata name="Description">two corners</metadata>
  <resources>
    <basematerials id="1">
      <base name="red &lt;matte&gt;" displaycolor="#FF0080"/>
      <base name="glass" displaycolor="#0033FF80"/>
    </basematerials>
    <object id="2" type="model" name="corner" pid="1" pindex="1">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/>
          <vertex x="1" y="0" z="0"/>
          <vertex x="0" y="1" z="0"/>
          <vertex x="0" y="0" z="1"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="2" v3="1"/>
          <triangle v1="0" v2="1" v3="3"/>
          <triangle v1="0" v2="3" v3="2"/>
          <triangle v1="1" v2="2" v3="3"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build>
    <item objectid="2"/>
    <item objectid="2" transform="0 1 0 -1 0 0 0 0 1 2.5 0 -0.333333"/>
  </build>
</model>
"##;

#[test]
fn a_3mf_file_has_names_colors_and_places() {
    let (shapes, body) = (Shapes::default(), corner());
    let turned = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::new(2.5, 0.0, -1.0 / 3.0) };
    let scene = scene(&shapes, &body, turned);
    let facts = [("Description", "two corners"), ("Designer", "somebody")];
    let file = threemf::write(&scene, &facts).unwrap();
    assert_eq!(file, threemf::write(&scene, &facts).unwrap());
    let archive = Archive::open(&file).unwrap();
    assert_eq!(archive.names().collect::<Vec<_>>(), ["3D/3dmodel.model", "[Content_Types].xml", "_rels/.rels"]);
    let model = |file: &[u8]| {
        let model = Archive::open(file).unwrap().read("3D/3dmodel.model", 1 << 20).unwrap();
        String::from_utf8(model).unwrap()
    };
    assert_eq!(model(&file), MODEL);
    // Nobody is named who was not given
    let plain = MODEL.replace("  <metadata name=\"Designer\">somebody</metadata>\n", "");
    assert_eq!(model(&threemf::write(&scene, &facts[..1]).unwrap()), plain);
}

#[test]
fn numbers_in_3mf_files_have_six_decimals() {
    let shapes = Shapes::default();
    let mut body = corner();
    // In the middle between two, tiny, and minus nothing
    let odd = [[-0.0, 1e-9, 1.0 / 128.0], [3.0 / 128.0, -1.0 / 128.0, -1e-7], [12345.0078125, 0.1 + 0.2, 7.0000006]];
    for (point, [x, y, z]) in body.mesh.points.iter_mut().zip(odd) {
        *point = Vec3::new(x, y, z);
    }
    let file = threemf::write(&scene(&shapes, &body, Matrix::IDENTITY), &[]).unwrap();
    let model = Archive::open(&file).unwrap().read("3D/3dmodel.model", 1 << 20).unwrap();
    let text = String::from_utf8(model).unwrap();
    let found: Vec<&str> = text.lines().filter_map(|line| line.trim().strip_prefix("<vertex ")).collect();
    let wanted = [
        r#"x="0" y="0" z="0.007813"/>"#,
        r#"x="0.023438" y="-0.007813" z="0"/>"#,
        r#"x="12345.007813" y="0.3" z="7.000001"/>"#,
        r#"x="0" y="0" z="1"/>"#,
    ];
    assert_eq!(found, wanted);
}

#[test]
fn what_the_formats_cannot_hold_is_an_error() {
    let (shapes, body) = (Shapes::default(), corner());
    let says = |result: Result<Vec<u8>, io::Error>, what: &str| {
        let error = result.unwrap_err().to_string();
        assert!(error.contains(what), "{error}");
    };
    let mirror = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    says(threemf::write(&scene(&shapes, &body, mirror), &[]), "cannot mirror");
    let far = Matrix { origin: Vec3::X * 1e300, ..Matrix::IDENTITY };
    says(stl::write(&scene(&shapes, &body, far)), "too far away");
    let flat = Matrix { x: Vec3::ZERO, ..Matrix::IDENTITY };
    says(stl::write(&scene(&shapes, &body, flat)), "not a place");
    let mut none = scene(&shapes, &body, Matrix::IDENTITY);
    none.items.clear();
    says(stl::write(&none), "nothing to write");
    let mut wrong = body.clone();
    wrong.mesh.triangles[0][0] = 4;
    says(stl::write(&scene(&shapes, &wrong, Matrix::IDENTITY)), "does not have");
}

/// The numbers of an STL file have some seven digits. A body of 1 mm that stands 100 m away would lose its shape.
#[test]
fn an_stl_file_keeps_the_shape_or_is_an_error() {
    let (shapes, body) = (Shapes::default(), corner());
    let written = |scale: f64, far: f64| {
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| axis * scale);
        stl::write(&scene(&shapes, &body, Matrix { x, y, z, origin: Vec3::X * far }))
    };
    assert!(written(1.0, 10_000.0).is_ok());
    let error = written(0.1, 1e6).unwrap_err().to_string();
    assert!(error.starts_with("second: it is so far away that its points move by 0.0"), "{error}");
    assert!(written(0.1, 1e7).is_err());
    // A hall of 200 m has the same rounding, which nobody sees there
    assert!(written(200_000.0, 0.3).is_ok());
}

#[test]
fn a_3mf_file_keeps_small_scales_and_line_breaks() {
    let (shapes, body) = (Shapes::default(), corner());
    let place = |scale: f64, angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let [x, y] = [Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0)];
        Matrix { x: x * scale, y: y * scale, z: Vec3::Z * scale, origin: Vec3::ZERO }
    };
    let transform = |place: Matrix| {
        let mut scene = scene(&shapes, &body, place);
        scene.parts[0].name = "one\ntwo\tthree\r";
        let file = threemf::write(&scene, &[]).unwrap();
        let model = Archive::open(&file).unwrap().read("3D/3dmodel.model", 1 << 20).unwrap();
        let model = String::from_utf8(model).unwrap();
        assert!(model.contains("name=\"one&#10;two&#9;three&#13;\""), "{model}");
        model.split("transform=\"").nth(1).unwrap().split('"').next().unwrap().to_string()
    };
    assert_eq!(transform(place(1e-7, 0.0)), "0.0000001 0 0 0 0.0000001 0 0 0 0.0000001 0 0 0");
    // An angle of 90 degrees leaves no crumbs, and 30 degrees have nine digits
    assert_eq!(transform(place(1.0, std::f64::consts::FRAC_PI_2)), "0 1 0 -1 0 0 0 0 1 0 0 0");
    assert!(transform(place(1.0, std::f64::consts::FRAC_PI_6)).starts_with("0.866025404 0.5 0 -0.5 0.866025404 "));
}
