// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::{corner, drilled, is_corner, mirrored, same, says, scene};
use body::Shapes;
use io::stl::{Options, read, read_in, write_each, write_model, write_with};
use io::{Fineness, Model, Unit};
use num::{Matrix, Vec3};

const TEXT: &str = "solid corner units=mm
facet normal 0 0 -1
outer loop
vertex 0 0 0
vertex 0 1 0
vertex 1 0 0
endloop
endfacet
facet normal 0 -1 0
outer loop
vertex 0 0 0
vertex 1 0 0
vertex 0 0 1
endloop
endfacet
facet normal -1 0 0
outer loop
vertex 0 0 0
vertex 0 0 1
vertex 0 1 0
endloop
endfacet
facet normal 0.57735 0.57735 0.57735
outer loop
vertex 1 0 0
vertex 0 1 0
vertex 0 0 1
endloop
endfacet
endsolid corner units=mm
";

#[test]
fn a_text_line_by_line() {
    let options = Options { text: true, ..Options::default() };
    let file = write_model(&Model::one(corner()), &options).unwrap();
    assert_eq!(String::from_utf8(file).unwrap(), TEXT);
    let model = read(TEXT.as_bytes()).unwrap();
    is_corner(&model.parts[0], &Matrix::IDENTITY);
    assert_eq!((model.name.as_str(), model.left_out.len()), ("corner", 0));
}

#[test]
fn every_unit_there_and_back() {
    let size = |scale: f64| Matrix { x: Vec3::X * scale, y: Vec3::Y * scale, z: Vec3::Z * scale, origin: Vec3::ZERO };
    for unit in Unit::ALL {
        for text in [true, false] {
            let file = write_model(&Model::one(corner()), &Options { text, unit, fineness: None }).unwrap();
            // Ours says its unit
            is_corner(&read(&file).unwrap().parts[0], &Matrix::IDENTITY);
            // The numbers in the file are lengths in that unit: read as millimetres they have another size
            let numbers = read_in(&file, Unit::Millimeter).unwrap();
            let volume = 1.0 / 6.0 / unit.size().powi(3);
            assert!((numbers.parts[0].volume() / volume - 1.0).abs() < 2e-5, "{unit:?}");
            // And a file without a word about it is in the unit that the caller says
            let plain = String::from_utf8_lossy(&file).contains("units=");
            assert!(plain);
        }
    }
    let inch = TEXT.replace(" units=mm", "");
    is_corner(&read_in(inch.as_bytes(), Unit::Inch).unwrap().parts[0], &size(25.4));
    is_corner(&read(inch.as_bytes()).unwrap().parts[0], &Matrix::IDENTITY);
}

#[test]
fn other_programs_write_it_otherwise() {
    // Capital letters, everything in few lines, exponents, no name, breaks as on Windows, and two solids
    let odd = TEXT
        .replace(" units=mm", "")
        .to_uppercase()
        .replace("OUTER LOOP\n", "OUTER LOOP ")
        .replace(" 1 ", " 1.0E+000 ");
    let two = format!("{odd}\r\n{}", TEXT.replace("corner units=mm", "").replace('\n', "\r\n"));
    let model = read(two.as_bytes()).unwrap();
    assert_eq!(model.parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>(), ["CORNER", ""]);
    model.parts.iter().for_each(|part| is_corner(part, &Matrix::IDENTITY));
    // A binary file that begins with "solid"
    let mut file = write_model(&Model::one(corner()), &Options::default()).unwrap();
    file[..5].copy_from_slice(b"solid");
    is_corner(&read(&file).unwrap().parts[0], &Matrix::IDENTITY);
    // Normals that say nothing
    let nan = TEXT.replace("normal 0 0 -1", "normal nan nan nan");
    is_corner(&read(nan.as_bytes()).unwrap().parts[0], &Matrix::IDENTITY);
}

