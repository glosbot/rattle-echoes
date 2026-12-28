// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Compares every function with what CPython has drawn from the same seeds. make.py writes the table.

use std::path::PathBuf;

use random::Random;

/// The pieces of 32 bits of a hexadecimal number without its sign, the lowest first.
fn pieces(number: &str) -> Vec<u32> {
    let digits = number.trim_start_matches('-').as_bytes();
    digits.rchunks(8).map(|part| u32::from_str_radix(std::str::from_utf8(part).unwrap(), 16).unwrap()).collect()
}

fn hexadecimal(pieces: &[u32]) -> String {
    let text: String = pieces.iter().rev().map(|piece| format!("{piece:08x}")).collect();
    let text = text.trim_start_matches('0');
    String::from(if text.is_empty() { "0" } else { text })
}

fn listed(numbers: &[u64]) -> String {
    numbers.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
}

fn drawn(random: &mut Random, draw: &str) -> String {
    let words: Vec<&str> = draw.split(' ').collect();
    let whole = |place: usize| words[place].parse::<u64>().unwrap();
    let float = |place: usize| f64::from_bits(u64::from_str_radix(words[place], 16).unwrap());
    match words[0] {
        "random" => format!("{:016x}", random.random().to_bits()),
        "skip" => {
            for _ in 0..whole(1) {
                random.random();
            }
            String::new()
        }
        "uniform" => format!("{:016x}", random.uniform(float(1), float(2)).to_bits()),
        "bits" => hexadecimal(&random.bits(whole(1) as usize)),
        "below" => random.below(whole(1)).unwrap().to_string(),
        "below_pieces" => hexadecimal(&random.below_pieces(&pieces(words[1])).unwrap()),
        "whole" => random.whole(words[1].parse().unwrap(), words[2].parse().unwrap()).unwrap().to_string(),
        "choice" => random.choice(&(0..whole(1)).collect::<Vec<u64>>()).unwrap().to_string(),
        "shuffle" => {
            let mut items: Vec<u64> = (0..whole(1)).collect();
            random.shuffle(&mut items);
            listed(&items)
        }
        "sample" => listed(&random.sample(whole(1), whole(2) as usize).unwrap()),
        what => panic!("no draw {what}"),
    }
}

#[test]
fn gives_the_numbers_of_cpython() {
    let table = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cpython.txt");
    let table = std::fs::read_to_string(table).unwrap();
    let (mut rows, mut draws, mut differences) = (0, 0, 0);
    for line in table.lines().filter(|line| !line.starts_with('#')) {
        let parts: Vec<&str> = line.split('|').collect();
        let mut random = Random::from_pieces(&pieces(parts[0]));
        // A seed that fits is given as a number too, with its sign
        let mut other = i64::from_str_radix(parts[0], 16).map(Random::new).unwrap_or_else(|_| random.clone());
        rows += 1;
        for (draw, expected) in parts[1].split(';').zip(parts[2].split(';')) {
            draws += 1;
            let ours = [drawn(&mut random, draw), drawn(&mut other, draw)];
            if ours != [expected, expected] {
                differences += 1;
                println!("seed {}, {draw}\n  CPython {expected}\n  here    {ours:?}", parts[0]);
            }
        }
    }
    println!("{rows} rows, {draws} draws, {differences} differences");
    assert!(rows > 0 && differences == 0);
}

#[test]
fn nothing_to_draw_from() {
    let mut random = Random::new(7);
    let first = random.clone().random();
    assert_eq!(random.below(0), None);
    assert_eq!(random.below_pieces(&[0, 0]), None);
    assert_eq!(random.whole(2, 1), None);
    assert_eq!(random.choice::<u8>(&[]), None);
    assert_eq!(random.sample(2, 3), None);
    assert_eq!(random.sample(0, 0), Some(vec![]));
    random.shuffle::<u8>(&mut []);
    assert_eq!(random.random(), first, "none of these draws anything");
}
