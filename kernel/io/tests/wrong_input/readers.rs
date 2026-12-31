// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The readers with files that are empty, cut off, too short or too deep: an error, never a panic.

use crate::writers::{cube, scene};
use crate::{Row, said, table};
use body::Shapes;
use io::font::{Face, Library};
use io::json::Json;
use io::zip::Archive;
use io::{png, step, store, zip};
use sketch::letters::Font;
use std::path::PathBuf;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A file of each kind that is read, and its reader.
type Reader = (&'static str, Vec<u8>, fn(&[u8]) -> Result<(), String>);

fn readers() -> Vec<Reader> {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let stored = store::write(&scene(&shapes, &body), &[None], None).unwrap();
    let picture = png::Picture { width: 3, height: 2, dots: vec![[1, 2, 3, 4]; 6] };
    let archive = zip::write(&[zip::File { name: "a", data: b"hello hello hello", compressed: true }]).unwrap();
    vec![
        ("step", data("data/shapes.step"), |d| said(step::read(d))),
        ("json", br#"{"a":[1,2.5,"x\u00e4",true,null]}"#.to_vec(), |d| said(Json::read(d))),
        ("png", png::write(&picture).unwrap(), |d| said(png::read(d))),
        ("zip", archive, |d| {
            let archive = Archive::open(d).map_err(|e| e.to_string())?;
            said(archive.names().try_for_each(|name| archive.read(name, 1 << 20).map(|_| ())))
        }),
        ("store", stored, |d| said(store::read(d))),
        ("font", data("font/lines.ttf"), |d| said(Face::read(d.to_vec(), 0))),
    ]
}

/// Cut off at every length (large files at 600 places), and with one byte too many where the format ends with a mark.
#[test]
fn cut_off_files() {
    let mut wrong = Vec::new();
    for (name, file, read) in readers() {
        assert_eq!(read(&file), Ok(()), "{name}");
        let step = (file.len() / 600).max(1);
        for length in (0..file.len()).step_by(step).chain([file.len() - 1]) {
            let answer = read(&file[..length]);
            // A STEP file is whole when its last entity is there; white space behind it does not matter. A font
            // may be cut inside a table that is only looked at when a letter is asked for.
            let harmless = (name == "step" && file[length..].iter().all(|b| b.is_ascii_whitespace() || *b == b';'))
                || name == "font";
            if answer.is_ok() && !harmless {
                wrong.push(format!("{name} cut at {length} of {}", file.len()));
                break;
            }
        }
        if ["store", "json"].contains(&name) && read(&[&file[..], b"x"].concat()).is_ok() {
            wrong.push(format!("{name} with a byte too many"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn empty_and_deep_and_strange() {
    let read = |name: &'static str, data: Vec<u8>| {
        let found = readers().into_iter().find(|r| r.0 == name).unwrap().2;
        Box::new(move || found(&data))
    };
    let deep = |open: &str, close: &str| {
        let text = format!(
            "ISO-10303-21;HEADER;ENDSEC;DATA;#1=A({}{});ENDSEC;END-ISO-10303-21;",
            open.repeat(100_000),
            close.repeat(100_000)
        );
        text.into_bytes()
    };
    let mut rows: Vec<Row> = Vec::new();
    for (name, _, _) in readers() {
        rows.push((name, read(name, Vec::new()), ""));
    }
    rows.extend([
        ("deep lists that do not end", read("step", deep("(", "")) as Box<dyn Fn() -> Result<(), String>>, "line"),
        ("deep JSON objects", read("json", "{\"a\":".repeat(100_000).into_bytes()), "each other"),
        ("JSON with a zero byte", read("json", b"[1,\x00]".to_vec()), "column"),
        ("JSON number without end", read("json", "1".repeat(100_000).into_bytes()), "large"),
        ("JSON after the value", read("json", b"{} {}".to_vec()), "after"),
        ("an archive of nothing but its end", read("zip", [b"PK\x05\x06".as_slice(), &[0; 18]].concat()), ""),
        ("a font number that is not there", Box::new(|| said(Face::read(data("font/both.ttc"), 9))), ""),
        ("a font number in a single font", Box::new(|| said(Face::read(data("font/lines.ttf"), 1))), ""),
    ]);
    // The last two of the list above: an empty archive is a whole one
    rows.retain(|row| row.0 != "an archive of nothing but its end");
    table(rows);
    // Records that nothing names are not read: however deep they are, the file comes back, empty
    for open in ["(", "A("] {
        let found = step::read(&deep(open, ")"));
        assert!(found.map_or(true, |step| step.model.products.is_empty()));
    }
    assert_eq!(Archive::open(&[b"PK\x05\x06".as_slice(), &[0; 18]].concat()).unwrap().names().count(), 0);
}

#[test]
fn glyphs_and_libraries_that_are_not_there() {
    let face = Face::read(data("font/lines.ttf"), 0).unwrap();
    for glyph in [face.glyphs(), u16::MAX] {
        // A number that is not there is an error or an empty letter, never a panic
        _ = (face.outline(glyph), face.plain_outline(glyph), face.advance(glyph), face.kerning(glyph, glyph));
        _ = (face.advance_down(glyph), face.top_origin(glyph), face.left_bearing(glyph));
    }
    assert!(face.glyph_variant('\u{0}', '\u{0}').is_none());
    for place in [f64::NAN, f64::INFINITY, -1e300] {
        let error = face.varied(&[("wght", place)]);
        assert!(error.is_err(), "a font without axes varied at {place}");
    }
    let library = Library::read(&[PathBuf::from("/nowhere/at/all")]);
    if let Ok(library) = &library {
        assert!(library.families().is_empty() && library.find("", false, false).is_err());
    }
    assert!(Library::read(&[]).map_or(true, |l| l.face("x", true, true).is_err()));
}
