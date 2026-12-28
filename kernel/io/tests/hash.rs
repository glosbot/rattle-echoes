// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SHA-256 against published hashes and against Python 3.11's hashlib.

use io::{Sha256, sha256};

/// The examples of the standard (FIPS 180-2, appendix B; the empty text from NIST's test vectors for SHA-256).
#[test]
fn the_examples_of_the_standard() {
    assert_eq!(sha256(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(
        sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(sha256(&[b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
}

/// Lengths at which the end just fits into the last block, or needs one more. From Python's hashlib.
#[test]
fn lengths_around_the_end_of_a_block() {
    let hashes = [
        (55, "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"),
        (56, "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"),
        (63, "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"),
        (64, "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
        (65, "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0"),
        (119, "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb"),
        (120, "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c"),
    ];
    for (length, hash) in hashes {
        assert_eq!(sha256(&vec![b'a'; length]), hash, "{length} times the letter a");
    }
}

#[test]
fn pieces_give_the_hash_of_the_whole() {
    let bytes: Vec<u8> = (0..200).collect();
    let whole = sha256(&bytes);
    for first in 0..=bytes.len() {
        for second in [first, (first + 1).min(200), (first + 64).min(200), 200] {
            let mut hash = Sha256::new();
            hash.update(&bytes[..first]);
            hash.update(&bytes[first..second]);
            hash.update(&bytes[second..]);
            assert_eq!(hash.hex(), whole, "cut at {first} and {second}");
        }
    }
}

#[test]
fn more_may_follow_after_a_digest() {
    let mut hash = Sha256::default();
    hash.update(b"ab");
    assert_eq!(hash.hex(), sha256(b"ab"));
    hash.update(b"c");
    // The first bytes of the hash of "abc", see above.
    assert_eq!(hash.digest()[..4], [0xba, 0x78, 0x16, 0xbf]);
}
