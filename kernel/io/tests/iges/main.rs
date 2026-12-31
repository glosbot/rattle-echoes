// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies there and back as IGES, files of another program, and what is refused.

#[path = "../write/bodies.rs"]
#[allow(dead_code)]
mod bodies;
#[path = "../brep/trip.rs"]
mod trip;

use io::exact::Model;
use io::iges::{self, Form, Iges, Unit};

fn through(form: Form, unit: Unit) -> impl Fn(&Model) -> Result<(Vec<u8>, Model), io::Error> {
    move |model: &Model| {
        let bytes = iges::write(&Iges { model: model.clone(), form, unit, ..Iges::default() })?;
        let back = iges::read(&bytes)?;
        assert!(back.left_out.is_empty() && back.repairs.is_empty(), "{:?} {:?}", back.left_out, back.repairs);
        assert_eq!((back.form, back.unit), (form, unit));
        Ok((bytes, back.model))
    }
}

#[test]
fn solids_come_back_as_they_were() {
    trip::all(&through(Form::Solids, Unit::Millimetre), "solids.igs");
}

#[test]
fn faces_are_sewn_together_again() {
    trip::all(&through(Form::Faces, Unit::Millimetre), "faces.igs");
}

#[test]
fn inches_come_back_as_millimetres() {
    trip::all(&through(Form::Solids, Unit::Inch), "inch.igs");
    trip::all(&through(Form::Faces, Unit::Inch), "inch_faces.igs");
}

#[test]
fn a_machine_keeps_its_parts_names_and_colors() {
    let (model, loose) = trip::machine();
    let first = Iges { model, loose, unit: Unit::Centimetre, ..Iges::default() };
    let before = trip::placed(&first.model);
    for form in [Form::Solids, Form::Faces] {
        let bytes = iges::write(&Iges { form, ..first.clone() }).unwrap();
        if let Ok(folder) = std::env::var("FILES") {
            std::fs::write(format!("{folder}/machine_{form:?}.igs"), &bytes).unwrap();
        }
        let back = iges::read(&bytes).unwrap();
        assert!(back.left_out.is_empty() && back.repairs.is_empty(), "{:?} {:?}", back.left_out, back.repairs);
        let names = |file: &Iges| {
            let one = |product: &io::exact::Product| {
                let parts: Vec<_> = product.parts.iter().map(|part| part.name.clone()).collect();
                (product.name.clone(), parts)
            };
            let mut all: Vec<_> = file.model.products.iter().map(one).collect();
            all.sort();
            // A mirrored part has a product of its own
            all.dedup();
            all
        };
        assert_eq!(names(&back), names(&first));
        let mut after = trip::placed(&back.model);
        let mut before = before.clone();
        let key = |one: &(String, bool, Option<io::exact::Color>, [f64; 5])| format!("{} {:.3?}", one.0, one.3);
        after.sort_by_key(key);
        before.sort_by_key(key);
        assert_eq!(after.len(), before.len());
        for (a, b) in after.iter().zip(&before) {
            assert_eq!((&a.0, a.1), (&b.0, b.1), "{form:?}");
            assert!(trip::near(&a.3, &b.3), "{form:?} {}: {:?} became {:?}", a.0, b.3, a.3);
            // Trimmed faces carry the color of a body that has faces of other colors
            assert!(a.2 == b.2 || form == Form::Faces, "{}: {:?} became {:?}", a.0, b.2, a.2);
        }
        let boxed =
            back.model.products.iter().flat_map(|product| &product.bodies).find(|body| body.name.contains("; marks"));
        let front: Vec<_> = boxed.unwrap().faces.iter().filter(|face| face.name == "front").collect();
        assert_eq!(front.len(), 1);
        assert_eq!(front[0].color.as_ref().map(|color| &color.name[..]), Some("Signal red"));
        assert_eq!((back.loose.wires.len(), back.loose.spots.len()), (5, 1));
        for (a, b) in back.loose.wires.iter().zip(&first.loose.wires) {
            assert_eq!((&a.name, &a.color), (&b.name, &b.color));
            assert!(trip::near(&trip::along(a), &trip::along(b)), "{}: {:?} became {:?}", b.name, b.curves, a.curves);
        }
        let (a, b) = (&back.loose.spots[0], &first.loose.spots[0]);
        assert!((a.at - b.at).length() < 1e-9 && a.name == b.name && a.color == b.color);
        assert_eq!(iges::write(&Iges { form, ..first.clone() }).unwrap(), bytes);
    }
}

/// A file of the tests with something changed in it.
fn changed(name: &str, from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(file(name)).unwrap();
    assert!(text.contains(from), "{name} has no {from}");
    text.replacen(from, &format!("{to:<width$}", width = from.len()), 1).into_bytes()
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/iges/data/{name}.igs", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn fault(bytes: &[u8]) -> String {
    iges::read(bytes).expect_err("this should be refused").to_string()
}

/// A file cut off anywhere, or with one byte changed, is an error or another file, and never a crash or an endless wait.
#[test]
fn survives_damage() {
    let bytes = b"0123456789,;.-EDH \n\xff";
    let mut random = 1u64;
    let mut next = |most: usize| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 33) as usize % most
    };
    for name in [
        "occt/tip_solids",
        "occt/plate_faces",
        "made/rows",
        "made/csg_bracket",
        "made/patch_powers",
        "made/shifted",
        "made/hyperbola",
    ] {
        let data = file(name);
        for end in (0..data.len() - 90).step_by(301) {
            assert!(iges::read(&data[..end]).is_err(), "{name} cut at {end}");
        }
        let mut copy = data.clone();
        for _ in 0..200 {
            let at = next(data.len());
            copy[at] = bytes[next(bytes.len())];
            if let Ok(back) = iges::read(&copy) {
                back.model.placed(1000);
            }
            copy[at] = data[at];
        }
    }
}

