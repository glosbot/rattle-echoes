// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Wrong input: every error says where, and nothing panics or runs without an end.

use super::*;

fn error(text: &str) -> String {
    read(text.as_bytes()).unwrap_err().to_string()
}

/// A file with nothing but these entities.
fn entities(text: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{text}0\nENDSEC\n0\nEOF\n")
}

#[test]
fn errors_say_where() {
    let cases = [
        ("", "line 1"),
        ("solid cube\nfacet normal 0 0 1\n", "line 1"),
        ("0\nSECTION\n2\nENTITIES\n0\nLINE\n", "line"),
        ("0\nLINE\n8\n0\n0\nEOF\n", "line 2"),
        ("0\nSECTION\n0\nENDSEC\n0\nEOF\n", "no name"),
    ];
    for (text, wanted) in cases {
        let error = error(text);
        assert!(error.contains(wanted), "{text:?}: {error}");
    }
    let wrong = [
        ("0\nLINE\n8\n0\n10\nabc\n20\n0\n11\n1\n21\n1\n", "line 10"),
        ("0\nLINE\n8\n0\n10\nNaN\n20\n0\n11\n1\n21\n1\n", "line 10"),
        ("0\nLINE\n8\n0\n10\n0\n20\n0\n", "no group 11"),
        ("0\nSPLINE\n8\n0\n71\n3\n40\n0\n40\n1\n10\n0\n20\n0\n10\n1\n20\n0\n", "do not fit"),
        ("0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1\n210\n0\n220\n0\n230\n0\n", "normal"),
        ("0\nPOLYLINE\n8\n0\n66\n1\n0\nVERTEX\n8\n0\n10\n0\n20\n0\n", "line 6"),
    ];
    for (text, wanted) in wrong {
        let error = error(&entities(text));
        assert!(error.contains(wanted), "{text:?}: {error}");
    }
}

/// What is whole but says nothing is left out, with its reason, and the rest is read.
#[test]
fn what_is_left_out() {
    let text = "0\nLINE\n8\n0\n10\n1\n20\n1\n11\n1\n21\n1\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n0\n0\n3DSOLID\n8\n0\n1\nxyz\n\
                0\nINSERT\n8\n0\n2\nNONE\n10\n0\n20\n0\n0\nPOINT\n8\n0\n10\n1\n20\n2\n";
    let document = read(entities(text).as_bytes()).unwrap();
    assert_eq!(document.entities.len(), 1);
    let left: Vec<&str> = document.left_out.iter().map(|one| one.what.as_str()).collect();
    assert_eq!(left, ["LINE", "CIRCLE", "3DSOLID", "INSERT"]);
    assert_eq!(document.left_out[0].first, "line 6");
    assert!(document.left_out.iter().all(|one| one.count == 1 && !one.why.is_empty()));
    let units = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n99\n0\nENDSEC\n0\nEOF\n";
    assert!(error(units).contains("no units have the number 99"));
}

/// Windows and old Macintosh lines, blanks before the codes, and an end without EOF's last line break.
#[test]
fn line_ends() {
    let text = entities("0\nLINE\n8\nCUT\n10\n0\n20\n0\n11\n3\n21\n4\n");
    let first = read(text.as_bytes()).unwrap();
    assert_eq!(first.entities.len(), 1);
    for other in [
        text.replace('\n', "\r\n"),
        text.trim_end().to_string(),
        text.replace("\n10\n", "\n  10\n"),
        format!("\u{feff}{text}"),
    ] {
        assert_eq!(read(other.as_bytes()).unwrap().entities, first.entities);
    }
}

