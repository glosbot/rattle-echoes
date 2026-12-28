// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rules of a font for lines of text, with an invented font whose every number is written here. The page of the
//! OpenType format says what each table means; the results are worked out by hand.

mod build_font;

use build_font::Out;
use io::font::Face;
use num::{Fault, Result};
use sketch::letters::{Font, Run, Set, Shaping};

// The letters of the font. All are 500 wide but the accent, which has 300.
const A: i64 = 1;
const B: i64 = 2;
const F: i64 = 3;
const I: i64 = 4;
const F_WITH_I: i64 = 5;
const ACCENT: i64 = 6;
const BEH: i64 = 7;
const FIRST: i64 = 8;
const MIDDLE: i64 = 9;
const LAST: i64 = 10;
const OTHER_B: i64 = 11;
const COUNT: i64 = 12;

/// Words, then the place of each part, counted from the beginning, then the parts.
fn nest(words: &[i64], parts: &[Vec<u8>]) -> Vec<u8> {
    let mut at = (2 * words.len() + 2 * parts.len()) as i64;
    let mut out = Out::new().words(words);
    for part in parts {
        out = out.u16(at);
        at += part.len() as i64;
    }
    parts.iter().fold(out, |out, part| out.bytes(part)).0
}

/// The same with the number of the parts before their places.
fn counted(words: &[i64], parts: &[Vec<u8>]) -> Vec<u8> {
    nest(&[words, &[parts.len() as i64]].concat(), parts)
}

/// A list of letters.
fn cover(glyphs: &[i64]) -> Vec<u8> {
    Out::new().words(&[1, glyphs.len() as i64]).words(glyphs).0
}

/// One rule of a kind, with its parts.
fn lookup(kind: i64, part: Vec<u8>) -> Vec<u8> {
    counted(&[kind, 0], &[part])
}

/// A table GSUB or GPOS for all scripts: features by name, each with the number of its rule, and the rules.
fn layout(features: &[(&[u8; 4], i64)], rules: &[Vec<u8>]) -> Vec<u8> {
    let named = |entries: Vec<(&[u8; 4], Vec<u8>)>| {
        let mut at = 2 + 6 * entries.len() as i64;
        let mut out = Out::new().u16(entries.len() as i64);
        for (name, part) in &entries {
            out = out.bytes(*name).u16(at);
            at += part.len() as i64;
        }
        entries.iter().fold(out, |out, (_, part)| out.bytes(part)).0
    };
    let all: Vec<i64> = (0..features.len() as i64).collect();
    let script = Out::new().words(&[4, 0, 0, 0xFFFF, all.len() as i64]).words(&all).0;
    let scripts = named(vec![(b"DFLT", script)]);
    let features = named(features.iter().map(|&(name, rule)| (name, Out::new().words(&[0, 1, rule]).0)).collect());
    nest(&[1, 0], &[scripts, features, counted(&[], rules)])
}

/// Changes one letter into another.
fn single(from: i64, to: i64) -> Vec<u8> {
    lookup(1, Out::new().words(&[2, 8, 1, to]).bytes(&cover(&[from])).0)
}

fn font(more: Vec<(&str, Vec<u8>)>) -> Face {
    let square = build_font::simple(&[&[(100, 0, true), (100, 500, true), (400, 500, true), (400, 0, true)]], &[]);
    let (glyf, loca) = build_font::glyf(&vec![square; COUNT as usize]);
    let widths: Vec<(i64, i64)> = (0..COUNT).map(|glyph| (if glyph == ACCENT { 300 } else { 500 }, 100)).collect();
    // One part of format 4 for all characters: a, b, f, i, the accent and Beh, each a stretch of its own.
    let known = [('a', A), ('b', B), ('f', F), ('i', I), ('\u{301}', ACCENT), ('\u{628}', BEH)];
    let ends: Vec<i64> = known.iter().map(|&(c, _)| c as i64).chain([0xFFFF]).collect();
    let steps: Vec<i64> = known.iter().map(|&(c, glyph)| glyph - c as i64).chain([1]).collect();
    let many = ends.len() as i64;
    let map = Out::new().words(&[4, 16 + 8 * many, 0, 2 * many, 0, 0, 0]).words(&ends).u16(0).words(&ends);
    let map = map.words(&steps).words(&vec![0; ends.len()]).0;
    let mut tables = vec![
        ("OS/2", build_font::os2(450, (60, 330), (500, 700), 0x40)),
        ("cmap", build_font::cmap(3, 1, &map)),
        ("glyf", glyf),
        ("head", build_font::head(1000)),
        ("hhea", build_font::hhea(800, -200, 0, COUNT)),
        ("hmtx", build_font::hmtx(&widths)),
        ("loca", loca),
        ("maxp", build_font::maxp(COUNT)),
    ];
    tables.extend(more);
    tables.sort_by(|a, b| a.0.cmp(b.0));
    Face::read(build_font::sfnt(&[0, 1, 0, 0], &tables), 0).unwrap()
}

