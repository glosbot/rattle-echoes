// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rarer forms of a font file: invented ones, with values worked out by hand from the format descriptions.

mod build_font;

use build_font::{Out, TRUE_TYPE};
use io::font::{Band, Face, Vertical};
use num::{Fault, Vec2};
use sketch::letters::{Font, Outline};

/// The points of each contour: its start and the end of each piece but the last, which leads back.
fn corners(outline: &Outline) -> Vec<Vec<(f64, f64)>> {
    outline
        .contours
        .iter()
        .map(|contour| {
            let mut out = vec![(contour.start.x, contour.start.y)];
            for piece in &contour.pieces[..contour.pieces.len() - 1] {
                out.push((piece.end().x, piece.end().y));
            }
            out
        })
        .collect()
}

const SQUARE: [(i64, i64, bool); 4] = [(100, 0, true), (100, 500, true), (600, 500, true), (600, 0, true)];

/// A TrueType font of three letters (the second and third are squares) with these further tables.
fn small(cmap: Vec<u8>, more: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let square = build_font::simple(&[&SQUARE], &[]);
    let (glyf, loca) = build_font::glyf(&[Vec::new(), square.clone(), square]);
    let mut tables = vec![
        ("OS/2", build_font::os2(450, (60, 330), (500, 700), 0x40)),
        ("cmap", cmap),
        ("glyf", glyf),
        ("head", build_font::head(1000)),
        ("hhea", build_font::hhea(800, -200, 0, 3)),
        ("hmtx", build_font::hmtx(&[(500, 0), (700, 100), (800, 100)])),
        ("loca", loca),
        ("maxp", build_font::maxp(3)),
    ];
    tables.extend(more.iter().cloned());
    tables.sort_by(|a, b| a.0.cmp(b.0));
    build_font::sfnt(&TRUE_TYPE, &tables)
}

fn plain() -> Vec<u8> {
    build_font::cmap(3, 1, &build_font::list(65, &[1, 2]))
}

fn read(data: Vec<u8>) -> Face {
    Face::read(data, 0).unwrap()
}

fn letters(face: &Face, characters: &str) -> Vec<Option<u16>> {
    characters.chars().map(|c| face.glyph(c)).collect()
}

// ---- Character maps. ----

/// Format 0 with these codes and letters.
fn by_bytes(codes: &[(usize, u8)]) -> Vec<u8> {
    let mut map = [0u8; 256];
    for &(code, glyph) in codes {
        map[code] = glyph;
    }
    Out::new().words(&[0, 262, 0]).bytes(&map).0
}

/// Format 2: the codes 0x41 and 0x42 of one byte, and 0x8140 of two.
fn by_high_bytes() -> Vec<u8> {
    let mut keys = [0i64; 256];
    keys[0x81] = 8;
    let mut out = Out::new().words(&[2, 0, 0]).words(&keys);
    // First code, count, what to add, and where the letters are, counted from the last of these numbers.
    out = out.words(&[0x41, 2, 0, 10]).words(&[0x40, 1, 1, 6]);
    out.words(&[1, 2, 1]).0
}

/// Formats 8, 12 and 13 from their groups.
fn by_groups(format: i64, groups: &[(i64, i64, i64)]) -> Vec<u8> {
    let mut out = Out::new().words(&[format, 0]).u32(0).u32(0);
    if format == 8 {
        out = out.bytes(&[0; 8192]);
    }
    out = out.u32(groups.len() as i64);
    for &(first, last, glyph) in groups {
        out = out.u32(first).u32(last).u32(glyph);
    }
    out.0
}

#[test]
fn every_form_of_character_map_is_read() {
    let face = |platform, encoding, part: &[u8]| read(small(build_font::cmap(platform, encoding, part), &[]));
    let bytes = face(3, 1, &by_bytes(&[(65, 1), (66, 2)]));
    assert_eq!(letters(&bytes, "ABC"), [Some(1), Some(2), None]);
    let high = face(0, 3, &by_high_bytes());
    assert_eq!(letters(&high, "ABC\u{8140}\u{8141}"), [Some(1), Some(2), None, Some(2), None]);
    let eight = face(3, 10, &by_groups(8, &[(65, 66, 1), (0x1_F600, 0x1_F600, 2)]));
    assert_eq!(letters(&eight, "AB\u{1F600}C"), [Some(1), Some(2), Some(2), None]);
    let trimmed = Out::new().words(&[10, 0]).u32(24).u32(0).u32(0x1_0400).u32(2).words(&[2, 1]).0;
    let trimmed = face(3, 10, &trimmed);
    assert_eq!(letters(&trimmed, "\u{10400}\u{10401}\u{10402}"), [Some(2), Some(1), None]);
    // Format 13: all characters of a range show one letter.
    let many = face(0, 6, &by_groups(13, &[(0x100, 0x1FF, 2)]));
    assert_eq!(letters(&many, "\u{FF}\u{100}\u{1FF}\u{200}"), [None, Some(2), Some(2), None]);
}

