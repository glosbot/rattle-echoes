// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::bytes::Bytes;
use super::face::Face;
use super::matrix::Matrix;
use super::program::{MOST_STEPS, Pair, Points, Programs, WHOLE, stretched};
use super::tuples::{self, Sets};
use super::{Error, Result, error, gvar};
use num::{Fault, Vec2};
use sketch::letters::{Contour, Measures, Outline, Piece};

// Bits of a point in a simple letter.
const ON_CURVE: u8 = 0x01;
const X_SHORT: u8 = 0x02;
const Y_SHORT: u8 = 0x04;
const REPEAT: u8 = 0x08;
const X_SAME: u8 = 0x10;
const Y_SAME: u8 = 0x20;

// Bits of a part of a composite letter.
const WORDS: u16 = 0x0001;
const OFFSETS: u16 = 0x0002;
const TO_GRID: u16 = 0x0004;
const SCALE: u16 = 0x0008;
const MORE: u16 = 0x0020;
const SCALE_XY: u16 = 0x0040;
const MATRIX: u16 = 0x0080;
const PROGRAM: u16 = 0x0100;
const ITS_WIDTH: u16 = 0x0200;
const SCALED_OFFSET: u16 = 0x0800;

/// How many parts and points a letter may have in all, so that a damaged file can't keep us busy for ever or fill the
/// memory. More points than these can't be counted by the format either, in table 'maxp'.
const MOST_PARTS: usize = 2000;
const MOST_POINTS: usize = 65_535;
const DEEPEST: usize = 16;

/// What the parts of a letter may still take together.
struct Left {
    parts: usize,
    points: usize,
    /// Of their programs.
    steps: usize,
}

impl Left {
    const ALL: Left = Left { parts: MOST_PARTS, points: MOST_POINTS, steps: MOST_STEPS };
}

/// The points of a letter in units of the font.
struct Shape {
    at: Vec<Vec2>,
    on_curve: Vec<bool>,
    /// The number of the last point of each contour.
    ends: Vec<usize>,
    /// Where the letter begins and ends, and its top and bottom. Its program sees them as four more points.
    corners: [Vec2; 4],
}

impl Shape {
    fn empty(corners: [Vec2; 4]) -> Shape {
        Shape { at: Vec::new(), on_curve: Vec::new(), ends: Vec::new(), corners }
    }
}

/// Windows puts every point on a 64th of a pixel, and here a pixel is a unit of the font.
const PARTS: f64 = 64.0;

/// A place in 64ths of a unit, on which it stands exactly wherever programs are run.
fn in_parts(p: Vec2) -> Pair {
    [(p.x * PARTS) as i32, (p.y * PARTS) as i32]
}

fn in_units([x, y]: Pair) -> Vec2 {
    Vec2::new(f64::from(x), f64::from(y)) / PARTS
}

/// The outline of a letter in table 'glyf' (TrueType: lines and parabolas): with the font's programs as Windows draws it,
/// without them as the file has it.
pub(crate) fn outline(face: &Face, glyph: u16, programs: Option<&Programs>) -> Result<Outline> {
    let shape = load(face, glyph, programs, [WHOLE; 2], 0, &mut { Left::ALL })?;
    // The letter stands where its left side bearing says, whatever its points say. A program can also lift that place.
    let begin = shape.corners[0];
    let points: Vec<Vec2> = shape.at.iter().map(|&p| p - begin).collect();
    let mut contours = Vec::new();
    let mut first = 0;
    for end in shape.ends {
        let start = if programs.is_some() { start_of_windows } else { first_on_curve };
        let on_curve = &shape.on_curve[first..=end];
        contours.extend(contour(&points[first..=end], on_curve, start(on_curve)));
        first = end + 1;
    }
    Ok(Outline { contours })
}

/// The data of a letter, `None` for one without an outline.
fn header(face: &Face, glyph: u16) -> Result<Option<Bytes<'_>>> {
    let loca = face.table("loca")?;
    let i = usize::from(glyph);
    let (start, end) = if face.long_loca {
        (loca.u32(4 * i)? as usize, loca.u32(4 * i + 4)? as usize)
    } else {
        (2 * usize::from(loca.u16(2 * i)?), 2 * usize::from(loca.u16(2 * i + 2)?))
    };
    if end < start {
        return Err(loca.wrong("isn't in order"));
    }
    if start == end { Ok(None) } else { Ok(Some(face.table("glyf")?.part(start, end - start)?)) }
}

