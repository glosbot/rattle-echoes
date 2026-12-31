// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PDF read back: the table of places, the pages, and the operators of their contents.

use crate::inflate;
use crate::sample::{cubic, ellipse, page, rational_circle, v};
use drawing::{Page, Pen, arc, pdf};
use geom::Segment;
use num::{Vec2, Vec3};
use std::f64::consts::{PI, TAU};

fn find(data: &[u8], what: &str, from: usize) -> Option<usize> {
    data[from..].windows(what.len()).position(|w| w == what.as_bytes()).map(|i| i + from)
}

/// The objects of a file, by the table at its end; stream objects come back unpacked behind their dictionary.
fn objects(file: &[u8]) -> Vec<String> {
    assert!(file.starts_with(b"%PDF-1.4\n") && file.ends_with(b"%%EOF\n"));
    let mark = file.windows(9).rposition(|w| w == b"startxref").unwrap();
    let tail = std::str::from_utf8(&file[mark..]).unwrap();
    let table: usize = tail.lines().nth(1).unwrap().parse().unwrap();
    assert!(file[table..].starts_with(b"xref\n0 "));
    let text = String::from_utf8_lossy(&file[table..mark]).into_owned();
    let mut lines = text.lines().skip(1);
    let count: usize = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    assert!(text.contains(&format!("/Size {count}")));
    let entries: Vec<&str> = lines.take(count).collect();
    assert_eq!(entries[0], "0000000000 65535 f ");
    let object = |(i, entry): (usize, &&str)| {
        assert_eq!(entry.len() + 1, 20);
        let place: usize = entry[..10].parse().unwrap();
        let head = format!("{i} 0 obj\n");
        assert!(file[place..].starts_with(head.as_bytes()), "object {i} is not at {place}");
        let end = find(file, "endobj", place).unwrap();
        if let Some(start) = find(&file[..end], "stream\n", place) {
            let dictionary = std::str::from_utf8(&file[place + head.len()..start]).unwrap();
            let length: usize =
                dictionary.split("/Length ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
            let data = &file[start + 7..start + 7 + length];
            assert!(file[start + 7 + length..].starts_with(b"\nendstream\nendobj\n"));
            assert!(dictionary.contains("/FlateDecode"));
            format!("{dictionary}{}", String::from_utf8(inflate::unpack(data)).unwrap())
        } else {
            std::str::from_utf8(&file[place + head.len()..end]).unwrap().to_string()
        }
    };
    entries.iter().enumerate().skip(1).map(object).collect()
}

/// The points along each path of a content, in millimetres.
fn paths(content: &str) -> Vec<Vec<Vec2>> {
    let mut found: Vec<Vec<Vec2>> = Vec::new();
    let mut at = v(0.0, 0.0);
    for line in content.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| words[i].parse::<f64>().unwrap();
        match words.last() {
            Some(&"m") => {
                at = v(n(0), n(1));
                found.push(vec![at]);
            }
            Some(&"l") => {
                let to = v(n(0), n(1));
                found.last_mut().unwrap().extend((1..=64).map(|i| at + (to - at) * (f64::from(i) / 64.0)));
                at = to;
            }
            Some(&"c") => {
                let (one, two, to) = (v(n(0), n(1)), v(n(2), n(3)), v(n(4), n(5)));
                found.last_mut().unwrap().extend((1..=64).map(|i| {
                    let s = f64::from(i) / 64.0;
                    let r = 1.0 - s;
                    at * (r * r * r) + one * (3.0 * r * r * s) + two * (3.0 * r * s * s) + to * (s * s * s)
                }));
                at = to;
            }
            _ => {}
        }
    }
    found
}

fn on(points: &[Vec2], curve: &Segment) {
    let lift = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
    for &p in points {
        let off = (curve.curve.point(curve.nearest(lift(p))) - lift(p)).length();
        assert!(off < 0.001, "{p:?} is off by {off}");
    }
    assert!((lift(points[0]) - curve.start_point()).length() < 1e-5);
    assert!((lift(points[points.len() - 1]) - curve.end_point()).length() < 1e-5);
}

#[test]
fn every_curve_stays_within_a_thousandth_of_a_millimetre() {
    let curves = [
        arc(v(100.0, 100.0), 0.1, 0.0, TAU),
        arc(v(100.0, 100.0), 80.0, 1.0, -3.0),
        // A large radius, where quarter circles would be off by more
        arc(v(100.0, -4900.0), 5000.0, PI / 2.0 - 0.02, PI / 2.0 + 0.02),
        arc(v(2000.0, 2000.0), 1900.0, 0.0, TAU),
        ellipse(120.0, 50.0, 90.0, 5.0, 0.5, false, 0.0, TAU),
        ellipse(120.0, 50.0, 30.0, 12.0, 2.5, true, 5.0, 0.5),
        cubic(),
        rational_circle(100.0, 100.0),
    ];
    for curve in curves {
        let mut ink = drawing::Ink::default();
        ink.draw(curve.clone(), Pen::Visible);
        let page = Page { size: v(4000.0, 4000.0), ink, group: 0.5, title: "one".into() };
        let objects = objects(&pdf::write(&[page]).unwrap());
        let content = objects.iter().find(|o| o.contains(" cm\n")).unwrap();
        let found = paths(content);
        assert_eq!(found.len(), 1);
        on(&found[0], &curve);
    }
}

#[test]
fn a_file_of_two_pages() {
    let mut other = page();
    other.size = v(420.0, 297.0);
    let file = pdf::write(&[page(), other]).unwrap();
    let objects = objects(&file);
    let pages: Vec<&String> = objects.iter().filter(|o| o.contains("/Type /Page ")).collect();
    assert_eq!(pages.len(), 2);
    assert!(objects[1].contains("/Count 2"));
    // 297 by 210 mm and A3 in points of 1/72 inch
    assert!(pages[0].contains("/MediaBox [0 0 841.889764 595.275591]"), "{}", pages[0]);
    assert!(pages[1].contains("/MediaBox [0 0 1190.551181 841.889764]"));
    let content = objects.iter().find(|o| o.contains(" cm\n")).unwrap();
    assert!(content.contains("2.834646 0 0 2.834646 0 0 cm\n1 J 1 j\n"));
    assert!(content.contains("0.25 w [2.75 1] 0 d\n"));
    assert!(content.contains("0.5 w [] 0 d\n"));
    // One invisible text for each line of words, as hexadecimal codes; "upwards 123" turned by a quarter
    assert_eq!(content.matches("BT 3 Tr").count(), page().ink.words.len());
    assert!(content.contains("<7570776172647320313233>"));
    assert!(content.contains("BT 3 Tr 0 1 -1 0 15 "));
    // The drawing symbols are in the second font with their map
    let map = objects.iter().find(|o| o.contains("beginbfchar")).unwrap();
    for code in ["<2300>", "<21A7>", "<2334>", "<2335>", "<2316>", "<24C2>"] {
        assert!(map.contains(code), "{code}");
    }
    // The title, as UTF-16; no date
    assert!(objects.last().unwrap().contains("/Title <FEFF00530061006D0070006C0065"));
    assert!(!String::from_utf8_lossy(&file).contains("Date"));
}
