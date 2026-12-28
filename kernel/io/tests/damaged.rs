// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random damage: each reader gets some thousands of files that are whole but for a few places. Whatever it answers, it
//! answers: no panic, no endless search, no number without an end. What it did read without a
//! repair can be written and read again.
//!
//! The cases are the same every time. `DAMAGED_FILES=100000 cargo test --release -p io --test damaged` tries more of them.

use io::font::Face;
use io::json::Json;
use io::{Item, Part, Scene, Sha256, png, step, stl, store, threemf, zip};
use num::{Error, Vec3};
use sketch::letters::Font;
use std::time::{Duration, Instant};

/// How many files each reader gets when nobody says more.
const FILES: u64 = 2000;
/// No file here takes a reader longer than this, not even in a debug build on a busy computer.
const LONGEST: Duration = Duration::from_secs(20);

/// Random numbers after Marsaglia (xorshift): the same for the same start.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() >> 11) as usize % count.max(1)
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Says which file it was when a reader panics.
struct Case(&'static str, u64);

impl Drop for Case {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("this was the damaged file {} of {}", self.1, self.0);
        }
    }
}

/// Damages the files in turn and hands them to `read`, which tells whether it was read. Some must be, and some not:
/// otherwise the damage tests nothing.
fn damage(name: &'static str, files: &[Vec<u8>], hurt: fn(&mut Random, &mut Vec<u8>), read: impl Fn(Vec<u8>) -> bool) {
    let count = std::env::var("DAMAGED_FILES").ok().and_then(|text| text.parse().ok()).unwrap_or(FILES);
    let mut whole = 0;
    for number in 0..count {
        let case = Case(name, number);
        let mut random = Random((number + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        (0..5).for_each(|_| _ = random.next());
        let mut data = files[number as usize % files.len()].clone();
        hurt(&mut random, &mut data);
        let start = Instant::now();
        whole += u64::from(read(data));
        assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
        drop(case);
    }
    println!("{name}: {whole} of {count} damaged files were read");
    assert!(whole > 0 && whole < count);
}

/// Where the numbers of a text begin and end.
fn numbers(data: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let start = at;
        let sign = usize::from(data[at] == b'-');
        if data.get(at + sign).is_some_and(u8::is_ascii_digit) {
            at += sign;
            while data.get(at).is_some_and(|c| c.is_ascii_digit() || b".E-+".contains(c)) {
                at += 1;
            }
            found.push((start, at));
        } else {
            at += 1;
        }
    }
    found
}

/// For texts: numbers change their places or become odd ones, pieces are missing, one record gets the text of another.
fn hurt_text(random: &mut Random, data: &mut Vec<u8>) {
    const ODD: [&str; 13] =
        ["0", "-1", "1.E300", "1.E-300", "1.E11", "-0.", "1", "2", "3", "1000000000", "0.5", "1.7E308", "99999999"];
    for _ in 0..1 + random.below(3) {
        let places = numbers(data);
        let (start, end) = random.one_of(&places);
        match random.below(8) {
            0..3 => {
                let (from, to) = random.one_of(&places);
                let other = data[from..to].to_vec();
                data.splice(start..end, other);
            }
            3 | 4 => _ = data.splice(start..end, random.one_of(&ODD).bytes()),
            5 => {
                let from = random.below(data.len());
                let to = (from + 1 + random.below(60)).min(data.len());
                data.drain(from..to);
            }
            6 => {
                let at = random.below(data.len());
                data[at] = random.next() as u8;
            }
            _ => {
                let records: Vec<usize> = (0..data.len()).filter(|&at| data[at] == b'=').collect();
                if records.len() > 1 {
                    let [one, other] = [random.one_of(&records), random.one_of(&records)];
                    let end = |start: usize| (start..data.len()).find(|&at| data[at] == b';').unwrap_or(data.len());
                    let (end, text) = (end(one), data[other..end(other)].to_vec());
                    data.splice(one..end, text);
                }
            }
        }
    }
}

/// For files of bytes: some change, some are copied from another place, and now and then the end is missing.
fn hurt_bytes(random: &mut Random, data: &mut Vec<u8>) {
    for _ in 0..1 + random.below(8) {
        let at = random.below(data.len());
        match random.below(6) {
            0 | 1 => data[at] = random.next() as u8,
            2 => data[at] ^= 1 << random.below(8),
            3 => {
                let number: u16 = random.one_of(&[0, 1, 0xffff, 0x7fff, 0x8000, 0xff]);
                data.iter_mut().skip(at).zip(number.to_be_bytes()).for_each(|(old, new)| *old = new);
            }
            4 => {
                let from = random.below(data.len());
                let piece: Vec<u8> = data[from..].iter().take(1 + random.below(16)).copied().collect();
                data.iter_mut().skip(at).zip(piece).for_each(|(old, new)| *old = new);
            }
            _ if random.below(20) == 0 => data.truncate(at.max(1)),
            _ => data[at] = random.one_of(&[0, 255, 127, 128]),
        }
    }
}

fn file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

#[test]
fn step_files() {
    let files = ["parts", "shapes", "surface"].map(|name| file(&format!("data/{name}.step")));
    damage("STEP", &files, hurt_text, |data| {
        let Ok(found) = step::read(&data) else { return false };
        for body in found.model.products.iter().flat_map(|product| &product.bodies) {
            let corners = body.corners.iter().all(|corner| corner.length().is_finite());
            let edges = body.edges.iter().all(|edge| edge.curve.length().is_finite());
            assert!(corners && edges && body.gap.is_finite(), "{}: a number without an end", body.name);
        }
        if let Ok(written) = step::write(&found.model, &found.header) {
            let again = step::read(&written);
            // An edge that is a metre beside its corner has got a line in `repairs`, and its next reading can be another one
            assert!(again.is_ok() || !found.repairs.is_empty(), "{:?}", again.err());
        }
        true
    });
}

#[test]
fn json_texts() {
    damage("JSON", &[file("data/topology.json")], hurt_text, |data| {
        let Ok(found) = Json::read(&data) else { return false };
        assert_eq!(Json::read(found.write().unwrap().as_bytes()).unwrap(), found);
        true
    });
}

#[test]
fn zip_archives() {
    damage("zip", &[file("data/python.zip")], hurt_bytes, |data| {
        let Ok(archive) = zip::Archive::open(&data) else { return false };
        let names: Vec<&str> = archive.names().collect();
        names.into_iter().filter(|name| archive.read(name, 1 << 24).is_ok()).count() > 0
    });
}

#[test]
fn png_pictures() {
    let files =
        ["colours", "colours_cover", "grey", "grey_cover", "ways"].map(|name| file(&format!("data/{name}.png")));
    damage("PNG", &files, hurt_bytes, |mut data| {
        // With right checksums, or nothing behind them would ever be tested
        let mut at = 8;
        while let Some(length) = data.get(at..).and_then(|rest| rest.first_chunk()) {
            let end = at + 8 + u32::from_be_bytes(*length) as usize;
            let Some(sum) = data.get(at + 4..end).map(zip::checksum) else { break };
            data.iter_mut().skip(end).zip(sum.to_be_bytes()).for_each(|(old, new)| *old = new);
            at = end + 4;
        }
        png::read_up_to(&data, 1 << 24).is_ok_and(|picture| picture.dots.len() == picture.width * picture.height)
    });
}

/// A block and a cone as a file of the store.
fn stored() -> Result<Vec<u8>, Error> {
    let mut shapes = body::Shapes::default();
    let block = feature::cuboid(&mut shapes, &geom::Frame::WORLD, Vec3::new(3.0, 4.0, 5.0))?;
    let [bottom, top] = [(0.0, 3.0), (5.0, 1.0)].map(|(z, radius)| feature::End { centre: Vec3::Z * z, radius });
    let cone = feature::cone(&mut shapes, bottom, top)?;
    let part = |name, body| Part { name, body, look: None, faces: Vec::new() };
    let item = |name, part| Item { name, part, place: None };
    let scene = Scene {
        name: "two",
        program: "test",
        shapes: &shapes,
        looks: Vec::new(),
        parts: vec![part("block", &block), part("cone", &cone)],
        items: vec![item("block", 0), item("cone", 1)],
    };
    let topologies = [body::topology(&shapes, &block)?, body::topology(&shapes, &cone)?];
    Ok(store::write(&scene, &[Some(&topologies[0]), Some(&topologies[1])], None)?)
}

#[test]
fn stored_scenes() {
    damage("the store", &[stored().unwrap()], hurt_bytes, |mut data| {
        // The checksum at the end is put right as well
        if let Some((whole, sum)) = data.split_last_chunk_mut::<32>() {
            let mut hash = Sha256::new();
            hash.update(whole);
            *sum = hash.digest();
        }
        let Ok(found) = store::read(&data) else { return false };
        let scene = found.scene();
        // They may refuse it, but have to come back
        _ = step::model(&scene).and_then(|made| step::write(&made.model, &step::Header::default()));
        _ = (threemf::write(&scene, &[]), stl::write(&scene));
        true
    });
}

#[test]
fn fonts() {
    let files =
        ["bold.ttf", "both.ttc", "curves.otf", "lines.ttf", "moved.ttf"].map(|name| file(&format!("font/{name}")));
    damage("a font", &files, hurt_bytes, |data| {
        let Ok(face) = Face::read(data, 0) else { return false };
        let place: Vec<(String, f64)> = face.axes().iter().map(|axis| (axis.tag.to_string(), axis.most)).collect();
        let place: Vec<(&str, f64)> = place.iter().map(|(tag, value)| (tag.as_str(), *value)).collect();
        let varied = if place.is_empty() { None } else { face.varied(&place).ok() };
        for face in [Some(&face), varied.as_ref()].into_iter().flatten() {
            _ = (face.extras(), face.family(), face.bold(), face.italic(), face.measures());
            for glyph in (0..face.glyphs()).step_by(usize::from(face.glyphs() / 40).max(1)) {
                _ = (face.advance(glyph), face.advance_down(glyph), face.top_origin(glyph), face.left_bearing(glyph));
                _ = (face.outline(glyph).map(|outline| outline.area()), face.plain_outline(glyph));
                _ = face.kerning(glyph, glyph);
            }
            _ = ['A', 'g', '\u{e4}', '\u{5b57}'].map(|c| (face.glyph(c), face.glyph_variant(c, '\u{fe0f}')));
        }
        true
    });
}