/// The points of a letter after its program. `stretch` is for a part of another letter, and counts only with programs.
fn load(
    face: &Face,
    glyph: u16,
    programs: Option<&Programs>,
    stretch: Pair,
    depth: usize,
    left: &mut Left,
) -> Result<Shape> {
    if left.parts == 0 || depth > DEEPEST {
        let what = format!("has a letter with more than {MOST_PARTS} parts, or parts in parts {DEEPEST} times");
        return Err(face.table("glyf")?.wrong(&what));
    }
    left.parts -= 1;
    let data = header(face, glyph)?;
    let begin = match data {
        Some(data) => f64::from(data.i16(2)?) - f64::from(face.default_bearing(glyph)?),
        None => 0.0,
    };
    let Measures { ascent, descent, .. } = face.usual_measures;
    let corners = [(begin, 0.0), (begin + face.default_advance(glyph)?, 0.0), (0.0, ascent), (0.0, -descent)];
    let corners = corners.map(|(x, y)| Vec2::new(x, y));
    let Some(data) = data else {
        let mut shape = Shape::empty(corners);
        vary(face, glyph, &mut [], &[], &mut shape.corners, programs)?;
        return Ok(shape);
    };
    let contours = data.i16(0)?;
    if contours >= 0 {
        simple(face, glyph, data, contours as usize, corners, programs, stretch, left)
    } else {
        composite(face, glyph, data, corners, programs, stretch, depth, left)
    }
}

/// Moves the points of a letter, and those at its sides, to the face's place. Programs count in 64ths of a unit.
fn vary(
    face: &Face,
    glyph: u16,
    points: &mut [Vec2],
    ends: &[usize],
    corners: &mut [Vec2; 4],
    programs: Option<&Programs>,
) -> Result<()> {
    if !face.moved_in_space() {
        return Ok(());
    }
    let Some(gvar) = face.optional("gvar")? else { return Ok(()) };
    let mut all = points.to_vec();
    all.extend(*corners);
    let changes = gvar::deltas(gvar, glyph, &all, ends, face.place())?;
    let fine = programs.is_some();
    for (point, change) in points.iter_mut().chain(corners.iter_mut()).zip(changes) {
        *point = *point + change;
        if fine {
            *point = Vec2::new((point.x * PARTS).round(), (point.y * PARTS).round()) / PARTS;
        }
    }
    Ok(())
}

/// The top of the box of a letter at the usual place, 0 for one without an outline.
pub(crate) fn top(face: &Face, glyph: u16) -> Result<f64> {
    match header(face, glyph)? {
        Some(data) => Ok(f64::from(data.i16(8)?)),
        None => Ok(0.0),
    }
}

/// How far the points at the sides of a letter have moved. A letter that takes the width of one of its parts takes that
/// part's points.
pub(crate) fn side_changes(face: &Face, glyph: u16) -> Result<[Vec2; 4]> {
    let mut glyph = glyph;
    for _ in 0..DEEPEST {
        match part_with_width(face, glyph)? {
            Some(part) => glyph = part,
            None => break,
        }
    }
    if !face.moved_in_space() {
        return Ok([Vec2::ZERO; 4]);
    }
    // At the usual place the letter begins and ends here.
    let begin = match header(face, glyph)? {
        Some(data) => f64::from(data.i16(2)?) - f64::from(face.default_bearing(glyph)?),
        None => 0.0,
    };
    let Measures { ascent, descent, .. } = face.usual_measures;
    let usual = [(begin, 0.0), (begin + face.default_advance(glyph)?, 0.0), (0.0, ascent), (0.0, -descent)];
    let shape = load(face, glyph, None, [WHOLE; 2], 0, &mut { Left::ALL })?;
    let mut out = shape.corners;
    for (moved, (x, y)) in out.iter_mut().zip(usual) {
        *moved = *moved - Vec2::new(x, y);
    }
    Ok(out)
}

/// The part whose width the letter takes, if it says so.
fn part_with_width(face: &Face, glyph: u16) -> Result<Option<u16>> {
    let Some(data) = header(face, glyph)? else { return Ok(None) };
    if data.i16(0)? >= 0 {
        return Ok(None);
    }
    let mut at = 10;
    for _ in 0..MOST_PARTS {
        let flags = data.u16(at)?;
        if flags & ITS_WIDTH != 0 {
            return Ok(Some(data.u16(at + 2)?));
        }
        if flags & MORE == 0 {
            break;
        }
        at += part_length(flags);
    }
    Ok(None)
}

