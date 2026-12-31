// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PNG pictures: from Pillow (`judge/make_pictures.py`), put together here after the specification, and what we write,
//! read again.

use io::png::{Picture, read, read_up_to, write};
use io::zip::checksum;

const WIDTH: usize = 31;
const HEIGHT: usize = 40;

/// As in `judge/make_pictures.py`.
fn dot(x: usize, y: usize) -> [u8; 4] {
    if y >= 32 {
        return [0, 1, 2, 3].map(|part| ((x * x * 48271 + y * 977 + part * 131) % 251) as u8);
    }
    [x * 7 % 256, y * 9 % 256, (x * 5 + y * 3) % 256, 255 - (x + y) % 9 * 20].map(|part| part as u8)
}

fn picture(change: impl Fn([u8; 4]) -> [u8; 4]) -> Picture {
    let dots = (0..WIDTH * HEIGHT).map(|i| change(dot(i % WIDTH, i / WIDTH))).collect();
    Picture { width: WIDTH, height: HEIGHT, dots }
}

fn from_pillow(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}.png", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn reads_what_pillow_wrote() {
    assert!(read(&from_pillow("grey")).unwrap() == picture(|[a, _, _, _]| [a, a, a, 255]));
    assert!(read(&from_pillow("grey_cover")).unwrap() == picture(|[a, _, _, d]| [a, a, a, d]));
    assert!(read(&from_pillow("colours")).unwrap() == picture(|[a, b, c, _]| [a, b, c, 255]));
    assert!(read(&from_pillow("ways")).unwrap() == picture(|[a, b, c, _]| [a, b, c, 255]));
    assert!(read(&from_pillow("colours_cover")).unwrap() == picture(|dot| dot));
}

/// Few bits, a list of colours, 16 bits and Adam7 (`judge/make_pictures.py`); the dots are those of the pattern there.
#[test]
fn reads_the_other_kinds_of_pillow() {
    let all = |dot: fn(usize, usize) -> [u8; 4]| Picture {
        width: 11,
        height: 10,
        dots: (0..110).map(|i| dot(i % 11, i / 11)).collect(),
    };
    let bits = all(|x, y| {
        let shade = if (x * y + x) % 3 == 0 { 255 } else { 0 };
        [shade, shade, shade, 255]
    });
    assert_eq!(read(&from_pillow("bits")).unwrap(), bits);
    let list = all(|x, y| {
        let colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 8, 7], [200, 100, 50]];
        let number = (x + 2 * y) % 5;
        let [red, green, blue] = colours[number];
        [red, green, blue, [0, 128, 255, 255, 255][number]]
    });
    assert_eq!(read(&from_pillow("list")).unwrap(), list);
    let deep = all(|x, y| {
        let shade = (((x * 6007 + y * 257 * 3) % 65536 + 128) / 257) as u8;
        [shade, shade, shade, 255]
    });
    assert_eq!(read(&from_pillow("deep")).unwrap(), deep);
    let laced = all(|x, y| [(x * 23) as u8, (y * 25) as u8, ((x + y) * 12) as u8, 255]);
    assert_eq!(read(&from_pillow("laced")).unwrap(), laced);
}

