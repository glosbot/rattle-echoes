// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How long the questions about a whole body take. Run with `--release -- --ignored --nocapture`.

mod help;

use help::*;
use inspect::{Hull, Subject, Walls};
use num::{Result, Vec3};
use std::time::Instant;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A plate of 100 x 80 x 8 with 5 x 6 round bosses and holes and pockets: some two hundred faces.
fn part() -> Result<Made> {
    made(|s| {
        let plate = block(s, Vec3::ZERO, v(100.0, 80.0, 8.0))?;
        let mut tools = Vec::new();
        for i in 0..6 {
            for k in 0..5 {
                let (x, y) = (10.0 + 16.0 * i as f64, 8.0 + 16.0 * k as f64);
                tools.push(prism(s, &[circle([x, y], 3.0, false)], -1.0, 9.0)?);
                tools.push(block(s, v(x + 5.0, y - 3.0, 3.0), v(x + 9.0, y + 3.0, 9.0))?);
            }
        }
        let tools: Vec<&body::Body> = tools.iter().collect();
        without(s, &plate, &tools)
    })
}

fn timed<T>(name: &str, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let start = Instant::now();
    let found = work()?;
    eprintln!("TIME {name}: {:.3} s", start.elapsed().as_secs_f64());
    Ok(found)
}

#[test]
#[ignore = "a clock, not a check: about half a minute"]
fn whole_bodies() -> Result<()> {
    let part = timed("build", part)?;
    let subject = timed("subject", || part.subject())?;
    eprintln!("faces {} triangles {}", part.faces.faces.len(), part.body.mesh.triangles.len());
    for spacing in [2.0, 1.0] {
        let map = timed(&format!("map ball {spacing}"), || {
            subject.map(spacing, None, |spot| Ok(subject.wall(spot, Walls::Ball)?.map(|wall| wall.thickness)))
        })?;
        eprintln!("places {}", map.readings.len());
    }
    timed("map ray 1", || {
        subject.map(1.0, None, |spot| Ok(subject.wall(spot, Walls::Ray)?.map(|wall| wall.thickness)))
    })?;
    timed("seams", || subject.seams())?;
    timed("thinnest ball 1.5", || subject.thinnest(Walls::Ball, 1.5, Subject::TURN, 5, 3.0))?;
    timed("gaps ball 1.5", || subject.narrowest_gaps(Walls::Ball, 1.5, Subject::TURN, 5, 3.0))?;
    let hull = timed("hull of body", || subject.hull())?;
    timed("depth of 2000", || Ok(subject.spots(3.0, None)?.iter().map(|spot| hull.depth(spot.point)).count()))?;
    timed("is_seen all 2", || {
        let mut seen = 0;
        for spot in subject.spots(2.0, None)? {
            seen += usize::from(subject.is_seen(&spot, Vec3::Z)?);
        }
        Ok(seen)
    })?;
    timed("is_reached all 3", || {
        let mut seen = 0;
        for spot in subject.spots(3.0, None)? {
            seen += usize::from(subject.is_reached(&spot, Vec3::Z, 2.0)?);
        }
        Ok(seen)
    })?;
    let turn = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let ball: Vec<Vec3> = (0..60_000)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / 60_000.0;
            let r = (1.0 - z * z).sqrt();
            v(r * (turn * i as f64).cos(), r * (turn * i as f64).sin(), z) * 10.0
        })
        .collect();
    let hull = timed("hull 60000 on a ball", || Hull::of(&ball))?;
    timed("depth 1000 on big hull", || Ok((0..1000).map(|i| hull.depth(ball[i] * 0.5)).sum::<f64>()))?;
    Ok(())
}
