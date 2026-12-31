// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PNG pictures: writing with 8 bits for each part of a colour, and reading every kind that the specification has.
//!
//! The format is that of the W3C's specification, third edition. What is written has no date and no name, so the same
//! picture gives the same bytes.

use crate::{Error, deflate, zip};

const START: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// The most dots that are read or written: 1 GB in memory.
const MOST: usize = 1 << 28;
/// How a dot is kept: grey or red, green and blue, alone or with how much covers what is behind, or as a number in a list
/// of colours.
const GREY: u8 = 0;
const COLOURS: u8 = 2;
const LISTED: u8 = 3;
const GREY_AND_COVER: u8 = 4;
const COLOURS_AND_COVER: u8 = 6;
/// The seven passes of an interlaced picture (Adam7): the first column and row of each, and the steps to the next ones.
const PASSES: [[usize; 4]; 7] =
    [[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]];
/// How many ways there are to write a row as the difference from its neighbours.
const WAYS: u8 = 5;

/// A picture, row by row from the top, each row from the left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// In dots.
    pub width: usize,
    /// In dots.
    pub height: usize,
    /// Red, green and blue as on a screen (sRGB), and how much the dot covers what is behind: 255 for all of it.
    pub dots: Vec<[u8; 4]>,
}

/// The file of a picture. An error when it has no dots, more than 2^28, or another number than its size says.
pub fn write(picture: &Picture) -> Result<Vec<u8>, Error> {
    let wrong = |what: &str| Err(Error::new("the picture", what));
    let (Ok(width), Ok(height)) = (u32::try_from(picture.width), u32::try_from(picture.height)) else {
        return wrong("it is too large");
    };
    match size(picture.width, picture.height) {
        Some(count) if count == picture.dots.len() => {}
        Some(_) => return wrong("its size does not fit its dots"),
        None => return wrong("it has no dots or more than 2^28"),
    }
    // Without the fourth number where it says nothing: the file is smaller, and more programs can use its data as they are
    let covers = picture.dots.iter().all(|dot| dot[3] == 255);
    let (parts, kind) = if covers { (3, COLOURS) } else { (4, COLOURS_AND_COVER) };
    let mut data = Vec::with_capacity(picture.height * (picture.width * parts + 1));
    let mut above = vec![0; picture.width * parts];
    for row in picture.dots.chunks(picture.width) {
        let row: Vec<u8> = row.iter().flat_map(|dot| &dot[..parts]).copied().collect();
        // The way with the smallest differences packs best nearly always; the specification advises it
        let packed = (0..WAYS).map(|way| (way, differences(way, &row, &above, parts)));
        let cost = |bytes: &[u8]| bytes.iter().map(|&byte| u64::from(byte.min(byte.wrapping_neg()))).sum::<u64>();
        if let Some((way, bytes)) = packed.min_by_key(|(_, bytes)| cost(bytes)) {
            data.push(way);
            data.extend(bytes);
        }
        above = row;
    }
    let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
    // 8 bits, the kind of colour, and the only way that there is to pack and to filter; not interlaced
    head.extend([8, kind, 0, 0, 0]);
    let packed = zlib(&data);
    let mut out = START.to_vec();
    for (name, bytes) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &Vec::new())] {
        let Ok(length) = u32::try_from(bytes.len()) else { return wrong("it is too large") };
        let named = [&name[..], bytes].concat();
        out.extend(length.to_be_bytes());
        out.extend(&named);
        out.extend(zip::checksum(&named).to_be_bytes());
    }
    Ok(out)
}

/// Data packed as a zlib stream (RFC 1950): deflate with a window of 32 kB, with its head and checksum. PNG pictures
/// and PDF files hold their data so. The same data give the same bytes.
pub fn zlib(data: &[u8]) -> Vec<u8> {
    // The head: deflate with a window of 32 kB, packed well
    let mut packed = vec![0x78, 0xda];
    packed.extend(deflate::pack(data));
    packed.extend(checksum(data).to_be_bytes());
    packed
}

/// The picture in a file, of any kind that the specification has: 1 to 16 bits, grey, colours, lists of colours, with
/// or without parts that let through what is behind (also by `tRNS`), and interlaced. 16 bits become 8 by rounding
/// value/257, fewer are spread over 0 to 255. What the file says about gamma and colour spaces is not applied.
///
/// A picture has 2^28 dots at most. That is 1 GB, and a file of 1 MB can hold it: [`read_up_to`] takes a lower limit.
pub fn read(data: &[u8]) -> Result<Picture, Error> {
    read_up_to(data, MOST)
}

