// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies of a body in rows, around an axis and behind a mirror. The faces of a copy have its number in their name, `#4:2(…)`.

use super::bodies::combined;
use super::places::{axis_of, axis_settings, plane_of, plane_settings, with_all};
use crate::{Kind, Named, Operation, Setting, Use, Work};
use feature::{circle, mirror};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

pub(super) fn all() -> Vec<Operation> {
    let copies = |key, about, make: fn(&mut Work) -> Result<()>| {
        Operation::new(key, about, make)
            .with(Setting::new("body", "Body", Kind::Body(Use::Change)))
            .with(Setting::choice("how", "The copies are", &["one body with it", "bodies of their own"]))
    };
    let count = |name| Setting::count("count", name, 2).between(1.0, 10_000.0);
    vec![
        copies("row", "Copies in a row, or in several.", row)
            .with(count("How many, with the first one"))
            .with(Setting::length("x", "From one to the next along x", 0.0))
            .with(Setting::length("y", "From one to the next along y", 0.0))
            .with(Setting::length("z", "From one to the next along z", 0.0))
            .with(Setting::count("rows", "How many rows", 1).between(1.0, 10_000.0))
            .with(Setting::length("row x", "From one row to the next along x", 0.0))
            .with(Setting::length("row y", "From one row to the next along y", 0.0))
            .with(Setting::length("row z", "From one row to the next along z", 0.0)),
        with_all(
            copies("circle of copies", "Copies around an axis.", around)
                .with(count("How many, with the first one"))
                .with(Setting::angle("angle", "The whole angle", 360.0).between(-360.0, 360.0)),
            axis_settings(),
        ),
        with_all(copies("mirror", "A copy behind a plane.", mirrored), plane_settings()),
    ]
}

fn row(work: &mut Work) -> Result<()> {
    let step = |keys: [&str; 3]| -> Result<Vec3> {
        Ok(Vec3::new(work.number(keys[0])?, work.number(keys[1])?, work.number(keys[2])?))
    };
    let (along, across) = (step(["x", "y", "z"])?, step(["row x", "row y", "row z"])?);
    let (count, rows) = (work.count("count")?, work.count("rows")?);
    if count > 1 && along == Vec3::ZERO || rows > 1 && across == Vec3::ZERO {
        return Err(Error::refused("the copies lie in each other: the step from one to the next is 0"));
    }
    let mut places = Vec::new();
    for j in 0..rows {
        for i in 0..count {
            // The number of a copy stays when a row gets longer
            let name = if rows == 1 { format!("{}", i + 1) } else { format!("{}/{}", i + 1, j + 1) };
            places.push((name, Matrix { origin: along * f64::from(i) + across * f64::from(j), ..Matrix::IDENTITY }));
        }
    }
    copied(work, places)
}

fn around(work: &mut Work) -> Result<()> {
    let (count, angle) = (work.count("count")?, work.number("angle")?);
    let total = if angle.abs() > TAU - 1e-9 { TAU * angle.signum() } else { angle };
    let all = circle(&axis_of(work)?, count, total, false)?;
    copied(work, (1..).zip(all).map(|(i, matrix): (u32, _)| (i.to_string(), matrix)).collect())
}

fn mirrored(work: &mut Work) -> Result<()> {
    let matrix = mirror(&plane_of(work)?)?;
    copied(work, vec![("1".into(), Matrix::IDENTITY), ("2".into(), matrix)])
}

/// The first place is that of the body itself.
fn copied(work: &mut Work, places: Vec<(String, Matrix)>) -> Result<()> {
    let (name, body) = work.body("body")?;
    let mut copies: Vec<(String, Named)> = Vec::new();
    for (copy, matrix) in places.into_iter().skip(1) {
        let made = work.copy(&body, &matrix, &copy)?;
        copies.push((copy, made));
    }
    if work.text("how")? == "bodies of their own" {
        work.put(&name, (*body).clone())?;
        return copies.into_iter().try_for_each(|(copy, made)| work.put(&format!("{name} {copy}"), made));
    }
    if copies.is_empty() {
        return work.put(&name, (*body).clone());
    }
    let made = combined(work, "join", &body, &copies.iter().map(|(_, copy)| copy).collect::<Vec<_>>())?;
    work.put(&name, made)
}
