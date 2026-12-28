// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bidirectional algorithm of UAX #9 (sketch::letters::bidi): a few cases from the report and worked out by hand,
//! and all cases of the two conformance files of Unicode 15.1.

use sketch::letters::bidi::{Base, levels, mirrored, of_line, order, removed, runs};

/// Capital letters stand for Hebrew ones, as in the examples of UAX #9; all else is itself.
fn text(written: &str) -> Vec<char> {
    written
        .chars()
        .map(
            |c| {
                if c.is_ascii_uppercase() { char::from_u32(0x05D0 + u32::from(c) - u32::from('A')).unwrap() } else { c }
            },
        )
        .collect()
}

/// The line as it stands from left to right, brackets and signs mirrored where L4 asks for it.
fn shown(paragraph: &[char], base: Base) -> String {
    let found = levels(paragraph, base);
    let line = of_line(&found, paragraph, 0..paragraph.len());
    order(&line)
        .into_iter()
        .filter(|&at| !removed(paragraph[at]))
        .map(|at| match mirrored(paragraph[at]) {
            Some(other) if line[at] % 2 == 1 => other,
            _ => paragraph[at],
        })
        .collect()
}

#[test]
fn examples_of_the_report() {
    // UAX #9, 3.3.3: the digits of a number stay left to right inside text that runs from right to left.
    assert_eq!(shown(&text("HE SAID 123"), Base::Auto), String::from_iter(text("123 DIAS EH")));
    // 3.3.5, the first example of N0: the brackets take the direction of the paragraph, since an R stands inside.
    let line = text("AB(CD[&ef]!)gh");
    assert_eq!(levels(&line, Base::LeftToRight).levels, [1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(levels(&line, Base::RightToLeft).levels, [1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1, 1, 2, 2]);
    // 2.7: an isolate keeps what is inside from changing the order around it.
    assert_eq!(shown(&text("A \u{2066}b C\u{2069} D"), Base::RightToLeft), "\u{5d3} \u{2069}b \u{5d2}\u{2066} \u{5d0}");
}

#[test]
fn paragraph_level() {
    // P2: the first strong letter, but not one inside an isolate.
    assert_eq!(levels(&text("12 A b"), Base::Auto).base, 1);
    assert_eq!(levels(&text("\u{2067}A\u{2069} b"), Base::Auto).base, 0);
    assert_eq!(levels(&text("\u{2066}b\u{2069} A"), Base::Auto).base, 1);
    assert_eq!(levels(&text("12 !"), Base::Auto).base, 0);
    assert_eq!(levels(&[], Base::Auto).levels, [0u8; 0]);
    assert_eq!(levels(&[], Base::RightToLeft).base, 1);
    assert!(order(&[]).is_empty() && runs(&[]).is_empty());
}

#[test]
fn brackets_that_are_equivalent_make_a_pair() {
    // U+2329 and U+3009 are a pair by canonical equivalence (BD16); both get the direction R of the paragraph.
    let line = text("A\u{2329}b\u{3009}");
    assert_eq!(levels(&line, Base::RightToLeft).levels, [1, 1, 2, 1]);
}

#[test]
fn trailing_space_of_a_line() {
    // L1: the space before the break goes to the level of the paragraph, though the same space inside a line doesn't.
    let paragraph = text("ab CD EF");
    let found = levels(&paragraph, Base::LeftToRight);
    assert_eq!(found.levels, [0, 0, 0, 1, 1, 1, 1, 1]);
    assert_eq!(of_line(&found, &paragraph, 0..6), [0, 0, 0, 1, 1, 0]);
    // A tab is a segment separator: itself and the space before it go to the paragraph level.
    let paragraph = text("AB \tCD");
    let found = levels(&paragraph, Base::LeftToRight);
    assert_eq!(of_line(&found, &paragraph, 0..6), [1, 1, 0, 0, 1, 1]);
}

#[test]
fn stretches_in_visual_order() {
    assert_eq!(runs(&[0, 0, 1, 1, 2, 1, 0]), [(0..2, false), (5..6, true), (4..5, false), (2..4, true), (6..7, false)]);
    assert_eq!(order(&[0, 0, 1, 1, 2, 1, 0]), [0, 1, 5, 4, 3, 2, 6]);
    // With no odd level nothing moves.
    assert_eq!(runs(&[0, 2, 0]), [(0..1, false), (1..2, false), (2..3, false)]);
}

#[test]
fn characters_that_mirror_and_that_are_removed() {
    assert_eq!(mirrored('('), Some(')'));
    assert_eq!(mirrored('»'), Some('«'));
    assert_eq!(mirrored('a'), None);
    assert_eq!(mirrored('\u{222b}'), None); // mirrored in print, without a partner
    assert!(removed('\u{202e}') && removed('\u{200d}') && !removed('\u{2067}') && !removed('\u{200f}'));
}

#[test]
fn deeper_than_allowed() {
    // X1 to X8: the deepest level is 125, what goes beyond is counted and ignored.
    let mut paragraph = vec!['\u{202b}'; 200];
    paragraph.extend(['\u{5d0}', 'a']);
    // The Hebrew letter stays at 125; I2 puts the Latin one a level higher, the only way to 126.
    let found = levels(&paragraph, Base::LeftToRight);
    assert_eq!(found.levels[200..], [125, 126]);
}

/// A case in the words of BidiTest.txt and BidiCharacterTest.txt: levels with "x" for removed characters, and the
/// visual order without them.
fn answers(paragraph: &[char], base: Base) -> (u8, Vec<String>, Vec<usize>) {
    let found = levels(paragraph, base);
    let line = of_line(&found, paragraph, 0..paragraph.len());
    let written =
        line.iter().zip(paragraph).map(|(level, &c)| if removed(c) { "x".into() } else { level.to_string() }).collect();
    let visual = order(&line).into_iter().filter(|&at| !removed(paragraph[at])).collect();
    (found.base, written, visual)
}

fn file(name: &str) -> String {
    std::fs::read_to_string(format!("/usr/share/unicode/{name}")).expect("Debian: package unicode-data")
}

fn numbers(field: &str) -> Vec<usize> {
    field.split_whitespace().map(|word| word.parse().unwrap()).collect()
}

#[test]
#[ignore = "needs the files of Unicode"]
fn conformance_of_characters() {
    let (mut cases, mut wrong) = (0, Vec::new());
    for row in file("BidiCharacterTest.txt").lines().filter(|row| !row.is_empty() && !row.starts_with('#')) {
        let fields: Vec<&str> = row.split(';').collect();
        let paragraph: Vec<char> = fields[0]
            .split_whitespace()
            .map(|word| char::from_u32(u32::from_str_radix(word, 16).unwrap()).unwrap())
            .collect();
        let base = [Base::LeftToRight, Base::RightToLeft, Base::Auto][numbers(fields[1])[0]];
        let wanted: Vec<String> = fields[3].split_whitespace().map(String::from).collect();
        let found = answers(&paragraph, base);
        cases += 1;
        if found != (numbers(fields[2])[0] as u8, wanted, numbers(fields[4])) {
            wrong.push(row.to_string());
        }
    }
    println!("BidiCharacterTest.txt: {cases} cases, {} wrong", wrong.len());
    assert!(cases > 90_000 && wrong.is_empty(), "{} of {cases} wrong, first: {:?}", wrong.len(), wrong.first());
}

/// A character of each class, for BidiTest.txt. The brackets are not among them.
fn of_class(class: &str) -> char {
    match class {
        "L" => 'a',
        "R" => '\u{5d0}',
        "AL" => '\u{627}',
        "EN" => '1',
        "ES" => '+',
        "ET" => '$',
        "AN" => '\u{661}',
        "CS" => ',',
        "NSM" => '\u{300}',
        "BN" => '\u{ad}',
        "B" => '\u{2029}',
        "S" => '\t',
        "WS" => ' ',
        "ON" => '!',
        "LRE" => '\u{202a}',
        "LRO" => '\u{202d}',
        "RLE" => '\u{202b}',
        "RLO" => '\u{202e}',
        "PDF" => '\u{202c}',
        "LRI" => '\u{2066}',
        "RLI" => '\u{2067}',
        "FSI" => '\u{2068}',
        "PDI" => '\u{2069}',
        other => panic!("unknown class {other}"),
    }
}

#[test]
#[ignore = "needs the files of Unicode"]
fn conformance_of_classes() {
    let (mut cases, mut count, mut first) = (0, 0, None);
    let (mut wanted, mut visual) = (Vec::new(), Vec::new());
    for row in file("BidiTest.txt").lines().filter(|row| !row.is_empty() && !row.starts_with('#')) {
        if let Some(rest) = row.strip_prefix("@Levels:") {
            wanted = rest.split_whitespace().map(String::from).collect();
        } else if let Some(rest) = row.strip_prefix("@Reorder:") {
            visual = numbers(rest);
        } else if !row.starts_with('@') {
            let (classes, bits) = row.split_once(';').unwrap();
            let paragraph: Vec<char> = classes.split_whitespace().map(of_class).collect();
            let bits: u32 = bits.trim().parse().unwrap();
            // The bit set says for which paragraph directions the line holds: auto, left to right, right to left.
            for (bit, base) in [(1, Base::Auto), (2, Base::LeftToRight), (4, Base::RightToLeft)] {
                if bits & bit == 0 {
                    continue;
                }
                let (_, found_levels, found_order) = answers(&paragraph, base);
                cases += 1;
                if found_levels != wanted || found_order != visual {
                    count += 1;
                    first.get_or_insert_with(|| format!("{row} {base:?}: {found_levels:?} {found_order:?}"));
                }
            }
        }
    }
    println!("BidiTest.txt: {cases} cases, {count} wrong");
    assert!(cases > 700_000 && count == 0, "{count} of {cases} wrong, first: {first:?}");
}

#[test]
fn long_lines_take_linear_time() {
    // 100,000 characters each of what could make a rule look back or ahead again and again. With quadratic time this
    // would run for minutes.
    let long = |unit: &str| text(&unit.repeat(100_000 / unit.chars().count()));
    for unit in ["(", "(A)b", "((((a", "\u{2068}", "\u{2067}A\u{2069}", "$", " ", "A1 ,", "\u{202b}a"] {
        let paragraph = long(unit);
        let found = levels(&paragraph, Base::Auto);
        let line = of_line(&found, &paragraph, 0..paragraph.len());
        assert_eq!(order(&line).len(), paragraph.len());
    }
}
