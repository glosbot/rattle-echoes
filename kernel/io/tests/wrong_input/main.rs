// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user can get wrong with the files: every answer is an error that says what is wrong, never a panic, an endless
//! call or a file that cannot be read back. Beside this, `damaged.rs` tries thousands of hurt files.

mod random;
mod readers;
mod writers;

/// A call that has to fail, with its name and a word that its error must contain.
pub type Row<'a> = (&'a str, Box<dyn Fn() -> Result<(), String> + 'a>, &'a str);

/// The answer of a call, as text when it is wrong.
pub fn said<T, E: std::fmt::Display>(result: Result<T, E>) -> Result<(), String> {
    result.map(|_| ()).map_err(|error| error.to_string())
}

/// Every row gives an error with its word.
pub fn table(rows: Vec<Row>) {
    let mut wrong = Vec::new();
    for (name, call, word) in rows {
        match call() {
            Ok(()) => wrong.push(format!("{name}: no error")),
            Err(error) if !error.contains(word) => wrong.push(format!("{name}: \"{error}\" without \"{word}\"")),
            Err(_) => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
