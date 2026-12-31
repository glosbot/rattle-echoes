// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Damages files at random places, the same ones every time.

use std::time::{Duration, Instant};

/// How many files each reader gets when nobody says more.
const FILES: u64 = 2000;
/// No file here takes a reader longer than this, not even in a debug build on a busy computer.
pub const LONGEST: Duration = Duration::from_secs(20);

/// Random numbers after Marsaglia (xorshift): the same for the same start.
pub struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() >> 11) as usize % count.max(1)
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Says which file it was when a reader panics.
struct Case(&'static str, u64);

impl Drop for Case {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("this was the damaged file {} of {}", self.1, self.0);
        }
    }
}

/// Damages the files in turn and hands them to `read`, which tells whether it was read. Some must be, and some not:
/// otherwise the damage tests nothing.
pub fn damage(
    name: &'static str,
    files: &[Vec<u8>],
    hurt: fn(&mut Random, &mut Vec<u8>),
    read: impl Fn(Vec<u8>) -> bool,
) {
    let count = std::env::var("DAMAGED_FILES").ok().and_then(|text| text.parse().ok()).unwrap_or(FILES);
    let mut whole = 0;
    for number in 0..count {
        let case = Case(name, number);
        let mut random = Random((number + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        (0..5).for_each(|_| _ = random.next());
        let mut data = files[number as usize % files.len()].clone();
        hurt(&mut random, &mut data);
        let start = Instant::now();
        whole += u64::from(read(data));
        assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
        drop(case);
    }
    println!("{name}: {whole} of {count} damaged files were read");
    assert!(whole > 0 && whole < count);
}

/// Where the numbers of a text begin and end.
fn numbers(data: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let start = at;
        let sign = usize::from(data[at] == b'-');
        if data.get(at + sign).is_some_and(u8::is_ascii_digit) {
            at += sign;
            while data.get(at).is_some_and(|c| c.is_ascii_digit() || b".E-+".contains(c)) {
                at += 1;
            }
            found.push((start, at));
        } else {
            at += 1;
        }
    }
    found
}

/// For texts: numbers change their places or become odd ones, pieces are missing, one record gets the text of another.
pub fn hurt_text(random: &mut Random, data: &mut Vec<u8>) {
    const ODD: [&str; 13] =
        ["0", "-1", "1.E300", "1.E-300", "1.E11", "-0.", "1", "2", "3", "1000000000", "0.5", "1.7E308", "99999999"];
    for _ in 0..1 + random.below(3) {
        let places = numbers(data);
        if places.is_empty() {
            return;
        }
        let (start, end) = random.one_of(&places);
        match random.below(8) {
            0..3 => {
                let (from, to) = random.one_of(&places);
                let other = data[from..to].to_vec();
                data.splice(start..end, other);
            }
            3 | 4 => _ = data.splice(start..end, random.one_of(&ODD).bytes()),
            5 => {
                let from = random.below(data.len());
                let to = (from + 1 + random.below(60)).min(data.len());
                data.drain(from..to);
            }
            6 => {
                let at = random.below(data.len());
                data[at] = random.next() as u8;
            }
            _ => {
                let records: Vec<usize> = (0..data.len()).filter(|&at| data[at] == b'=').collect();
                if records.len() > 1 {
                    let [one, other] = [random.one_of(&records), random.one_of(&records)];
                    let end = |start: usize| (start..data.len()).find(|&at| data[at] == b';').unwrap_or(data.len());
                    let (end, text) = (end(one), data[other..end(other)].to_vec());
                    data.splice(one..end, text);
                }
            }
        }
    }
}

/// For files of bytes: some change, some are copied from another place, and now and then the end is missing.
pub fn hurt_bytes(random: &mut Random, data: &mut Vec<u8>) {
    for _ in 0..1 + random.below(8) {
        let at = random.below(data.len());
        match random.below(6) {
            0 | 1 => data[at] = random.next() as u8,
            2 => data[at] ^= 1 << random.below(8),
            3 => {
                let number: u16 = random.one_of(&[0, 1, 0xffff, 0x7fff, 0x8000, 0xff]);
                data.iter_mut().skip(at).zip(number.to_be_bytes()).for_each(|(old, new)| *old = new);
            }
            4 => {
                let from = random.below(data.len());
                let piece: Vec<u8> = data[from..].iter().take(1 + random.below(16)).copied().collect();
                data.iter_mut().skip(at).zip(piece).for_each(|(old, new)| *old = new);
            }
            _ if random.below(20) == 0 => data.truncate(at.max(1)),
            _ => data[at] = random.one_of(&[0, 255, 127, 128]),
        }
    }
}