/// The colours that two programs keep in the spare bytes: 5 bits for each part, 31 is all of it.
#[test]
fn colours_in_the_spare_bytes_become_looks() {
    let file = write_model(&Model::one(corner()), &Options::default()).unwrap();
    let spare = |i: usize| 84 + 50 * i + 48;
    let mut one = file.clone();
    // Red lies above, green in the middle, blue below; the highest bit says that there is a colour
    one[spare(1)..spare(1) + 2].copy_from_slice(&(1u16 << 15 | 31 << 10).to_le_bytes());
    one[spare(3)..spare(3) + 2].copy_from_slice(&(1u16 << 15 | 31).to_le_bytes());
    let model = read(&one).unwrap();
    assert_eq!(model.looks.iter().map(|look| look.color.rgb).collect::<Vec<_>>(), [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    assert_eq!((&model.parts[0].looks[..], model.parts[0].look), (&[None, Some(0), None, Some(1)][..], None));
    let mut other = file;
    other[60..70].copy_from_slice(b"COLOR=\x00\xff\x00\xff");
    other[spare(2)..spare(2) + 2].copy_from_slice(&31u16.to_le_bytes());
    let model = read(&other).unwrap();
    let part = &model.parts[0];
    assert_eq!(model.looks[part.look.unwrap()].color.rgb, [0.0, 1.0, 0.0]);
    assert_eq!(model.looks[part.looks[2].unwrap() as usize].color.rgb, [1.0, 0.0, 0.0]);
    assert_eq!([part.looks[0], part.looks[1], part.looks[3]], [None; 3]);
}

#[test]
fn a_body_comes_back() {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    let scene = scene(&shapes, &body, Some(mirrored()));
    let model = scene.model().unwrap();
    for (text, within) in [(true, 1e-6), (false, 4e-6)] {
        let file = write_with(&scene, &Options { text, ..Options::default() }).unwrap();
        let back = read(&file).unwrap();
        same(&model, &back, within);
        assert!(back.parts.iter().all(|part| part.body().solid || !text));
    }
    let files = write_each(&scene, &Options::default()).unwrap();
    assert_eq!(files.iter().map(|file| file.0.as_str()).collect::<Vec<_>>(), ["first", "second"]);
    for (_, file) in files {
        let part = &read(&file).unwrap().parts[0];
        assert!(part.body().solid && (part.volume() - model.parts[0].volume()).abs() < 1e-2);
    }
}

/// With facets of an angle a, a hole of radius r is a prism with n sides, whose area is n r² sin(2π/n) / 2, or a little
/// more where the points lie outside. So the volume of the plate lies between the exact one and the one without that part.
#[test]
fn the_fineness_can_be_chosen() {
    let mut shapes = Shapes::default();
    let (body, volume) = drilled(&mut shapes);
    let scene = scene(&shapes, &body, None);
    let all = scene.model().unwrap().count();
    let mut last = 0;
    for (fineness, sides) in [(Fineness::LOW, 12.0), (Fineness::MEDIUM, 20.0), (Fineness::HIGH, 45.0)] {
        let file = write_with(&scene, &Options { text: true, fineness: Some(fineness), ..Options::default() }).unwrap();
        let part = read(&file).unwrap().parts.remove(0);
        assert!(part.body().solid);
        assert!(part.triangles.len() > last && part.triangles.len() < all, "{} of {all}", part.triangles.len());
        last = part.triangles.len();
        let turn = std::f64::consts::TAU / sides;
        let missing = 160.0 * (std::f64::consts::PI - sides * turn.sin() / 2.0);
        let more = part.volume() - volume;
        assert!(more > 0.0 && more < missing, "{more} of {missing}");
        // No farther from the wall of the hole than was asked for, with the half that a bend may add
        for [a, b, c] in part.corners() {
            for p in [(a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0] {
                let r = p.x.hypot(p.y);
                assert!(r > 4.0 - 1.5 * fineness.distance - 1e-6, "{r}");
            }
        }
    }
    let small = Fineness { longest: Some(3.0), ..Fineness::MEDIUM };
    let model = scene.model_as(&small).unwrap();
    assert!(model.parts[0].body().solid);
    for [a, b, c] in model.parts[0].corners() {
        let most = (b - a).length().max((c - b).length()).max((a - c).length());
        assert!(most <= 3.0);
    }
    says(scene.model_as(&Fineness { distance: 0.001, ..Fineness::HIGH }), "0.002 mm");
}

#[test]
fn broken_files_say_where() {
    says(read(b""), "it has no triangles");
    says(read(b"hello"), "too short");
    says(read(b"solid x\nendsolid x\n"), "it has no triangles");
    says(read(TEXT.replacen("vertex 0 1 0", "vertex 0 1", 1).as_bytes()), "line 5: a corner without three numbers");
    says(read(TEXT.replacen("vertex 0 1 0", "vertex 0 1,5 0", 1).as_bytes()), "line 5: a corner without three numbers");
    says(read(TEXT.replacen("endloop", "vertex 1 1 1\nendloop", 1).as_bytes()), "\"vertex\" stands where \"endloop\"");
    says(read(&TEXT.as_bytes()[..TEXT.len() / 2]), "line 1");
    says(read(TEXT.replace("endsolid corner units=mm\n", "").as_bytes()), "the file ends within a solid");
    says(read(format!("{TEXT}rest").as_bytes()), "something follows");
    let file = write_model(&Model::one(corner()), &Options::default()).unwrap();
    says(read(&file[..file.len() - 1]), "it says 4 triangles and ends after 3");
    let mut wrong = file.clone();
    wrong[96..100].copy_from_slice(&f32::NAN.to_le_bytes());
    says(read(&wrong), "triangle 0: a corner is not a number");
    let mut none = file[..84].to_vec();
    none[80] = 0;
    says(read(&none), "no triangles");
    // Four billion triangles in 84 bytes
    none[80..84].copy_from_slice(&[255; 4]);
    says(read(&none), "it says 4294967295 triangles");
    let more = read(&[&file[..], b"rest"].concat()).unwrap();
    assert_eq!(more.left_out, ["4 bytes behind the last triangle"]);
    let empty = TEXT.replacen("vertex 0 1 0", "vertex 0 0 0", 1);
    assert_eq!(read(empty.as_bytes()).unwrap().left_out, ["1 triangles with two corners at one place"]);
}
