// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! 3MF files: a file with every extension that is read, written by hand after the published examples of the standard.

use crate::help::{corner, says};
use io::threemf::{
    Ball, Beam, Blend, Cap, Clip, Content, Group, Kind, Package, Pick, Tile, read, read_package, write_model,
};
use io::zip::{self, File};
use io::{Look, Model, Unit};
use num::{Matrix, Vec2, Vec3};

pub const MODEL: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<model unit="inch" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"
 xmlns:m="http://schemas.microsoft.com/3dmanufacturing/material/2015/02"
 xmlns:pro="http://schemas.microsoft.com/3dmanufacturing/production/2015/06"
 xmlns:s="http://schemas.microsoft.com/3dmanufacturing/slice/2015/07"
 xmlns:b="http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02"
 xmlns:b2="http://schemas.microsoft.com/3dmanufacturing/beamlattice/balls/2020/07"
 xmlns:t="http://schemas.microsoft.com/3dmanufacturing/trianglesets/2021/07"
 requiredextensions="pro b">
 <metadata name="Title">A &amp; B</metadata>
 <metadata name="Designer">nobody</metadata>
 <resources>
  <m:pbmetallicdisplayproperties id="90"><m:pbmetallic name="s" metallicness="1" roughness="0.25"/></m:pbmetallicdisplayproperties>
  <basematerials id="1" displaypropertiesid="90"><base name="steel" displaycolor="#808080"/><base name="red" displaycolor="#FF000080"/></basematerials>
  <m:colorgroup id="2"><m:color color="#000000"/><m:color color="#0000FF"/><m:color color="#FFFFFF80"/></m:colorgroup>
  <m:texture2d id="3" path="/3D/Textures/a%20b.png" contenttype="image/png" tilestyleu="mirror"/>
  <m:texture2dgroup id="4" texid="3"><m:tex2coord u="0" v="0"/><m:tex2coord u="1" v="0"/><m:tex2coord u="0" v="0.5"/></m:texture2dgroup>
  <m:compositematerials id="5" matid="1" matindices="0 1"><m:composite values="0.5 0.5"/><m:composite values="0 3"/></m:compositematerials>
  <m:multiproperties id="6" pids="1 2" blendmethods="multiply"><m:multi pindices="1 2"/></m:multiproperties>
  <s:slicestack id="7" zbottom="0"><s:slice ztop="0.5"><s:vertices><s:vertex x="0" y="0"/><s:vertex x="1" y="0"/><s:vertex x="0" y="1"/></s:vertices>
   <s:polygon startv="0"><s:segment v2="1"/><s:segment v2="2"/><s:segment v2="0"/></s:polygon></s:slice><s:slice ztop="1"/></s:slicestack>
  <object id="8" type="model" name="corner" pid="1" pindex="0" partnumber="K-1" s:slicestackid="7" pro:UUID="11111111-2222-3333-4444-555555555555">
   <mesh>
    <vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1"/>
     <triangle v1="0" v2="1" v3="3" pid="2" p1="0" p2="1" p3="2"/>
     <triangle v1="1" v2="2" v3="3" pid="5" p1="0"/>
     <triangle v1="2" v2="0" v3="3" pid="6" p1="0"/>
    </triangles>
    <t:trianglesets><t:triangleset name="sides" identifier="x"><t:ref index="0"/><t:refrange startindex="2" endindex="3"/></t:triangleset></t:trianglesets>
   </mesh>
  </object>
  <object id="9" name="picture"><mesh>
    <vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices>
    <triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3" pid="4" p1="0" p2="1" p3="2"/><triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/></triangles>
  </mesh></object>
  <object id="10" name="lattice"><mesh>
    <vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles/>
    <b:beamlattice minlength="0.001" radius="0.1" cap="hemisphere" clippingmode="inside" clippingmesh="8" b2:ballmode="all" b2:ballradius="0.2">
     <b:beams><b:beam v1="0" v2="1"/><b:beam v1="1" v2="2" r1="0.05" r2="0.15" cap1="butt" cap2="sphere"/></b:beams>
     <b2:balls><b2:ball vindex="1" r="0.3"/></b2:balls>
     <b:beamsets><b:beamset name="one" identifier="i"><b:ref index="1"/><b2:ballref index="0"/></b:beamset></b:beamsets>
    </b:beamlattice></mesh></object>
  <object id="11" name="stand" type="support"><components><component objectid="8"/></components></object>
  <object id="12" name="all"><components>
   <component objectid="8" transform="0 1 0 -1 0 0 0 0 1 2 0 0"/>
   <component pro:path="/3D/other.model" objectid="1" pro:UUID="u"/>
  </components></object>
 </resources>
 <build><item objectid="12" transform="1 0 0 0 1 0 0 0 1 0 0 3" partnumber="P"/><item objectid="9"/><item objectid="10"/><item objectid="11"/></build>
