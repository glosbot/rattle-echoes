// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions, tolerances and datums that OpenCascade does not write: records by hand, models of our own that are
//! written and read, and data that has to be refused. What OpenCascade writes is in `judged_step_pmi.rs`.

use geom::{Curve, Frame, Segment, Spline};
use io::step::pmi::{AngleSide, Datum, DatumModifier, DatumReference, Dimension, DimensionKind, Limits, Note};
use io::step::pmi::{SizeModifier, Target, TargetShape, Tolerance, ToleranceKind, ToleranceModifier, Unit};
use io::step::pmi::{ValuedModifier, Zone};
use io::step::{Pmi, Reading, Spot, Step, Thing, read, read_with, write_with};
use num::Vec3;
use std::sync::Arc;

/// A box of 10 x 20 x 30 mm without anything beside it.
fn plain() -> Step {
    let path = format!("{}/tests/step/pmi_distance_pm.step", env!("CARGO_MANIFEST_DIR"));
    let mut step = read(&std::fs::read(path).expect("a file of the judged test")).expect("it is read");
    step.extra.pmi = Pmi::default();
    step
}

/// The number of each record of the given kind.
fn ids(text: &str, kind: &str) -> Vec<String> {
    let found = text.lines().filter_map(|line| line.split_once('='));
    found.filter(|(_, rest)| rest.starts_with(kind)).map(|(id, _)| id.to_string()).collect()
}

/// The file of the box with more records. In them `FACE0` to `FACE5` are its faces, `SHAPE` its
/// PRODUCT_DEFINITION_SHAPE, `REP` its representation, `CONTEXT` its context, `MM` and `RAD` the units.
fn with(records: &str) -> Vec<u8> {
    let step = plain();
    let text = String::from_utf8(write_with(&step.model, &step.header, &step.extra).expect("written")).expect("text");
    let mut records = records.to_string();
    for (i, face) in ids(&text, "ADVANCED_FACE").iter().enumerate() {
        records = records.replace(&format!("FACE{i}"), face);
    }
    let one = |kind: &str| ids(&text, kind).first().unwrap_or_else(|| panic!("there is no {kind}")).clone();
    let context = one("(GEOMETRIC_REPRESENTATION_CONTEXT(3)");
    let records = records
        .replace("SHAPE;", &format!("{};", one("PRODUCT_DEFINITION_SHAPE")))
        .replace("SHAPE,", &format!("{},", one("PRODUCT_DEFINITION_SHAPE")))
        .replace("SHAPE)", &format!("{})", one("PRODUCT_DEFINITION_SHAPE")))
        .replace("REP,", &format!("{},", one("ADVANCED_BREP_SHAPE_REPRESENTATION")))
        .replace("CONTEXT)", &format!("{context})"))
        .replace("MM)", &format!("{})", one("(LENGTH_UNIT()")))
        .replace("RAD)", &format!("{})", one("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()")));
    let end = text.rfind("ENDSEC;").expect("the end of the data");
    format!("{}{records}\n{}", &text[..end], &text[end..]).into_bytes()
}

/// Shape aspects `#1000` to `#1005` on the six faces.
const ASPECTS: &str = "
#1000=SHAPE_ASPECT('','',SHAPE,.T.);
#1001=SHAPE_ASPECT('','',SHAPE,.T.);
#1002=SHAPE_ASPECT('','',SHAPE,.T.);
#1003=SHAPE_ASPECT('','',SHAPE,.T.);
#1004=SHAPE_ASPECT('','',SHAPE,.T.);
#1005=SHAPE_ASPECT('','',SHAPE,.T.);
#1010=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1000,REP,FACE0);
#1011=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1001,REP,FACE1);
#1012=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1002,REP,FACE2);
#1013=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1003,REP,FACE3);
#1014=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1004,REP,FACE4);
#1015=ITEM_IDENTIFIED_REPRESENTATION_USAGE('','',#1005,REP,SET_REPRESENTATION_ITEM((FACE5,FACE4)));
";

fn face(number: u32) -> Spot {
    Spot { product: 0, thing: Thing::Face(0, number) }
}

