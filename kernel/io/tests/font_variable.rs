// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Variable fonts: invented ones with values worked out by hand, and, when asked for, tables of fontTools, HarfBuzz and
//! FreeType that `font_variable.py` wrote.

use io::font::{Band, Face, Library};
use num::Fault;
use sketch::letters::{Font, Outline, Piece};
use std::path::PathBuf;

mod build_font;

use build_font::Out;

/// Names for Windows in English: number and text.
fn names(list: &[(i64, &str)]) -> Vec<u8> {
    let (mut head, mut texts) = (Out::new().words(&[0, list.len() as i64, 6 + 12 * list.len() as i64]), Vec::new());
    for &(number, text) in list {
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        head = head.words(&[3, 1, 0x409, number, text.len() as i64, texts.len() as i64]);
        texts.extend_from_slice(&text);
    }
    head.bytes(&texts).0
}

/// A letter of parts, each a letter and an offset.
fn composite(x_min: i64, parts: &[(i64, i64, i64)]) -> Vec<u8> {
    let mut out = Out::new().words(&[-1, x_min, 0, 0, 0]);
    for (i, &(glyph, x, y)) in parts.iter().enumerate() {
        let more = if i + 1 < parts.len() { 0x20 } else { 0 };
        out = out.words(&[3 | more, glyph, x, y]);
    }
    out.0
}

const SQUARE: [(i64, i64, bool); 4] = [(100, 0, true), (100, 500, true), (600, 500, true), (600, 0, true)];

/// The points of one set of 'gvar' or 'cvar' with all deltas as words.
fn words(values: &[i64]) -> Out {
    values.chunks(64).fold(Out::new(), |out, run| out.u8(0x40 | (run.len() as u32 - 1)).words(run))
}

/// The variations of one letter: sets with a peak and, if not all points move, the numbers of those that do.
fn letter_sets(sets: &[(f64, Option<&[u32]>, &[i64], &[i64])]) -> Vec<u8> {
    let mut heads = Out::new();
    let mut data = Out::new();
    for &(peak, points, x, y) in sets {
        let mut own = Out::new();
        if let Some(points) = points {
            // How many, then one run of steps in bytes.
            own = own.u8(points.len() as u32).u8(points.len() as u32 - 1);
            let mut last = 0;
            for &point in points {
                own = own.u8(point - last);
                last = point;
            }
        }
        let own = own.bytes(&words(x).0).bytes(&words(y).0);
        let flags = 0x8000 | if points.is_some() { 0x2000 } else { 0 };
        heads = heads.words(&[own.0.len() as i64, flags]).f14(peak);
        data = data.bytes(&own.0);
    }
    let start = 4 + heads.0.len() as i64;
    Out::new().words(&[sets.len() as i64, start]).bytes(&heads.0).bytes(&data.0).0
}

fn gvar(letters: &[Vec<u8>]) -> Vec<u8> {
    let count = letters.len() as i64;
    let data_at = 20 + 4 * (count + 1);
    let mut out = Out::new().words(&[1, 0, 1, 0]).u32(20).words(&[count, 1]).u32(data_at);
    let mut at = 0;
    out = out.u32(0);
    for letter in letters {
        at += letter.len() as i64;
        out = out.u32(at);
    }
    letters.iter().fold(out, |out, letter| out.bytes(letter)).0
}

/// A store of variations of one axis with the region from 0 to 1, and one number of 2 bytes for each item.
fn store(deltas: &[i64]) -> Vec<u8> {
    let regions = Out::new().words(&[1, 1]).f14(0.0).f14(1.0).f14(1.0);
    let part = Out::new().words(&[deltas.len() as i64, 1, 1, 0]).words(deltas);
    let head = Out::new().u16(1).u32(12).u16(1).u32(12 + regions.0.len() as i64);
    head.bytes(&regions.0).bytes(&part.0).0
}

fn hvar(deltas: &[i64]) -> Vec<u8> {
    Out::new().words(&[1, 0]).u32(20).u32(0).u32(0).u32(0).bytes(&store(deltas)).0
}