</model>"##;

const OTHER: &str = r#"<model unit="meter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>
 <object id="1" name="far"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="0.01" y="0" z="0"/><vertex x="0" y="0.01" z="0"/><vertex x="0" y="0" z="0.01"/></vertices>
 <triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/></triangles></mesh></object>
</resources><build/></model>"#;

const LINKS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Target="/Small/a.png" Id="b" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail"/>
<Relationship Target="/3D/Main.model" Id="a" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;

pub fn archive(model: &str) -> Vec<u8> {
    let files = [
        ("_rels/.rels", LINKS),
        ("3D/main.model", model),
        ("3D/other.model", OTHER),
        ("3D/Textures/a b.png", "dots"),
        ("Small/a.png", "small"),
    ];
    zip::write(&files.map(|(name, text)| File { name, data: text.as_bytes(), compressed: true })).unwrap()
}

const INCH: f64 = 25.4;

#[test]
fn a_package_with_every_extension() {
    let package = read_package(&archive(MODEL), 1 << 20).unwrap();
    assert_eq!(package.unit, Unit::Inch);
    assert_eq!(package.facts[0], ("Title".into(), "A & B".into()));
    assert_eq!(package.thumbnail, Some(("Small/a.png".into(), b"small".to_vec())));
    assert_eq!(package.left_out, Vec::<String>::new());
    let Group::Base(looks) = &package.groups[0] else { panic!() };
    assert_eq!((looks[0].metalness, looks[0].roughness), (1.0, 0.25));
    assert_eq!(looks[1].color.name, "red");
    assert_eq!(package.groups[1], Group::Colours(vec![[0, 0, 0, 255], [0, 0, 255, 255], [255, 255, 255, 128]]));
    assert_eq!(package.groups[2], Group::Places { picture: 0, places: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 0.5]] });
    let mixed = Group::Mixed { base: 0, materials: vec![0, 1], parts: vec![vec![0.5, 0.5], vec![0.0, 3.0]] };
    assert_eq!(package.groups[3], mixed);
    let several = Group::Several { layers: vec![0, 1], blends: vec![Blend::Multiply], picks: vec![vec![1, 2]] };
    assert_eq!(package.groups[4], several);
    assert_eq!(package.pictures[0].data, b"dots");
    assert_eq!(package.pictures[0].tiles, [Tile::Mirror, Tile::Wrap]);
    // Slices
    let stack = &package.stacks[0];
    let corner = [Vec2::new(0.0, 0.0), Vec2::new(INCH, 0.0), Vec2::new(0.0, INCH), Vec2::new(0.0, 0.0)];
    assert_eq!((stack.slices[0].top, &stack.slices[0].outlines[..]), (12.7, &[corner.to_vec()][..]));
    assert_eq!((stack.slices[1].top, stack.slices[1].outlines.len()), (INCH, 0));
    // Objects
    let object = |name: &str| package.objects.iter().find(|object| object.name == name).unwrap();
    let first = object("corner");
    assert_eq!((first.number.as_str(), first.kind, first.stack), ("K-1", Kind::Model, Some(0)));
    assert_eq!(first.id.as_deref(), Some("11111111-2222-3333-4444-555555555555"));
    assert_eq!(first.pick, Some(Pick { group: 0, entries: [0; 3] }));
    let Content::Mesh { points, picks, sets, .. } = &first.content else { panic!() };
    assert_eq!(points[3], Vec3::new(0.0, 0.0, INCH));
    assert_eq!(picks[0], None);
    assert_eq!(picks[1], Some(Pick { group: 1, entries: [0, 1, 2] }));
    assert_eq!((sets[0].name.as_str(), &sets[0].members[..]), ("sides", &[0, 2, 3][..]));
    // Beams: the second has radii and ends of its own; every end without a ball gets one of 0.2 inches
    let Content::Mesh { lattice: Some(lattice), .. } = &object("lattice").content else { panic!() };
    let near = |a: f64, inches: f64| assert!((a - inches * INCH).abs() < 1e-12, "{a}");
    assert_eq!(lattice.beams[0].caps, [Cap::Half; 2]);
    let Beam { ends, radii, caps, .. } = lattice.beams[1];
    assert_eq!((ends, caps), ([1, 2], [Cap::Flat, Cap::Ball]));
    near(radii[0], 0.05);
    near(radii[1], 0.15);
    assert_eq!(lattice.balls.iter().map(|ball| ball.point).collect::<Vec<_>>(), [1, 0, 2]);
    near(lattice.balls[0].radius, 0.3);
    near(lattice.balls[2].radius, 0.2);
    let number = package.objects.iter().position(|object| object.name == "corner").unwrap();
    assert_eq!(lattice.clip, Some(Clip::Inside(number)));
    assert_eq!((&lattice.sets[0].members[..], &lattice.sets[0].balls[..]), (&[1][..], &[0][..]));
    // The object of the other file, which counts in metres
    assert_eq!(object("far").file.as_deref(), Some("3D/other.model"));
    assert_eq!(package.items[0].number, "P");
}