#[test]
fn a_symbol_font_answers_for_the_low_characters_too() {
    // Format 6 from U+F041.
    let face = read(small(build_font::cmap(3, 0, &build_font::list(0xF041, &[1, 2])), &[]));
    assert_eq!(letters(&face, "AB\u{F041}\u{141}"), [Some(1), Some(2), Some(1), None]);
}

#[test]
fn a_map_of_the_macintosh_gives_its_characters_their_unicode() {
    // Code 0x8A of the Macintosh's set is the small a with two dots.
    let face = read(small(build_font::cmap(1, 0, &by_bytes(&[(65, 1), (0x8A, 2)])), &[]));
    assert_eq!(letters(&face, "A\u{E4}\u{8A}"), [Some(1), Some(2), None]);
}

#[test]
fn variants_are_told_by_their_selector() {
    // Format 14: for U+FE00, 'A' is its usual letter and 'B' the letter 1; for U+E0100, nothing.
    let usual = Out::new().u32(1).bytes(&[0, 0, 0x41, 0]).0;
    let own = Out::new().u32(1).bytes(&[0, 0, 0x42]).u16(1).0;
    let head = 10 + 11;
    let records = Out::new().bytes(&[0, 0xFE, 0]).u32(head).u32(head + usual.len() as i64);
    let variants = Out::new().u16(14).u32(0).u32(1).bytes(&records.0).bytes(&usual).bytes(&own).0;
    let letters_part = build_font::list(65, &[1, 2]);
    let cmap = Out::new().words(&[0, 2, 0, 5]).u32(20).words(&[3, 1]).u32(20 + variants.len() as i64);
    let face = read(small(cmap.bytes(&variants).bytes(&letters_part).0, &[]));
    assert_eq!(face.glyph_variant('A', '\u{FE00}'), Some(1));
    assert_eq!(face.glyph_variant('B', '\u{FE00}'), Some(1));
    assert_eq!(face.glyph_variant('C', '\u{FE00}'), None);
    assert_eq!(face.glyph_variant('A', '\u{E0100}'), None);
    assert_eq!(face.glyph('B'), Some(2));
}

#[test]
fn a_map_that_names_no_unicode_is_refused() {
    let error = Face::read(small(build_font::cmap(3, 2, &by_high_bytes()), &[]), 0).unwrap_err();
    assert_eq!(error.text, "the font doesn't say which letter shows which character of Unicode");
}

// ---- Pairs. ----

/// Microsoft's format 2: letters 1 and 2 before letters 1 and 2 are two classes on each side.
fn microsoft_classes() -> Vec<u8> {
    // Heads of 6 and 8 bytes, the classes of 8 bytes each, then the values: two rows of two.
    let (left, right, array) = (14i64, 22i64, 30i64);
    let sub = Out::new().words(&[0, 38, 0x0201, 4, left, right, array]);
    let sub = sub.words(&[1, 2, array, array + 4]).words(&[1, 2, 0, 2]).words(&[-10, -20, -30, -40]);
    Out::new().words(&[0, 1]).bytes(&sub.0).0
}

/// Apple's table with its three forms of pairs, and one for upright text that does not count.
fn apple() -> Vec<u8> {
    let list = Out::new().words(&[1, 6, 0, 0]).words(&[1, 2, -5]).0;
    let classes = Out::new().words(&[4, 16, 22, 28]).words(&[1, 1, 28]).words(&[2, 1, 0]).words(&[-100]).0;
    // Three values, classes of 3 letters: 2 on each side.
    let small = Out::new().words(&[3]).bytes(&[3, 2, 2, 0]).words(&[0, 7, 9]).bytes(&[0, 0, 1]).bytes(&[0, 0, 1]);
    let small = small.bytes(&[0, 0, 0, 2]).0;
    let part = |coverage: i64, body: &[u8]| Out::new().u32(8 + body.len() as i64).words(&[coverage, 0]).bytes(body).0;
    let upright = part(0x8000, &list);
    let parts = [part(0, &list), part(2, &classes), part(3, &small), upright];
    let head = Out::new().u32(0x0001_0000).u32(parts.len() as i64);
    parts.iter().fold(head, |out, part| out.bytes(part)).0
}

#[test]
fn pairs_by_classes_are_read() {
    let face = read(small(plain(), &[("kern", microsoft_classes())]));
    let pairs: Vec<f64> = [(1, 1), (1, 2), (2, 1), (2, 2), (0, 1), (1, 0)].map(|(a, b)| face.kerning(a, b)).to_vec();
    assert_eq!(pairs, [-10.0, -20.0, -30.0, -40.0, 0.0, 0.0]);
}