/// Tags and what they move by.
fn mvar(records: &[(&str, i64)]) -> Vec<u8> {
    let count = records.len() as i64;
    let mut out = Out::new().words(&[1, 0, 0, 8, count, 12 + 8 * count]);
    for (i, (tag, _)) in records.iter().enumerate() {
        out = out.bytes(tag.as_bytes()).words(&[0, i as i64]);
    }
    let deltas: Vec<i64> = records.iter().map(|record| record.1).collect();
    out.bytes(&store(&deltas)).0
}

/// The axis 'wght' from 100 over 400 to 900, with the instance 'Bold' at 700.
fn fvar() -> Vec<u8> {
    let head = Out::new().words(&[1, 0, 16, 2, 1, 20, 1, 8]);
    let axis = head.bytes(b"wght").fixed(100.0).fixed(400.0).fixed(900.0).words(&[0, 256]);
    axis.words(&[257, 0]).fixed(700.0).0
}

/// 'avar' that brings the half of the upper side to three quarters.
fn avar() -> Vec<u8> {
    let out = Out::new().words(&[1, 0, 0, 1, 4]);
    out.f14(-1.0).f14(-1.0).f14(0.0).f14(0.0).f14(0.5).f14(0.75).f14(1.0).f14(1.0).0
}

/// A variable font: letter 1 is a square, 2 the square moved, 3 a contour whose points follow two of them, 4 to 6 squares
/// with programs.
fn variable(with_hvar: bool) -> Vec<u8> {
    let follow = [(0, 0, true), (50, 100, true), (100, 300, true), (300, 300, true), (300, 0, true)];
    // SVTCA x, PUSHB point, GETVARIATION, SHPIX: point 2 moves by the place on the axis, in 64ths.
    let moved_by_place = [0x01, 0xB0, 2, 0x91, 0x38];
    // SVTCA y, PUSHB point and entry, MIAP: point 1 goes to the distance of 'cvt '.
    let to_distance = [0x00, 0xB1, 1, 0, 0x3E];
    // SVTCA x, PUSHB point, PUSHB 8, GETINFO, SHPIX: point 0 moves by 1024 64ths in a font with variations.
    let told = [0x01, 0xB0, 0, 0xB0, 8, 0x88, 0x38];
    let letters = [
        Vec::new(),
        build_font::simple(&[&SQUARE], &[]),
        composite(150, &[(1, 50, 10)]),
        build_font::simple(&[&follow], &[]),
        build_font::simple(&[&SQUARE], &moved_by_place),
        build_font::simple(&[&SQUARE], &to_distance),
        build_font::simple(&[&SQUARE], &told),
    ];
    let (glyf, loca) = build_font::glyf(&letters);
    let none = || Vec::new();
    let variations = [
        none(),
        letter_sets(&[
            (1.0, None, &[0, 0, 100, 100, 0, 100, 0, 0], &[0, 40, 40, 0, 0, 0, 0, 0]),
            // One point of a contour moves: all others of it move as far.
            (-1.0, Some(&[0]), &[-20], &[0]),
        ]),
        // The offset of the part, and the point at the letter's end.
        letter_sets(&[(1.0, None, &[30, 0, 50, 0, 0], &[0, 0, 0, 0, 0])]),
        letter_sets(&[(1.0, Some(&[0, 3]), &[10, 30], &[0, 60])]),
        none(),
        none(),
        none(),
    ];
    let widths = [(500, 0), (700, 100), (800, 150), (400, 0), (700, 100), (700, 100), (700, 100)];
    // A set of 'cvar' with all entries: +64.
    let changes = Out::new().words(&[1, 0, 1, 14, 3, 0x8000]).f14(1.0).bytes(&words(&[64]).0);
    let mut tables = vec![
        ("OS/2", build_font::os2(450, (50, 300), (500, 700), 0x40)),
        ("avar", avar()),
        ("cmap", build_font::cmap(3, 1, &build_font::list(65, &[1, 2, 3, 4, 5, 6]))),
        ("cvar", changes.0),
        ("cvt ", Out::new().u16(500).0),
        ("fvar", fvar()),
        ("glyf", glyf),
        ("gvar", gvar(&variations)),
        ("head", build_font::head(1000)),
        ("hhea", build_font::hhea(800, -200, 90, 7)),
        ("hmtx", build_font::hmtx(&widths)),
        ("loca", loca),
        ("maxp", build_font::maxp(7)),
        ("name", names(&[(1, "Invented Weights"), (256, "Weight"), (257, "Bold")])),
        ("post", build_font::post(0.0, -100, 50)),
        ("MVAR", mvar(&[("hasc", 40), ("hdsc", -20), ("undo", -12), ("unds", 8), ("xhgt", 30), ("stro", 4)])),
    ];
    if with_hvar {
        tables.push(("HVAR", hvar(&[0, 200, 0, 0, 0, 0, 0])));
    }
    build_font::sfnt(&build_font::TRUE_TYPE, &tables)
}

