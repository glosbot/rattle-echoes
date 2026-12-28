// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fonts against fontTools. `font.py` wrote the tables and describes them.

use io::font::{Face, Library};
use num::Vec2;
use sketch::letters::{Contour, Font, Outline, Piece};
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}. font.py writes it", path.display()))
}

fn numbers(line: &str) -> Vec<f64> {
    line.split(' ').map(|word| word.parse().unwrap()).collect()
}

/// Counts and sums that notice every wrong point.
fn described(outline: &Outline) -> [f64; 9] {
    let (mut pieces, mut sum) = (0, Vec2::ZERO);
    for contour in &outline.contours {
        assert_eq!(contour.pieces.last().unwrap().end(), contour.start, "a contour isn't closed");
        for piece in &contour.pieces {
            pieces += 1;
            sum = sum
                + match *piece {
                    Piece::Line(a) => a,
                    Piece::Quadratic(a, b) => a + b,
                    Piece::Cubic(a, b, c) => a + b + c,
                };
        }
    }
    let (low, high) = outline.bounds().unwrap_or((Vec2::ZERO, Vec2::ZERO));
    [outline.contours.len() as f64, pieces as f64, outline.area(), low.x, low.y, high.x, high.y, sum.x, sum.y]
}

/// Compares every face of a table and gives the largest difference, as a share of the number itself or of 1 unit.
fn compare(table: &Path, fonts: &Path) -> f64 {
    let table = text(table);
    let (mut faces, mut letters, mut worst) = (0, 0, 0.0f64);
    for part in table.split("face ").skip(1) {
        let mut lines = part.lines();
        let title: Vec<&str> = lines.next().unwrap().splitn(6, ' ').collect();
        let file = fonts.join(title[0].replace("%20", " "));
        let data = std::fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let face =
            Face::read(data, title[1].parse().unwrap()).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        assert_eq!(f64::from(face.glyphs()), title[4].parse().unwrap(), "{}", file.display());
        faces += 1;
        let (mut characters, mut told_pairs) = (Vec::new(), Vec::new());
        for line in lines {
            let (kind, rest) = line.split_once(' ').unwrap();
            let told = numbers(rest);
            let told_letter = told[0] as u16;
            match kind {
                "lengths" => {
                    let measures = face.measures();
                    let ours = [
                        face.units_per_em,
                        measures.ascent,
                        measures.descent,
                        measures.line_gap,
                        measures.average_width,
                    ];
                    assert_eq!(ours[..], told[..], "{}", file.display());
                }
                "character" => {
                    characters.push(told[0] as u32);
                    let character = char::from_u32(told[0] as u32);
                    // Half of a pair of UTF-16 is no character, but some fonts list it.
                    let Some(character) = character else { continue };
                    assert_eq!(face.glyph(character), Some(told[1] as u16), "{}: {character:?}", file.display());
                }
                "pair" => {
                    assert_eq!(face.kerning(told_letter, told[1] as u16), told[2], "{}: {line}", file.display());
                    told_pairs.push((told_letter, told[1] as u16));
                }
                "letter" => {
                    letters += 1;
                    assert_eq!(face.advance(told_letter).unwrap(), told[1], "{}: {line}", file.display());
                    let ours = face
                        .plain_outline(told_letter)
                        .unwrap_or_else(|error| panic!("{}: {line}: {error}", file.display()));
                    let ours = described(&ours);
                    assert_eq!(ours[..2], told[2..4], "{}: {line}", file.display());
                    for (a, b) in ours[2..].iter().zip(&told[4..]) {
                        let difference = (a - b).abs() / b.abs().max(1.0);
                        assert!(difference < 1e-9, "{}: {line}: {ours:?}", file.display());
                        worst = worst.max(difference);
                    }
                }
                _ => panic!("{line}"),
            }
        }
        // And nothing that fontTools doesn't have.
        for code in 0..0x3000 {
            let ours = char::from_u32(code).is_some_and(|character| face.glyph(character).is_some());
            assert_eq!(ours, characters.binary_search(&code).is_ok(), "{}: character {code}", file.display());
        }
        for left in 0..face.glyphs().min(200) {
            for right in 0..face.glyphs().min(200) {
                if face.kerning(left, right) != 0.0 {
                    assert!(told_pairs.binary_search(&(left, right)).is_ok(), "{}: {left} {right}", file.display());
                }
            }
        }
    }
    println!("{faces} faces, {letters} letters: largest difference {worst:.0e}");
    assert!(faces > 0 && letters > 0);
    worst
}