/// Which letters are accents.
fn kinds() -> (&'static str, Vec<u8>) {
    let classes = Out::new().words(&[2, 1, ACCENT, ACCENT, 3]).0;
    ("GDEF", Out::new().words(&[1, 0, 12, 0, 0, 0]).bytes(&classes).0)
}

fn set(face: &Face, text: &str, shaping: &Shaping) -> Result<Vec<Set>> {
    let text: Vec<char> = text.chars().collect();
    let right_to_left = text.iter().any(|&c| c == '\u{628}');
    face.shaped(&Run { text: &text, from: 0, to: text.len(), right_to_left, down: false, shaping })
}

/// Number and width of each letter, from left to right.
fn seen(sets: &[Set]) -> Vec<(i64, f64)> {
    sets.iter().map(|set| (i64::from(set.glyph), set.advance)).collect()
}

fn ligature() -> Vec<u8> {
    let one = Out::new().words(&[F_WITH_I, 2, I]).0;
    let set = counted(&[], &[one]);
    let head = 8;
    lookup(4, Out::new().words(&[1, head + set.len() as i64, 1, head]).bytes(&set).bytes(&cover(&[F])).0)
}

#[test]
fn two_letters_become_one() {
    let face = font(vec![("GSUB", layout(&[(b"liga", 0)], &[ligature()]))]);
    let usual = Shaping::default();
    assert_eq!(seen(&set(&face, "afib", &usual).unwrap()), [(A, 500.0), (F_WITH_I, 500.0), (B, 500.0)]);
    let sets = set(&face, "ffi", &usual).unwrap();
    assert_eq!(sets.iter().map(|set| set.from).collect::<Vec<_>>(), [0, 1]);
    for off in [
        Shaping { ligatures: false, ..Shaping::default() },
        Shaping { features: vec![("liga".to_string(), 0)], ..Shaping::default() },
    ] {
        assert_eq!(seen(&set(&face, "fi", &off).unwrap()), [(F, 500.0), (I, 500.0)]);
    }
}

#[test]
fn a_feature_counts_when_it_is_asked_for() {
    let face = font(vec![("GSUB", layout(&[(b"ss01", 0)], &[single(B, OTHER_B)]))]);
    assert_eq!(seen(&set(&face, "ab", &Shaping::default()).unwrap()), [(A, 500.0), (B, 500.0)]);
    let on = Shaping { features: vec![("ss01".to_string(), 1)], ..Shaping::default() };
    assert_eq!(seen(&set(&face, "ab", &on).unwrap()), [(A, 500.0), (OTHER_B, 500.0)]);
}

#[test]
fn a_letter_changes_only_behind_another() {
    // Format 3 of a chain: a before, b itself, nothing behind; then rule 1 for the first letter of the middle.
    let (before, own) = (cover(&[A]), cover(&[B]));
    let head = 2 * 10;
    let words = [3, 1, head, 1, head + before.len() as i64, 0, 1, 0, 1];
    let chain = Out::new().words(&words).u16(0).bytes(&before).bytes(&own).0;
    let face = font(vec![("GSUB", layout(&[(b"calt", 0)], &[lookup(6, chain), single(B, OTHER_B)]))]);
    let sets = set(&face, "bab", &Shaping::default()).unwrap();
    assert_eq!(seen(&sets), [(B, 500.0), (A, 500.0), (OTHER_B, 500.0)]);
}