#[test]
fn apples_pairs_add_up() {
    let face = read(small(plain(), &[("kern", apple())]));
    // The list: (1, 2) by -5. The classes: (1, 2) by -100. The small classes: (2, 2) by 9.
    assert_eq!(face.kerning(1, 2), -105.0);
    assert_eq!(face.kerning(2, 2), 9.0);
    assert_eq!(face.kerning(1, 1), 0.0);
    assert_eq!(face.kerning(0, 2), 0.0);
}

// ---- Styles and upright text. ----

#[test]
fn styles_and_upright_measures_are_told() {
    let mut vhea = Out::new().u32(0x0001_1000).words(&[500, -500, 20]).0;
    vhea.resize(34, 0);
    let vhea = Out::new().bytes(&vhea).u16(2).0;
    let vmtx = Out::new().words(&[1000, 30, 900, 40, 50]).0;
    let more = [("post", build_font::post(-12.0, -100, 50)), ("vhea", vhea), ("vmtx", vmtx)];
    let face = read(small(plain(), &more));
    let extras = face.extras();
    assert_eq!(extras.underline, Some(Band { middle: -125.0, thickness: 50.0 }));
    assert_eq!(extras.strikeout, Some(Band { middle: 300.0, thickness: 60.0 }));
    assert_eq!((extras.capitals, extras.small), (Some(700.0), Some(500.0)));
    assert_eq!(extras.slant, (-12f64).to_radians());
    assert_eq!(extras.vertical, Some(Vertical { ascent: 500.0, descent: 500.0, gap: 20.0 }));
    assert_eq!(face.advance_down(1).unwrap(), Some(900.0));
    // After the two letters with heights of their own only the distance to the top is listed.
    assert_eq!(face.advance_down(2).unwrap(), Some(900.0));
    // The middle of the width, and above the top of the square (500) by the distance that 'vmtx' gives.
    assert_eq!(face.top_origin(1).unwrap(), Some(Vec2::new(350.0, 540.0)));
    assert_eq!(face.top_origin(2).unwrap(), Some(Vec2::new(400.0, 550.0)));
    assert!(!face.bold() && !face.italic() && face.family().is_none());

    let origins = Out::new().words(&[1, 0, 880, 1, 2, 900]).0;
    let face = read(small(plain(), &[("VORG", origins)]));
    assert_eq!(face.top_origin(1).unwrap(), Some(Vec2::new(350.0, 880.0)));
    assert_eq!(face.top_origin(2).unwrap(), Some(Vec2::new(400.0, 900.0)));
    assert_eq!(face.advance_down(1).unwrap(), None);
    let bare = read(small(plain(), &[]));
    assert_eq!((bare.top_origin(1).unwrap(), bare.advance_down(1).unwrap()), (None, None));
    assert_eq!((bare.extras().underline, bare.extras().slant), (None, 0.0));
    assert!(bare.advance_down(3).is_err() && bare.top_origin(3).is_err());
}

// ---- PostScript outlines. ----

/// A list of pieces with offsets of 4 bytes, counted with 2 bytes, or 4 in 'CFF2'.
fn index(pieces: &[Vec<u8>], wide: bool) -> Vec<u8> {
    let count = pieces.len() as i64;
    let mut out = if wide { Out::new().u32(count) } else { Out::new().u16(count) };
    if count == 0 {
        return out.0;
    }
    out = out.u8(4).u32(1);
    let mut at = 1;
    for piece in pieces {
        at += piece.len() as i64;
        out = out.u32(at);
    }
    pieces.iter().fold(out, |out, piece| out.bytes(piece)).0
}

/// A step of a letter's program: a number, or an instruction.
#[derive(Clone, Copy)]
enum Step {
    N(i64),
    Op(u32),
}
use Step::{N, Op};

fn program(steps: &[Step]) -> Vec<u8> {
    let out = steps.iter().fold(Out::new(), |out, &step| match step {
        N(value) => out.u8(28).u16(value),
        Op(code) if code >= 0x100 => out.u8(12).u8(code & 0xFF),
        Op(code) => out.u8(code),
    });
    out.0
}

const RMOVE: Step = Op(21);
const RLINE: Step = Op(5);
const HLINE: Step = Op(6);
const VLINE: Step = Op(7);
const END: Step = Op(14);

/// A dictionary entry: whole numbers of 5 bytes each, then the operator.
fn entry(numbers: &[i64], operator: u32) -> Vec<u8> {
    let out = numbers.iter().fold(Out::new(), |out, &n| out.u8(29).u32(n));
    if operator >= 0x100 { out.u8(12).u8(operator & 0xFF).0 } else { out.u8(operator).0 }
}

