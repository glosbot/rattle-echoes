// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Builds the car and writes its files into the folder that is named behind the program. Names of trades behind the
//! folder build only those.

use electric_suv::held::loose;
use electric_suv::make::{build, checked, make};
use electric_suv::trades::{TRADES, Trade, side_by_side};
use electric_suv::{file, surfaces};
use std::path::Path;
use std::time::Instant;

type Done = Result<(), Box<dyn std::error::Error>>;

/// Words that are not names of trades: measure the painted surfaces, which alone builds all trades that have some; look
/// whether the parts of these trades share space; look which of them hang on nothing; write finer triangles.
const SURFACES: &str = "surfaces";
const CHECK: &str = "check";
const HELD: &str = "held";
const FINE: &str = "fine";

/// The trades that some words ask for: each word is a part of a name.
fn chosen(words: &[String]) -> Result<Vec<Trade>, String> {
    let mut wishes: Vec<&str> =
        words.iter().map(String::as_str).filter(|word| ![SURFACES, CHECK, HELD, FINE].contains(word)).collect();
    if wishes.is_empty() && words.iter().any(|word| word == SURFACES) {
        wishes = vec!["panels", "ends"];
    }
    if let Some(wish) = wishes.iter().find(|wish| !TRADES.iter().any(|trade| trade.name.contains(**wish))) {
        let names: Vec<&str> = TRADES.iter().map(|trade| trade.name).collect();
        return Err(format!("no trade has {wish:?} in its name; there are {}", names.join(", ")));
    }
    let wanted = TRADES.iter().filter(|trade| wishes.is_empty() || wishes.iter().any(|w| trade.name.contains(w)));
    Ok(wanted.copied().collect())
}

/// Builds some trades side by side, each with a scene of its own, for a look at them. A trade that fails has no file, and
/// all failures are the answer. Of the checks only the one of the painted surfaces is made, and only when it is asked for.
fn preview(folder: &Path, words: &[String]) -> Done {
    let has = |word: &str| words.iter().any(|one| one == word);
    let coarse = if has(FINE) { &file::FINE } else { &file::COARSE };
    let start = Instant::now();
    let cars = side_by_side(&chosen(words)?, |trade, car| {
        let scene = file::scene(car, coarse).map_err(|error| error.to_string())?;
        let file = folder.join(format!("{}.glb", trade.name.replace([' ', ':'], "_")));
        std::fs::write(file, scene).map_err(|error| error.to_string())?;
        println!("{}: {} parts, done at {:.1} s", trade.name, car.parts.len(), start.elapsed().as_secs_f64());
        Ok(())
    })?;
    if has(SURFACES) {
        let text = surfaces::report(&surfaces::measure(&cars.iter().collect::<Vec<_>>())?);
        std::fs::write(folder.join("surfaces.txt"), &text)?;
        print!("{text}");
    }
    Ok(())
}

fn main() -> Done {
    let folder = std::env::args().nth(1).ok_or("the folder for the files is missing")?;
    let words: Vec<String> = std::env::args().skip(2).collect();
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    let start = Instant::now();
    let mut say = |line: &str| println!("{:.1} s  {line}", start.elapsed().as_secs_f64());
    let has = |word: &str| words.iter().any(|one| one == word);
    if has(CHECK) || has(HELD) {
        let car = build(&chosen(&words)?, &mut say)?;
        let loose = if has(HELD) { loose(&car)? } else { Vec::new() };
        loose.iter().for_each(|loose| say(&loose.to_string()));
        if has(CHECK) {
            checked(folder, &car, None, &mut say)?;
        }
        if !loose.is_empty() {
            return Err(format!("{} parts or groups of parts hang on nothing that was built", loose.len()).into());
        }
        return Ok(());
    }
    if !words.is_empty() {
        return preview(folder, &words);
    }
    make(folder, &mut say)
}
