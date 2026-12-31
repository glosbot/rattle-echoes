// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a STEP file holds beside its bodies, in records that other programs write and OpenCascade does not: each test
//! puts them by hand into the file of a box.

mod step_extra;

use io::step::{Property, Reading, Shape, Spot, Step, Thing, Value, read, read_with, write_with};
use num::Vec3;

/// The file of the box of the scenes, 10 x 20 x 30 mm, with these records behind it. In them `{pd}` stands for the
/// PRODUCT_DEFINITION, `{pds}` for its shape, `{body}`, `{face}` and `{rep}` for the body, its first face and the
/// representation, `{mm}` for the millimetre and `{ctx}` for the context.
fn with(records: &str) -> String {
    let (model, _) = step_extra::scene("ours_checked");
    let base =
        String::from_utf8(write_with(&model, &io::step::Header::default(), &io::step::Extra::default()).unwrap())
            .unwrap();
    let id = |kind: &str| {
        let line = base.lines().find(|line| line.contains(&format!("={kind}"))).unwrap_or_else(|| panic!("{kind}"));
        line.split('=').next().unwrap().to_string()
    };
    let mut records = records.to_string();
    for (word, kind) in [
        ("{pd}", "PRODUCT_DEFINITION('design'"),
        ("{pds}", "PRODUCT_DEFINITION_SHAPE("),
        ("{body}", "MANIFOLD_SOLID_BREP("),
        ("{face}", "ADVANCED_FACE("),
        ("{rep}", "ADVANCED_BREP_SHAPE_REPRESENTATION("),
        ("{mm}", "(LENGTH_UNIT()"),
        ("{ctx}", "(GEOMETRIC_REPRESENTATION_CONTEXT"),
    ] {
        records = records.replace(word, &id(kind));
    }
    base.replace("ENDSEC;\nEND-ISO", &format!("{records}\nENDSEC;\nEND-ISO"))
}

fn step(records: &str) -> Step {
    let step = read(with(records).as_bytes()).unwrap_or_else(|error| panic!("{error}"));
    assert!(step.repairs.is_empty(), "{:?}", step.repairs);
    step
}

fn spot(thing: Thing) -> Spot {
    Spot { product: 0, thing }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs()
}

/// A material by its designation, and densities in kilograms per cubic metre and in pounds per cubic inch.
#[test]
fn densities_in_other_units() {
    let found = step(
        "#900=MATERIAL_DESIGNATION('PA12',({pd}));
#901=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.));
#902=(MASS_UNIT()NAMED_UNIT(*)SI_UNIT(.KILO.,.GRAM.));
#903=DERIVED_UNIT_ELEMENT(#902,1.);
#904=DERIVED_UNIT_ELEMENT(#901,-3.);
#905=DERIVED_UNIT((#903,#904));
#906=MEASURE_REPRESENTATION_ITEM('density',POSITIVE_RATIO_MEASURE(1010.),#905);
#907=REPRESENTATION('density',(#906),{ctx});
#908=PROPERTY_DEFINITION('material property','density',{pd});
#909=PROPERTY_DEFINITION_REPRESENTATION(#908,#907);",
    );
    assert_eq!(found.extra.materials.len(), 1);
    let material = &found.extra.materials[0];
    assert_eq!((material.name.as_str(), material.on.clone()), ("PA12", vec![spot(Thing::Product)]));
    assert!(near(material.density.unwrap(), 1.01), "{:?}", material.density);

    // 0.283 lb/in3 is 7.833... g/cm3: the pound is 453.59237 g, the inch 25.4 mm
    let found = step(
        "#900=(CONVERSION_BASED_UNIT('POUND',#902)MASS_UNIT()NAMED_UNIT(*));
#901=(MASS_UNIT()NAMED_UNIT(*)SI_UNIT($,.GRAM.));
#902=MASS_MEASURE_WITH_UNIT(MASS_MEASURE(453.59237),#901);
#903=(CONVERSION_BASED_UNIT('INCH',#904)LENGTH_UNIT()NAMED_UNIT(*));
#904=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),{mm});
#905=DERIVED_UNIT((#906,#907));
#906=DERIVED_UNIT_ELEMENT(#900,1.);
#907=DERIVED_UNIT_ELEMENT(#903,-3.);
#908=(MEASURE_REPRESENTATION_ITEM()MEASURE_WITH_UNIT(POSITIVE_RATIO_MEASURE(0.283),#905)REPRESENTATION_ITEM('density'));
#909=DESCRIPTIVE_REPRESENTATION_ITEM('material name','Stahl \\X2\\00C4\\X0\\');
#910=REPRESENTATION('material',(#909,#908),{ctx});
#911=MATERIAL_PROPERTY('material property','',{pd});
#912=PROPERTY_DEFINITION_REPRESENTATION(#911,#910);",
    );
    let material = &found.extra.materials[0];
    assert_eq!(material.name, "Stahl \u{c4}");
    let expected = 0.283 * 453.59237 / (2.54 * 2.54 * 2.54);
    assert!(near(material.density.unwrap(), expected), "{:?}", material.density);
}