/// Blocks that show themselves, and blocks in blocks that would show 10^18 entities.
#[test]
fn blocks_without_an_end() {
    let insert = |name: &str, count: u32| {
        on("0", Shape::Insert(Insert { count: [count, count], step: [1.0, 1.0], ..Insert::new(name, Frame::WORLD) }))
    };
    let block = |name: &str, entities| Block { name: name.into(), base: Vec3::ZERO, entities };
    let mut document = drawing(vec![insert("A", 1)]);
    document.blocks = vec![block("A", vec![insert("B", 1)]), block("B", vec![insert("a", 1)])];
    assert!(document.placed().unwrap_err().to_string().contains("shows itself"));
    let point = on("0", Shape::Point(Vec3::ZERO));
    document.blocks = vec![
        block("A", vec![insert("B", 1000)]),
        block("B", vec![insert("C", 1000)]),
        block("C", vec![insert("D", 1000)]),
        block("D", vec![point]),
    ];
    document.entities = vec![insert("A", 1)];
    assert!(document.placed().unwrap_err().to_string().contains("more than"));
    document.blocks = (0..100).map(|i| block(&format!("N{i}"), vec![insert(&format!("N{}", i + 1), 1)])).collect();
    document.blocks.push(block("N100", Vec::new()));
    document.entities = vec![insert("N0", 1)];
    assert!(document.placed().unwrap_err().to_string().contains("deep"));
    document.entities = vec![insert("NOWHERE", 1)];
    assert!(document.placed().unwrap_err().to_string().contains("no such block"));
    assert!(document.write(&How::default()).is_err());
}

#[test]
fn what_cannot_be_written() {
    let round = |radius: f64| Shape::Curve(circle(at(0.0, 0.0), radius));
    let layers = |names: &[&str]| names.iter().map(|&name| LayerStyle::new(name)).collect::<Vec<_>>();
    let good = drawing(vec![on("0", round(1.0))]);
    assert!(good.write(&How::default()).is_ok());
    let wrong = [
        drawing(vec![on("0", round(f64::NAN))]),
        drawing(vec![on("0", round(-1.0))]),
        drawing(vec![on("0", Shape::Point(at(f64::INFINITY, 0.0)))]),
        drawing(vec![on("", round(1.0))]),
        drawing(vec![on("a|b", round(1.0))]),
        drawing(vec![on("line\nbreak", round(1.0))]),
        drawing(vec![on("0", Shape::Text(Text::new(Frame::WORLD, "x", 0.0)))]),
        drawing(vec![on("0", Shape::Facets { points: vec![at(0.0, 0.0)], faces: vec![vec![0, 1, 2]] })]),
        Document { layers: layers(&["CUT", "cut"]), ..good.clone() },
    ];
    for (number, document) in wrong.iter().enumerate() {
        assert!(document.write(&How::default()).is_err(), "case {number} was written");
    }
    for lines in [0.0, -1.0, f64::NAN] {
        assert!(good.write(&How { lines: Some(lines), ..How::default() }).is_err(), "{lines}");
    }
}

/// Thousands of files with bytes changed, taken out, doubled and cut off: an answer or an error, never a panic. What is
/// read can be taken apart and written, or is refused.
#[test]
fn random_damage() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let (mut read_well, mut refused) = (0, 0);
    for name in ["everything_r12.dxf", "everything_r2000.dxf", "everything_binary.dxf", "everything_r12_binary.dxf"] {
        let whole = file(name);
        for _ in 0..500 {
            let mut data = whole.clone();
            for _ in 0..=random(4) {
                let at = random(data.len());
                match random(5) {
                    0 => data[at] = random(256) as u8,
                    1 => data[at] = b"0123456789-.eE\n"[random(15)],
                    2 => drop(data.drain(at..(at + 1 + random(200)).min(data.len()))),
                    3 => {
                        let piece = data[at..(at + 1 + random(200)).min(data.len())].to_vec();
                        let to = random(data.len());
                        data.splice(to..to, piece);
                    }
                    _ => data.truncate(at + 1),
                }
            }
            match read(&data) {
                Ok(document) => {
                    read_well += 1;
                    let _ = document.placed();
                    let _ = document.sketch(&Choice { hidden: true, hatches: true, ..Choice::default() });
                    if let Ok(data) = document.write(&How { version: Version::R2004, ..How::default() }) {
                        read(&data).unwrap_or_else(|error| panic!("we do not read what we wrote: {error}"));
                    }
                }
                Err(error) => {
                    assert!(!error.to_string().is_empty());
                    refused += 1;
                }
            }
        }
    }
    println!("{read_well} of 2000 damaged files were read, {refused} refused");
    assert!(read_well > 100 && refused > 100);
}