fn corners(outline: &Outline) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for contour in &outline.contours {
        out.push((contour.start.x, contour.start.y));
        for piece in &contour.pieces[..contour.pieces.len() - 1] {
            out.push((piece.end().x, piece.end().y));
        }
    }
    out
}

fn square(left: f64, low: f64, right: f64, high: f64) -> Vec<(f64, f64)> {
    vec![(left, low), (left, high), (right, high), (right, low)]
}

fn at(face: &Face, weight: f64) -> Face {
    face.varied(&[("wght", weight)]).unwrap()
}

#[test]
fn axes_and_instances_are_told() {
    let face = Face::read(variable(true), 0).unwrap();
    let [axis] = face.axes() else { panic!("{:?}", face.axes()) };
    assert_eq!((axis.tag.as_str(), axis.name.as_deref(), axis.hidden), ("wght", Some("Weight"), false));
    assert_eq!((axis.least, axis.usual, axis.most), (100.0, 400.0, 900.0));
    let [instance] = face.instances() else { panic!("{:?}", face.instances()) };
    assert_eq!((instance.name.as_deref(), instance.place.as_slice()), (Some("Bold"), &[700.0][..]));
}

#[test]
fn only_places_on_the_axes_are_taken() {
    let face = Face::read(variable(true), 0).unwrap();
    let refused = |place: &[(&str, f64)]| {
        let error = face.varied(place).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        error.text
    };
    assert_eq!(refused(&[("wdth", 100.0)]), "the font has no axis 'wdth'; its axes are wght");
    assert_eq!(refused(&[("wght", 950.0)]), "the axis 'wght' goes from 100 to 900, not 950");
    assert_eq!(refused(&[("wght", 99.0)]), "the axis 'wght' goes from 100 to 900, not 99");
    assert_eq!(refused(&[("wght", f64::NAN)]), "the axis 'wght' goes from 100 to 900, not NaN");
    assert_eq!(refused(&[("wght", f64::INFINITY)]), "the axis 'wght' goes from 100 to 900, not inf");
    // A place names what differs from the usual one, so the empty place is the usual one.
    assert_eq!(face.varied(&[]).unwrap().advance(1).unwrap(), 700.0);
    assert_eq!(at(&at(&face, 900.0), 400.0).advance(1).unwrap(), 700.0);
}

#[test]
fn points_and_widths_follow_the_place() {
    let face = Face::read(variable(true), 0).unwrap();
    assert_eq!(corners(&face.plain_outline(1).unwrap()), square(100.0, 0.0, 600.0, 500.0));
    // 900 is 1 on the axis: the square's right side moves 100, its top 40; 'HVAR' says 200 for the width.
    let heavy = at(&face, 900.0);
    assert_eq!(corners(&heavy.plain_outline(1).unwrap()), square(100.0, 0.0, 700.0, 540.0));
    assert_eq!(heavy.advance(1).unwrap(), 900.0);
    // 650 is 0.5 before 'avar' and 0.75 after it.
    let half = at(&face, 650.0);
    assert_eq!(corners(&half.plain_outline(1).unwrap()), square(100.0, 0.0, 675.0, 530.0));
    assert_eq!(half.advance(1).unwrap(), 850.0);
    assert_eq!(half.left_bearing(1).unwrap(), 100.0);
    // 250 is -0.5: the one point moves 10 to the left, and its contour with it. The width has no change below 0.
    let light = at(&face, 250.0);
    assert_eq!(corners(&light.plain_outline(1).unwrap()), square(90.0, 0.0, 590.0, 500.0));
    assert_eq!(light.advance(1).unwrap(), 700.0);
    assert_eq!(light.left_bearing(1).unwrap(), 90.0);
}

