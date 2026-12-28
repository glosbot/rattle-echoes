// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! All of it in one call: the solids, the files and the check.

use crate::kit::House;
use crate::trades::TRADES;
use crate::{check, file};
use std::error::Error;
use std::path::Path;
use std::time::Instant;

/// Builds the house and writes `house.glb`, `house.step` and, when all else is done, `parts.txt` into this folder. After
/// each piece of the work `say` gets a line about it. An error also when two parts share space: `parts.txt` names them.
pub fn make(folder: &Path, say: &mut dyn FnMut(&str)) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let begin = Instant::now();
    let mut house = House::default();
    for (name, build) in TRADES {
        let start = Instant::now();
        build(&mut house)?;
        say(&format!("{name}: {} parts so far, {:.2} s", house.parts.len(), start.elapsed().as_secs_f64()));
    }
    say(&format!("all solids: {:.2} s", begin.elapsed().as_secs_f64()));
    std::fs::write(folder.join("house.glb"), file::scene(&house)?)?;
    say(&format!("house.glb: {:.2} s", begin.elapsed().as_secs_f64()));
    let (step, notes) = file::step(&house)?;
    std::fs::write(folder.join("house.step"), step)?;
    say(&format!("house.step: {:.2} s, {} notes", begin.elapsed().as_secs_f64(), notes.len()));
    for note in notes.iter().take(5) {
        say(&format!("  {note}"));
    }
    let found = check::check(&house)?;
    for line in found.text.lines().take_while(|line| !line.is_empty()) {
        say(line);
    }
    say(&format!("checked: {:.2} s, {} faults", begin.elapsed().as_secs_f64(), found.faults));
    std::fs::write(folder.join("parts.txt"), &found.text)?;
    if found.faults > 0 {
        return Err(format!("{} pairs of parts share space; parts.txt names them", found.faults).into());
    }
    Ok(())
}
