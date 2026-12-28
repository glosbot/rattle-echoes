// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Builds the house and writes its files into the folder that is named behind the program.

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("the folder for the files is missing")?;
    house::make::make(Path::new(&folder), &mut |line| println!("{line}"))
}