#[test]
fn the_same_package_after_writing() {
    let mut package = read_package(&archive(MODEL), 1 << 20).unwrap();
    // Numbers are written with 8 decimals of an inch, so one in millimetres comes back to the last digit
    package.unit = Unit::Millimeter;
    let bytes = package.write().unwrap();
    assert_eq!(bytes, package.write().unwrap());
    let back = read_package(&bytes, 1 << 20).unwrap();
    assert_eq!(back.groups, package.groups);
    assert_eq!(back.stacks, package.stacks);
    assert_eq!(back.pictures, package.pictures);
    assert_eq!(back.thumbnail, package.thumbnail);
    assert_eq!(back.facts, package.facts);
    assert_eq!(back.items.len(), 4);
    // Every thing has a lasting name now, because one had
    assert!(back.objects.iter().all(|object| object.id.as_ref().is_some_and(|id| id.len() == 36 || id == "u")));
    let model = |package: &Package| {
        let mut model = package.model().unwrap();
        model.parts.sort_by(|a, b| a.name.cmp(&b.name));
        model.items.sort_by(|a, b| a.name.cmp(&b.name));
        // Three times 25.4 is not 76.2 to the last bit
        let round = |x: f64| (x * 1e9).round() / 1e9;
        for item in &mut model.items {
            item.part = 0;
            if let Some(place) = &mut item.place {
                let Vec3 { x, y, z } = place.origin;
                place.origin = Vec3::new(round(x), round(y), round(z));
            }
        }
        model
    };
    assert_eq!(model(&back), model(&package));
}

#[test]
fn a_model_of_a_package() {
    let model = read(&archive(MODEL)).unwrap();
    assert_eq!((model.name.as_str(), &model.facts[..]), ("A & B", &[("Designer".into(), "nobody".into())][..]));
    let names: Vec<&str> = model.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["corner", "far", "picture", "lattice"]);
    assert_eq!(model.left_out.len(), 2, "{:?}", model.left_out);
    let part = |name: &str| model.parts.iter().find(|part| part.name == name).unwrap();
    // A corner of a cube has a sixth of its volume: one inch, and 10 mm
    assert!((part("corner").volume() - INCH.powi(3) / 6.0).abs() < 1e-9);
    assert!((part("far").volume() - 1000.0 / 6.0).abs() < 1e-9);
    // Turned a quarter around z, 2 inches along x and 3 up: the corner on x comes to (2, 1, 3)
    let place = model.items[0].place.unwrap();
    assert!((place.point(Vec3::new(INCH, 0.0, 0.0)) - Vec3::new(2.0, 1.0, 3.0) * INCH).length() < 1e-9);
    let colours = &part("corner").colours;
    assert_eq!(colours[0], [[128, 128, 128, 255]; 3]);
    assert_eq!(colours[1], [[0, 0, 0, 255], [0, 0, 255, 255], [255, 255, 255, 128]]);
    // Half steel, half red that covers half: the means of 128 and 255, of 128 and 0, of 255 and 128
    assert_eq!(colours[2], [[192, 64, 64, 192]; 3]);
    // Red multiplied with white, and 128/255 with itself: 64
    assert_eq!(colours[3], [[255, 0, 0, 64]; 3]);
    let picture = part("picture");
    assert_eq!(picture.places[1], [[0.0, 0.0], [1.0, 0.0], [0.0, 0.5]]);
    assert_eq!(picture.looks[1].map(|look| look as usize), Some(model.pictures[0].look));
    assert_eq!((picture.looks[0], &model.pictures[0].data[..]), (None, &b"dots"[..]));
    assert_eq!(part("lattice").lines, [[0, 1], [1, 2]]);
}

