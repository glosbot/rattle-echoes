// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! PNG pictures: four from Pillow 13.0.0 (`judge/make_pictures.py`), and what we write, read again.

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
    // The bits, the kind of colour, and whether it is interlaced
    for (at, value, why) in [
        (24, 16, "only 8 bits for each part of a colour are read, and no list of colours"),
        (25, 3, "only 8 bits for each part of a colour are read, and no list of colours"),
        (28, 1, "it is interlaced, which is not read"),
    ] {
        let mut file = from_pillow("grey");
        file[at] = value;
        let sum = checksum(&file[12..29]);
        file[29..33].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(read(&file).unwrap_err().to_string(), format!("the PNG file: {why}"));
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
