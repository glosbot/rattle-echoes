// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The whole way from the plan to the files, for the program and for any other that wants to make this car.

use crate::kit::Car;
use crate::trades::{TRADES, Trade, side_by_side};
use crate::{check, file};
use echoes_kernel::{Error, Result};
use std::path::Path;

type Done = std::result::Result<(), Box<dyn std::error::Error>>;

/// Builds trades side by side and puts them together to one car, in their order. An error names all trades that failed.
pub fn build(trades: &[Trade], say: &mut dyn FnMut(&str)) -> Result<Car> {
    let cars = side_by_side(trades, |_, _| Ok(())).map_err(Error::refused)?;
    say(&format!("{} trades are done", trades.len()));
    let mut whole = Car::default();
    cars.into_iter().for_each(|car| whole.join(car));
    say(&format!("they have {} parts", whole.parts.len()));
    Ok(whole)
}

/// Looks at the parts and writes `parts.txt`: what it found, behind it the notes about the STEP file, or that there is no
/// such file. Parts that share space, parts of several pieces and shapes that are wrong in the STEP file are an error, after
/// the file is written.
pub fn checked(folder: &Path, car: &Car, step: Option<&[file::StepNote]>, say: &mut dyn FnMut(&str)) -> Done {
    let found = check::check(car)?;
    let notes = step.unwrap_or_default();
    let wrong = notes.iter().filter(|note| note.wrong).count();
    let about = match step {
        Some(notes) => format!("{} notes about the STEP file, {wrong} of them faults", notes.len()),
        None => "STEP: NOT RUN".to_string(),
    };
    let mut text = format!("{}\n{about}\n", found.text);
    notes.iter().for_each(|note| text.push_str(&format!("{note}\n")));
    std::fs::write(folder.join("parts.txt"), &text)?;
    text.lines().take_while(|line| !line.is_empty()).for_each(&mut *say);
    say(&about);
    let (faults, scattered) = (found.shared.len(), found.scattered.len());
    if faults + scattered + wrong > 0 {
        let text = format!(
            "{faults} pairs of parts share space, {scattered} parts are not one piece, {}",
            if step.is_some() { format!("{wrong} shapes are wrong in the STEP file") } else { about }
        );
        return Err(text.into());
    }
    Ok(())
}

/// Makes the car and writes its files into a folder: `electric_suv.glb`, `electric_suv.step` and, as the last one,
/// `parts.txt` with what the check found. It says one line after every step, and fails when parts share space or when
/// some hang on nothing.
pub fn make(folder: &Path, say: &mut dyn FnMut(&str)) -> Done {
    std::fs::create_dir_all(folder)?;
    let car = build(&TRADES, say)?;
    std::fs::write(folder.join("electric_suv.glb"), file::scene(&car, &file::COARSE)?)?;
    say("electric_suv.glb is written");
    let (step, notes) = file::step(&car)?;
    std::fs::write(folder.join("electric_suv.step"), step)?;
    say("electric_suv.step is written");
    checked(folder, &car, Some(&notes), say)?;
    let hang = crate::held::loose(&car)?;
    hang.iter().for_each(|loose| say(&loose.to_string()));
    if hang.is_empty() {
        say("every part is held");
        return Ok(());
    }
    Err(format!("{} parts or groups of parts hang on nothing", hang.len()).into())
}