/// A dictionary entry of decimal numbers.
fn decimals(numbers: &[&str], operator: u32) -> Vec<u8> {
    let mut out = Out::new();
    for number in numbers {
        let mut halves: Vec<u8> = number
            .chars()
            .map(|c| match c {
                '.' => 10,
                '-' => 14,
                c => c.to_digit(10).unwrap() as u8,
            })
            .collect();
        halves.push(15);
        if halves.len() % 2 == 1 {
            halves.push(15);
        }
        out = out.u8(30);
        for pair in halves.chunks(2) {
            out = out.u8(u32::from(pair[0] << 4 | pair[1]));
        }
    }
    if operator >= 0x100 { out.u8(12).u8(operator & 0xFF).0 } else { out.u8(operator).0 }
}

/// An OpenType font around a table of PostScript outlines.
fn open_type(table: (&str, Vec<u8>), letters: i64, more: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let widths: Vec<(i64, i64)> = (0..letters).map(|_| (600, 0)).collect();
    let mut tables = vec![
        table,
        ("OS/2", build_font::os2(450, (50, 300), (500, 700), 0x40)),
        ("cmap", plain()),
        ("head", build_font::head(1000)),
        ("hhea", build_font::hhea(800, -200, 0, letters)),
        ("hmtx", build_font::hmtx(&widths)),
        ("maxp", Out::new().u32(0x5000).u16(letters).0),
    ];
    tables.extend(more.iter().cloned());
    tables.sort_by(|a, b| a.0.cmp(b.0));
    build_font::sfnt(b"OTTO", &tables)
}

/// The letters of the 'CFF ' font: 'A' and the acute as squares, the two together as one, and a letter that works out
/// where it goes.
fn cff_letters() -> Vec<Vec<u8>> {
    let a = [N(10), N(0), RMOVE, N(100), HLINE, N(200), VLINE, N(-100), HLINE, END];
    let acute = [N(20), N(220), RMOVE, N(30), HLINE, N(40), VLINE, N(-30), HLINE, END];
    // A width, the step of the accent, and the codes of 'A' and 'acute' in the standard encoding.
    let both = [N(600), N(40), N(30), N(65), N(194), END];
    let sums = [
        Op(0x0C00), // dotsection
        N(100),
        N(50),
        Op(0x0C0B), // sub
        N(0),
        RMOVE,
        N(2),
        N(150),
        Op(0x0C18), // mul
        HLINE,
        N(400),
        N(0),
        Op(0x0C14), // put
        N(0),
        Op(0x0C15), // get
        N(2),
        Op(0x0C0C), // div
        VLINE,
        N(-300),
        N(999),
        N(1),
        N(2),
        Op(0x0C16), // ifelse: the first, since 1 <= 2
        HLINE,
        N(10),
        N(-20),
        N(30),
        N(3),
        N(1),
        Op(0x0C1E), // roll: 30 10 -20
        Op(0x0C12), // drop
        Op(0x0C1C), // exch: 10 30
        RLINE,
        N(16),
        Op(0x0C1A), // sqrt
        N(3),
        Op(0x0C0E), // neg
        RLINE,
        N(7),
        Op(0x0C1B), // dup
        RLINE,
        N(5),
        N(9),
        N(1),
        Op(0x0C1D), // index: 5 9 5
        Op(0x0C12),
        RLINE,
        N(0),
        Op(0x0C05), // not
        N(1),
        N(0),
        Op(0x0C04), // or
        RLINE,
        END,
    ];
    let empty = [END];
    vec![program(&empty), program(&a), program(&acute), program(&both), program(&sums)]
}

/// Table 'CFF ' with these letters, further entries of the top dictionary, and a list of the letters' names.
fn cff(letters: &[Vec<u8>], top_more: &[u8]) -> Vec<u8> {
    let head = [1, 0, 4, 1];
    let name = index(&[b"Invented".to_vec()], false);
    let charset = Out::new().u8(0).words(&[34, 125, 171, 1]).0;
    let top_size = |top: &[u8]| index(&[top.to_vec()], false).len();
    let top = |charset_at: i64, letters_at: i64| {
        let mut top = entry(&[charset_at], 15);
        top.extend(entry(&[letters_at], 17));
        top.extend_from_slice(top_more);
        top
    };
    let charset_at = head.len() + name.len() + top_size(&top(0, 0)) + 2 + 2;
    let letters_at = charset_at + charset.len();
    let mut out = head.to_vec();
    out.extend(name);
    out.extend(index(&[top(charset_at as i64, letters_at as i64)], false));
    out.extend([0, 0, 0, 0]); // no texts, no subroutines
    out.extend(charset);
    out.extend(index(letters, false));
    out
}

