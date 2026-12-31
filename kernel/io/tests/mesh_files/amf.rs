// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::{corner, drilled, is_corner, look, mirrored, same, says, scene, turned};
use body::Shapes;
use io::amf::{read, read_up_to, write};
use io::{Model, Unit};
use num::{Matrix, Vec3};

pub const TEXT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<amf unit="inch" version="1.1">
 <metadata type="name">A &amp; B</metadata>
 <metadata type="cad">test 1</metadata>
 <metadata type="author">somebody</metadata>
 <material id="2"><metadata type="name">red</metadata><color><r>1</r><g>0</g><b>0.2</b></color></material>
 <object id="7">
  <metadata type="name">corner</metadata>
  <mesh>
   <vertices>
    <vertex><coordinates><x>0</x><y>0</y><z>0</z></coordinates></vertex>
    <vertex><coordinates><x>1</x><y>0</y><z>0</z></coordinates><color><r>0</r><g>1</g><b>0</b><a>0.4</a></color></vertex>
    <vertex><coordinates><x>0</x><y>1</y><z>0</z></coordinates></vertex>
    <vertex><coordinates><x>0</x><y>0</y><z>1</z></coordinates></vertex>
   </vertices>
   <volume materialid="2">
    <triangle><v1>0</v1><v2>2</v2><v3>1</v3></triangle>
    <triangle><color><r>0</r><g>0</g><b>1</b></color><v1>0</v1><v2>1</v2><v3>3</v3></triangle>
    <triangle><v1>0</v1><v2>3</v2><v3>2</v3></triangle>
    <triangle><v1>1</v1><v2>2</v2><v3>3</v3></triangle>
   </volume>
  </mesh>
 </object>
 <constellation id="8">
  <instance objectid="7"><deltax>2</deltax><rz>90</rz></instance>
  <instance objectid="7"><deltay>-1</deltay><rx>90</rx><ry>90</ry></instance>
 </constellation>
 <constellation id="9">
  <instance objectid="8"><deltaz>3</deltaz></instance>
 </constellation>
</amf>
"#;

#[test]
fn a_file_with_everything_in_it() {
    let model = read(TEXT.as_bytes()).unwrap();
    assert_eq!((model.name.as_str(), model.program.as_str()), ("A & B", "test 1"));
    assert_eq!((model.facts.len(), model.parts.len(), model.items.len()), (1, 1, 2));
    let inch = |x: Vec3, y: Vec3, z: Vec3| Matrix { x: x * 25.4, y: y * 25.4, z: z * 25.4, origin: Vec3::ZERO };
    is_corner(&model.parts[0], &inch(Vec3::X, Vec3::Y, Vec3::Z));
    // Turned by a quarter around z: x goes to y and y to -x. Both stand three inches higher
    let first = model.items[0].place.unwrap();
    assert_eq!((first.x, first.y, first.z), (Vec3::Y, -Vec3::X, Vec3::Z));
    assert!((first.origin - Vec3::new(2.0, 0.0, 3.0) * 25.4).length() < 1e-12);
    // Around x first, y goes to z and z to -y; then around y, where z goes to x and x to -z
    let second = model.items[1].place.unwrap();
    assert_eq!((second.x, second.y, second.z), (-Vec3::Z, Vec3::X, -Vec3::Y));
    let part = &model.parts[0];
    assert_eq!(model.looks[part.look.unwrap()].color.name, "red");
    assert_eq!(model.looks[part.looks[1].unwrap() as usize].color.rgb, [0.0, 0.0, 1.0]);
    assert_eq!(part.colours[0], [[255; 4], [255; 4], [0, 255, 0, 102]]);
}