fn read_records(records: &str) -> Step {
    read(&with(&format!("{ASPECTS}{records}"))).expect("the file is read")
}

#[test]
fn degrees_inches_and_a_size_between_two_faces() {
    let step = read_records(
        "#2000=(CONVERSION_BASED_UNIT('DEGREE',#2001)NAMED_UNIT(#2002)PLANE_ANGLE_UNIT());
#2001=PLANE_ANGLE_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(1.745329251994E-2),RAD);
#2002=DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.);
#2003=(CONVERSION_BASED_UNIT('INCH',#2004)LENGTH_UNIT()NAMED_UNIT(#2002));
#2004=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),MM);
#2010=ANGULAR_LOCATION('the slope',$,#1000,#1001,.LARGE.);
#2011=MEASURE_REPRESENTATION_ITEM('nominal value',PLANE_ANGLE_MEASURE(90.),#2000);
#2012=SHAPE_DIMENSION_REPRESENTATION('',(#2011),CONTEXT);
#2013=DIMENSIONAL_CHARACTERISTIC_REPRESENTATION(#2010,#2012);
#2020=DIMENSIONAL_SIZE(#1005,'thickness');
#2021=MEASURE_REPRESENTATION_ITEM('nominal value',LENGTH_MEASURE(2.),#2003);
#2022=SHAPE_DIMENSION_REPRESENTATION('wall',(#2021),CONTEXT);
#2023=DIMENSIONAL_CHARACTERISTIC_REPRESENTATION(#2020,#2022);",
    );
    let [angle, size] = &step.extra.pmi.dimensions[..] else { panic!("{:?}", step.extra.pmi) };
    assert_eq!(angle.kind, DimensionKind::Angle);
    assert_eq!(angle.angle, AngleSide::Large);
    assert_eq!(angle.name, "the slope");
    assert!((angle.value.expect("a value") - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!((size.kind, size.name.as_str()), (DimensionKind::Thickness, "wall"));
    assert!((size.value.expect("a value") - 50.8).abs() < 1e-12);
    // The set of items names two faces
    assert_eq!(size.from.len(), 2);
    assert!(step.left_out.is_empty(), "{:?}", step.left_out);
}

#[test]
fn old_datum_references_and_old_modifiers() {
    let step = read_records(
        "#2000=DATUM_FEATURE('','',SHAPE,.T.);
#2001=DATUM('','',SHAPE,.F.,'A');
#2002=SHAPE_ASPECT_RELATIONSHIP('','',#2000,#2001);
#2003=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#2000,REP,FACE0);
#2004=DATUM_FEATURE('','',SHAPE,.T.);
#2005=DATUM('','',SHAPE,.F.,'B');
#2006=SHAPE_ASPECT_RELATIONSHIP('','',#2004,#2005);
#2007=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#2004,REP,FACE1);
#2010=DATUM_REFERENCE(2,#2001);
#2011=DATUM_REFERENCE(1,#2005);
#2012=DATUM_REFERENCE(2,#2005);
#2020=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.2),MM);
#2021=ANGULARITY_TOLERANCE('old','',#2020,#1002,(#2010,#2011,#2012));
#2022=(GEOMETRIC_TOLERANCE('','',#2020,#1003)MODIFIED_GEOMETRIC_TOLERANCE(.MAXIMUM_MATERIAL_CONDITION.)
POSITION_TOLERANCE());
#2023=DATUM_REFERENCE_COMPARTMENT('','',SHAPE,.F.,#2001,(.MAXIMUM_MATERIAL_REQUIREMENT.));
#2024=(GEOMETRIC_TOLERANCE('','',#2020,#1004)GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE((#2023))
SYMMETRY_TOLERANCE());",
    );
    let pmi = &step.extra.pmi;
    assert_eq!(pmi.datums.len(), 2);
    let [angularity, position, symmetry] = &pmi.tolerances[..] else { panic!("{pmi:?}") };
    let letters: Vec<Vec<usize>> = angularity.datums.iter().map(|reference| reference.datums.clone()).collect();
    assert_eq!(letters, [vec![1], vec![0, 1]]);
    assert_eq!(position.modifiers, [ToleranceModifier::MaximumMaterial]);
    assert_eq!(symmetry.datums[0].modifiers, [DatumModifier::MaximumMaterial]);
    assert_eq!(symmetry.on, [face(4)]);
    assert!(step.left_out.is_empty(), "{:?}", step.left_out);
}

