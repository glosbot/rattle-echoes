// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Streams written down by hand after RFC 1951: each way that unpacking can refuse one.

use super::{pack, unpack, unpack64};

/// Writes a stream bit by bit.
#[derive(Default)]
struct Stream {
    bytes: Vec<u8>,
    count: usize,
}

impl Stream {
    /// A number, its lowest bit first, as everything but codes is written.
    fn number(mut self, value: u32, bits: u32) -> Stream {
        for i in 0..bits {
            if self.count.is_multiple_of(8) {
                self.bytes.push(0);
            }
            self.bytes[self.count / 8] |= ((value >> i & 1) as u8) << (self.count % 8);
            self.count += 1;
        }
        self
    }

    /// A code, written as the standard prints it: its highest bit first.
    fn code(mut self, code: u32, bits: u32) -> Stream {
        for i in (0..bits).rev() {
            self = self.number(code >> i & 1, 1);
        }
        self
    }

    /// The head of the last block, of the kind 0, 1 or 2.
    fn last(self, kind: u32) -> Stream {
        self.number(1, 1).number(kind, 2)
    }

    /// The head of a block with codes of its own: the lengths of the codes for lengths, in the order of the standard,
    /// for so many symbols and distances.
    fn codes(self, symbols: u32, distances: u32, lengths: &[u32]) -> Stream {
        let head = self.last(2).number(symbols - 257, 5).number(distances - 1, 5).number(lengths.len() as u32 - 4, 4);
        lengths.iter().fold(head, |stream, &length| stream.number(length, 3))
    }
}

fn error(stream: Stream) -> &'static str {
    unpack(&stream.bytes, 10).unwrap_err()
}

/// The fixed codes of section 3.2.6: 'a' is 0x30 + 97 in 8 bits, the length 3 (257) is 1 in 7 bits, the end is 0.
#[test]
fn a_block_with_the_fixed_codes() {
    let stream = Stream::default().last(1).code(0x30 + 97, 8).code(1, 7).code(0, 5).code(0, 7);
    assert_eq!(unpack(&stream.bytes, 4).unwrap(), b"aaaa");
    assert_eq!(unpack(&stream.bytes, 3).unwrap_err(), "more data than the file says");
    assert_eq!(unpack(&stream.bytes, 5).unwrap_err(), "less data than the file says");
    // A claim of almost every byte there is takes no memory
    assert_eq!(unpack(&stream.bytes, usize::MAX).unwrap_err(), "less data than the file says");
    assert_eq!(unpack(&stream.bytes[..2], 4).unwrap_err(), "the data end too early");
}

#[test]
fn what_the_fixed_codes_can_not_mean() {
    let begin = || Stream::default().last(1).code(0x30, 8);
    // 286 is the seventh of the codes of 8 bits from 11000000 on
    assert_eq!(error(begin().code(0b1100_0110, 8)), "a length that does not exist");
    assert_eq!(error(begin().code(1, 7).code(30, 5)), "a distance that does not exist");
    assert_eq!(error(begin().code(1, 7).code(1, 5)), "a repeat from before the beginning");
}

#[test]
fn blocks_as_they_are() {
    assert_eq!(unpack(&[1, 2, 0, 0xfd, 0xff, b'h', b'i'], 2).unwrap(), b"hi");
    assert_eq!(unpack(&[1, 2, 0, 0, 0, b'h', b'i'], 2).unwrap_err(), "a block with a wrong length");
    assert_eq!(unpack(&[1, 2, 0, 0xfd, 0xff, b'h'], 2).unwrap_err(), "the data end too early");
    assert_eq!(unpack(&[1, 2, 0, 0xfd, 0xff, b'h', b'i'], 1).unwrap_err(), "more data than the file says");
    assert_eq!(unpack(&[7], 1).unwrap_err(), "a block of an unknown kind");
    assert_eq!(unpack(&[], 1).unwrap_err(), "the data end too early");
}

#[test]
fn codes_that_a_block_brings() {
    // The order of the lengths is 16, 17, 18, 0, ...: with 1 bit for 17 and 18 there is no room for a third code
    assert_eq!(error(Stream::default().codes(257, 1, &[0, 1, 1, 1])), "more codes than there can be");
    assert_eq!(error(Stream::default().codes(257, 1, &[0, 2, 2, 2])), "codes that lead nowhere");
    assert_eq!(error(Stream::default().codes(288, 1, &[0; 4])), "too many codes");
    assert_eq!(error(Stream::default().codes(257, 31, &[0; 4])), "too many codes");
    // 16 and 18 in one bit each, and 16 first
    let stream = Stream::default().codes(257, 1, &[1, 0, 1, 0]).code(0, 1).number(0, 2);
    assert_eq!(error(stream), "a repeat without a beginning");
    // 276 zeros for 258 places
    let stream = Stream::default().codes(257, 1, &[1, 0, 1, 0]).code(1, 1).number(127, 7).code(1, 1).number(127, 7);
    assert_eq!(error(stream), "wrong lengths of codes");
}