#[test]
fn bodies_come_back_at_their_places() {
    let mut shapes = Shapes::default();
    let (body, _) = drilled(&mut shapes);
    let (sin, cos) = 0.7f64.sin_cos();
    let slanted = Matrix {
        x: Vec3::new(cos, 0.0, -sin),
        y: Vec3::new(sin * sin, cos, sin * cos),
        z: Vec3::new(sin * cos, -sin, cos * cos),
        origin: Vec3::new(1.0, -2.0, 3.0),
    };
    // Upright, where two of the three angles turn around the same line
    let upright = Matrix { x: -Vec3::Z, y: Vec3::new(sin, cos, 0.0), z: Vec3::new(cos, -sin, 0.0), origin: Vec3::ZERO };
    let larger = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::X };
    for (place, parts) in [(turned(), 1), (slanted, 1), (upright, 1), (mirrored(), 2), (larger, 2)] {
        let model = scene(&shapes, &body, Some(place)).model().unwrap();
        for unit in Unit::ALL {
            for packed in [false, true] {
                let file = write(&model, unit, packed).unwrap();
                assert_eq!(file.starts_with(b"PK"), packed);
                let back = read(&file).unwrap();
                same(&model, &back, 4e-6);
                assert_eq!((back.parts.len(), back.items.len()), (parts, 2));
                assert!(back.parts.iter().all(|part| part.body().solid));
                assert_eq!(
                    (back.looks[0].color.name.as_str(), back.looks[0].color.rgb),
                    ("red <matte>", [1.0, 0.0, 0.0])
                );
            }
        }
    }
    // One body that stands where it is needs no constellation, which many programs do not read
    let text = String::from_utf8(write(&Model::one(corner()), Unit::Millimeter, false).unwrap()).unwrap();
    assert!(!text.contains("constellation"));
    let mut model = Model::one(corner());
    model.looks = vec![look("a", [1.0; 3], 1.0)];
    let colour = |corner: u32| [51 * corner as u8, 0, 255, 102];
    model.parts[0].colours = model.parts[0].triangles.iter().map(|three| three.map(colour)).collect();
    let back = read(&write(&model, Unit::Millimeter, true).unwrap()).unwrap();
    assert_eq!(back.parts[0].colours, model.parts[0].colours);
}

#[test]
fn broken_files_say_where() {
    let read = |text: &str| io::amf::read(text.as_bytes());
    says(read(""), "it is empty");
    says(read("<svg/>"), "<svg> stands where <amf> should be");
    says(read("<amf/>"), "it has no triangles");
    says(read(&TEXT.replace("inch", "parsec")), "line 2: the unit \"parsec\" is not known");
    says(
        read(&TEXT.replace("<v3>3</v3></triangle>\n   </volume>", "</triangle>\n   </volume>")),
        "line 20: a triangle without v1",
    );
    says(read(&TEXT.replace("<v3>3</v3>", "<v3>9</v3>")), "names a point that is not there");
    says(read(&TEXT.replace("<z>1</z>", "")), "line 14: a point without x, y and z");
    says(read(&TEXT.replace("<z>1</z>", "<z>1,5</z>")), "line 14: <z> is no number");
    says(read(&TEXT.replace("<b>0.2</b>", "<b>x+1</b>")), "formula");
    says(read(&TEXT.replace("objectid=\"7\"", "objectid=\"6\"")), "object 6: a constellation names it");
    says(read(&TEXT[..TEXT.find("   <volume").unwrap()]), "line 16: the file ends within <mesh>");
    // A constellation that holds itself has no end
    says(
        read(
            &TEXT
                .replace("objectid=\"8\"", "objectid=\"9\"")
                .replace("<instance objectid=\"7\">", "<instance objectid=\"9\">"),
        ),
        "constellation 9: too many constellations in each other",
    );
    // Each holds the one before it ten times: 10^12 corners from a few lines
    let many: String = (8..20)
        .map(|id| {
            format!(
                "<constellation id=\"{id}\">{}</constellation>",
                format!("<instance objectid=\"{}\"/>", id - 1).repeat(10)
            )
        })
        .collect();
    let head = TEXT.split(" <constellation").next().unwrap();
    says(read(&format!("{head}{many}</amf>")), "more than a million places");
    let packed = write(&Model::one(corner()), Unit::Millimeter, true).unwrap();
    says(read_up_to(&packed, 100), "more than the 100 allowed");
}