#[test]
fn groups_centres_all_around_and_a_tolerance_on_a_dimension() {
    let step = read_records(
        "#2000=ALL_AROUND_SHAPE_ASPECT('','',SHAPE,.T.);
#2001=SHAPE_ASPECT_RELATIONSHIP('','',#2000,#1000);
#2002=SHAPE_ASPECT_RELATIONSHIP('','',#2000,#1001);
#2003=CENTRE_OF_SYMMETRY('','',SHAPE,.T.);
#2004=SHAPE_ASPECT_DERIVING_RELATIONSHIP('','',#2003,#1002);
#2005=SHAPE_ASPECT_DERIVING_RELATIONSHIP('','',#2003,#1003);
#2006=DIMENSIONAL_SIZE(#1004,'diameter');
#2010=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.1),MM);
#2011=SURFACE_PROFILE_TOLERANCE('','',#2010,#2000);
#2012=POSITION_TOLERANCE('','',#2010,#2003);
#2013=POSITION_TOLERANCE('','',#2010,#2006);
#2014=FLATNESS_TOLERANCE('','',#2010,SHAPE);",
    );
    let [around, centre, size, whole] = &step.extra.pmi.tolerances[..] else { panic!("{:?}", step.extra.pmi) };
    assert!(around.all_around);
    assert_eq!(around.on, [face(0), face(1)]);
    assert_eq!(centre.on, [face(2), face(3)]);
    assert_eq!(size.on, [face(4)]);
    assert_eq!(whole.on, [Spot { product: 0, thing: Thing::Product }]);
    assert!(step.left_out.is_empty(), "{:?}", step.left_out);
}