#[test]
fn a_part_moves_and_its_offset_too() {
    let face = Face::read(variable(false), 0).unwrap();
    assert_eq!(corners(&face.plain_outline(2).unwrap()), square(150.0, 10.0, 650.0, 510.0));
    // The offset moves by 30 and the square's points as in the square.
    let heavy = at(&face, 900.0);
    assert_eq!(corners(&heavy.plain_outline(2).unwrap()), square(180.0, 10.0, 780.0, 550.0));
    // Without 'HVAR' the widths come from the points at the sides: 800 + 50, and 700 + 100 for the square.
    assert_eq!(heavy.advance(2).unwrap(), 850.0);
    assert_eq!(heavy.advance(1).unwrap(), 800.0);
    // At 0.75 nothing is rounded: 150 + 30 * 0.75.
    assert_eq!(corners(&at(&face, 650.0).plain_outline(2).unwrap())[0], (172.5 + 0.0, 10.0));
}

#[test]
fn points_without_a_change_follow_their_neighbours() {
    let face = at(&Face::read(variable(true), 0).unwrap(), 900.0);
    let got = corners(&face.plain_outline(3).unwrap());
    // Points 0 and 3 move by (10, 0) and (30, 60). Between them in x and y, a point moves in proportion; beyond them, as
    // the nearer one.
    let third = 20.0 / 3.0;
    let want = [(10.0, 0.0), (60.0 + third / 2.0, 120.0), (110.0 + third, 360.0), (330.0, 360.0), (330.0, 0.0)];
    assert_eq!(got.len(), want.len());
    for (got, want) in got.iter().zip(want) {
        assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9, "{got:?} {want:?}");
    }
}

#[test]
fn measures_follow_the_place() {
    let face = Face::read(variable(true), 0).unwrap();
    let measures = face.measures();
    assert_eq!((measures.ascent, measures.descent, measures.line_gap), (800.0, 200.0, 90.0));
    let extras = face.extras();
    assert_eq!(extras.underline, Some(Band { middle: -125.0, thickness: 50.0 }));
    assert_eq!(extras.strikeout, Some(Band { middle: 275.0, thickness: 50.0 }));
    assert_eq!((extras.small, extras.capitals, extras.slant, extras.vertical), (Some(500.0), Some(700.0), 0.0, None));
    let heavy = at(&face, 900.0);
    let measures = heavy.measures();
    assert_eq!((measures.ascent, measures.descent, measures.line_gap), (840.0, 220.0, 90.0));
    // The top of the underline moves to -112 and its thickness to 58.
    assert_eq!(heavy.extras().underline, Some(Band { middle: -141.0, thickness: 58.0 }));
    assert_eq!(heavy.extras().strikeout, Some(Band { middle: 279.0, thickness: 50.0 }));
    assert_eq!((heavy.extras().small, heavy.extras().capitals), (Some(530.0), Some(700.0)));
    assert!(heavy.bold() && !face.bold() && !heavy.italic());
    assert_eq!(face.family(), Some("Invented Weights"));
}

#[test]
fn programs_run_at_the_place() {
    let face = Face::read(variable(true), 0).unwrap();
    // At the usual place the place on the axis is 0, and the distance is 500: only GETINFO moves something.
    assert_eq!(corners(&face.outline(4).unwrap()), square(100.0, 0.0, 600.0, 500.0));
    assert_eq!(corners(&face.outline(5).unwrap()), square(100.0, 0.0, 600.0, 500.0));
    assert_eq!(corners(&face.outline(6).unwrap())[0], (116.0, 0.0));
    let heavy = at(&face, 900.0);
    // 1 on the axis is 16384 64ths, 256 units; the third point is (600, 500).
    assert_eq!(corners(&heavy.outline(4).unwrap())[2], (856.0, 500.0));
    assert_eq!(corners(&at(&face, 650.0).outline(4).unwrap())[2], (792.0, 500.0));
    // 'cvar' adds 64 to the distance.
    assert_eq!(corners(&heavy.outline(5).unwrap())[1], (100.0, 564.0));
    assert_eq!(corners(&at(&face, 650.0).outline(5).unwrap())[1], (100.0, 548.0));
    // The plain outline has none of this.
    assert_eq!(corners(&heavy.plain_outline(5).unwrap()), square(100.0, 0.0, 600.0, 500.0));
}