#[test]
fn letters_are_built_from_two_and_work_out_their_numbers() {
    let face = read(open_type(("CFF ", cff(&cff_letters(), &[])), 5, &[]));
    let square = vec![(10.0, 0.0), (110.0, 0.0), (110.0, 200.0), (10.0, 200.0)];
    assert_eq!(corners(&face.plain_outline(1).unwrap()), [square.clone()]);
    let accent = vec![(60.0, 250.0), (90.0, 250.0), (90.0, 290.0), (60.0, 290.0)];
    assert_eq!(corners(&face.plain_outline(3).unwrap()), [square, accent]);
    let worked = corners(&face.plain_outline(4).unwrap());
    let want = vec![
        (50.0, 0.0),
        (350.0, 0.0),
        (350.0, 200.0),
        (50.0, 200.0),
        (60.0, 230.0),
        (64.0, 227.0),
        (71.0, 234.0),
        (76.0, 243.0),
        (77.0, 244.0),
    ];
    assert_eq!(worked, [want]);
}

#[test]
fn a_font_matrix_scales_the_outlines() {
    let matrix = decimals(&["0.002", "0", "0.0005", "0.002", "0.01", "0"], 0x0C07);
    let face = read(open_type(("CFF ", cff(&cff_letters(), &matrix)), 5, &[]));
    // Units per em are 1000: x' = 2 x + 0.5 y + 10, y' = 2 y.
    let want = [(30.0, 0.0), (230.0, 0.0), (330.0, 400.0), (130.0, 400.0)];
    for (got, want) in corners(&face.plain_outline(1).unwrap())[0].iter().zip(want) {
        assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9, "{got:?} {want:?}");
    }
    // A matrix written with few digits for 1/1000 changes nothing.
    let rounded = decimals(&["0.00100001", "0", "0", "0.00100001", "0", "0"], 0x0C07);
    let face = read(open_type(("CFF ", cff(&cff_letters(), &rounded)), 5, &[]));
    assert_eq!(corners(&face.plain_outline(1).unwrap())[0][2], (110.0, 200.0));
    let flat = decimals(&["0.001", "0", "0.001", "0", "0", "0"], 0x0C07);
    let error = Face::read(open_type(("CFF ", cff(&cff_letters(), &flat)), 5, &[]), 0).unwrap_err();
    assert_eq!(error.text, "the font's FontMatrix flattens its letters");
}

#[test]
fn a_letter_that_takes_random_numbers_is_refused() {
    let random = [Op(0x0C17), N(0), RMOVE, END];
    let letters = [program(&[END]), program(&random), program(&[END]), program(&[END]), program(&[END])];
    let face = read(open_type(("CFF ", cff(&letters, &[])), 5, &[]));
    assert_eq!(face.plain_outline(1).unwrap_err().fault, Fault::Missing);
}

/// A 'CFF ' table of the kind for large sets (with groups of letters): the second group's letters are doubled.
fn grouped(top_matrix: Option<&str>, own_matrix: &str) -> Vec<u8> {
    let square = program(&[N(10), N(0), RMOVE, N(100), HLINE, N(200), VLINE, N(-100), HLINE, END]);
    let letters = index(&[program(&[END]), square.clone(), square], false);
    // Letters 0 and 1 are in group 0, letter 2 in group 1.
    let select = Out::new().u8(3).u16(2).words(&[0]).u8(0).words(&[2]).u8(1).u16(3).0;
    let own = decimals(&[own_matrix, "0", "0", own_matrix, "0", "0"], 0x0C07);
    let groups = index(&[Vec::new(), own], false);
    let head = [1, 0, 4, 1];
    let name = index(&[b"Invented".to_vec()], false);
    let top = |letters_at: i64, groups_at: i64, select_at: i64| {
        let mut top = entry(&[0, 0, 0], 0x0C1E); // names of a set of characters
        top.extend(entry(&[letters_at], 17));
        top.extend(entry(&[groups_at], 0x0C24));
        top.extend(entry(&[select_at], 0x0C25));
        if let Some(m) = top_matrix {
            top.extend(decimals(&[m, "0", "0", m, "0", "0"], 0x0C07));
        }
        top
    };
    let start = head.len() + name.len() + index(&[top(0, 0, 0)], false).len() + 4;
    let (letters_at, groups_at) = (start, start + letters.len());
    let select_at = groups_at + groups.len();
    let mut out = head.to_vec();
    out.extend(name);
    out.extend(index(&[top(letters_at as i64, groups_at as i64, select_at as i64)], false));
    out.extend([0, 0, 0, 0]);
    out.extend(letters);
    out.extend(groups);
    out.extend(select);
    out
}

