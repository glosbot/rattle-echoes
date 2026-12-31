// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::{corner, drilled, is_corner, look, mirrored, same, says, scene};
use body::Shapes;
use io::ply::{Form, read, write};
use io::{Model, Unit};
use num::Matrix;

const HEAD: &str = "ply\nformat ascii 1.0\ncomment corner\nelement vertex 4\nproperty double x\nproperty double y\n\
                    property double z\nelement face 4\nproperty list uchar int vertex_indices\nend_header\n";
const REST: &str = "0 0 0\n1 0 0\n0 1 0\n0 0 1\n3 0 2 1\n3 0 1 3\n3 0 3 2\n3 1 2 3\n";

#[test]
fn a_file_line_by_line() {
    let file = write(&Model::one(corner()), Unit::Millimeter, Form::Text).unwrap();
    assert_eq!(String::from_utf8(file).unwrap(), format!("{HEAD}{REST}"));
    let model = read(format!("{HEAD}{REST}").as_bytes(), Unit::Millimeter).unwrap();
    is_corner(&model.parts[0], &Matrix::IDENTITY);
    assert_eq!(model.name, "corner");
    // The binary ones by their bytes: the point 1 0 0 and the last face
    for (form, name, one, three) in [
        (Form::Binary, "binary_little_endian", 1f64.to_le_bytes(), 3u32.to_le_bytes()),
        (Form::BinaryHighest, "binary_big_endian", 1f64.to_be_bytes(), 3u32.to_be_bytes()),
    ] {
        let file = write(&Model::one(corner()), Unit::Millimeter, form).unwrap();
        let head = HEAD.replace("ascii", name);
        assert_eq!(&file[..head.len()], head.as_bytes());
        let rest = &file[head.len()..];
        assert_eq!((rest.len(), &rest[24..32], &rest[rest.len() - 4..]), (4 * 24 + 4 * 13, &one[..], &three[..]));
        is_corner(&read(&file, Unit::Millimeter).unwrap().parts[0], &Matrix::IDENTITY);
    }
}

/// Everything that a header may say: other kinds of numbers, normals, colours of points and faces, lists in between, an
/// element that nobody knows, edges and strips.
#[test]
fn files_of_other_programs() {
    let text = "ply\nformat ascii 1.0\nobj_info x\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\n\
                property list uchar short more\nproperty float nx\nproperty float ny\nproperty float nz\nproperty uchar red\n\
                property uchar green\nproperty uchar blue\nproperty float s\nproperty float t\n\
                element thing 2\nproperty int a\nproperty list int int b\n\
                element face 2\nproperty list uchar uint vertex_index\nproperty float red\nproperty float green\n\
                property float blue\nelement edge 1\nproperty int vertex1\nproperty int vertex2\nend_header\n\
                0 0 0 1 5 0 0 1 255 0 0 0 0\n2 0 0 0 0 0 1 0 255 0 1 0\n2 2 0 0 0 0 1 0 0 255 1 1\n0 2 0 0 nan nan nan 7 7 7 0 1\n\
                1 2 5 6\n1 0\n4 0 1 2 3 0 0.5 1\n3 2 1 0 1 1 1\n0 2\n";
    let model = read(text.as_bytes(), Unit::Millimeter).unwrap();
    let part = &model.parts[0];
    assert_eq!((part.triangles.len(), part.area(), part.lines.len()), (3, 6.0, 1));
    assert_eq!(
        (part.colours[0], part.normals[0][0]),
        ([[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]], [0.0, 0.0, 1.0])
    );
    assert_eq!((part.places[0][2], part.looks[0], part.looks[2]), ([1.0, 1.0], Some(0), Some(1)));
    assert_eq!(model.looks[0].color.name, "#0080FF");
    assert_eq!(model.left_out, ["elements of the kind \"thing\""]);

    // A strip of two triangles, and one more behind -1: every second one is turned
    let strip = "ply\nformat ascii 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\n\
                 element tristrips 1\nproperty list int int vertex_indices\nend_header\n\
                 0 0 0\n1 0 0\n0 1 0\n1 1 0\n8 0 1 2 3 -1 0 1 3\n";
    let model = read(strip.as_bytes(), Unit::Millimeter).unwrap();
    assert_eq!(model.parts[0].triangles, [[0, 1, 2], [2, 1, 3], [0, 1, 3]]);
}

#[test]
fn bodies_come_back_with_their_colours() {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    let model = scene(&shapes, &body, Some(mirrored())).model().unwrap();
    for form in [Form::Binary, Form::BinaryHighest, Form::Text] {
        for unit in Unit::ALL {
            let back = read(&write(&model, unit, form).unwrap(), unit).unwrap();
            same(&model, &back, if form == Form::Text { 2e-6 } else { 1e-13 });
            assert!(back.parts[0].body().solid);
            let colours: Vec<&str> = back.looks.iter().map(|look| look.color.name.as_str()).collect();
            assert!(
                colours.contains(&"#FF0000") && colours.contains(&"#0033FF66") && colours.len() == 2,
                "{colours:?}"
            );
        }
    }
    // Colours of points stay at the points
    let mut model = Model::one(corner());
    model.looks = vec![look("grey", [0.5; 3], 1.0)];
    let colour = |corner: u32| [10 * corner as u8, 20, 30, 40];
    model.parts[0].colours = model.parts[0].triangles.iter().map(|three| three.map(colour)).collect();
    let back = read(&write(&model, Unit::Millimeter, Form::Binary).unwrap(), Unit::Millimeter).unwrap();
    assert_eq!(back.parts[0].colours, model.parts[0].colours);
}

#[test]
fn broken_files_say_where() {
    let read = |text: &str| read(text.as_bytes(), Unit::Millimeter);
    let whole = format!("{HEAD}{REST}");
    says(read("off"), "begin with \"ply\"");
    says(read("ply\nformat ascii 1.0\n"), "the header has no end");
    says(read(&whole.replace("ascii", "ebcdic")), "line 2: a form that is not known");
    says(read(&whole.replace("double y", "quad y")), "line 6: a kind of number");
    says(read(&whole.replace("double y", "double w")), "line 4: its points have no x, y and z");
    says(read(&whole.replace("vertex 4", "vertex 4000000000")), "line 4: it says 4000000000 times \"vertex\"");
    says(read(&whole.replace("face 4", "face 5")), "ends too early");
    says(read(&whole.replace("3 1 2 3", "3 1 2 4")), "line 18: a face names a point that is not there");
    says(read(&whole.replace("3 1 2 3", "300 1 2 3")), "a list with a length that cannot be");
    says(read(&whole.replace("3 1 2 3", "-1 1 2 3")), "a list with a length that cannot be");
    says(read(&whole.replace("1 0 0\n", "1 x 0\n")), "line 12: this is no number");
    says(read("ply\nformat ascii 1.0\nelement vertex 1000000000\nend_header\n"), "more than the file can have");
    let file = write(&Model::one(corner()), Unit::Millimeter, Form::Binary).unwrap();
    says(io::ply::read(&file[..file.len() - 1], Unit::Millimeter), "ends too early");
}