/// How many bytes a part of a letter takes, by its flags.
fn part_length(flags: u16) -> usize {
    let numbers = if flags & WORDS != 0 { 4 } else { 2 };
    let matrix = if flags & SCALE != 0 {
        2
    } else if flags & SCALE_XY != 0 {
        4
    } else if flags & MATRIX != 0 {
        8
    } else {
        0
    };
    4 + numbers + matrix
}

/// The offsets of the parts of a letter, as they stand in the file: what `gvar` moves. A part that is placed by points has
/// a 0 there.
fn part_offsets(data: Bytes<'_>) -> Result<Vec<Vec2>> {
    let mut out = Vec::new();
    let mut at = 10;
    loop {
        let flags = data.u16(at)?;
        out.push(if flags & OFFSETS == 0 {
            Vec2::ZERO
        } else if flags & WORDS != 0 {
            Vec2::new(f64::from(data.i16(at + 4)?), f64::from(data.i16(at + 6)?))
        } else {
            Vec2::new(f64::from(data.u8(at + 4)? as i8), f64::from(data.u8(at + 5)? as i8))
        });
        if flags & MORE == 0 {
            return Ok(out);
        }
        if out.len() > MOST_PARTS {
            return Err(data.wrong("has a letter with too many parts"));
        }
        at += part_length(flags);
    }
}