#[test]
fn each_group_of_letters_has_its_matrix() {
    // The group's matrix alone, and together with the font's own.
    for (top, own) in [(None, "0.002"), (Some("0.001"), "2")] {
        let face = read(open_type(("CFF ", grouped(top, own)), 3, &[]));
        assert_eq!(corners(&face.plain_outline(2).unwrap())[0][2], (220.0, 400.0), "{top:?}");
        assert_eq!(corners(&face.plain_outline(1).unwrap())[0][2], (110.0, 200.0), "{top:?}");
    }
}

/// Axis 'wght' from 100 over 400 to 900.
fn weights() -> Vec<u8> {
    let head = Out::new().words(&[1, 0, 16, 2, 1, 20, 0, 8]);
    head.bytes(b"wght").fixed(100.0).fixed(400.0).fixed(900.0).words(&[0, 256]).0
}

/// Table 'CFF2' with two groups of letters. The first blends with the region from 0 to 1, the second with that one and
/// the one from -1 to 0.
fn cff2() -> Vec<u8> {
    const BLEND: Step = Op(16);
    let first = [N(100), N(0), RMOVE, N(500), N(50), N(1), BLEND, HLINE, N(300), VLINE, N(-500), N(-50), N(1), BLEND];
    let mut first = program(&first);
    first.extend(program(&[HLINE]));
    // 100 to the right, up by the group's subroutine, and back.
    let second = [N(0), N(0), RMOVE, N(100), N(10), N(20), N(1), BLEND, HLINE, N(-107), Op(10), N(-100), N(-10)];
    let mut second = program(&second);
    second.extend(program(&[N(-20), N(1), BLEND, HLINE]));
    let letters = index(&[Vec::new(), first, second], true);
    let regions = Out::new().words(&[1, 2]).f14(0.0).f14(1.0).f14(1.0).f14(-1.0).f14(-1.0).f14(0.0).0;
    let one = Out::new().words(&[0, 0, 1, 0]).0;
    let two = Out::new().words(&[0, 0, 2, 0, 1]).0;
    let list = 8 + 4 * 2;
    let store = Out::new().u16(1).u32(list).u16(2).u32(list + regions.len() as i64);
    let store = store.u32(list + (regions.len() + one.len()) as i64).bytes(&regions).bytes(&one).bytes(&two).0;
    let store = Out::new().u16(store.len() as i64).bytes(&store).0;
    // Format 4: the letters from 0 in group 0, from 2 in group 1.
    let select = Out::new().u8(4).u32(2).u32(0).u16(0).u32(2).u16(1).u32(3).0;
    // The first group's blue values blend two numbers by one delta each.
    let blues = entry(&[0, 10, 1, 2, 2], 23);
    let mut plain_private = blues;
    plain_private.push(6);
    let subroutine = program(&[N(100), VLINE]);
    let own_private = |subroutines_at: i64| {
        let mut out = entry(&[1], 22);
        // Two numbers with two deltas each.
        out.extend(entry(&[0, 10, 1, 2, 3, 4, 2], 23));
        out.push(6);
        out.extend(entry(&[subroutines_at], 19));
        out
    };
    let second_private = own_private(own_private(0).len() as i64);
    let subroutines = index(&[subroutine], true);

    let top = |letters_at: i64, groups_at: i64, select_at: i64, store_at: i64| {
        let mut top = entry(&[letters_at], 17);
        top.extend(entry(&[groups_at], 0x0C24));
        top.extend(entry(&[select_at], 0x0C25));
        top.extend(entry(&[store_at], 24));
        top
    };
    let top_length = top(0, 0, 0, 0).len();
    let store_at = 5 + top_length + 4;
    let select_at = store_at + store.len();
    let letters_at = select_at + select.len();
    let groups_at = letters_at + letters.len();
    let dictionary = |size: usize, at: usize| entry(&[size as i64, at as i64], 18);
    let groups_length = index(&[dictionary(0, 0), dictionary(0, 0)], true).len();
    let first_at = groups_at + groups_length;
    let second_at = first_at + plain_private.len();
    let groups = index(&[dictionary(plain_private.len(), first_at), dictionary(second_private.len(), second_at)], true);
    let mut out = vec![2, 0, 5];
    out.extend((top_length as u16).to_be_bytes());
    out.extend(top(letters_at as i64, groups_at as i64, select_at as i64, store_at as i64));
    out.extend([0, 0, 0, 0]);
    out.extend(store);
    out.extend(select);
    out.extend(letters);
    out.extend(groups);
    out.extend(plain_private);
    out.extend(second_private);
    out.extend(subroutines);
    out
}