#[test]
fn invented_fonts_agree_with_fonttools() {
    compare(&folder("tests/font/told.txt"), &folder("tests/font"));
}

/// `font.py installed` writes the table. It stays out of git because of the fonts' licences.
#[test]
#[ignore = "needs this computer's fonts: font.py installed"]
fn installed_fonts_agree_with_fonttools() {
    compare(&folder("out/font/installed.txt"), Path::new("/"));
}

/// The contours of a line of `font_windows.py`.
fn drawn(line: &str) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    let mut words = line.split_whitespace();
    while let Some(kind) = words.next() {
        let mut point = || {
            let mut number = || words.next().unwrap().parse().unwrap();
            Vec2::new(number(), number())
        };
        let piece = match kind {
            "M" => {
                out.push(Contour { start: point(), pieces: Vec::new() });
                continue;
            }
            "L" => Piece::Line(point()),
            "Q" => Piece::Quadratic(point(), point()),
            _ => panic!("{line}"),
        };
        out.last_mut().unwrap().pieces.push(piece);
    }
    // A contour without a length draws nothing.
    out.retain(|contour| !contour.pieces.is_empty());
    out
}

/// Compares every letter of a table of `font_windows.py` with ours and gives the number of differences. The outlines must be
/// equal to the last bit.
fn compare_with_windows(table: &Path, fonts: &[PathBuf]) -> usize {
    let library = Library::read(fonts).unwrap();
    let mut wrong = 0;
    for part in text(table).split("face ").skip(1) {
        let (title, lines) = part.split_once('\n').unwrap();
        let words: Vec<&str> = title.splitn(3, ' ').collect();
        let face = library.face(words[2], words[0] == "1", words[1] == "1").unwrap();
        let (mut letters, mut moved, mut other) = (0, 0, Vec::new());
        for line in lines.lines() {
            let words = line.strip_prefix("letter ").unwrap();
            let (number, line) = words.split_once(' ').unwrap_or((words, ""));
            let number: u16 = number.parse().unwrap();
            let told = drawn(line);
            letters += 1;
            moved += usize::from(face.plain_outline(number).unwrap().contours != told);
            match face.outline(number) {
                Ok(ours) if ours.contours == told => {}
                Ok(ours) => other.push(format!("{number}: {}", first_difference(&ours.contours, &told))),
                Err(error) => other.push(format!("{number}: {error}")),
            }
        }
        assert_eq!(letters, usize::from(face.glyphs()));
        println!("{title}: {letters} letters, {moved} not as in the file, {} not as Windows draws them", other.len());
        for line in other.iter().take(30) {
            println!("    {line}");
        }
        wrong += other.len();
    }
    wrong
}

/// `font_programs.py` makes the font. Its letters use every instruction that moves a point or gives a number.
#[test]
fn programs_move_points_as_windows_does() {
    assert_eq!(compare_with_windows(&folder("tests/font/moved.txt"), &[folder("tests/font")]), 0);
}

/// `font_windows.py` writes the table. It stays out of git because of the fonts' licences.
#[test]
#[ignore = "needs this computer's fonts: font_windows.py"]
fn letters_have_the_outlines_that_windows_draws() {
    let fonts = [PathBuf::from("/mnt/c/Windows/Fonts"), PathBuf::from("C:/Windows/Fonts")];
    assert_eq!(compare_with_windows(&folder("out/font/windows.txt"), &fonts), 0);
}

