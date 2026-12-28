// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Work that fails has to be heard: its error comes through with the name of the trade.

use echoes_kernel::{Error, Result};
use electric_suv::check::check;
use electric_suv::drawing::Axis;
use electric_suv::kit::{Car, Stage, tag};
use electric_suv::looks::Look;
use electric_suv::make::build;
use electric_suv::trades::{Trade, side_by_side};
use std::sync::Mutex;

fn plate(car: &mut Car) -> Result<()> {
    car.block(tag("plate", Look::Steel, Stage::Frame, 0), (0.0, 0.0, 0.0), (10.0, 10.0, 1.0))
}

/// Something is already built when it fails.
fn half(car: &mut Car) -> Result<()> {
    plate(car)?;
    Err(Error::argument("the bolt is too long"))
}

const FINE: Trade = Trade { name: "plates", build: plate, slow: false };
const FAILS: Trade = Trade { name: "bolts", build: half, slow: false };
const FAILS_TOO: Trade = Trade { name: "nuts", build: half, slow: false };

#[test]
fn a_trade_that_fails_stops_the_car() {
    let mut said = Vec::new();
    let error = build(&[FINE, FAILS, FAILS_TOO], &mut |line| said.push(line.to_string())).err();
    let error = error.map(|error| error.to_string()).unwrap_or_default();
    assert!(error.contains("bolts") && error.contains("the bolt is too long"), "{error:?}");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn trades_become_one_car() -> Result<()> {
    // The second one has the plate of the first one, its mirror image and a wedge that both sides have
    fn more(car: &mut Car) -> Result<()> {
        plate(car)?;
        car.both(|car| {
            let wedge = [(20.0, 20.0), (30.0, 20.0), (20.0, 24.0)];
            car.prism(tag("wedge", Look::Steel, Stage::Frame, 1), Axis::Z, &wedge, 1.0, 3.0)
        })
    }
    let more = Trade { name: "wedges", build: more, slow: false };
    let car = build(&[FINE, more, more], &mut |_| ())?;
    let bodies: Vec<usize> = car.parts.iter().map(|part| part.body).collect();
    assert_eq!(bodies, [0, 0, 1, 2, 0, 1, 2]);
    // All plates and wedges lie on two heights, and the plates touch at one place: shared surfaces are there once
    assert_eq!(car.shapes.surfaces.len(), build(&[FINE, more], &mut |_| ())?.shapes.surfaces.len());
    let found = check(&car)?;
    assert_eq!(found.shared.len(), 3 + 2, "{}", found.text);
    Ok(())
}

#[test]
fn a_preview_names_every_trade_that_failed() {
    let seen = Mutex::new(Vec::new());
    let answer = side_by_side(&[FAILS, FINE, FAILS_TOO], |trade, car| {
        seen.lock().map_err(|_| String::from("a thread stopped"))?.push((trade.name, car.parts.len()));
        Ok(())
    });
    let error = answer.err().unwrap_or_default();
    let lines: Vec<&str> = error.lines().collect();
    assert_eq!(lines.len(), 2, "{error}");
    assert!(lines[0].starts_with("bolts: ") && lines[1].starts_with("nuts: "), "{error}");
    assert!(lines.iter().all(|line| line.contains("the bolt is too long")), "{error}");
    // Nothing is written for a trade that failed
    assert_eq!(seen.into_inner().unwrap_or_default(), [("plates", 1)]);
}

#[test]
fn what_cannot_be_written_is_an_error_of_its_trade() {
    let answer = side_by_side(&[FINE], |_, _| Err(String::from("the disk is full")));
    assert_eq!(answer.err().as_deref(), Some("plates: the disk is full"));
}

#[test]
fn side_by_side_keeps_the_order() -> std::result::Result<(), String> {
    let cars = side_by_side(&[FINE; 12], |_, _| Ok(()))?;
    assert!(cars.len() == 12 && cars.iter().all(|car| car.parts.len() == 1));
    Ok(())
}