#[test]
fn a_cff2_font_blends_its_numbers() {
    let face = read(open_type(("CFF2", cff2()), 3, &[("fvar", weights())]));
    let rectangle = |low: (f64, f64), high: (f64, f64)| vec![low, (high.0, low.1), high, (low.0, high.1)];
    assert_eq!(corners(&face.plain_outline(1).unwrap()), [rectangle((100.0, 0.0), (600.0, 300.0))]);
    assert_eq!(corners(&face.plain_outline(2).unwrap()), [rectangle((0.0, 0.0), (100.0, 100.0))]);
    let heavy = face.varied(&[("wght", 900.0)]).unwrap();
    assert_eq!(corners(&heavy.plain_outline(1).unwrap()), [rectangle((100.0, 0.0), (650.0, 300.0))]);
    assert_eq!(corners(&heavy.plain_outline(2).unwrap()), [rectangle((0.0, 0.0), (110.0, 100.0))]);
    // Half way below: only the second group's second region counts, by one half.
    let light = face.varied(&[("wght", 250.0)]).unwrap();
    assert_eq!(corners(&light.plain_outline(1).unwrap()), [rectangle((100.0, 0.0), (600.0, 300.0))]);
    assert_eq!(corners(&light.plain_outline(2).unwrap()), [rectangle((0.0, 0.0), (110.0, 100.0))]);
    assert_eq!(heavy.advance(1).unwrap(), 600.0);
}

// ---- Packed files. ----

/// A WOFF file of a font: each table as a zlib stream of one stored block, or as it is where that is shorter.
fn woff(font: &[u8]) -> Vec<u8> {
    let number = |at: usize, size: usize| font[at..at + size].iter().fold(0i64, |n, &b| n << 8 | i64::from(b));
    let count = number(4, 2) as usize;
    let mut head = Out::new().bytes(b"wOFF").bytes(&font[..4]).u32(0).words(&[count as i64, 0]);
    head = head.u32(font.len() as i64);
    head.0.resize(44, 0);
    let mut bodies: Vec<u8> = Vec::new();
    for i in 0..count {
        let entry = 12 + 16 * i;
        let (start, length) = (number(entry + 8, 4) as usize, number(entry + 12, 4) as usize);
        let table = &font[start..start + length];
        let mut packed = vec![0x78, 0x01, 0x01];
        packed.extend((length as u16).to_le_bytes());
        packed.extend((!(length as u16)).to_le_bytes());
        packed.extend_from_slice(table);
        let (a, b) = table.iter().fold((1u32, 0u32), |(a, b), &byte| {
            let a = (a + u32::from(byte)) % 65521;
            (a, (b + a) % 65521)
        });
        packed.extend((b << 16 | a).to_be_bytes());
        // Every other table stored as it is.
        let body = if i % 2 == 0 && packed.len() < length + 12 { &packed[..] } else { table };
        let body = if body.len() > length { table } else { body };
        let at = 44 + 20 * count + bodies.len();
        head = head.bytes(&font[entry..entry + 4]).u32(at as i64).u32(body.len() as i64).u32(length as i64).u32(0);
        bodies.extend_from_slice(body);
    }
    head.bytes(&bodies).0
}

/// A font whose table 'name' is zeros and therefore packs well.
fn packable() -> Vec<u8> {
    small(plain(), &[("zzzz", vec![0; 400])])
}

/// The same, with the zeros packed by the fixed codes of deflate: a zero byte, then 399 more from one byte back.
fn woff_of_zeros() -> Vec<u8> {
    let font = packable();
    let packed = io::zip::write(&[io::zip::File { name: "z", data: &[0; 400], compressed: true }]).unwrap();
    // The stream in the archive lies after the head of 30 bytes and the name of one.
    let size = u32::from_le_bytes(packed[18..22].try_into().unwrap()) as usize;
    let mut stream = vec![0x78, 0x01];
    stream.extend_from_slice(&packed[31..31 + size]);
    // Adler-32 of 400 zeros: a stays 1, b counts 400.
    stream.extend([1, 144, 0, 1]);
    let mut out = woff(&font);
    let count = usize::from(u16::from_be_bytes([out[12], out[13]]));
    for i in 0..count {
        let entry = 44 + 20 * i;
        if &out[entry..entry + 4] == b"zzzz" {
            let at = out.len() as u32;
            out[entry + 4..entry + 8].copy_from_slice(&at.to_be_bytes());
            out[entry + 8..entry + 12].copy_from_slice(&(stream.len() as u32).to_be_bytes());
            out.extend_from_slice(&stream);
            break;
        }
    }
    out
}

