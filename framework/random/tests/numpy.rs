// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Compares `Pcg64` with what numpy has drawn from the same seeds. make_numpy.py writes the table.

use random::Pcg64;

/// The pieces of 32 bits of a hexadecimal number, the lowest first.
fn pieces(number: &str) -> Vec<u32> {
    let digits = number.as_bytes();
    digits.rchunks(8).map(|part| u32::from_str_radix(std::str::from_utf8(part).unwrap(), 16).unwrap()).collect()
}

#[test]
fn gives_the_numbers_of_numpy() {
    let table = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/numpy.txt")).unwrap();
    let (mut rows, mut draws) = (0, 0);
    for line in table.lines().filter(|line| !line.starts_with('#')) {
        let (seed, results) = line.split_once('|').unwrap();
        let mut row = Pcg64::from_pieces(&pieces(seed));
        let mut other = u64::from_str_radix(seed, 16).map_or_else(|_| row.clone(), Pcg64::new);
        for draw in results.split(';') {
            let floats: Vec<f64> =
                draw.split(' ').map(|word| f64::from_bits(u64::from_str_radix(word, 16).unwrap())).collect();
            let (mine, second, theirs) = match floats[..] {
                [theirs] => (row.random(), other.random(), theirs),
                [low, high, theirs] => (row.uniform(low, high), other.uniform(low, high), theirs),
                _ => panic!("no draw {draw}"),
            };
            assert_eq!([mine.to_bits(), second.to_bits()], [theirs.to_bits(); 2], "seed {seed}: {mine} for {theirs}");
            draws += 1;
        }
        rows += 1;
    }
    assert_eq!(rows, 500);
    assert!(draws > 2000, "{draws}");
}