#[test]
fn a_library_takes_bold_from_the_axes() {
    let folder = std::env::temp_dir().join(format!("io-font-variable-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.ttf"), variable(true)).unwrap();
    let library = Library::read(std::slice::from_ref(&folder)).unwrap();
    let face = library.face("Invented Weights", true, false).unwrap();
    // 700 is 0.6 before 'avar' and 0.8 after it, to the nearest 16384th.
    assert!((face.advance(1).unwrap() - (700.0 + 200.0 * 0.8)).abs() < 0.01);
    assert!(face.bold());
    assert_eq!(library.face("Invented Weights", false, false).unwrap().advance(1).unwrap(), 700.0);
    assert!(library.face("Invented Weights", false, true).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_damaged_variable_font_is_an_error() {
    build_font::damage(&variable(true));
    build_font::damage(&variable(false));
}

// ---- Tables of other programs. ----

fn folder(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}

/// All points that the pieces of an outline name, x and y each in order.
fn points(outline: &Outline) -> (usize, Vec<f64>, Vec<f64>) {
    let (mut pieces, mut all) = (0, Vec::new());
    for contour in &outline.contours {
        for piece in &contour.pieces {
            pieces += 1;
            match *piece {
                Piece::Line(a) => all.push(a),
                Piece::Quadratic(a, b) => all.extend([a, b]),
                Piece::Cubic(a, b, c) => all.extend([a, b, c]),
            }
        }
    }
    let mut x: Vec<f64> = all.iter().map(|p| p.x).collect();
    let mut y: Vec<f64> = all.iter().map(|p| p.y).collect();
    x.sort_by(f64::total_cmp);
    y.sort_by(f64::total_cmp);
    (pieces, x, y)
}

/// The largest differences of a run.
#[derive(Default)]
struct Worst {
    point: f64,
    advance: f64,
    area: f64,
    measure: f64,
    letters: usize,
    places: usize,
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace().map(|word| word.parse().unwrap()).collect()
}

fn largest(worst: &mut f64, a: &[f64], b: &[f64]) {
    for (a, b) in a.iter().zip(b) {
        *worst = worst.max((a - b).abs());
    }
}

/// Compares a table of `font_variable.py`. `points_allowed` is the largest difference of a coordinate, in units. HarfBuzz
/// rounds what widths change by to whole units, so a width may differ by half a unit.
fn compare(table: &str, points_allowed: f64) {
    let path = folder("out/font_variable").join(table);
    let table = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}. font_variable.py writes it", path.display()));
    let mut worst = Worst::default();
    let (mut whole, mut face) = (None::<Face>, None::<Face>);
    let mut at = String::new();
    for line in table.lines() {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "font" => whole = Some(Face::read(std::fs::read(rest).unwrap(), 0).unwrap()),
            "place" => {
                at = rest.to_string();
                let place: Vec<(&str, f64)> = rest
                    .split_whitespace()
                    .map(|word| word.split_once('=').unwrap())
                    .map(|(tag, value)| (tag, value.parse().unwrap()))
                    .collect();
                face = Some(whole.as_ref().unwrap().varied(&place).unwrap());
                worst.places += 1;
            }
            "measures" => {
                let face = face.as_ref().unwrap();
                let measures = face.measures();
                let extras = face.extras();
                let underline = extras.underline.map_or([0.0; 2], |band| [band.middle, band.thickness]);
                let strikeout = extras.strikeout.map_or([0.0; 2], |band| [band.middle, band.thickness]);
                let ours = [
                    measures.ascent,
                    measures.descent,
                    measures.line_gap,
                    measures.average_width,
                    extras.capitals.unwrap_or(0.0),
                    extras.small.unwrap_or(0.0),
                    underline[0],
                    underline[1],
                    strikeout[0],
                    strikeout[1],
                ];
                // The instancer rounds every number of the tables to a whole one.
                let told = numbers(rest);
                for (a, b) in ours.iter().zip(&told) {
                    assert!((a - b).abs() <= 1.0, "{table}: {line}: {ours:?}");
                }
                largest(&mut worst.measure, &ours, &told);
            }
            "letter" => {
                let face = face.as_ref().unwrap();
                let mut parts = rest.split('|');
                let head = numbers(parts.next().unwrap());
                let (x, y) = (numbers(parts.next().unwrap()), numbers(parts.next().unwrap()));
                let glyph = head[0] as u16;
                let advance = face.advance(glyph).unwrap();
                let outline = face.plain_outline(glyph).unwrap();
                let (pieces, our_x, our_y) = points(&outline);
                assert_eq!(
                    (outline.contours.len() as f64, pieces as f64, our_x.len()),
                    (head[2], head[3], x.len()),
                    "{table}: letter {glyph}: {line}"
                );
                largest(&mut worst.point, &our_x, &x);
                largest(&mut worst.point, &our_y, &y);
                worst.advance = worst.advance.max((advance - head[1]).abs());
                worst.area = worst.area.max((outline.area() - head[4]).abs() / head[4].abs().max(1000.0));
                worst.letters += 1;
                assert!(
                    worst.point <= points_allowed,
                    "{table}: {at}: letter {glyph}: points differ by {}",
                    worst.point
                );
                assert!(
                    worst.advance <= 0.5 + points_allowed,
                    "{table}: letter {glyph}: advance {advance}, {}",
                    head[1]
                );
            }
            _ => panic!("{line}"),
        }
    }
    let Worst { point, advance, area, measure, letters, places } = worst;
    println!(
        "{table}: {places} places, {letters} letters; largest differences: points {point:.2e}, advances {advance:.2e} units, \
         areas {area:.2e} of the area, measures {measure:.2e} units"
    );
    assert!(letters > 0 && area < 1e-4);
}