#[test]
fn a_woff_file_is_unpacked() {
    for data in [woff(&packable()), woff_of_zeros()] {
        let face = read(data);
        assert_eq!(face.glyphs(), 3);
        assert_eq!(corners(&face.plain_outline(1).unwrap())[0][2], (600.0, 500.0));
        assert_eq!(face.glyph('B'), Some(2));
    }
    // A wrong checksum is damage.
    let mut wrong = woff_of_zeros();
    let last = wrong.len() - 1;
    wrong[last] ^= 1;
    let error = Face::read(wrong, 0).unwrap_err();
    assert_eq!(error.text, "the font is damaged: table 'of the WOFF file' has a table that can't be unpacked");
}

#[test]
fn forms_that_are_not_read_are_named() {
    for (start, name) in [
        (&b"wOF2\0\0\0\0\0\0\0\0"[..], "a WOFF2 file (packed with Brotli)"),
        (&[0x80, 0x01, 0, 0, 0, 0], "a PostScript Type 1 font (.pfb)"),
        (b"%!PS-AdobeFont-1.0", "a PostScript Type 1 font (.pfa)"),
    ] {
        let error = Face::read(start.to_vec(), 0).unwrap_err();
        assert_eq!((error.fault, error.text), (Fault::Missing, format!("{name} is not read yet")));
    }
}

#[test]
fn a_damaged_file_of_a_rare_form_is_an_error() {
    let maps = [(3, 1, by_bytes(&[(65, 1)])), (0, 3, by_high_bytes()), (3, 10, by_groups(8, &[(65, 66, 1)]))];
    for (platform, encoding, part) in maps {
        build_font::damage(&small(build_font::cmap(platform, encoding, &part), &[]));
    }
    build_font::damage(&small(plain(), &[("kern", microsoft_classes())]));
    build_font::damage(&small(plain(), &[("kern", apple())]));
    build_font::damage(&open_type(("CFF ", cff(&cff_letters(), &[])), 5, &[]));
    build_font::damage(&open_type(("CFF ", grouped(None, "0.002")), 3, &[]));
    build_font::damage(&open_type(("CFF2", cff2()), 3, &[("fvar", weights())]));
    build_font::damage(&woff(&packable()));
}

// ---- Letters that would take for ever. ----

/// A font whose second letter is this one, and whose third has the second this many times as its parts.
fn many_parts(letter: Vec<u8>, count: usize) -> Face {
    let mut parts = Out::new().words(&[-1, 0, 0, 100, 100]);
    for i in 1..=count {
        // Two offsets of a byte each, and whether one more part follows
        parts = parts.words(&[if i < count { 0x22 } else { 2 }, 1]).u8(1).u8(1);
    }
    let (glyf, loca) = build_font::glyf(&[Vec::new(), letter, parts.0]);
    let tables = [
        ("OS/2", build_font::os2(500, (50, 300), (500, 700), 0)),
        ("cmap", plain()),
        ("glyf", glyf),
        ("head", build_font::head(1000)),
        ("hhea", build_font::hhea(800, -200, 0, 3)),
        ("hmtx", build_font::hmtx(&[(500, 0), (500, 0), (500, 0)])),
        ("loca", loca),
        ("maxp", build_font::maxp(3)),
    ];
    read(build_font::sfnt(&TRUE_TYPE, &tables))
}

#[test]
fn a_letter_has_limits_with_all_its_parts() {
    let refusal = |face: &Face| {
        let error = face.outline(2).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        error.text
    };
    let corner = [(0, 0, true), (0, 500, true), (400, 500, true)];
    assert_eq!(many_parts(build_font::simple(&[&corner], &[]), 1900).outline(2).unwrap().contours.len(), 1900);
    let text = refusal(&many_parts(build_font::simple(&[&corner], &[]), 2001));
    assert!(text.ends_with("has a letter with more than 2000 parts, or parts in parts 16 times"), "{text}");

    // A tenth of the points that a letter may have, seven and eleven times
    let long: Vec<(i64, i64, bool)> = (0..6553).map(|i| (i % 100, i / 100, true)).collect();
    let long = build_font::simple(&[&long], &[]);
    assert_eq!(many_parts(long.clone(), 7).outline(2).unwrap().contours.len(), 7);
    let text = refusal(&many_parts(long, 11));
    assert!(text.ends_with("has a letter with more than 65535 points"), "{text}");

    // A program that counts down from 1000 with some seven steps each time: enough for 400 parts, not for 1900
    let program = [0xB8, 0x03, 0xE8, 0xB0, 0x01, 0x61, 0x20, 0xB8, 0xFF, 0xF8, 0x23, 0x78, 0x21];
    let counting = build_font::simple(&[&corner], &program);
    assert_eq!(many_parts(counting.clone(), 200).outline(2).unwrap().contours.len(), 200);
    let text = refusal(&many_parts(counting, 1900));
    assert!(text.ends_with("a program in it takes more than 3000000 steps for a letter"), "{text}");
}