/// The head byte by byte, as the specification has it: the length, the name, both sizes, 8 bits, the kind of colour.
#[test]
fn reads_what_it_writes() {
    for (picture, kind) in [(picture(|dot| dot), 6), (picture(|[a, b, c, _]| [a, b, c, 255]), 2)] {
        let file = write(&picture).unwrap();
        let head = [&b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x1f\0\0\0\x28\x08"[..], &[kind, 0, 0, 0]].concat();
        assert_eq!(&file[..29], head);
        assert!(file.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"));
        assert!(read(&file).unwrap() == picture);
        assert_eq!(file, write(&picture).unwrap());
    }
}

/// Pillow needs 1351 bytes for this one at its best, and we at most a quarter more.
#[test]
fn a_smooth_picture_gets_small() {
    let dots = (0..600 * 400).map(|i| [(i % 600 / 3) as u8, (i / 600 / 2) as u8, 90, 255]).collect();
    let file = write(&Picture { width: 600, height: 400, dots }).unwrap();
    assert!(file.len() < 1351 * 5 / 4, "{}", file.len());
}

#[test]
fn refuses_what_is_no_picture() {
    let refusal =
        |width, height, count| write(&Picture { width, height, dots: vec![[0; 4]; count] }).unwrap_err().to_string();
    assert_eq!(refusal(0, 5, 0), "the picture: it has no dots or more than 2^28");
    assert_eq!(refusal(1 << 20, 1 << 20, 0), "the picture: it has no dots or more than 2^28");
    assert_eq!(refusal(2, 2, 3), "the picture: its size does not fit its dots");
    assert_eq!(read(b"GIF89a").unwrap_err().to_string(), "the PNG file: it does not begin as one");
    // In the head: the bits, the kind of colour, the ways to pack and to filter, and whether it is interlaced
    let no_kind = "there is no such kind of colour with this many bits";
    let no_way = "it is packed, filtered or interlaced in a way that is not known";
    for (at, value, why) in [
        (24, 3, no_kind),
        (25, 5, no_kind),
        (25, 2 + 1, "its list of colours is missing"),
        (26, 1, no_way),
        (27, 1, no_way),
        (28, 2, no_way),
    ] {
        let mut file = from_pillow("grey");
        file[at] = value;
        let sum = checksum(&file[12..29]);
        file[29..33].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(read(&file).unwrap_err().to_string(), format!("the PNG file: {why}"));
    }
}

/// A file put together as the specification says, with the rows written in all five ways by turns.
struct Made {
    width: usize,
    height: usize,
    kind: u8,
    bits: u8,
    interlaced: bool,
    list: Vec<u8>,
    clear: Vec<u8>,
}

/// The head, the parts, the end.
fn chunks(parts: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (name, bytes) in parts {
        let named = [&name[..], bytes].concat();
        out.extend((bytes.len() as u32).to_be_bytes());
        out.extend(&named);
        out.extend(checksum(&named).to_be_bytes());
    }
    out
}

impl Made {
    fn new(width: usize, height: usize, kind: u8, bits: u8, interlaced: bool) -> Made {
        let list = if kind == 3 { (0..1usize << bits).flat_map(listed).collect() } else { Vec::new() };
        Made { width, height, kind, bits, interlaced, list, clear: Vec::new() }
    }

    fn parts(&self) -> usize {
        [1, 0, 3, 1, 2, 0, 4][usize::from(self.kind)]
    }

    /// The number in the file for one part of a dot.
    fn value(&self, x: usize, y: usize, part: usize) -> u16 {
        ((x * 40503 + y * 30011 + part * 12345 + x * y * 7 + 5) % (1 << self.bits)) as u16
    }

    /// The dots of one grid: from (x, y) on, every `right`-th column and every `down`-th row.
    fn rows(&self, [x, y, right, down]: [usize; 4], out: &mut Vec<u8>) {
        let across: Vec<usize> = (x..self.width).step_by(right).collect();
        if across.is_empty() {
            return;
        }
        let step = (self.parts() * usize::from(self.bits)).div_ceil(8);
        let mut above = Vec::new();
        for (number, y) in (y..self.height).step_by(down).enumerate() {
            // The numbers one after the other, the highest bits first
            let mut line = Vec::new();
            let mut used = 0;
            for &x in &across {
                for part in 0..self.parts() {
                    let value = self.value(x, y, part);
                    for bit in (0..self.bits).rev() {
                        if used % 8 == 0 {
                            line.push(0);
                        }
                        line[used / 8] |= ((value >> bit & 1) as u8) << (7 - used % 8);
                        used += 1;
                    }
                }
            }
            above.resize(line.len(), 0);
            let way = (number % 5) as u8;
            out.push(way);
            for i in 0..line.len() {
                let near = |row: &[u8]| if i < step { 0 } else { i32::from(row[i - step]) };
                let (left, up, corner) = (near(&line), i32::from(above[i]), near(&above));
                let away = |near: i32| (left + up - corner - near).abs();
                let guess = match way {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => (left + up) / 2,
                    _ if away(left) <= away(up) && away(left) <= away(corner) => left,
                    _ if away(up) <= away(corner) => up,
                    _ => corner,
                };
                out.push(line[i].wrapping_sub(guess as u8));
            }
            above = line;
        }
    }

    fn file(&self) -> Vec<u8> {
        let mut data = Vec::new();
        if self.interlaced {
            // Section 8.2: the seven passes of Adam7
            for grid in
                [[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]]
            {
                self.rows(grid, &mut data);
            }
        } else {
            self.rows([0, 0, 1, 1], &mut data);
        }
        let mut head = [(self.width as u32).to_be_bytes(), (self.height as u32).to_be_bytes()].concat();
        head.extend([self.bits, self.kind, 0, 0, u8::from(self.interlaced)]);
        let packed = io::png::zlib(&data);
        let mut parts: Vec<(&[u8; 4], &[u8])> = vec![(b"IHDR", &head)];
        if !self.list.is_empty() {
            parts.push((b"PLTE", &self.list));
        }
        if !self.clear.is_empty() {
            parts.push((b"tRNS", &self.clear));
        }
        parts.extend([(b"IDAT", &packed[..]), (b"IEND", &[])]);
        chunks(&parts)
    }

    /// What has to be read, from the numbers: a number of so many bits is a share of the largest one, times 255.
    fn dots(&self) -> Vec<[u8; 4]> {
        let most = f64::from((1u32 << self.bits) - 1);
        let eight = |value: u16| (f64::from(value) * 255.0 / most).round() as u8;
        let clear: Vec<u16> =
            self.clear.chunks(2).filter(|_| self.kind != 3).map(|two| u16::from_be_bytes([two[0], two[1]])).collect();
        let dot = |x: usize, y: usize| {
            let values: Vec<u16> = (0..self.parts()).map(|part| self.value(x, y, part)).collect();
            let cover = if values == clear { 0 } else { 255 };
            match (self.kind, &values[..]) {
                (0, &[grey]) => [eight(grey), eight(grey), eight(grey), cover],
                (3, &[number]) => {
                    let [red, green, blue] = listed(usize::from(number));
                    [red, green, blue, self.clear.get(usize::from(number)).copied().unwrap_or(255)]
                }
                (4, &[grey, cover]) => [eight(grey), eight(grey), eight(grey), eight(cover)],
                (2, &[red, green, blue]) => [eight(red), eight(green), eight(blue), cover],
                _ => [0, 1, 2, 3].map(|part| eight(values[part])),
            }
        };
        (0..self.width * self.height).map(|i| dot(i % self.width, i / self.width)).collect()
    }

    fn check(&self) {
        let read = read(&self.file()).unwrap();
        let name = (self.width, self.height, self.kind, self.bits, self.interlaced, self.clear.len());
        assert_eq!((read.width, read.height), (self.width, self.height));
        assert!(read.dots == self.dots(), "{name:?}");
    }
}

/// The colour with this number in the lists of the tests.
fn listed(number: usize) -> [u8; 3] {
    [number, 255 - number, number * 7 % 256].map(|part| part as u8)
}

/// Every pair of kind and bits of table 11.1 of the specification.
const KINDS: [(u8, &[u8]); 5] =
    [(0, &[1, 2, 4, 8, 16]), (2, &[8, 16]), (3, &[1, 2, 4, 8]), (4, &[8, 16]), (6, &[8, 16])];

#[test]
fn reads_every_kind_interlaced_and_not() {
    for (kind, depths) in KINDS {
        for &bits in depths {
            for interlaced in [false, true] {
                for (width, height) in [(1, 1), (3, 5), (9, 9), (2, 1), (1, 9), (33, 17)] {
                    let mut made = Made::new(width, height, kind, bits, interlaced);
                    made.check();
                    // The colour of one dot lets through all, or the first colours of the list are partly clear
                    let (x, y) = (width / 2, height / 2);
                    made.clear = match kind {
                        0 => made.value(x, y, 0).to_be_bytes().to_vec(),
                        2 => (0..3).flat_map(|part| made.value(x, y, part).to_be_bytes()).collect(),
                        3 => (0..(1usize << bits).div_ceil(2)).map(|i| (i * 90 % 256) as u8).collect(),
                        _ => continue,
                    };
                    made.check();
                }
            }
        }
    }
}

/// value/257 rounded: 128 is nearer to 0, 129 to 1, and the largest number stays the largest.
#[test]
fn sixteen_bits_are_rounded() {
    let numbers: [u16; 6] = [0, 128, 129, 385, 386, 65535];
    let line: Vec<u8> = [0].into_iter().chain(numbers.iter().flat_map(|number| number.to_be_bytes())).collect();
    let head = [0, 0, 0, 6, 0, 0, 0, 1, 16, 0, 0, 0, 0];
    let file = chunks(&[(b"IHDR", &head), (b"IDAT", &io::png::zlib(&line)), (b"IEND", &[])]);
    let shades: Vec<u8> = read(&file).unwrap().dots.iter().map(|dot| dot[0]).collect();
    assert_eq!(shades, [0, 0, 1, 1, 2, 255]);
}

#[test]
fn refuses_wrong_lists() {
    let refusal = |made: &Made| read(&made.file()).unwrap_err().to_string();
    let mut made = Made::new(9, 9, 3, 4, false);
    made.list.truncate(3);
    assert_eq!(refusal(&made), "the PNG file: a dot has a colour that is not in the list");
    for length in [4, 3 * 17] {
        made.list = vec![0; length];
        assert_eq!(refusal(&made), "the PNG file: its list of colours has a wrong length");
    }
    made.list = vec![0; 6];
    made.clear = vec![0; 3];
    assert_eq!(refusal(&made), "the PNG file: its part about what is clear has a wrong length");
    for (kind, length) in [(0, 6), (2, 2), (0, 1)] {
        let mut made = Made::new(2, 2, kind, 8, false);
        made.clear = vec![0; length];
        assert_eq!(refusal(&made), "the PNG file: its part about what is clear has a wrong length");
    }
}

/// A head that claims far more than the file holds: refused by its size, or else found short without taking the memory.
#[test]
fn enormous_sizes_are_refused() {
    let file = |width: u32, height: u32| {
        let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
        head.extend([16, 6, 0, 0, 1]);
        chunks(&[(b"IHDR", &head), (b"IDAT", &io::png::zlib(&[0; 100])), (b"IEND", &[])])
    };
    for (width, height) in [(u32::MAX, u32::MAX), (1 << 31, 1), (1 << 15, 1 << 14), (0, 3)] {
        let error = read(&file(width, height)).unwrap_err().to_string();
        assert_eq!(error, "the PNG file: it has no dots or more than 2^28", "{width} {height}");
    }
    for (width, height) in [(1 << 28, 1), (1, 1 << 28), (1 << 14, 1 << 14)] {
        let error = read(&file(width, height)).unwrap_err().to_string();
        assert_eq!(error, "the PNG file: less data than the file says", "{width} {height}");
    }
}

/// Small files of the kinds with lists and few bits, changed byte by byte behind their checksums: an answer, never a
/// panic.
#[test]
fn survives_changed_parts() {
    for (kind, bits) in [(3, 4), (0, 1), (2, 16)] {
        let mut made = Made::new(9, 9, kind, bits, true);
        made.clear = vec![0; if kind == 2 { 6 } else { 2 }];
        let whole = made.file();
        for at in 8..whole.len() {
            for value in [0, 1, 3, 16, 255] {
                let mut copy = whole.clone();
                copy[at] = value;
                let mut place = 8;
                while let Some(length) = copy.get(place..).and_then(|rest| rest.first_chunk()) {
                    let end = place + 8 + u32::from_be_bytes(*length) as usize;
                    let Some(sum) = copy.get(place + 4..end).map(checksum) else { break };
                    copy.iter_mut().skip(end).zip(sum.to_be_bytes()).for_each(|(old, new)| *old = new);
                    place = end + 4;
                }
                _ = read_up_to(&copy, 1 << 16);
            }
        }
    }
}

/// Cut or changed anywhere, it is an error: every byte is under a checksum.
#[test]
fn notices_damage() {
    let whole = from_pillow("colours_cover");
    for end in 0..whole.len() {
        assert!(read(&whole[..end]).is_err(), "cut at {end}");
    }
    let mut copy = whole.clone();
    for at in 0..whole.len() {
        copy[at] ^= 1;
        assert!(read(&copy).is_err(), "changed at {at}");
        copy[at] = whole[at];
    }
}

/// A file of 1 MB can hold a picture of 1 GB. A program that has less memory says how much a picture may have.
#[test]
fn a_program_can_set_a_lower_limit() {
    let file = from_pillow("colours_cover");
    let picture = read(&file).unwrap();
    let count = picture.dots.len();
    assert_eq!(read_up_to(&file, count).unwrap(), picture);
    let text = format!("the PNG file: it has {count} dots, more than the {} that may be read", count - 1);
    assert_eq!(read_up_to(&file, count - 1).unwrap_err().to_string(), text);
}

#[test]
fn zlib_streams_have_a_head_and_a_checksum() {
    // The Adler-32 of "Wikipedia" is 11E60398, and every head is divisible by 31 (RFC 1950)
    let packed = io::png::zlib(b"Wikipedia");
    assert_eq!(packed[..2], [0x78, 0xda]);
    assert_eq!(u16::from_be_bytes([packed[0], packed[1]]) % 31, 0);
    assert_eq!(packed[packed.len() - 4..], [0x11, 0xe6, 0x03, 0x98]);
}