#[test]
fn joined_letters_take_the_form_of_their_place() {
    let rules = [single(BEH, FIRST), single(BEH, MIDDLE), single(BEH, LAST)];
    let face = font(vec![("GSUB", layout(&[(b"fina", 2), (b"init", 0), (b"medi", 1)], &rules))]);
    let usual = Shaping::default();
    let glyphs = |text: &str| seen(&set(&face, text, &usual).unwrap()).iter().map(|s| s.0).collect::<Vec<_>>();
    // From left to right: the last letter first.
    assert_eq!(glyphs("\u{628}\u{628}\u{628}\u{628}"), [LAST, MIDDLE, MIDDLE, FIRST]);
    assert_eq!(glyphs("\u{628}\u{628}"), [LAST, FIRST]);
    assert_eq!(glyphs("\u{628}"), [BEH]);
}

/// The table GPOS with a pair, a and b closer by 30, and an accent on a: the point (250, 700) of a meets (100, 500) of the
/// accent.
fn places() -> Vec<u8> {
    let pairs = Out::new().words(&[1, B, -30]).0;
    let head = 12;
    let pair = Out::new().words(&[1, head + pairs.len() as i64, 4, 0, 1, head]).bytes(&pairs).bytes(&cover(&[A])).0;
    let point = |x: i64, y: i64| Out::new().words(&[1, x, y]).0;
    let marks = Out::new().words(&[1, 0, 6]).bytes(&point(100, 500)).0;
    let bases = Out::new().words(&[1, 4]).bytes(&point(250, 700)).0;
    let (accents, letters) = (cover(&[ACCENT]), cover(&[A]));
    let at = [12, 12 + accents.len(), 12 + accents.len() + letters.len()].map(|at| at as i64);
    let mark = Out::new().words(&[1, at[0], at[1], 1, at[2], at[2] + marks.len() as i64]);
    let mark = mark.bytes(&accents).bytes(&letters).bytes(&marks).bytes(&bases).0;
    layout(&[(b"kern", 0), (b"mark", 1)], &[lookup(2, pair), lookup(4, mark)])
}

#[test]
fn pairs_and_accents() {
    let face = font(vec![kinds(), ("GPOS", places())]);
    let usual = Shaping::default();
    assert_eq!(seen(&set(&face, "aba", &usual).unwrap()), [(A, 470.0), (B, 500.0), (A, 500.0)]);
    let without = Shaping { kerning: false, ..Shaping::default() };
    assert_eq!(seen(&set(&face, "ab", &without).unwrap()), [(A, 500.0), (B, 500.0)]);
    // The pen stands at 500 behind the a. The accent goes to 250 - 100 = 150, and to 700 - 500 = 200 upwards.
    let sets = set(&face, "a\u{301}b", &usual).unwrap();
    assert_eq!(seen(&sets).iter().map(|s| s.0).collect::<Vec<_>>(), [A, ACCENT, B]);
    assert_eq!((sets[1].advance, sets[1].sits), (0.0, true));
    let accent = sets[0].advance + sets[1].shift.x;
    assert_eq!((accent, sets[1].shift.y), (150.0, 200.0));
}

#[test]
fn an_accent_without_a_place_is_refused() {
    let error = set(&font(vec![kinds()]), "a\u{301}", &Shaping::default()).unwrap_err();
    assert!(matches!(error.fault, Fault::Refused), "{error}");
}

#[test]
fn rules_for_whole_words_in_table_kern_are_missing_and_said_so() {
    // Apple's table of version 1 with one part of format 1.
    let kern = Out::new().u32(0x0001_0000).u32(1).u32(16).words(&[1, 0]).bytes(&[0; 8]).0;
    let face = font(vec![("kern", kern)]);
    let error = set(&face, "ab", &Shaping::default()).unwrap_err();
    assert!(matches!(error.fault, Fault::Missing), "{error}");
    let without = Shaping { kerning: false, ..Shaping::default() };
    assert_eq!(seen(&set(&face, "ab", &without).unwrap()), [(A, 500.0), (B, 500.0)]);
}

#[test]
fn damaged_rules_give_an_error_or_an_answer() {
    let rules = [ligature(), single(B, OTHER_B)];
    for (name, table) in [("GSUB", layout(&[(b"liga", 0), (b"calt", 1)], &rules)), ("GPOS", places())] {
        for at in 0..table.len() {
            for value in [0, 1, 0x7F, 0xFF, table[at].wrapping_add(1)] {
                let mut damaged = table.clone();
                damaged[at] = value;
                let face = font(vec![kinds(), (name, damaged)]);
                _ = set(&face, "afiab\u{301}\u{628}", &Shaping::default());
            }
        }
    }
}
