// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! glTF files: small ones written by hand after the standard, and models that go out and come back.

use crate::help::{corner, drilled, is_corner, mirrored, same, says, scene, turned};
use body::Shapes;
use io::glb::{Form, read, write, write_model};
use io::json::Json;
use io::model::Picture;
use io::{Look, Model, Placed};
use num::{Matrix, Vec3};

fn bytes<T: Copy, const N: usize>(values: &[T], to: fn(T) -> [u8; N]) -> Vec<u8> {
    values.iter().flat_map(|&value| to(value)).collect()
}

/// The corner of a cube of 1 m, twice: once with short whole numbers in a strip of bytes, and once with the points
/// between others. A view of 48 bytes with points and colours by turns, one with the numbers of the points, one with
/// other places for a point.
fn numbers() -> Vec<u8> {
    let mut data = Vec::new();
    for (point, colour) in
        [([0.0f32, 0.0, 0.0], 0u8), ([1.0, 0.0, 0.0], 255), ([0.0, 1.0, 0.0], 0), ([0.0, 0.0, 1.0], 51)]
    {
        data.extend(bytes(&point, f32::to_le_bytes));
        data.extend([colour, 0, 255, 0]);
    }
    assert_eq!(data.len(), 64);
    data.extend(bytes(&[0u16, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3], u16::to_le_bytes)); // 64: triangles
    data.extend([0, 1, 2, 3, 0, 1, 0, 0]); // 88: a strip that is a closed corner, too
    data.extend([3, 0, 0, 0]); // 96: the point that is moved
    data.extend(bytes(&[0.0f32, 0.0, 2.0], f32::to_le_bytes)); // 100: where to
    data.extend(bytes(&[0i16, 0, 0, 0, 32767, 0, 0, 0, 0, 32767, 0, 0, 0, 0, 32767, 0], i16::to_le_bytes)); // 112
    data
}

pub const TEXT: &str = r#"{
 "asset": {"version": "2.0", "generator": "hand"},
 "scenes": [{"name": "yard", "nodes": [0, 3]}],
 "nodes": [
  {"name": "cart", "translation": [1, 2, 3], "rotation": [0, 0.7071067811865476, 0, 0.7071067811865476], "children": [1, 2]},
  {"name": "wheel", "mesh": 0, "scale": [2, 2, 2]},
  {"mesh": 0, "matrix": [-1,0,0,0, 0,1,0,0, 0,0,1,0, 5,0,0,1]},
  {"name": "short", "mesh": 1}
 ],
 "meshes": [
  {"name": "corner", "primitives": [{"attributes": {"POSITION": 0, "COLOR_0": 1}, "indices": 2, "material": 0}]},
  {"primitives": [{"attributes": {"POSITION": 5}, "indices": 2, "material": 1},
                  {"attributes": {"POSITION": 4}, "indices": 3, "mode": 3}]}
 ],
 "materials": [
  {"name": "half", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 0.21404114048223255, 0.5], "metallicFactor": 0.25}, "alphaMode": "BLEND"},
  {"pbrMetallicRoughness": {"baseColorFactor": [1, 0, 0, 0.5]}}
 ],
 "accessors": [
  {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"},
  {"bufferView": 0, "byteOffset": 12, "componentType": 5121, "normalized": true, "count": 4, "type": "VEC3"},
  {"bufferView": 1, "componentType": 5123, "count": 12, "type": "SCALAR"},
  {"bufferView": 2, "componentType": 5121, "count": 4, "type": "SCALAR"},
  {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
   "sparse": {"count": 1, "indices": {"bufferView": 3, "componentType": 5121}, "values": {"bufferView": 4}}},
  {"bufferView": 5, "componentType": 5122, "normalized": true, "count": 4, "type": "VEC3"}
 ],
 "bufferViews": [
  {"buffer": 0, "byteLength": 64, "byteStride": 16},
  {"buffer": 0, "byteOffset": 64, "byteLength": 24},
  {"buffer": 0, "byteOffset": 88, "byteLength": 8},
  {"buffer": 0, "byteOffset": 96, "byteLength": 4},
  {"buffer": 0, "byteOffset": 100, "byteLength": 12},
  {"buffer": 0, "byteOffset": 112, "byteLength": 32, "byteStride": 8}
 ],
 "buffers": [{"byteLength": 144, "uri": "my%20numbers.bin"}],
 "extensionsUsed": ["KHR_mesh_quantization"], "extensionsRequired": ["KHR_mesh_quantization"]
}"#;

pub fn beside(name: &str) -> Option<Vec<u8>> {
    (name == "my numbers.bin").then(numbers)
}

fn none(_: &str) -> Option<Vec<u8>> {
    None
}

