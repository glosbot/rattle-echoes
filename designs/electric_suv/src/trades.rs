// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The order of the work.

use crate::kit::Car;
use crate::{
    battery, boots, cabin, chassis, doors, drive, ends, ground, knuckle, panels, seats, shell, systems, top, trim,
    wheels,
};
use echoes_kernel::Result;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Some work.
#[derive(Clone, Copy, Debug)]
pub struct Trade {
    /// Its name.
    pub name: &'static str,
    /// What does it.
    pub build: fn(&mut Car) -> Result<()>,
    /// Whether it makes large curved skins or many soft bodies. That takes from ten seconds to minutes, so the quick test
    /// leaves it out.
    pub slow: bool,
}

const fn quick(name: &'static str, build: fn(&mut Car) -> Result<()>) -> Trade {
    Trade { name, build, slow: false }
}

const fn slow(name: &'static str, build: fn(&mut Car) -> Result<()>) -> Trade {
    Trade { name, build, slow: true }
}

/// All work, in the order of the assembly.
pub const TRADES: [Trade; 28] = [
    quick("battery tray", battery::tray),
    quick("battery cells", battery::fill),
    quick("battery lid", battery::close),
    quick("frame", drive::frame),
    quick("drive", drive::units),
    quick("suspension", chassis::suspension),
    slow("knuckles", knuckle::build),
    quick("steering", chassis::steering),
    quick("brakes", wheels::brakes),
    quick("wheels", wheels::wheels),
    quick("cooling", systems::cooling),
    quick("harness", systems::harness),
    quick("shell", shell::build),
    quick("wheel houses", shell::houses),
    quick("cabin", cabin::build),
    quick("boot", boots::build),
    slow("seats", seats::build),
    slow("doors", doors::build),
    slow("trim", trim::build),
    slow("panels: bonnet", panels::bonnet),
    slow("panels: wings", panels::wings),
    slow("panels: sides", panels::sides_of),
    slow("panels: glass and roof", top::above),
    slow("ends: lamps", ends::faces),
    slow("ends: front bumper", ends::bumper_ahead),
    slow("ends: rear bumper", ends::bumper_behind),
    slow("ends: tailgate", ends::back),
    quick("ground", ground::build),
];

/// So many trades are at work at once.
const AT_ONCE: usize = 5;

/// Builds trades side by side, each into a car of its own, and hands every finished one on, but none of a trade that
/// failed. The answer holds all cars in the order of the trades, or all errors, each with the name of its trade.
pub fn side_by_side(
    trades: &[Trade],
    seen: impl Fn(&Trade, &Car) -> std::result::Result<(), String> + Sync,
) -> std::result::Result<Vec<Car>, String> {
    let next = AtomicUsize::new(0);
    let answers = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(trades.len()) {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    let Some(trade) = trades.get(number) else { break };
                    let mut car = Car::default();
                    let built = (trade.build)(&mut car).map_err(|error| error.to_string());
                    let answer = built.and_then(|()| seen(trade, &car)).map(|()| car);
                    if let Ok(mut answers) = answers.lock() {
                        answers.push((number, answer.map_err(|error| format!("{}: {error}", trade.name))));
                    }
                }
            });
        }
    });
    let mut answers = answers.into_inner().map_err(|_| String::from("a trade stopped"))?;
    answers.sort_by_key(|(number, _)| *number);
    let (cars, faults): (Vec<_>, Vec<_>) = answers.into_iter().map(|(_, answer)| answer).partition(|one| one.is_ok());
    let faults: Vec<String> = faults.into_iter().filter_map(std::result::Result::err).collect();
    if faults.is_empty() { Ok(cars.into_iter().flatten().collect()) } else { Err(faults.join("\n")) }
}
