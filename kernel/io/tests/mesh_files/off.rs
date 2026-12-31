// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::{corner, drilled, is_corner, look, mirrored, same, says, scene};
use body::Shapes;
use io::off::{read, write};
use io::{Model, Unit};
use num::Matrix;

const TEXT: &str = "OFF\n4 4 0\n0 0 0\n1 0 0\n0 1 0\n0 0 1\n3 0 2 1\n3 0 1 3\n3 0 3 2\n3 1 2 3\n";

#[test]
fn a_file_line_by_line() {
    assert_eq!(String::from_utf8(write(&Model::one(corner()), Unit::Millimeter).unwrap()).unwrap(), TEXT);
    is_corner(&read(TEXT.as_bytes(), Unit::Millimeter).unwrap().parts[0], &Matrix::IDENTITY);
    let mut model = Model::one(corner());
    model.looks = vec![look("red", [1.0, 0.0, 0.0], 1.0), look("half", [0.0, 1.0, 0.0], 0.4)];
    model.parts[0].looks = vec![None, Some(0), None, Some(1)];
    let text = String::from_utf8(write(&model, Unit::Millimeter).unwrap()).unwrap();
    assert!(text.ends_with("3 0 2 1\n3 0 1 3 255 0 0\n3 0 3 2\n3 1 2 3 0 255 0 102\n"), "{text}");
    let back = read(text.as_bytes(), Unit::Millimeter).unwrap();
    assert_eq!(back.parts[0].looks, [None, Some(0), None, Some(1)]);
    assert_eq!(back.looks[1].color.opacity, 0.4);
}

/// A cube of 2 mm with square faces, as other programs write it: remarks, everything on the first line, no word at all.
#[test]
fn faces_with_more_corners_and_other_heads() {
    let points = "0 0 0\n2 0 0\n2 2 0\n0 2 0\n0 0 2\n2 0 2\n2 2 2\n0 2 2\n";
    let faces = "4 3 2 1 0\n4 4 5 6 7\n4 0 1 5 4\n4 1 2 6 5\n4 2 3 7 6\n4 3 0 4 7\n";
    for head in ["OFF 8 6 12\n", "OFF\n# a cube\n\n8 6 0\n", "8 6 12\n", "OFF # x\n8 6 0 # y\n"] {
        let model = read(format!("{head}{points}{faces}").as_bytes(), Unit::Millimeter).unwrap();
        assert!((model.parts[0].volume() - 8.0).abs() < 1e-12 && model.parts[0].area() == 24.0, "{head}");
        assert!(model.parts[0].body().solid);
    }
    let coloured = points.replace('\n', " 0.5 0 1 1\n");
    let model = read(format!("COFF\n8 6 0\n{coloured}{faces}").as_bytes(), Unit::Centimeter).unwrap();
    assert!((model.parts[0].volume() - 8000.0).abs() < 1e-9);
    assert_eq!(model.parts[0].colours[0][0], [128, 0, 255, 255]);
    let all = points.replace('\n', " 9 0 0 1 0.25 0.75\n").replace(" 9 0 0 1", " 0 0 1 9 8 7 255");
    let model = read(format!("STCNOFF\n8 6 0\n{all}{faces}").as_bytes(), Unit::Millimeter).unwrap();
    let part = &model.parts[0];
    assert_eq!(
        (part.colours[3][1], part.normals[3][1], part.places[3][1]),
        ([9, 8, 7, 255], [0.0, 0.0, 1.0], [0.25, 0.75])
    );
}

#[test]
fn a_body_comes_back() {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    let model = scene(&shapes, &body, Some(mirrored())).model().unwrap();
    for unit in Unit::ALL {
        let back = read(&write(&model, unit).unwrap(), unit).unwrap();
        same(&model, &back, 2e-6);
        assert!(back.parts[0].body().solid);
    }
}

#[test]
fn broken_files_say_where() {
    let read = |text: &str| read(text.as_bytes(), Unit::Millimeter);
    says(read(""), "it is empty");
    says(read("PLY\n"), "line 1: an OFF file begins with OFF");
    says(read("4OFF\n1 1 1\n"), "more than three numbers");
    says(read("OFF BINARY\n"), "binary");
    says(read("OFF\n4000000000 4 0\n"), "line 2: it says more points");
    says(read(&TEXT.replace("0 1 0\n0 0 1", "0 1 0\n0 0")), "line 6: a point with too few numbers");
    says(read(&TEXT.replace("3 1 2 3", "3 1 2 4")), "line 10: a corner of a face");
    says(read(&TEXT.replace("3 1 2 3", "3 1 2 -1")), "line 10: a corner of a face");
    says(read(&TEXT.replace("3 1 2 3\n", "")), "the file ends within its faces");
    says(read("OFF\n4 0 0\n0 0 0\n1 0 0\n0 1 0\n0 0 1\n"), "it has no faces");
    says(read(&TEXT.replace("3 1 2 3", "3 1 2 3 1 x 3")), "a colour that is no number");
}