/// Values of every kind as CATIA and NX write them: by GENERAL_PROPERTY, on a face by the item that it is.
#[test]
fn properties_of_a_face_and_a_part() {
    let found = step(
        "#900=SHAPE_ASPECT('','',{pds},.F.);
#901=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#900,{rep},{face});
#902=(MASS_UNIT()NAMED_UNIT(*)SI_UNIT(.KILO.,.GRAM.));
#903=(MEASURE_REPRESENTATION_ITEM()MEASURE_WITH_UNIT(MASS_MEASURE(2.5),#902)REPRESENTATION_ITEM('weight'));
#904=INTEGER_REPRESENTATION_ITEM('count',4);
#905=BOOLEAN_REPRESENTATION_ITEM('checked',.T.);
#906=(CONVERSION_BASED_UNIT('INCH',#907)LENGTH_UNIT()NAMED_UNIT(*));
#907=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),{mm});
#908=MEASURE_REPRESENTATION_ITEM('wall',LENGTH_MEASURE(0.5),#906);
#909=CARTESIAN_POINT('handle',(1.,2.,3.));
#910=DESCRIPTIVE_REPRESENTATION_ITEM('finish','anodised');
#911=REPRESENTATION('user defined attribute',(#903,#904,#905,#908,#909),{ctx});
#912=GENERAL_PROPERTY('','data',$);
#913=PROPERTY_DEFINITION('data','user defined attribute',{pd});
#914=GENERAL_PROPERTY_ASSOCIATION('user defined attribute',$,#912,#913);
#915=PROPERTY_DEFINITION_REPRESENTATION(#913,#911);
#916=REPRESENTATION('',(#910),{ctx});
#917=PROPERTY_DEFINITION('surface','',#900);
#918=PROPERTY_DEFINITION_REPRESENTATION(#917,#916);",
    );
    assert!(found.left_out.is_empty(), "{:?}", found.left_out);
    let of = |name: &str, value: Value, thing: Thing| Property { name: name.into(), value, on: spot(thing) };
    let part = Thing::Product;
    assert_eq!(
        found.extra.properties,
        [
            of("weight", Value::Number(2.5), part),
            of("count", Value::Number(4.0), part),
            of("checked", Value::Text("true".into()), part),
            of("wall", Value::Length(12.7), part),
            of("handle", Value::Place(Vec3::new(1.0, 2.0, 3.0)), part),
            of("finish", Value::Text("anodised".into()), Thing::Face(0, 0)),
        ]
    );
}

/// Layers on a representation and on a styled item, and hidden things that are no part of the model.
#[test]
fn layers_of_other_kinds() {
    let found = step(
        "#900=PRESENTATION_LAYER_ASSIGNMENT('whole','',({rep}));
#901=STYLED_ITEM('',(),{face});
#902=PRESENTATION_LAYER_ASSIGNMENT('styled','',(#901));
#903=CARTESIAN_POINT('',(0.,0.,0.));
#904=PRESENTATION_LAYER_ASSIGNMENT('nothing','',(#903));
#905=INVISIBILITY((#902));
#906=STYLED_ITEM('',(),#903);
#907=INVISIBILITY((#906));",
    );
    let layers: Vec<(&str, &[Spot])> = found.extra.layers.iter().map(|l| (l.name.as_str(), &l.on[..])).collect();
    assert_eq!(
        layers,
        [("whole", &[spot(Thing::Product)][..]), ("styled", &[spot(Thing::Face(0, 0))][..]), ("nothing", &[][..])]
    );
    assert_eq!(found.extra.hidden, [spot(Thing::Face(0, 0))]);
    let left: Vec<(&str, usize)> = found.left_out.iter().map(|(what, &count)| (what.as_str(), count)).collect();
    assert_eq!(
        left,
        [
            ("CARTESIAN_POINT on a layer", 1),
            ("hidden thing that is no part of the model, such as one use of a part", 1)
        ]
    );
}

/// A document without a file of its own, a file that lies somewhere else, and a product definition with documents.
#[test]
fn documents_of_other_kinds() {
    let found = step(
        "#900=DOCUMENT_TYPE('drawing');
#901=DOCUMENT('D-17','assembly drawing','sheet 1',#900);
#902=APPLIED_DOCUMENT_REFERENCE(#901,'',({pd}));
#903=IDENTIFICATION_ROLE('external document id and location',$);
#904=EXTERNAL_SOURCE(IDENTIFIER('parts/'));
#905=APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT('bolt.stp',#903,#904,({pd}));
#906=DOCUMENT_FILE('seen.pdf','','about it',#900,'',$);
#907=APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT('/srv/seen.pdf',#903,#904,(#906));",
    );
    let all: Vec<(&str, &str, &[Spot])> =
        found.extra.documents.iter().map(|d| (d.name.as_str(), d.about.as_str(), &d.on[..])).collect();
    let on = [spot(Thing::Product)];
    assert_eq!(all, [("D-17", "sheet 1", &on[..]), ("bolt.stp", "parts/", &on[..]), ("seen.pdf", "about it", &[][..])]);
}

