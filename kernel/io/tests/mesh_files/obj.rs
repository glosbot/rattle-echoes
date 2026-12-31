// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::{corner, drilled, is_corner, look, mirrored, same, says, scene, turned};
use body::Shapes;
use io::model::Y_UP;
use io::obj::{read, write};
use io::{Fineness, Model, Unit};
use num::{Matrix, Vec3};

fn alone(_: &str) -> Option<Vec<u8>> {
    None
}

const TEXT: &str =
    "#  corner units=mm\no corner\nv 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n";

#[test]
fn a_file_line_by_line() {
    let file = write(&Model::one(corner()), Unit::Millimeter, "").unwrap();
    assert_eq!(
        (String::from_utf8(file.object).unwrap().as_str(), file.materials),
        (&TEXT.replace("#  ", "# ")[..], None)
    );
    is_corner(&read(TEXT.as_bytes(), Unit::Millimeter, &alone).unwrap().parts[0], &Matrix::IDENTITY);
}

/// A cube of 2 mm in two groups with materials, numbers from the end, texture places, normals, lines that go on, remarks.
#[test]
fn files_of_other_programs() {
    let text = "# cube\nmtllib my parts.mtl\nv 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0\nv 0 0 2 1.0\nv 2 0 2\nv 2 2 2\nv 0 2 2\n\
                vt 0 0\nvt 1 0 0\nvt 1 1\nvn 0 0 1\ns off\ng low part\nusemtl steel\nf 4 3 2 1\nf 1/1 2/2 6/3 \\\n5/1\nf 2 3 7 6\n\
                g high\nusemtl glass\nf -4//1 -3//-1 -2//1 -1//1 # top\nf 3 4 8 7\nusemtl steel\nf 4 1 5 8\nl 1 2 3\np 1\n";
    let materials = "newmtl steel\nKd 0.5 0.6 0.7\nPm 1\nPr 0.3\nmap_Kd -s 1 1 1 -clamp on brushed steel.png\nillum 2\n\n\
                     newmtl glass\nKd 0 0 1\nTr 0.75\nNs 14\n";
    let files = |name: &str| match name {
        "my parts.mtl" => Some(materials.as_bytes().to_vec()),
        "brushed steel.png" => Some(vec![1, 2, 3]),
        _ => None,
    };
    let model = read(text.as_bytes(), Unit::Millimeter, &files).unwrap();
    assert_eq!(model.parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>(), ["low part", "high"]);
    let all = model.joined().unwrap();
    assert!((all.volume() - 8.0).abs() < 1e-12);
    assert_eq!((all.area(), all.triangles.len()), (24.0, 12));
    let [low, high] = [&model.parts[0], &model.parts[1]];
    assert_eq!(
        (low.look, high.look, &high.looks[..]),
        (Some(0), None, &[Some(1), Some(1), Some(1), Some(1), Some(0), Some(0)][..])
    );
    let [steel, glass] = [&model.looks[0], &model.looks[1]];
    assert_eq!((steel.color.rgb, steel.metalness, steel.roughness), ([0.5, 0.6, 0.7], 1.0, 0.3));
    // (2 / (14 + 2))^(1/4)
    assert!((glass.color.opacity, (glass.roughness - 0.125f64.powf(0.25)).abs() < 1e-15) == (0.25, true));
    assert_eq!(
        (model.pictures[0].look, model.pictures[0].name.as_str(), &model.pictures[0].data[..]),
        (0, "brushed steel.png", &[1, 2, 3][..])
    );
    // The second face has places; the first got none, and the third neither
    assert_eq!((low.places[0], low.places[2]), ([[0.0; 2]; 3], [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]));
    // The wall of the second part has the normal of its triangles, because the file has none for it
    assert_eq!((high.normals[0][0], high.normals[2][0]), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
    assert_eq!((high.lines.len(), &model.left_out[..]), (1, &["single points".to_string()][..]));
    // With "o" in the file the groups do not divide it
    let one = read(text.replace("# cube", "o cube").as_bytes(), Unit::Millimeter, &files).unwrap();
    assert_eq!((one.parts.len(), one.parts[0].name.as_str(), one.parts[0].body().solid), (1, "cube", true));
    // y up becomes z up: what was 2 mm high along y is so along z now
    let flat = "v 0 0 0\nv 1 0 0\nv 0 3 0\nf 1 2 3\n";
    let high = read(flat.as_bytes(), Unit::Millimeter, &alone).unwrap().placed(&Y_UP);
    assert_eq!(high.bounds().unwrap(), [Vec3::ZERO, Vec3::new(1.0, 0.0, 3.0)]);
    // Colours behind the places of the points
    let colours = "v 0 0 0 1 0 0\nv 1 0 0 0 1 0\nv 0 3 0 0 0 0.5\nf 1 2 3\n";
    let model = read(colours.as_bytes(), Unit::Millimeter, &alone).unwrap();
    assert_eq!(model.parts[0].colours, [[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 128, 255]]]);
}

