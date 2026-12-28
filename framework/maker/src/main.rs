// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! See `lib.rs`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let ended = maker::start(&words);
    print!("{}", ended.printed);
    eprint!("{}", ended.errors);
    ExitCode::from(ended.code)
}