#[test]
#[ignore = "needs fontTools and uharfbuzz: font_variable.py"]
fn invented_variable_fonts_agree_with_harfbuzz_and_fonttools() {
    // HarfBuzz works with numbers of 24 bits.
    compare("invented.txt", 0.01);
}

#[test]
#[ignore = "needs Inter's variable font and uharfbuzz: font_variable.py inter"]
fn inter_agrees_with_harfbuzz() {
    compare("inter.txt", 0.01);
}

#[test]
#[ignore = "needs Inter's variable font and fontTools: font_variable.py inter"]
fn inter_measures_agree_with_the_instancer() {
    compare("inter_measures.txt", 0.01);
}

/// FreeType draws a font with programs at one pixel for each unit. Its points are those of the file, ours also those that
/// lie between two off the curve: so each of FreeType's has to be among ours.
#[test]
#[ignore = "needs freetype-py: font_variable.py hinted"]
fn hinted_letters_at_varied_places_agree_with_freetype() {
    let table = std::fs::read_to_string(folder("out/font_variable/hinted.txt")).unwrap();
    let (mut whole, mut face) = (None::<Face>, None::<Face>);
    let (mut worst, mut moved, mut letters) = (0.0f64, 0, 0);
    for line in table.lines() {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "font" => whole = Some(Face::read(std::fs::read(rest).unwrap(), 0).unwrap()),
            "place" => {
                let place: Vec<(&str, f64)> = rest
                    .split_whitespace()
                    .map(|word| word.split_once('=').unwrap())
                    .map(|(tag, value)| (tag, value.parse().unwrap()))
                    .collect();
                face = Some(whole.as_ref().unwrap().varied(&place).unwrap());
            }
            _ => {
                let face = face.as_ref().unwrap();
                let mut parts = rest.split('|');
                let glyph = numbers(parts.next().unwrap())[0] as u16;
                let (x, y) = (numbers(parts.next().unwrap()), numbers(parts.next().unwrap()));
                let outline = face.outline(glyph).unwrap();
                let (_, our_x, our_y) = points(&outline);
                moved += usize::from(outline != face.plain_outline(glyph).unwrap());
                letters += 1;
                for (told, ours) in [(&x, &our_x), (&y, &our_y)] {
                    for value in told.iter() {
                        let off = ours.iter().map(|v| (v - value).abs()).fold(f64::INFINITY, f64::min);
                        worst = worst.max(off);
                    }
                }
            }
        }
    }
    println!("{letters} letters, {moved} moved by programs; largest distance to FreeType's points {worst} units");
    assert!(moved > 0 && worst <= 1.0 / 32.0, "{worst}");
}