#[test]
fn bodies_come_back_with_looks_and_normals() {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    for place in [mirrored(), turned()] {
        let model = scene(&shapes, &body, Some(place)).model_as(&Fineness::MEDIUM).unwrap();
        for unit in Unit::ALL {
            let made = write(&model, unit, "plate.mtl").unwrap();
            let materials = made.materials.unwrap();
            let files = |name: &str| (name == "plate.mtl").then(|| materials.clone());
            let back = read(&made.object, unit, &files).unwrap();
            same(&model, &back, 2e-6);
            assert_eq!(back.parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>(), ["first", "second"]);
            assert!(back.parts.iter().all(|part| part.body().solid) && back.left_out.is_empty());
            // Every normal points out of its triangle, as a mirror turns both
            for part in &back.parts {
                for ([a, b, c], normals) in part.corners().zip(&part.normals) {
                    let flat = (b - a).cross(c - a).unit().unwrap();
                    for n in normals {
                        let n = Vec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
                        assert!(flat.dot(n) > 0.95 && (n.length() - 1.0).abs() < 1e-5);
                    }
                }
            }
            for (one, other) in model.looks.iter().zip(&back.looks) {
                assert_eq!(one.color.name.replace(' ', "_"), other.color.name);
                let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
                assert!(close(one.color.opacity, other.color.opacity) && close(one.metalness, other.metalness));
                assert!(close(one.roughness, other.roughness) && one.color.rgb == other.color.rgb);
            }
        }
    }
    let mut model = Model::one(corner());
    model.looks = vec![look("a", [1.0; 3], 1.0)];
    says(write(&model, Unit::Millimeter, " "), "needs a name");
}

#[test]
fn broken_files_say_where() {
    let read = |text: &str| read(text.as_bytes(), Unit::Millimeter, &alone);
    says(read(""), "it has no faces");
    says(read(&TEXT.replace("f 2 3 4", "f 2 3 5")), "line 10: a face names a point that is not there");
    says(read(&TEXT.replace("f 2 3 4", "f 2 3 0")), "line 10: a face names a point that is not there");
    says(read(&TEXT.replace("f 2 3 4", "f 2 3 -5")), "line 10: a face names a point that is not there");
    says(read(&TEXT.replace("f 2 3 4", "f 2/1 3/1 4/1")), "line 10: a face names a place on a picture");
    says(read(&TEXT.replace("f 2 3 4", "f 2//1 3//1 4//1")), "line 10: a face names a normal");
    says(read(&TEXT.replace("f 2 3 4", "f 2 3")), "line 10: a face with fewer than three corners");
    says(read(&TEXT.replace("v 0 0 1", "v 0 0")), "line 6: a point with fewer than three numbers");
    says(read(&TEXT.replace("v 0 0 1", "v 0 0 1e999")), "line 6: a point with something that is no number");
    says(read(&TEXT.replace("f 2 3 4", "hello")), "line 10: \"hello\" begins no line");
    let left = read(&TEXT.replace("o corner", "o corner\nmtllib no.mtl\nusemtl red\ncurv 0 1")).unwrap().left_out;
    assert_eq!(left.len(), 3, "{left:?}");
}