/// Only the end has a code, of one bit, and there are no distances: the other bit means nothing.
#[test]
fn a_single_code_leaves_the_others_unused() {
    let begin = || {
        // 18 in one bit, 0 and 1 in two: 138 and 118 zeros, then 1 for the end and 0 for the only distance
        let lengths = [0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
        let head = Stream::default().codes(257, 1, &lengths);
        head.code(0, 1).number(127, 7).code(0, 1).number(107, 7).code(0b11, 2).code(0b10, 2)
    };
    assert_eq!(unpack(&begin().code(0, 1).bytes, 0).unwrap(), b"");
    assert_eq!(error(begin().code(1, 1).number(0, 24)), "a code that does not exist");
    assert_eq!(error(begin().code(1, 1)), "the data end too early");
}

fn noise(count: usize) -> Vec<u8> {
    let mut state = 1u64;
    let mut next = || {
        state = state * 48271 % 2147483647;
        (state >> 8) as u8
    };
    (0..count).map(|_| next()).collect()
}

/// Every length around the ends of the pieces that are compared at once, and a repeat as far back as there can be one.
#[test]
fn packs_what_it_unpacks() {
    let text = b"abcabcabd".repeat(40);
    for length in 0..text.len() {
        let data = &text[..length];
        assert_eq!(unpack(&pack(data), length).unwrap(), data);
    }
    for distance in [32767, 32768, 32769] {
        let piece = noise(300);
        let mut data = piece.clone();
        data.extend(noise(distance - 300).iter().map(|byte| byte ^ 0x55));
        data.extend(&piece);
        let packed = pack(&data);
        assert_eq!(unpack(&packed, data.len()).unwrap(), data, "{distance}");
        assert_eq!(packed, pack(&data));
        // Noise does not get smaller, so only the second piece can: by nearly all of it where it can be reached
        assert_eq!(packed.len() < data.len() - 200, distance <= 32768, "{distance}: {}", packed.len());
    }
}

/// Deflate64 as APPNOTE.TXT has it, with the fixed codes: 285 is 3 and 16 more bits, the distances 30 and 31 begin at
/// 32769 and 49153 with 14 more bits. Only the order of the bits is that of RFC 1951.
#[test]
fn far_and_long_repeats() {
    let old = noise(65535);
    // A block as it is, not the last one, and then one with the fixed codes
    let mut start = vec![0, 0xff, 0xff, 0, 0];
    start.extend(&old);
    let repeats: [(u32, u32, usize); 4] = [(30, 0, 32769), (30, 16383, 49152), (31, 0, 49153), (31, 16383, 65536)];
    let mut stream = Stream::default().last(1).code(0x30 + 97, 8);
    let mut wanted = old.clone();
    wanted.push(b'a');
    for (code, more, distance) in repeats {
        // A length of 1000 and one of 3, the shortest that 285 can say
        for length in [1000, 3] {
            stream = stream.code(0b1100_0101, 8).number(length - 3, 16).code(code, 5).number(more, 14);
            (0..length).for_each(|_| wanted.push(wanted[wanted.len() - distance]));
        }
    }
    // The longest: 65538 bytes from one back
    stream = stream.code(0b1100_0101, 8).number(65535, 16).code(0, 5).code(0, 7);
    wanted.extend(vec![wanted[wanted.len() - 1]; 65538]);
    let data = [start, stream.bytes].concat();
    assert!(unpack64(&data, wanted.len()).unwrap() == wanted);
    assert_eq!(unpack64(&data, wanted.len() - 1).unwrap_err(), "more data than the file says");
    assert_eq!(unpack64(&data[..data.len() - 2], wanted.len()).unwrap_err(), "the data end too early");
    // Deflate means 258 by the same code and nothing by the two distances
    assert!(unpack(&data, wanted.len()).is_err());
    // 32 codes of distances are too many for deflate only
    assert_eq!(
        unpack64(&Stream::default().codes(257, 32, &[0, 2, 2, 2]).bytes, 1).unwrap_err(),
        "codes that lead nowhere"
    );
    assert_eq!(unpack(&Stream::default().codes(257, 32, &[0, 2, 2, 2]).bytes, 1).unwrap_err(), "too many codes");
}