#[test]
fn tessellated_notes_with_a_place_of_their_own() {
    let step = read_records(
        "#2000=COORDINATES_LIST('',3,((0.,0.,0.),(3.,0.,0.),(3.,4.,0.)));
#2001=CARTESIAN_POINT('',(0.,0.,7.));
#2002=AXIS2_PLACEMENT_3D('',#2001,$,$);
#2003=(GEOMETRIC_REPRESENTATION_ITEM()REPOSITIONED_TESSELLATED_ITEM(#2002)REPRESENTATION_ITEM('')
TESSELLATED_CURVE_SET(#2000,((1,2,3)))TESSELLATED_ITEM());
#2004=TESSELLATED_GEOMETRIC_SET('',(#2003));
#2005=TESSELLATED_ANNOTATION_OCCURRENCE('flag',(),#2004);
#2006=DRAUGHTING_CALLOUT('flag',(#2005));
#2007=DRAUGHTING_MODEL('',(#2006),CONTEXT);
#2008=DRAUGHTING_MODEL_ITEM_ASSOCIATION('PMI representation to presentation link','',#1002,#2007,#2006);",
    );
    let [note] = &step.extra.pmi.notes[..] else { panic!("{:?}", step.extra.pmi) };
    assert_eq!((note.name.as_str(), &note.on[..]), ("flag", &[face(2)][..]));
    let ends: Vec<Vec3> = note.lines.iter().map(Segment::end_point).collect();
    assert_eq!(ends, [Vec3::new(3.0, 0.0, 7.0), Vec3::new(3.0, 4.0, 7.0)]);
}

#[test]
fn what_cannot_be_read_is_counted() {
    let step = read_records(
        "#2000=DIMENSIONAL_SIZE(#1000,'width of the thread');
#2001=DIMENSIONAL_SIZE(#1001,'diameter');
#2002=DESCRIPTIVE_REPRESENTATION_ITEM('','');
#2003=TYPE_QUALIFIER('average');
#2004=(LENGTH_MEASURE_WITH_UNIT()MEASURE_REPRESENTATION_ITEM()MEASURE_WITH_UNIT(LENGTH_MEASURE(5.),MM)
QUALIFIED_REPRESENTATION_ITEM((#2003))REPRESENTATION_ITEM('nominal value'));
#2005=SHAPE_DIMENSION_REPRESENTATION('',(#2004,#2002),CONTEXT);
#2006=DIMENSIONAL_CHARACTERISTIC_REPRESENTATION(#2001,#2005);",
    );
    assert_eq!(step.extra.pmi.dimensions.len(), 1);
    let left: Vec<&str> = step.left_out.keys().map(String::as_str).collect();
    let expected = [
        "dimension of an unknown kind",
        "modifier of a dimension without a word",
        "qualifier of a dimension other than minimum and maximum",
    ];
    assert_eq!(left, expected);
}

#[test]
fn damaged_records_are_an_error_or_left_out() {
    let records = "#2000=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.1),MM);
#2001=FLATNESS_TOLERANCE('','',#2000,#9999);
#2002=FLATNESS_TOLERANCE('','',#2000,#1000);";
    let data = with(&format!("{ASPECTS}{records}"));
    let error = read(&data).expect_err("a record is not there");
    assert!(error.to_string().contains("#9999"), "{error}");
    let step = read_with(&data, &Reading { keep_going: true, ..Reading::default() }).expect("it goes on");
    assert_eq!(step.extra.pmi.tolerances.len(), 1);
    assert_eq!(step.left_out.get("tolerance, damaged"), Some(&1));
    assert_eq!(step.repairs.len(), 1);
}

/// A note that is cut off in its text does not take the others with it.
#[test]
fn a_damaged_note_is_left_out() {
    let whole = std::fs::read_to_string("tests/step/pmi_drawn_notes.step").expect("the file is there");
    let many = read(whole.as_bytes()).expect("the whole file is read").extra.pmi.notes.len();
    let at = whole.find("DRAUGHTING_CALLOUT(").expect("a note") + "DRAUGHTING_CALLOUT(".len();
    let data = format!("{}$$,{}", &whole[..at], &whole[at..]);
    read(data.as_bytes()).expect_err("the record is damaged");
    let step = read_with(data.as_bytes(), &Reading { keep_going: true, ..Reading::default() }).expect("it goes on");
    assert!(step.extra.pmi.notes.len() + 1 >= many && !step.repairs.is_empty(), "{:?}", step.left_out);
}

/// Everything that the types hold.
fn everything() -> Pmi {
    let frame = Frame { origin: Vec3::new(1.0, 2.0, 3.0), x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
    let target = |number: u32, shape: TargetShape, on: Vec<Spot>| Target { number, shape, frame, on };
    let place = |target: Target| {
        if target.shape == TargetShape::Area { Target { frame: Frame::WORLD, ..target } } else { target }
    };
    let datums = vec![
        Datum { letter: "A".into(), on: vec![face(0)], targets: Vec::new() },
        Datum { letter: "B".into(), on: vec![face(1), face(2)], targets: Vec::new() },
        Datum {
            letter: "C".into(),
            on: Vec::new(),
            targets: vec![
                place(target(1, TargetShape::Point, vec![face(3)])),
                place(target(2, TargetShape::Line(4.0), Vec::new())),
                place(target(3, TargetShape::Rectangle(5.0, 2.0), vec![face(3)])),
                place(target(4, TargetShape::Circle(3.0), vec![face(3)])),
                place(target(5, TargetShape::Area, vec![face(3)])),
            ],
        },
    ];
    let dimension = |kind: DimensionKind, from: Vec<Spot>| Dimension {
        name: String::new(),
        kind,
        from,
        to: Vec::new(),
        value: Some(5.0),
        limits: Limits::Open,
        modifiers: Vec::new(),
        digits: None,
        angle: AngleSide::Equal,
    };
    let dimensions = vec![
        Dimension {
            limits: Limits::Exact,
            name: "pitch 'M'".into(),
            ..dimension(DimensionKind::Diameter, vec![face(0)])
        },
        Dimension { limits: Limits::Reference, ..dimension(DimensionKind::Radius, vec![face(1), face(2)]) },
        Dimension {
            limits: Limits::Fit { letters: "h".into(), grade: "6".into(), hole: false },
            modifiers: vec![SizeModifier::Envelope, SizeModifier::Independent, SizeModifier::ByArea],
            digits: Some((2, 1)),
            ..dimension(DimensionKind::Diameter, vec![face(3)])
        },
        Dimension {
            value: None,
            limits: Limits::Between { low: 4.0, high: 6.0 },
            ..dimension(DimensionKind::Thickness, vec![face(4)])
        },
        Dimension {
            to: vec![face(5)],
            value: Some(0.0),
            limits: Limits::Around { below: -0.1, above: 0.0 },
            ..dimension(DimensionKind::Distance, vec![face(4)])
        },
        Dimension {
            to: vec![face(1)],
            value: Some(1.5),
            angle: AngleSide::Small,
            limits: Limits::Most,
            ..dimension(DimensionKind::Angle, vec![face(0)])
        },
        Dimension {
            value: None,
            ..dimension(DimensionKind::CurveLength, vec![Spot { product: 0, thing: Thing::Product }])
        },
    ];
    let tolerance = |kind: ToleranceKind, on: Vec<Spot>| Tolerance {
        name: String::new(),
        kind,
        value: 0.1,
        zone: Zone::Width,
        on,
        modifiers: Vec::new(),
        datums: Vec::new(),
        projected: None,
        most: None,
        unequal: None,
        per: None,
        all_around: false,
    };
    let reference = |datums: Vec<usize>| DatumReference { datums, ..DatumReference::default() };
    let tolerances = vec![
        Tolerance {
            name: "holes".into(),
            zone: Zone::Diameter,
            modifiers: vec![ToleranceModifier::MaximumMaterial, ToleranceModifier::Separate],
            datums: vec![
                DatumReference {
                    valued: vec![(ValuedModifier::Spherical, 6.0), (ValuedModifier::Distance, 1.5)],
                    ..reference(vec![0])
                },
                DatumReference { modifiers: vec![DatumModifier::Plane, DatumModifier::Basic], ..reference(vec![1, 2]) },
            ],
            projected: Some(12.0),
            most: Some(0.4),
            ..tolerance(ToleranceKind::Position, vec![face(3)])
        },
        Tolerance {
            unequal: Some(-0.05),
            all_around: true,
            ..tolerance(ToleranceKind::SurfaceProfile, vec![face(1), face(2)])
        },
        Tolerance { per: Some(Unit::Length(100.0)), ..tolerance(ToleranceKind::Straightness, vec![face(0)]) },
        Tolerance { per: Some(Unit::Square(50.0)), ..tolerance(ToleranceKind::Flatness, vec![face(0)]) },
        Tolerance { per: Some(Unit::Rectangle(50.0, 20.0)), ..tolerance(ToleranceKind::Flatness, vec![face(1)]) },
        Tolerance { per: Some(Unit::Circle(8.0)), ..tolerance(ToleranceKind::Flatness, vec![face(2)]) },
        Tolerance {
            zone: Zone::Sphere,
            projected: Some(3.0),
            ..tolerance(ToleranceKind::Position, vec![Spot { product: 0, thing: Thing::Product }])
        },
    ];
    let line = |from: Vec3, to: Vec3| {
        let (direction, end) = ((to - from).unit().expect("two points"), (to - from).length());
        Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end }
    };
    let flat = Frame { origin: Vec3::new(0.0, 0.0, 40.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    let spline = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::new(0.0, 0.0, 41.0), Vec3::new(2.0, 3.0, 41.0), Vec3::new(4.0, 0.0, 41.0)],
        weights: Vec::new(),
    };
    let notes = vec![
        Note {
            name: "frame".into(),
            on: vec![face(3)],
            lines: vec![
                line(Vec3::new(0.0, 0.0, 40.0), Vec3::new(8.0, 0.0, 40.0)),
                line(Vec3::new(8.0, 0.0, 40.0), Vec3::new(8.0, 6.0, 40.0)),
                Segment { curve: Curve::Circle { frame: flat, radius: 3.0 }, start: 5.0, end: 1.0 },
                Segment {
                    curve: Curve::Ellipse { frame: flat, major: 5.0, minor: 2.0 },
                    start: 0.0,
                    end: std::f64::consts::TAU,
                },
                Segment { curve: Curve::Spline(Arc::new(spline)), start: 1.0, end: 0.0 },
            ],
            product: 0,
        },
        Note { name: "free".into(), on: Vec::new(), lines: vec![line(Vec3::ZERO, Vec3::X)], product: 0 },
    ];
    Pmi { datums, dimensions, tolerances, notes }
}

fn written(pmi: Pmi) -> Result<Vec<u8>, io::Error> {
    let mut step = plain();
    step.extra.pmi = pmi;
    write_with(&step.model, &step.header, &step.extra)
}

#[test]
fn everything_is_written_and_read_again() {
    let pmi = everything();
    let data = written(pmi.clone()).expect("written");
    if let Ok(folder) = std::env::var("PMI_WRITTEN") {
        std::fs::write(format!("{folder}/everything.step"), &data).expect("the folder is there");
    }
    let step = read(&data).expect("read");
    assert!(step.left_out.is_empty(), "{:?}", step.left_out);
    assert_eq!(step.extra.pmi.datums, pmi.datums);
    for (found, meant) in step.extra.pmi.dimensions.iter().zip(&pmi.dimensions) {
        assert_eq!(found, meant);
    }
    assert_eq!(step.extra.pmi.dimensions.len(), pmi.dimensions.len());
    for (found, meant) in step.extra.pmi.tolerances.iter().zip(&pmi.tolerances) {
        assert_eq!(found, meant);
    }
    assert_eq!(step.extra.pmi.tolerances.len(), pmi.tolerances.len());
    assert_eq!(step.extra.pmi.notes.len(), 2);
    for (found, meant) in step.extra.pmi.notes.iter().zip(&pmi.notes) {
        assert_eq!((&found.name, &found.on, found.product), (&meant.name, &meant.on, meant.product));
        // Lines come back as they were; their parameters may differ in the last digits
        assert_eq!(found.lines.len(), meant.lines.len(), "{}", found.name);
        for (found, meant) in found.lines.iter().zip(&meant.lines) {
            for share in [0.0, 0.25, 0.5, 1.0] {
                let at = |line: &Segment| line.curve.point(line.start + (line.end - line.start) * share);
                assert!((at(found) - at(meant)).length() < 1e-9, "{found:?} is not {meant:?}");
            }
        }
    }
}

#[test]
fn bad_data_is_refused_with_what_is_wrong() {
    let all = everything();
    let cases: [(&str, fn(&mut Pmi)); 14] = [
        ("a datum that is not there", |p| p.tolerances[0].datums[0].datums[0] = 3),
        ("more than 0", |p| p.tolerances[0].value = 0.0),
        ("more than 0", |p| p.tolerances[0].value = f64::NAN),
        ("needs a datum", |p| p.tolerances[2].kind = ToleranceKind::Parallelism),
        ("`on` is empty", |p| p.tolerances[1].on.clear()),
        ("material condition", |p| p.tolerances[0].modifiers.clear()),
        ("a size has no `to`", |p| p.dimensions[0].to = vec![face(1)]),
        ("a distance needs `to`", |p| p.dimensions[4].to.clear()),
        ("`from` is empty", |p| p.dimensions[0].from.clear()),
        ("lower limit is above", |p| p.dimensions[3].limits = Limits::Between { low: 2.0, high: 1.0 }),
        ("`on` is empty", |p| p.datums[0].on.clear()),
        ("a product that is not there", |p| p.notes[0].product = 1),
        ("only an angle", |p| p.dimensions[0].angle = AngleSide::Large),
        ("does not have", |p| p.dimensions[0].from = vec![face(17)]),
    ];
    for (words, spoil) in cases {
        let mut pmi = all.clone();
        spoil(&mut pmi);
        let error = written(pmi).expect_err(words);
        assert!(error.to_string().contains(words), "{words}: {error}");
    }
}
