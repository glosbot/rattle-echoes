// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The colours in which the pictures show the materials.

use examples::Look;

/// Red, green and blue, as on a screen.
pub fn colour(look: Look) -> [u8; 3] {
    match look {
        Look::Steel => [0x9a, 0xa3, 0xad],
        Look::Aluminium => [0xd3, 0xd8, 0xde],
        Look::Brass => [0xd9, 0xb6, 0x5a],
        Look::Copper => [0xc9, 0x7b, 0x55],
        Look::Blue => [0x4f, 0x86, 0xc6],
        Look::Green => [0x5f, 0x9e, 0x6e],
        Look::Red => [0xc8, 0x4b, 0x46],
        Look::Yellow => [0xe8, 0xc5, 0x47],
        Look::White => [0xf0, 0xf0, 0xec],
        Look::Grey => [0x9b, 0x9b, 0x9b],
        Look::Black => [0x3c, 0x3f, 0x44],
        Look::Wood => [0xb5, 0x85, 0x55],
        Look::Clear => [0xbf, 0xdd, 0xe8],
        Look::Mark => [0xe0, 0x5a, 0x1e],
    }
}