/// The first place where two outlines differ, in words.
fn first_difference(ours: &[Contour], told: &[Contour]) -> String {
    if ours.len() != told.len() {
        return format!("{} contours, not {}", ours.len(), told.len());
    }
    for (a, b) in ours.iter().zip(told) {
        if (a.start, a.pieces.len()) != (b.start, b.pieces.len()) {
            return format!("{:?} with {} pieces, not {:?} with {}", a.start, a.pieces.len(), b.start, b.pieces.len());
        }
        if let Some((a, b)) = a.pieces.iter().zip(&b.pieces).find(|(a, b)| a != b) {
            return format!("{a:?}, not {b:?}");
        }
    }
    String::from("nothing")
}

#[test]
fn a_library_finds_family_and_style() {
    let library = Library::read(&[folder("no such folder"), folder("tests/font")]).unwrap();
    assert_eq!(library.families(), ["invented", "invented curves", "invented programs"]);
    let file = |family, bold, italic| {
        library.find(family, bold, italic).map(|(path, n)| (path.file_name().unwrap().to_owned(), n))
    };
    // The first file by name wins: bold.ttf before both.ttc, both.ttc before curves.otf.
    assert_eq!(file("Invented", false, false).unwrap(), ("lines.ttf".into(), 0));
    assert_eq!(file("INVented", true, false).unwrap(), ("bold.ttf".into(), 0));
    assert_eq!(file("Invented Curves", false, false).unwrap(), ("both.ttc".into(), 0));
    assert_eq!(file("Invented Wide", true, false).unwrap(), ("bold.ttf".into(), 0));
    assert_eq!(library.face("Invented", false, false).unwrap().glyphs(), 14);

    let missing = |family, bold, italic| library.face(family, bold, italic).unwrap_err();
    let limit = |text: &str| num::Error::limit(text);
    assert_eq!(missing("Invente", false, false), limit("the font 'Invente' is not installed on this computer"));
    assert_eq!(missing("Invented", true, true), limit("the font 'Invented' has no bold italic face"));
    assert_eq!(missing("Invented Curves", true, false), limit("the font 'Invented Curves' has no bold face"));
}

/// Asks a font for everything it has. The answers may be wrong or errors, but it must give one.
fn use_all(data: Vec<u8>) -> bool {
    let mut fine = true;
    for number in 0..2 {
        let Ok(face) = Face::read(data.clone(), number) else {
            fine = false;
            continue;
        };
        for glyph in 0..face.glyphs().min(20) {
            fine &= face.advance(glyph).is_ok();
            match face.outline(glyph) {
                Ok(outline) => _ = (outline.area(), outline.bounds()),
                Err(_) => fine = false,
            }
        }
        _ = (face.glyph('A'), face.kerning(4, 5));
    }
    fine
}

#[test]
fn a_damaged_font_is_an_error() {
    assert!(use_all(std::fs::read(folder("tests/font/both.ttc")).unwrap()));
    for file in ["lines.ttf", "bold.ttf", "curves.otf", "both.ttc"] {
        let whole = std::fs::read(folder("tests/font").join(file)).unwrap();
        for length in 0..whole.len() {
            use_all(whole[..length].to_vec());
        }
        for place in 0..whole.len() {
            for value in [0, 1, 0x7F, 0x80, 0xFF, whole[place] ^ 1, whole[place] ^ 0x10, whole[place].wrapping_add(1)] {
                let mut damaged = whole.clone();
                damaged[place] = value;
                use_all(damaged);
            }
        }
    }
    let error = |data: &[u8]| Face::read(data.to_vec(), 0).unwrap_err().to_string();
    assert_eq!(error(b""), "the file isn't a font");
    assert_eq!(error(b"<html>not a font at all</html>"), "the file isn't a font");
    let whole = std::fs::read(folder("tests/font/lines.ttf")).unwrap();
    assert!(error(&whole[..whole.len() / 2]).starts_with("the font is damaged: table '"));
}
