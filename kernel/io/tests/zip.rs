// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Zip archives: one from Python's zipfile (`judge/make_archives.py`), a stored one written down by hand, and damaged ones.

use io::zip::{Archive, File, checksum, write};

const MOST: usize = 1 << 24;

fn python() -> Vec<u8> {
    std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/python.zip")).unwrap()
}

fn text() -> Vec<u8> {
    let line = |i: usize| format!("<vertex x=\"{}\" y=\"{}\" z=\"0\"/>\n", i * i % 977, i % 13);
    (0..3000).map(line).collect::<String>().into_bytes()
}

fn noise(count: usize) -> Vec<u8> {
    let mut state = 1u64;
    let mut next = || {
        state = state * 48271 % 2147483647;
        state as u8
    };
    (0..count).map(|_| next()).collect()
}

/// As APPNOTE.TXT of PKWARE, version 6.3, sections 4.3.7, 4.3.12 and 4.3.16 lay the fields out.
#[test]
fn a_stored_archive_byte_by_byte() {
    // Version 2.0, names in UTF-8, no compression, midnight, 1 January 1980, checksum, both sizes, length of the name
    #[rustfmt::skip]
    let facts = [20, 0, 0, 8, 0, 0, 0, 0, 33, 0, 0xac, 0x2a, 0x93, 0xd8, 2, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0];
    let wanted = [
        &b"PK\x03\x04"[..],
        &facts,
        b"a.txthi",
        b"PK\x01\x02\x14\x00",
        &facts,
        // No comment, first disk, no attributes, begins at 0
        &[0; 14],
        b"a.txt",
        // One file on one disk, a list of 51 bytes that begins at 37, no comment
        b"PK\x05\x06\0\0\0\0\x01\0\x01\0\x33\0\0\0\x25\0\0\0\0\0",
    ];
    assert_eq!(write(&[File { name: "a.txt", data: b"hi", compressed: false }]).unwrap(), wanted.concat());
}

#[test]
fn reads_what_zlib_packed() {
    let data = python();
    let archive = Archive::open(&data).unwrap();
    assert_eq!(archive.names().collect::<Vec<_>>(), ["3D/3dmodel.model", "Gehäuse Ω.txt", "leer", "noise"]);
    assert!(archive.read("3D/3dmodel.model", MOST).unwrap() == text());
    assert!(archive.read("noise", MOST).unwrap() == noise(5000));
    assert_eq!(archive.read("leer", MOST).unwrap(), b"");
    assert_eq!(archive.read("Gehäuse Ω.txt", MOST).unwrap(), b"a");
    let error = archive.read("noise", 4999).unwrap_err().to_string();
    assert_eq!(error, "noise: this file has 5000 bytes, more than the 4999 allowed");
    assert_eq!(archive.read("x", MOST).unwrap_err().to_string(), "x: the archive has no such file");
}

#[test]
fn unpacks_what_it_packs() {
    let mut cases = vec![
        Vec::new(),
        vec![7],
        vec![0; 200_000],
        text(),
        noise(200_000),
        (0..=255).collect(),
        b"abcabcabcabcabc".to_vec(),
    ];
    // Symbols of very different frequency need codes longer than allowed at first
    cases.push((0..30u32).flat_map(|i| vec![i as u8; 1 << (i / 2)]).collect());
    cases.push([noise(40_000), noise(40_000), text(), vec![1; 300]].concat());
    let files: Vec<(String, &Vec<u8>)> = cases.iter().enumerate().map(|(i, data)| (i.to_string(), data)).collect();
    let made =
        write(&files.iter().map(|(name, data)| File { name, data, compressed: true }).collect::<Vec<_>>()).unwrap();
    let archive = Archive::open(&made).unwrap();
    for (name, data) in &files {
        assert!(archive.read(name, MOST).unwrap() == **data, "{name}");
    }
    // zlib needs 8870 bytes for this text at its best
    let text = text();
    let packed = write(&[File { name: "t", data: &text, compressed: true }]).unwrap().len();
    assert!(packed < 9_500, "{packed}");
}

#[test]
fn checksum_as_in_the_standard() {
    assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
}

#[test]
fn survives_damage() {
    let whole = python();
    let everything = |data: &[u8]| -> bool {
        let Ok(archive) = Archive::open(data) else {
            return false;
        };
        archive.names().filter(|name| archive.read(name, MOST).is_ok()).count() == 4
    };
    assert!(everything(&whole));
    // The list of files at the end byte by byte, the rest here and there
    let places = || (0..whole.len()).filter(|at| at % 23 == 0 || at + 300 > whole.len());
    for end in places() {
        assert!(!everything(&whole[..end]), "cut at {end}");
    }
    let mut copy = whole.clone();
    for at in places() {
        for bit in [1, 128] {
            copy[at] ^= bit;
            everything(&copy);
            copy[at] = whole[at];
        }
    }
}

#[test]
fn a_name_stays_in_its_folder_and_is_there_once() {
    let written = |names: &[&str]| {
        let files: Vec<File> = names.iter().map(|name| File { name, data: b"abc", compressed: true }).collect();
        write(&files)
    };
    for name in ["", "/etc/x", "../x", "a/../../x", "a/..", "C:\\x", "C:/x", "a\\b"] {
        let error = written(&["a.txt", name]).unwrap_err().to_string();
        assert!(error.ends_with("a name in an archive is not empty and does not lead out of its folder"), "{error}");
    }
    assert_eq!(written(&["a", "b", "a"]).unwrap_err().to_string(), "a: this name is there twice");
    assert!(Archive::open(&written(&["a/b..c", "...", "[Content_Types].xml"]).unwrap()).is_ok());
}