#[test]
fn models_come_back() {
    let mut model = Model::one(corner());
    model.name = "one".into();
    model.looks = vec![Look::plain("a", [10, 20, 30, 255]), Look::plain("b", [1, 2, 3, 4])];
    model.parts[0].look = Some(1);
    model.parts[0].looks = vec![None, Some(0), None, Some(1)];
    let turned = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::new(1.5, 0.0, -2.0) };
    model.items.push(io::Placed { name: model.parts[0].name.clone(), part: 0, place: Some(turned) });
    for unit in Unit::ALL {
        let back = read(&write_model(&model, unit).unwrap()).unwrap();
        assert_eq!(back.looks, model.looks);
        assert_eq!(back.parts[0].triangles, model.parts[0].triangles);
        assert_eq!(
            (back.parts[0].look, &back.parts[0].looks[..]),
            (Some(1), &[Some(1), Some(0), Some(1), Some(1)][..])
        );
        assert!((back.parts[0].volume() - model.parts[0].volume()).abs() < 1e-6);
        assert!((back.items[1].place.unwrap().origin - turned.origin).length() < 1e-6);
    }
    model.parts[0].colours = vec![[[1, 2, 3, 255], [4, 5, 6, 7], [1, 2, 3, 255]]; 4];
    let back = read(&write_model(&model, Unit::Millimeter).unwrap()).unwrap();
    assert_eq!(back.parts[0].colours, model.parts[0].colours);
    model.items[1].place = Some(Matrix { x: -Vec3::X, ..Matrix::IDENTITY });
    says(write_model(&model, Unit::Millimeter).map(|_| Model::default()), "cannot mirror");
}

#[test]
fn broken_files_say_where() {
    let broken = |from: &str, to: &str| {
        assert!(MODEL.contains(from), "{from}");
        read(&archive(&MODEL.replacen(from, to, 1)))
    };
    says(read(b"solid"), "not a zip archive");
    says(read(&zip::write(&[]).unwrap()), "no 3MF file");
    says(read_package(&archive(MODEL), 3000).map(|_| Model::default()), "more than the");
    says(
        broken("requiredextensions=\"pro b\"", "requiredextensions=\"zz\""),
        "needs an extension that is not read: zz",
    );
    says(broken("unit=\"inch\"", "unit=\"yard\""), "the unit \"yard\" is not known");
    says(
        broken("<vertex x=\"0\" y=\"1\" z=\"0\"/>", "<vertex x=\"0\" y=\"1\"/>"),
        "line 24: a point without x, y and z",
    );
    says(broken("v1=\"1\" v2=\"2\" v3=\"3\"", "v1=\"1\" v2=\"2\" v3=\"4\""), "line 28: there is no point 4");
    says(
        broken("pid=\"2\" p1=\"0\" p2=\"1\" p3=\"2\"", "pid=\"2\" p1=\"0\" p2=\"1\" p3=\"3\""),
        "it has colour 3 of a list with 3",
    );
    says(broken("pid=\"5\"", "pid=\"55\""), "no list of colours or materials with the number 55");
    says(broken("<object id=\"9\"", "<object id=\"8\""), "the number 8 is there twice");
    says(broken("<item objectid=\"9\"/>", "<item objectid=\"99\"/>"), "no object with the number 99");
    says(broken("<component objectid=\"8\" ", "<component objectid=\"12\" "), "all: this object holds itself");
    says(broken("path=\"/3D/other.model\"", "path=\"/3D/none.model\""), "no such file");
    says(broken("0 1 0 -1 0 0 0 0 1 2 0 0", "0 1 0 -1 0 0 0 0 1 2 0"), "a place has twelve numbers");
    says(broken("0 1 0 -1 0 0 0 0 1 2 0 0", "0 1 0 -1 0 0 0 0 0 2 0 0"), "makes the object flat");
    says(broken("r2=\"0.15\"", "r2=\"-1\""), "without a radius");
    says(broken("endindex=\"3\"", "endindex=\"2000000000\""), "a set names a triangle that is not there");
    says(broken("ztop=\"1\"", "ztop=\"0.2\""), "a slice ends below the one before it");
    says(broken("pids=\"1 2\"", "pids=\"6 2\""), "lie in each other");
    // Each object holds the one before it ten times: 10^12 bodies from a few lines
    let many: String = (13..25)
        .map(|id| {
            let one = format!("<component objectid=\"{}\"/>", id - 1);
            format!("<object id=\"{id}\"><components>{}</components></object>", one.repeat(10))
        })
        .collect();
    let bomb = MODEL
        .replace(" </resources>", &format!("{many}</resources>"))
        .replace("item objectid=\"9\"", "item objectid=\"24\"");
    says(read(&archive(&bomb)), "more than a million places");
}

#[test]
fn a_ball_of_a_lattice_can_be_built_by_hand() {
    let mut package = read_package(&archive(MODEL), 1 << 20).unwrap();
    let lattice = package.objects.iter_mut().find_map(|object| match &mut object.content {
        Content::Mesh { lattice, .. } => lattice.as_mut(),
        Content::Parts(_) => None,
    });
    lattice.unwrap().balls = vec![Ball { point: 7, radius: 1.0, pick: None }];
    says(package.write().map(|_| Model::default()), "names a point that is not there");
}