#[test]
fn lines_may_end_in_every_way() {
    for name in ["occt/tip_solids", "made/rows"] {
        let (data, text) = (file(name), String::from_utf8(file(name)).unwrap());
        let first = iges::read(&data).unwrap();
        for text in
            [text.replace('\n', "\r\n"), text.replace('\n', "\r"), text.replace('\n', ""), text.trim_end().into()]
        {
            assert_eq!(iges::read(text.as_bytes()).unwrap(), first, "{name}");
        }
    }
}

#[test]
fn wrong_input_is_named() {
    assert!(fault(b"").contains("not an IGES file"), "{}", fault(b""));
    assert!(fault(b"ISO-10303-21;\nHEADER;\n").contains("not an IGES file"));
    let compressed = format!("{:72}C{:7}\n", "", 1);
    assert!(fault(compressed.as_bytes()).contains("compressed"));
    assert!(fault(&changed("made/spike", "156,15,", "156,0,")).contains("type 156: its size 1 is not above 0"));
    assert!(fault(&changed("made/ring", "160,10,2,", "160,1,20,")).contains("type 160"));
    // A pattern whose instance places the pattern
    let error = fault(&changed("made/circle", "408,3,", "408,7,"));
    assert!(error.contains("it is a part of itself"), "{error}");
    let error = fault(&changed("made/csg_bracket", "180,5,-1,-3,1,-5,3;", "180,2,-1,-3;"));
    assert!(error.contains("do not end with one shape"), "{error}");
    let error = fault(&changed("made/csg_bracket", "180,5,-1,-3,1,-5,3;", "180,5,-1,1,-3,-5,3;"));
    assert!(error.contains("without its two shapes"), "{error}");
}

/// An arc of a millionth of a millimetre stays one, and equal ends are a whole circle.
#[test]
fn a_short_arc_is_no_circle() {
    let length = |to: &str| {
        let back = iges::read(&changed("made/arc", "", "")).unwrap();
        assert_eq!(back.loose.wires.len(), 1);
        let text = String::from_utf8(file("made/arc")).unwrap();
        let old = text.lines().find(|line| line.starts_with("100,")).unwrap();
        let new = format!("{:<64}{}", to, &old[64..]);
        let more: Vec<&str> =
            text.lines().filter(|line| line.get(72..73) == Some("P") && !line.starts_with("100,")).collect();
        let text = more
            .iter()
            .fold(text.replace(old, &new), |text, line| text.replace(line, &format!("{:64}{}", "", &line[64..])));
        iges::read(text.as_bytes()).unwrap().loose.wires[0].curves[0].length()
    };
    assert!((length("100,0.,0.,0.,1000.,0.,1000.,1.E-6;") - 1e-6).abs() < 1e-12);
    assert!((length("100,0.,0.,0.,5.,0.,5.,0.;") - 10.0 * std::f64::consts::PI).abs() < 1e-9);
    assert!(
        (length("100,0.,5000.1,-3000.2,5000.15,-3000.2,5000.15,-3000.2;") - 0.1 * std::f64::consts::PI).abs() < 1e-9
    );
}

/// Scale, unit and marks of a file, the name in the column of an entry, and a color by its number.
#[test]
fn what_a_file_says_about_itself() {
    let volume = |bytes: &[u8]| trip::placed(&iges::read(bytes).unwrap().model)[0].3[0];
    let first = volume(&file("made/spike"));
    assert!((first - 80.0 * std::f64::consts::PI).abs() < 1e-6 * first);
    let near = |bytes: Vec<u8>, times: f64| assert!((volume(&bytes) / first / times - 1.0).abs() < 1e-9);
    // A model of half the size, and centimetres by their name alone
    near(changed("made/spike", "1.0,2,", "0.5,2,"), 8.0);
    let by_name = |unit: &str| {
        let text = String::from_utf8(changed("made/spike", "1.0,2,", "1.0,3,")).unwrap();
        text.replace("2HMM,", unit).into_bytes()
    };
    near(by_name("2HCM,"), 1000.0);
    assert!(fault(&by_name("2HXX,")).contains("a unit of length that is not known"));
    // Other marks between numbers and behind them
    let text = String::from_utf8(file("made/spike")).unwrap();
    let turned: Vec<String> = text
        .lines()
        .map(|line| match line.as_bytes()[72] {
            b'G' => {
                line.replace("1H,,1H;,", "1H/\u{1}1H$\u{1}").replace(',', "/").replace(';', "$").replace('\u{1}', "/")
            }
            b'P' => line.replace(',', "/").replace(';', "$"),
            _ => line.into(),
        })
        .collect();
    near(turned.join("\n").into_bytes(), 1.0);
    // The second line of an entry: type, weight, color, lines, form, two empty fields, label and its number
    let old = text.lines().find(|line| line.ends_with("D      2")).unwrap();
    let new = format!("{:>8}{:>8}{:>8}{}{:16}{:>8}{:>8}D      2", 156, 0, 5, &old[24..40], "", "SPIKE", 7);
    let back = iges::read(text.replace(old, &new).as_bytes()).unwrap();
    let body = &back.model.products[0].bodies[0];
    assert!(body.name.starts_with("SPIKE"), "{}", body.name);
    assert_eq!(body.color.as_ref().unwrap().rgb, [1.0, 1.0, 0.0]);
}
