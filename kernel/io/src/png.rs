// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PNG pictures with 8 bits for each part of a colour: writing and reading.
//!
//! The format is that of the W3C's specification, third edition. What is written has no date and no name, so the same
//! picture gives the same bytes.

use crate::{Error, deflate, zip};

const START: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// The most dots that are read or written: 1 GB in memory.
const MOST: usize = 1 << 28;
/// How the parts of a colour are kept: red, green and blue, alone or with how much covers what is behind.
const COLOURS: u8 = 2;
const COLOURS_AND_COVER: u8 = 6;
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
    // The head of zlib (RFC 1950): deflate with a window of 32 kB, packed well
    let mut packed = vec![0x78, 0xda];
    packed.extend(deflate::pack(&data));
    packed.extend(checksum(&data).to_be_bytes());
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

/// The picture in a file. Refused are files with 16 bits or fewer than 8 for a part, with a list of colours, and
/// interlaced ones, with an error that says so.
///
/// A picture has 2^28 dots at most. That is 1 GB, and a file of 1 MB can hold it: [`read_up_to`] takes a lower limit.
pub fn read(data: &[u8]) -> Result<Picture, Error> {
    read_up_to(data, MOST)
}

/// The same with an error for a picture of more dots than `most`, before any memory is taken for them. A dot takes about
/// eight bytes while it is read.
pub fn read_up_to(data: &[u8], most: usize) -> Result<Picture, Error> {
    let wrong = |what: &str| Error::new("the PNG file", what);
    let early = || wrong("it ends too early");
    let mut rest = data.strip_prefix(&START).ok_or_else(|| wrong("it does not begin as one"))?;
    let (mut head, mut packed) = (None, Vec::new());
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
            b"IDAT" => packed.extend(bytes),
            b"IEND" => break,
            // A capital letter says that nobody can read the picture without this part
            _ if name[0].is_ascii_uppercase() && name != b"PLTE" => {
                return Err(wrong("it has a part that is not known"));
            }
            _ => {}
        }
    }
    let Some(&[a, b, c, d, e, f, g, h, bits, kind, _, _, interlaced]) = head else {
        return Err(wrong("it does not say how large it is"));
    };
    let (width, height) = (u32::from_be_bytes([a, b, c, d]) as usize, u32::from_be_bytes([e, f, g, h]) as usize);
    let parts = match (bits, kind, interlaced) {
        (8, 0, 0) => 1,
        (8, 4, 0) => 2,
        (8, COLOURS, 0) => 3,
        (8, COLOURS_AND_COVER, 0) => 4,
        (_, _, 0) => return Err(wrong("only 8 bits for each part of a colour are read, and no list of colours")),
        _ => return Err(wrong("it is interlaced, which is not read")),
    };
    let count = size(width, height).ok_or_else(|| wrong("it has no dots or more than 2^28"))?;
    if count > most {
        return Err(wrong(&format!("it has {count} dots, more than the {most} that may be read")));
    }
    let row = width * parts;
    // Two bytes before what is packed, and a checksum of four behind it
    let (packed, sum) = packed.split_last_chunk().ok_or_else(early)?;
    let mut data = deflate::unpack(packed.get(2..).ok_or_else(early)?, height * (row + 1)).map_err(wrong)?;
    if checksum(&data) != u32::from_be_bytes(*sum) {
        return Err(wrong("the checksum of the dots is wrong"));
    }
    let mut above = vec![0; row];
    let mut dots = Vec::with_capacity(width * height);
    for line in data.chunks_mut(row + 1) {
        let Some((way, line)) = line.split_first_mut() else { continue };
        if *way >= WAYS {
            return Err(wrong("a row is written in a way that is not known"));
        }
        for i in 0..row {
            let [left, corner] = [&*line, &above[..]].map(|row| if i < parts { 0 } else { row[i - parts] });
            line[i] = line[i].wrapping_add(guess(*way, left, above[i], corner));
        }
        above.copy_from_slice(line);
        dots.extend(line.chunks(parts).map(|dot| match *dot {
            [grey] => [grey, grey, grey, 255],
            [grey, cover] => [grey, grey, grey, cover],
            [red, green, blue] => [red, green, blue, 255],
            _ => [dot[0], dot[1], dot[2], dot[3]],
        }));
    }
    Ok(Picture { width, height, dots })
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