/// The same with an error for a picture of more dots than `most`, before any memory is taken for them. A dot takes about
/// eight bytes while it is read, and twelve with 16 bits.
pub fn read_up_to(data: &[u8], most: usize) -> Result<Picture, Error> {
    let wrong = |what: &str| Error::new("the PNG file", what);
    let early = || wrong("it ends too early");
    let mut rest = data.strip_prefix(&START).ok_or_else(|| wrong("it does not begin as one"))?;
    let (mut head, mut packed) = (None, Vec::new());
    let (mut list, mut clear): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    loop {
        let length = u32::from_be_bytes(*rest.first_chunk().ok_or_else(early)?) as usize;
        let named = length.checked_add(8).and_then(|end| rest.get(4..end)).ok_or_else(early)?;
        let sum = rest.get(length + 8..).and_then(|sum| sum.first_chunk()).ok_or_else(early)?;
        if zip::checksum(named) != u32::from_be_bytes(*sum) {
            return Err(wrong("a checksum is wrong"));
        }
        rest = &rest[length + 12..];
        let (name, bytes) = named.split_at(4);
        match name {
            b"IHDR" => head = Some(bytes),
            b"PLTE" => list = Some(bytes),
            b"tRNS" => clear = Some(bytes),
            b"IDAT" => packed.extend(bytes),
            b"IEND" => break,
            // A capital letter says that nobody can read the picture without this part
            _ if name[0].is_ascii_uppercase() => return Err(wrong("it has a part that is not known")),
            _ => {}
        }
    }
    let Some(&[a, b, c, d, e, f, g, h, bits, kind, packing, filtering, interlaced]) = head else {
        return Err(wrong("it does not say how large it is"));
    };
    let (width, height) = (u32::from_be_bytes([a, b, c, d]) as usize, u32::from_be_bytes([e, f, g, h]) as usize);
    let parts = match (kind, bits) {
        (GREY, 1 | 2 | 4 | 8 | 16) | (LISTED, 1 | 2 | 4 | 8) => 1,
        (GREY_AND_COVER, 8 | 16) => 2,
        (COLOURS, 8 | 16) => 3,
        (COLOURS_AND_COVER, 8 | 16) => 4,
        _ => return Err(wrong("there is no such kind of colour with this many bits")),
    };
    if (packing, filtering) != (0, 0) || interlaced > 1 {
        return Err(wrong("it is packed, filtered or interlaced in a way that is not known"));
    }
    let count = size(width, height).ok_or_else(|| wrong("it has no dots or more than 2^28"))?;
    if count > most {
        return Err(wrong(&format!("it has {count} dots, more than the {most} that may be read")));
    }
    let colours = Colours::new(kind, bits, list, clear).map_err(wrong)?;

    // The whole picture at once, or in seven coarser and coarser grids. A grid that has no dot in the picture has no rows
    let grids: &[[usize; 4]] = if interlaced == 0 { &[[0, 0, 1, 1]] } else { &PASSES };
    let grids = grids.iter().map(|&[x, y, right, down]| {
        let across = width.saturating_sub(x).div_ceil(right);
        let rows = if across == 0 { 0 } else { height.saturating_sub(y).div_ceil(down) };
        // Each row begins on a whole byte
        let row = (across * parts * usize::from(bits)).div_ceil(8);
        ([x, y, right, down], rows, row)
    });
    let length = grids.clone().map(|(_, rows, row)| rows * (row + 1)).sum();
    // Two bytes before what is packed, and a checksum of four behind it
    let (packed, sum) = packed.split_last_chunk().ok_or_else(early)?;
    let mut data = deflate::unpack(packed.get(2..).ok_or_else(early)?, length).map_err(wrong)?;
    if checksum(&data) != u32::from_be_bytes(*sum) {
        return Err(wrong("the checksum of the dots is wrong"));
    }
    let mut dots = vec![[0; 4]; count];
    // A byte is guessed from the one a whole dot before it, or the one before where a dot is less than a byte
    let step = (parts * usize::from(bits)).div_ceil(8);
    let mut rest = data.as_mut_slice();
    for ([x, y, right, down], rows, row) in grids.filter(|&(_, rows, _)| rows > 0) {
        let (grid, after) = rest.split_at_mut(rows * (row + 1));
        rest = after;
        let mut above = vec![0; row];
        for (number, line) in grid.chunks_mut(row + 1).enumerate() {
            let Some((way, line)) = line.split_first_mut() else { continue };
            if *way >= WAYS {
                return Err(wrong("a row is written in a way that is not known"));
            }
            for i in 0..row {
                let [left, corner] = [&*line, &above[..]].map(|row| if i < step { 0 } else { row[i - step] });
                line[i] = line[i].wrapping_add(guess(*way, left, above[i], corner));
            }
            above.copy_from_slice(line);
            let start = (y + number * down) * width;
            for (i, dot) in dots[start..start + width].iter_mut().skip(x).step_by(right).enumerate() {
                *dot = colours.dot(line, i).ok_or_else(|| wrong("a dot has a colour that is not in the list"))?;
            }
        }
    }
    Ok(Picture { width, height, dots })
}

/// How the numbers of a row become colours.
struct Colours {
    kind: u8,
    bits: u8,
    /// For a list of colours: the colours, each with how much it covers.
    list: Vec<[u8; 4]>,
    /// For grey and colours: the one that lets through all of what is behind, as the file has it.
    clear: Option<[u16; 3]>,
}