#[test]
fn a_file_with_its_numbers_beside_it() {
    let model = read(TEXT.as_bytes(), &beside).unwrap();
    assert_eq!((model.name.as_str(), model.program.as_str()), ("yard", "hand"));
    let names: Vec<&str> = model.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["wheel", "corner", "short"]);
    // The turn of a quarter around y takes x to -z; the file has y up, so its (x, y, z) in metres is our (x, -z, y)
    let at = |item: usize, p: Vec3| model.items[item].place.unwrap_or(Matrix::IDENTITY).point(p);
    let near = |a: Vec3, b: Vec3| assert!((a - b).length() < 1e-6, "{a:?} {b:?}");
    let points = &model.parts[0].points;
    // The wheel: twice as large, (2, 0, 0) goes to (0, 0, -2) and to (1, 2, 1)
    near(at(0, points[1]), Vec3::new(1000.0, -1000.0, 2000.0));
    near(at(0, points[2]), Vec3::new(1000.0, -3000.0, 4000.0));
    // The mirrored one: (1, 0, 0) goes to (4, 0, 0), (0, 0, -4) and (1, 2, -1)
    near(at(1, points[1]), Vec3::new(1000.0, 1000.0, 2000.0));
    // Colours: 1 × 1 in light is 255, and 51/255 = 0.2 is 124 on a screen; the blue part has light 0.214, which is 0.5
    let look = &model.looks[0];
    assert_eq!((look.metalness, look.roughness, look.color.opacity), (0.25, 1.0, 0.5));
    assert!((look.color.rgb[2] - 0.5).abs() < 1e-6);
    let colours = &model.parts[0].colours;
    assert_eq!(colours[1], [[0, 0, 128, 128], [255, 0, 128, 128], [124, 0, 128, 128]]);
    // The second mesh: whole numbers that mean parts of one, a look that covers although it says half, and a line whose
    // last point is moved to 2 m
    let short = &model.parts[1];
    assert_eq!((short.name.as_str(), short.look), ("mesh 1", Some(1)));
    assert_eq!(model.looks[1].color.opacity, 1.0);
    let place = model.items[2].place.unwrap();
    // The points of the line lie behind those of the triangles
    let mut solid = short.clone();
    solid.points.truncate(4);
    is_corner(&solid, &Matrix { x: Vec3::X * 1000.0, y: Vec3::Y * 1000.0, z: Vec3::Z * 1000.0, origin: Vec3::ZERO });
    near(place.point(Vec3::Y), Vec3::Z);
    assert_eq!(short.lines.len(), 1);
    near(short.points[short.lines[0][3] as usize], Vec3::Z * 2000.0);
}

#[test]
fn strips_and_fans_turn_the_same_way() {
    // A square of two triangles in the plane of x and y of the file, once as a strip and once as a fan
    let data = bytes(&[0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0], f32::to_le_bytes);
    for (mode, order) in [(5, [0, 1, 2, 3]), (6, [0, 1, 3, 2])] {
        let list: Vec<u8> = order.to_vec();
        let file = |name: &str| if name == "a" { Some(data.clone()) } else { Some(list.clone()) };
        let text = format!(
            r#"{{"asset":{{"version":"2.0"}},"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"mode":{mode}}}]}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":1,"componentType":5121,"count":4,"type":"SCALAR"}}],
            "bufferViews":[{{"buffer":0,"byteLength":48}},{{"buffer":1,"byteLength":4}}],"buffers":[{{"uri":"a","byteLength":48}},{{"uri":"b","byteLength":4}}]}}"#
        );
        let part = &read(text.as_bytes(), &file).unwrap().parts[0];
        assert_eq!(part.triangles.len(), 2);
        for [a, b, c] in part.corners() {
            assert_eq!((b - a).cross(c - a), Vec3::Z * 1e6);
        }
    }
}

#[test]
fn bodies_and_models_come_back() {
    let mut shapes = Shapes::default();
    let (body, volume) = drilled(&mut shapes);
    let scene = scene(&shapes, &body, Some(turned()));
    // The file of the viewer, which counts in millimetres. Its numbers have 24 bits: 30 mm to 0.000002 mm
    let back = read(&write(&scene).unwrap(), &none).unwrap();
    assert_eq!(back.items.len(), 2);
    assert_eq!(back.items[1].place, Some(turned()));
    assert!(back.parts[0].body().solid);
    let exact = scene.model().unwrap().parts[0].volume();
    assert!((back.parts[0].volume() - exact).abs() < 1e-2, "{} {exact} {volume}", back.parts[0].volume());
    assert!(!back.parts[0].lines.is_empty());

    let mut model = scene.model().unwrap();
    model.items.push(Placed { name: "other hand".into(), part: 0, place: Some(mirrored()) });
    for form in [Form::Binary, Form::Text] {
        let back = read(&write_model(&model, form).unwrap(), &none).unwrap();
        assert_eq!(back.items.len(), 3);
        assert!(back.parts[0].body().solid);
        // One look after the other, so the triangles have another order
        let (a, b) = (back.joined().unwrap(), model.joined().unwrap());
        assert!((a.volume() - b.volume()).abs() < 1e-2, "{} {}", a.volume(), b.volume());
        assert_eq!(a.triangles.len(), b.triangles.len());
        let names = |model: &Model| model.looks.iter().map(|look| look.color.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&back), names(&model));
    }
}