/// The third edition can put a shape into another file.
#[test]
fn a_shape_in_another_file() {
    let file = with("").replace("DATA;\n", "REFERENCE;\n#950=<part.stp#a>;\nENDSEC;\nDATA;\n");
    let rep = file.lines().find(|line| line.contains("=SHAPE_DEFINITION_REPRESENTATION(")).unwrap();
    let elsewhere = format!("{},#950);", rep.split(',').next().unwrap());
    let found = read(file.replace(rep, &elsewhere).as_bytes()).unwrap();
    // The box of the file is then a shape of no part, which is read as a part of its own
    assert_eq!(found.model.products.iter().map(|p| p.bodies.len()).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(found.left_out.get("shape of a part that stands in another file"), Some(&1), "{:?}", found.left_out);
}

/// What is wrong in one of these records ends the reading with its place, and behind it the rest is read.
#[test]
fn faults_are_said_and_passed() {
    for (records, fault) in [
        ("#900=PRESENTATION_LAYER_ASSIGNMENT('a','',#1);", "#900: value 3"),
        ("#900=INVISIBILITY(7);", "#900: value 1"),
        ("#900=PRESENTATION_LAYER_ASSIGNMENT('a','',(#999));", "#999"),
        ("#900=PROPERTY_DEFINITION_REPRESENTATION(#999,#998);", "#999"),
        ("#900=MATERIAL_DESIGNATION('a',(#999));", "#999"),
        ("#900=DOCUMENT_FILE(1,2,3);", "#900"),
        ("#900=APPLIED_DOCUMENT_REFERENCE(#999,'',(#998));", "#99"),
        ("#900=APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT(1);", "#900"),
        (
            "#900=DERIVED_UNIT((#900));\n#901=DERIVED_UNIT_ELEMENT(#900,1.);\n\
             #902=MEASURE_REPRESENTATION_ITEM('a',LENGTH_MEASURE(1.),#900);\n#903=REPRESENTATION('',(#902),{ctx});\n\
             #904=PROPERTY_DEFINITION('a','',{pd});\n#905=PROPERTY_DEFINITION_REPRESENTATION(#904,#903);",
            "#900",
        ),
        ("#900=SHAPE_ASPECT('','',#900,.F.);\n#901=MATERIAL_DESIGNATION('a',(#900));\n#902=INVISIBILITY(#1);", "#902"),
    ] {
        let file = with(records);
        let error = read(file.as_bytes()).unwrap_err().to_string();
        assert!(error.contains(fault), "{records}: {error}");
        let want = Reading { keep_going: true, ..Reading::default() };
        let found = read_with(file.as_bytes(), &want).unwrap_or_else(|error| panic!("{records}: {error}"));
        assert!(!found.repairs.is_empty(), "{records}");
        assert_eq!(found.model.products[0].bodies[0].faces.len(), 6, "{records}");
    }
}

/// A product on a layer or hidden stands for its bodies and curves, and is read back as a product.
#[test]
fn a_whole_part_on_a_layer() {
    let (model, mut extra) = step_extra::scene("ours_points");
    let part = spot(Thing::Product);
    extra.layers = vec![io::step::Layer { name: "a".into(), about: String::new(), on: vec![part] }];
    extra.hidden = vec![part];
    let written = write_with(&model, &io::step::Header::default(), &extra).unwrap();
    let found = read(&written).unwrap();
    assert_eq!((found.extra.layers[0].on.clone(), found.extra.hidden), (vec![part], vec![part]));
    assert!(matches!(found.extra.singles[0].shape, Shape::Point(_)));
}

#[test]
fn refuses_what_it_cannot_write() {
    let (model, extra) = step_extra::scene("ours_points");
    let fails = |change: fn(&mut io::step::Extra), message: &str| {
        let mut extra = extra.clone();
        change(&mut extra);
        let error = write_with(&model, &io::step::Header::default(), &extra).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    };
    fails(|x| x.singles[0].product = 9, "its product is not in the model");
    fails(|x| x.singles[0].shape = Shape::Curve(Vec::new()), "it has no pieces");
    fails(|x| x.hidden = vec![Spot { product: 0, thing: Thing::Body(7) }], "the model does not have this");
    fails(
        |x| x.materials = vec![io::step::Material { name: "a".into(), ..io::step::Material::default() }],
        "nothing is made of it",
    );
    fails(|x| x.singles[0].shape = Shape::Point(Vec3::new(f64::NAN, 0.0, 0.0)), "not a number or infinite");
}