impl Colours {
    /// From the head and the parts `PLTE` and `tRNS`. A list of colours beside other kinds is only a hint to programs
    /// that show few colours, and `tRNS` says nothing where each dot says how much it covers.
    fn new(kind: u8, bits: u8, list: Option<&[u8]>, clear: Option<&[u8]>) -> Result<Colours, &'static str> {
        let mut colours = Colours { kind, bits, list: Vec::new(), clear: None };
        if kind == LISTED {
            let list = list.ok_or("its list of colours is missing")?;
            let (three, rest) = list.as_chunks::<3>();
            if !rest.is_empty() || three.is_empty() || three.len() > 1 << bits {
                return Err("its list of colours has a wrong length");
            }
            colours.list = three.iter().map(|&[red, green, blue]| [red, green, blue, 255]).collect();
        }
        let Some(clear) = clear else { return Ok(colours) };
        let wrong = "its part about what is clear has a wrong length";
        let number = |two: &[u8; 2]| u16::from_be_bytes(*two);
        match (kind, clear.as_chunks::<2>()) {
            (GREY, ([grey], [])) => colours.clear = Some([number(grey); 3]),
            (COLOURS, ([red, green, blue], [])) => colours.clear = Some([red, green, blue].map(number)),
            (GREY | COLOURS, _) => return Err(wrong),
            (LISTED, _) => {
                if clear.len() > colours.list.len() {
                    return Err(wrong);
                }
                colours.list.iter_mut().zip(clear).for_each(|(colour, &cover)| colour[3] = cover);
            }
            _ => {}
        }
        Ok(colours)
    }

    /// The colour of the dot with this number in a row. `None` when it is not in the list.
    #[inline]
    fn dot(&self, row: &[u8], number: usize) -> Option<[u8; 4]> {
        // The number with this place among all numbers of the row, the first one in the highest bits of a byte
        let value = |place: usize| -> u16 {
            match self.bits {
                8 => u16::from(row[place]),
                16 => u16::from_be_bytes([row[2 * place], row[2 * place + 1]]),
                bits => {
                    let at = place * usize::from(bits);
                    u16::from(row[at / 8] >> (8 - usize::from(bits) - at % 8)) & ((1 << bits) - 1)
                }
            }
        };
        let eight = |value: u16| match self.bits {
            8 => value as u8,
            16 => ((u32::from(value) + 128) / 257) as u8,
            bits => (value * (255 / ((1 << bits) - 1))) as u8,
        };
        // The one colour that is clear is compared with all bits that the file has
        let cover = |colour: [u16; 3]| if self.clear == Some(colour) { 0 } else { 255 };
        Some(match self.kind {
            GREY => {
                let grey = value(number);
                let [shade, cover] = [eight(grey), cover([grey; 3])];
                [shade, shade, shade, cover]
            }
            LISTED => *self.list.get(usize::from(value(number)))?,
            GREY_AND_COVER => {
                let [shade, cover] = [0, 1].map(|part| eight(value(2 * number + part)));
                [shade, shade, shade, cover]
            }
            COLOURS => {
                let colour = [0, 1, 2].map(|part| value(3 * number + part));
                let [red, green, blue] = colour.map(eight);
                [red, green, blue, cover(colour)]
            }
            _ => [0, 1, 2, 3].map(|part| eight(value(4 * number + part))),
        })
    }
}

/// The number of dots, if a file can have them.
fn size(width: usize, height: usize) -> Option<usize> {
    width.checked_mul(height).filter(|count| (1..=MOST).contains(count))
}

/// A row as what is left of it after a guess from its neighbours, of which each dot has this many `parts`.
fn differences(way: u8, row: &[u8], above: &[u8], parts: usize) -> Vec<u8> {
    let left = [0; 4].into_iter().take(parts).chain(row.iter().copied());
    let corner = [0; 4].into_iter().take(parts).chain(above.iter().copied());
    let near = left.zip(above).zip(corner);
    row.iter()
        .zip(near)
        .map(|(byte, ((left, &above), corner))| byte.wrapping_sub(guess(way, left, above, corner)))
        .collect()
}

/// What a byte is likely to be, from the same part of the dot to its left, of the one above, and of the one left of that.
fn guess(way: u8, left: u8, above: u8, corner: u8) -> u8 {
    match way {
        0 => 0,
        1 => left,
        2 => above,
        3 => left.midpoint(above),
        _ => {
            let [a, b, c] = [left, above, corner].map(i16::from);
            let away = |near: i16| (a + b - c - near).abs();
            if away(a) <= away(b) && away(a) <= away(c) {
                left
            } else if away(b) <= away(c) {
                above
            } else {
                corner
            }
        }
    }
}

/// The checksum at the end of zlib's data (Adler-32).
fn checksum(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // So many bytes can be added up before the sums have to be made smaller again
    for piece in data.chunks(5552) {
        for &byte in piece {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}