#[test]
fn colours_pictures_and_normals_come_back() {
    let mut part = corner();
    part.normals = vec![
        [[0.0, 0.0, -1.0]; 3],
        [[0.0, -1.0, 0.0]; 3],
        [[-1.0, 0.0, 0.0]; 3],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    part.places = vec![[[0.0, 0.0], [0.25, 1.0], [1.0, 0.5]]; 4];
    part.look = Some(0);
    let mut model = Model::one(part);
    model.looks = vec![Look::plain("wood", [255; 4])];
    model.pictures = vec![Picture { look: 0, name: "grain".into(), data: b"\x89PNG dots".to_vec() }];
    let back = read(&write_model(&model, Form::Binary).unwrap(), &none).unwrap();
    assert_eq!(back.pictures, model.pictures);
    same(&back, &model, 1e-6);
    assert_eq!(back.parts[0].places, model.parts[0].places);
    // A turn there and back changes nothing in the normals, which stay with the part
    assert_eq!(back.parts[0].normals, model.parts[0].normals);

    model.parts[0].places.clear();
    model.parts[0].colours = vec![[[0, 128, 255, 255], [1, 2, 3, 64], [250, 251, 252, 0]]; 4];
    let back = read(&write_model(&model, Form::Text).unwrap(), &none).unwrap();
    assert_eq!(back.parts[0].colours, model.parts[0].colours);
}

#[test]
fn broken_files_say_where() {
    let broken = |from: &str, to: &str| {
        assert!(TEXT.contains(from), "{from}");
        read(TEXT.replacen(from, to, 1).as_bytes(), &beside)
    };
    says(read(b"", &none), "the JSON part");
    says(read(b"{}", &none), "it does not say its version");
    says(read(TEXT.as_bytes(), &none), "buffer 0: \"my%20numbers.bin\" cannot be read");
    says(broken("\"2.0\"", "\"1.0\""), "version 1.0 is not read");
    says(
        broken("Required\": [\"KHR_mesh_quantization", "Required\": [\"KHR_draco_mesh_compression"),
        "it needs KHR_draco_mesh_compression",
    );
    says(broken("\"count\": 12", "\"count\": 13"), "the values are longer than it");
    says(broken("\"count\": 12", "\"count\": 11"), "its last triangle is not whole");
    says(broken("\"byteLength\": 24", "\"byteLength\": 2400"), "bufferViews, number 1: it is longer than its buffer");
    says(broken("\"count\": 12", "\"count\": -1"), "\"count\" is no whole number");
    says(broken("\"children\": [1, 2]", "\"children\": [1, 0]"), "it hangs below two others, or below itself");
    says(broken("\"children\": [1, 2]", "\"children\": [1, 9]"), "node 9: it is not there");
    says(broken("\"material\": 0", "\"material\": 7"), "its material is not there");
    says(broken("\"mesh\": 1", "\"mesh\": 7"), "its mesh is not there");
    says(broken("\"mode\": 3", "\"mode\": 9"), "the mode 9 is not known");
    says(broken("\"POSITION\": 0", "\"POSITION\": 2"), "its values have 1 parts and should have 3");
    says(broken("\"indices\": 2", "\"indices\": 0"), "it holds no whole numbers");
    // A list of ten thousand million zeros
    says(
        broken(
            "\"bufferView\": 0, \"componentType\": 5126, \"count\": 4",
            "\"componentType\": 5126, \"count\": 10000000000",
        ),
        "values that are nowhere",
    );
    let glb = write_model(&Model::one(corner()), Form::Binary).unwrap();
    says(read(&glb[..glb.len() - 8], &none), "it is shorter than it says");
    says(read(&glb[..10], &none), "it ends too early");
    let mut long = glb.clone();
    long[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    says(read(&long, &none), "a part of it ends too late");
    assert!(Json::read(TEXT.as_bytes()).is_ok());
}

/// Each face of a corner with points of its own, one of which is off by the last digit of 32 bits.
#[test]
fn faces_that_differ_in_the_last_digit_close() {
    let apart = |by: f32| {
        let mut part = corner();
        part.points = corner().corners().flatten().collect();
        part.triangles = (0..4).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
        let last = part.points.iter_mut().rfind(|p| **p == Vec3::X).unwrap();
        last.x += f64::from(by);
        part.normals.clear();
        read(&write_model(&Model::one(part), Form::Text).unwrap(), &none).unwrap()
    };
    let part = &apart(f32::EPSILON).parts[0];
    assert_eq!(part.points.len(), 4);
    assert!(part.body().solid);
    // A gap that can be seen stays one
    assert_eq!(apart(1e-4).parts[0].points.len(), 5);
}
