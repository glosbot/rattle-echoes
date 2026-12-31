// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Runs a table of wrong calls: each must give an error whose text holds the word.

use num::Result;

/// A call with a name and the word that its error must contain.
pub type Row = (&'static str, fn() -> Result<()>, &'static str);

pub fn run(rows: &[Row]) {
    for (name, call, word) in rows {
        match call() {
            Ok(()) => panic!("{name}: taken instead of refused"),
            Err(error) => assert!(error.text.contains(word), "{name}: {} (wanted '{word}')", error.text),
        }
    }
}