/// Moves the distances of table 'cvt ' as table 'cvar' says.
pub(crate) fn vary_distances(cvar: Bytes<'_>, distances: &mut [f64], place: &[f64]) -> Result<()> {
    if cvar.u16(0)? != 1 {
        return Err(cvar.wrong("has a version that this program doesn't read"));
    }
    let sets = Sets { data: cvar, at: 4, axes: place.len(), shared: &[] };
    for set in tuples::read(&sets, place, distances.len(), 1)? {
        for (i, delta) in set.deltas[0].iter().enumerate() {
            let item = set.items.as_ref().map_or(i, |items| items[i]);
            distances[item] += delta * set.scalar;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn simple(
    face: &Face,
    glyph: u16,
    data: Bytes<'_>,
    contours: usize,
    mut corners: [Vec2; 4],
    programs: Option<&Programs>,
    stretch: Pair,
    left: &mut Left,
) -> Result<Shape> {
    if contours == 0 {
        vary(face, glyph, &mut [], &[], &mut corners, programs)?;
        return Ok(Shape::empty(corners));
    }
    let mut count = 0;
    let mut ends = Vec::with_capacity(contours);
    for i in 0..contours {
        let end = usize::from(data.u16(10 + 2 * i)?) + 1;
        if end <= count && i > 0 {
            return Err(data.wrong("has a contour without points"));
        }
        ends.push(end - 1);
        count = end;
    }
    let Some(points) = left.points.checked_sub(count) else {
        return Err(data.wrong(&format!("has a letter with more than {MOST_POINTS} points")));
    };
    left.points = points;
    let hints = 10 + 2 * contours;
    let program = data.part(hints + 2, usize::from(data.u16(hints)?))?.all();
    let mut at = hints + 2 + program.len();
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = data.u8(at)?;
        at += 1;
        flags.push(flag);
        if flag & REPEAT != 0 {
            let times = usize::from(data.u8(at)?);
            at += 1;
            if flags.len() + times > count {
                return Err(data.wrong("has more points than it says"));
            }
            for _ in 0..times {
                flags.push(flag);
            }
        }
    }
    let xs = coordinates(data, &mut at, &flags, X_SHORT, X_SAME)?;
    let ys = coordinates(data, &mut at, &flags, Y_SHORT, Y_SAME)?;
    let mut at: Vec<Vec2> = xs.into_iter().zip(ys).map(|(x, y)| Vec2::new(f64::from(x), f64::from(y))).collect();
    vary(face, glyph, &mut at, &ends, &mut corners, programs)?;
    let on_curve = flags.iter().map(|flag| flag & ON_CURVE != 0).collect();
    moved(
        Shape { at, on_curve, ends, corners },
        Some(stretch),
        program,
        programs,
        face.moved_in_space(),
        &mut left.steps,
    )
}

/// Runs the letter's program. It measures a letter of one part in whole units of the font and still has to stretch it; one
/// that is put together, which has no `stretch`, it measures as its parts stand by now. At a place of a variable font
/// (`varied`) the points are no whole units: the program moves them from where they are, and measures what they were in
/// whole units, as FreeType does.
fn moved(
    mut shape: Shape,
    stretch: Option<Pair>,
    program: &[u8],
    programs: Option<&Programs>,
    varied: bool,
    steps: &mut usize,
) -> Result<Shape> {
    let Some(programs) = programs else { return Ok(shape) };
    if program.is_empty() || programs.off() {
        if let Some(stretch) = stretch {
            for point in &mut shape.at {
                *point = in_units(stretched(in_parts(*point), stretch));
            }
        }
        return Ok(shape);
    }
    let simple = stretch.is_some();
    let (share, scale) = if simple { (1.0, PARTS as i32) } else { (PARTS, 1) };
    let stretch = stretch.unwrap_or([WHOLE; 2]);
    let count = shape.at.len();
    shape.at.extend(shape.corners);
    shape.on_curve.extend([true; 4]);
    let fine = if simple && varied { Some(shape.at.iter().map(|&p| in_parts(p)).collect()) } else { None };
    let at = shape.at.iter().map(|&p| {
        let p = if fine.is_some() { Vec2::new(p.x.round(), p.y.round()) } else { p };
        [(p.x * share) as i32, (p.y * share) as i32]
    });
    let at = at.collect();
    let points = Points { at, scale, fine, stretch, on_curve: shape.on_curve, ends: shape.ends };
    let points = programs.run(program, points, steps)?;
    let mut at: Vec<Vec2> = points.at.into_iter().map(in_units).collect();
    let corners = [at[count], at[count + 1], at[count + 2], at[count + 3]];
    at.truncate(count);
    Ok(Shape { at, on_curve: points.on_curve[..count].to_vec(), ends: points.ends, corners })
}

fn coordinates(data: Bytes<'_>, at: &mut usize, flags: &[u8], short: u8, same: u8) -> Result<Vec<i32>> {
    let mut value = 0i32;
    let mut out = Vec::with_capacity(flags.len());
    for flag in flags {
        if flag & short != 0 {
            let step = i32::from(data.u8(*at)?);
            *at += 1;
            // For a short step, the other bit is its sign.
            value += if flag & same != 0 { step } else { -step };
        } else if flag & same == 0 {
            value += i32::from(data.i16(*at)?);
            *at += 2;
        }
        out.push(value);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)] // it calls itself for the parts of a part, with all it was given
fn composite(
    face: &Face,
    glyph: u16,
    data: Bytes<'_>,
    mut corners: [Vec2; 4],
    programs: Option<&Programs>,
    stretch: Pair,
    depth: usize,
    left: &mut Left,
) -> Result<Shape> {
    // At a varied place each part's offset is moved.
    let mut offsets = Vec::new();
    if face.moved_in_space() {
        let usual = part_offsets(data)?;
        offsets = usual.clone();
        vary(face, glyph, &mut offsets, &[], &mut corners, programs)?;
        for (moved, usual) in offsets.iter_mut().zip(usual) {
            *moved = *moved - usual;
        }
    }
    let mut number = 0;
    let mut out = Shape::empty(corners);
    let mut at = 10;
    loop {
        let flags = data.u16(at)?;
        let part = data.u16(at + 2)?;
        at += 4;
        let (first, second);
        if flags & WORDS != 0 {
            (first, second) = (data.u16(at)?, data.u16(at + 2)?);
            at += 4;
        } else {
            (first, second) = (u16::from(data.u8(at)?), u16::from(data.u8(at + 1)?));
            at += 2;
        }
        let matrix = match flags & (SCALE | SCALE_XY | MATRIX) {
            0 => None,
            bits if bits & SCALE != 0 => Some(Matrix::read(data, &mut at, 1)?),
            bits if bits & SCALE_XY != 0 => Some(Matrix::read(data, &mut at, 2)?),
            _ => Some(Matrix::read(data, &mut at, 4)?),
        };
        let mut own_stretch = [WHOLE; 2];
        let mut shape;
        match matrix {
            Some(matrix) if programs.is_some() => {
                let rest;
                (own_stretch, rest) = matrix.split()?;
                shape = load(face, part, programs, stretched(stretch, own_stretch), depth + 1, left)?;
                for point in &mut shape.at {
                    *point = in_units(rest.applied(in_parts(*point)));
                }
            }
            _ => {
                shape = load(face, part, programs, stretch, depth + 1, left)?;
                for point in &mut shape.at {
                    *point = matrix.map_or(*point, |matrix| matrix.applied(*point));
                }
            }
        }
        let change = offsets.get(number).copied().unwrap_or(Vec2::ZERO);
        number += 1;
        if flags & ITS_WIDTH != 0 && (programs.is_some() || face.moved_in_space()) {
            out.corners = shape.corners;
        }
        let move_by = if flags & OFFSETS != 0 {
            let by = change
                + if flags & WORDS != 0 {
                    Vec2::new(f64::from(first as i16), f64::from(second as i16))
                } else {
                    Vec2::new(f64::from(first as u8 as i8), f64::from(second as u8 as i8))
                };
            let with_part = flags & SCALED_OFFSET != 0;
            if programs.is_some() {
                let mut by = stretched(in_parts(by), stretch);
                if with_part {
                    // Stretched like the part, but never turned.
                    by = stretched(by, own_stretch);
                }
                let by = in_units(by);
                if flags & TO_GRID != 0 { Vec2::new(by.x.round(), by.y.round()) } else { by }
            } else {
                matrix.filter(|_| with_part).map_or(by, |matrix| matrix.applied(by))
            }
        } else {
            // A point of the part goes onto a point of what is there already.
            let (Some(&there), Some(&here)) = (out.at.get(usize::from(first)), shape.at.get(usize::from(second)))
            else {
                return Err(data.wrong("joins parts at a point that doesn't exist"));
            };
            there - here
        };
        let base = out.at.len();
        out.at.extend(shape.at.iter().map(|&p| p + move_by));
        out.on_curve.extend(shape.on_curve);
        out.ends.extend(shape.ends.iter().map(|end| base + end));
        if flags & MORE == 0 {
            if flags & PROGRAM == 0 {
                return Ok(out);
            }
            let program = data.part(at + 2, usize::from(data.u16(at)?))?.all();
            if stretch != [WHOLE; 2] && !program.is_empty() && programs.is_some_and(|programs| !programs.off()) {
                let text = "the font stretches a letter of several parts that has a program, which is not written yet";
                return Err(Error { fault: Fault::Missing, text: text.to_string(), case: None });
            }
            return moved(out, None, program, programs, false, &mut left.steps);
        }
    }
}

/// The number of the point at which a contour begins, `None` when it begins between the last and the first one.
fn first_on_curve(on_curve: &[bool]) -> Option<usize> {
    on_curve.iter().position(|&on| on)
}

/// The same as Windows has it, which looks at the first and at the last point only.
fn start_of_windows(on_curve: &[bool]) -> Option<usize> {
    let last = on_curve.len().checked_sub(1)?;
    [0, last].into_iter().find(|&i| on_curve[i])
}

/// Between two points off the curve lies one on it, in the middle. `None` for a single point, which draws nothing.
fn contour(points: &[Vec2], on_curve: &[bool], begin: Option<usize>) -> Option<Contour> {
    let n = points.len();
    if n < 2 {
        return None;
    }
    let middle = |i: usize, k: usize| (points[i] + points[k]) / 2.0;
    let (start, first) = match begin {
        Some(i) => (points[i], i + 1),
        None => (middle(n - 1, 0), 0),
    };
    let count = if begin.is_some() { n - 1 } else { n };
    let mut pieces = Vec::new();
    let mut control: Option<usize> = None;
    let mut at = start;
    for step in 0..count {
        let i = (first + step) % n;
        let end = match control {
            Some(c) if on_curve[i] => Piece::Quadratic(points[c], points[i]),
            Some(c) => Piece::Quadratic(points[c], middle(c, i)),
            None if on_curve[i] => Piece::Line(points[i]),
            None => {
                control = Some(i);
                continue;
            }
        };
        control = if on_curve[i] { None } else { Some(i) };
        push(&mut pieces, &mut at, end);
    }
    push(
        &mut pieces,
        &mut at,
        match control {
            Some(c) => Piece::Quadratic(points[c], start),
            None => Piece::Line(start),
        },
    );
    if pieces.is_empty() { None } else { Some(Contour { start, pieces }) }
}

/// Leaves out a line without length.
pub(crate) fn push(pieces: &mut Vec<Piece>, at: &mut Vec2, piece: Piece) {
    if piece != Piece::Line(*at) {
        *at = piece.end();
        pieces.push(piece);
    }
}

/// Says that a font has neither kind of outline.
pub(crate) fn none<T>() -> Result<T> {
    error("the font has no outlines that this program reads (neither 'glyf' nor 'CFF ')")
}
