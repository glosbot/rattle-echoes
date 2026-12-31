// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `mould`: slopes, undercuts, where the halves part, shrinkage.

use crate::fix::{Fix, NAN, PLACES, Table, either};
use body::Body;
use feature::{End, cone, cuboid};
use feature::{Halves, allow_shrinkage, parting, parting_surface, slopes, split_mould, split_silhouette, undercuts};
use geom::Frame;
use num::{Error, Result, Vec3};

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

fn pulls() -> [Vec3; 7] {
    [
        Vec3::Z,
        Vec3::ZERO,
        Vec3::Z * NAN,
        Vec3::Z * f64::INFINITY,
        Vec3::Z * 1e300,
        Vec3::Z * 1e-300,
        Vec3::new(1.0, 1.0, 1.0),
    ]
}

/// A part, the block around it, and both halves of its mould.
fn mould(f: &mut Fix, pull: Vec3, behind: bool, block_size: f64) -> Result<()> {
    let parts = body::topology(&f.shapes, &f.bar)?;
    let found = parting(&mut f.shapes, &f.bar, &parts, pull, behind)?;
    let size = Vec3::new(block_size, block_size, block_size * 2.0);
    let block = cuboid(&mut f.shapes, &Frame::WORLD, size)?;
    let sheet = parting_surface(&mut f.shapes, &found, &block);
    either(f, sheet, one)?;
    let halves = split_mould(&mut f.shapes, &found, &block, None);
    either(f, halves, |h: &Halves| vec![&h.front, &h.back])
}

#[test]
fn moulds() {
    let mut table = Table(Vec::new());
    table.add("ordinary", "?", |f| mould(f, Vec3::Z, false, 30.0));
    for pull in pulls() {
        let name = format!("{:e} {:e} {:e}", pull.x, pull.y, pull.z);
        let word = if pull == Vec3::ZERO || !pull.z.is_finite() { "pull" } else { "?" };
        table.add(format!("slopes {name}"), word, move |f| {
            let list = slopes(&f.shapes, &f.block, &f.parts, pull)?;
            let ok = list.iter().all(|s| s.least.is_finite() && s.most.is_finite());
            if ok { Ok(()) } else { Err(Error::broken("a slope that is no number")) }
        });
        table.add(format!("undercuts {name}"), word, move |f| undercuts(&f.shapes, &f.block, &f.parts, pull).map(drop));
        table.add(format!("parting {name}"), word, move |f| {
            parting(&mut f.shapes, &f.block, &f.parts, pull, false).map(drop)
        });
        let along = if word == "?" { "?" } else { "direction" };
        table.add(format!("silhouette {name}"), along, move |f| {
            let parts = body::topology(&f.shapes, &f.bar)?;
            let body = split_silhouette(&mut f.shapes, &f.bar, &parts, &[0, 1, 2], pull);
            either(f, body, one)
        });
    }
    for face in PLACES {
        table.add(format!("silhouette of face {face}"), if face >= 6 { "face" } else { "?" }, move |f| {
            let body = split_silhouette(&mut f.shapes, &f.block, &f.parts, &[face], Vec3::X);
            either(f, body, one)
        });
    }
    table.add("silhouette of no face", "?", |f| {
        let body = split_silhouette(&mut f.shapes, &f.block, &f.parts, &[], Vec3::X);
        either(f, body, one)
    });
    for number in [NAN, f64::INFINITY, 1e300, -1.0, 0.0, 1e-300, 5.0] {
        table.add(format!("a mould block of {number:e}"), "?", move |f| mould(f, Vec3::Z, true, number));
        table.add(format!("shrinkage {number:e}"), "?", move |f| {
            let body = allow_shrinkage(&mut f.shapes, &f.block, &f.parts, &Frame::WORLD, [number; 3]);
            either(f, body, one)?;
            let body = allow_shrinkage(&mut f.shapes, &f.block, &f.parts, &Frame::WORLD, [number, 0.01, 0.01]);
            either(f, body, one)
        });
        table.add(format!("shrinkage about {number:e}"), "?", move |f| {
            let frame = Frame { origin: Vec3::X * number, ..Frame::WORLD };
            let body = allow_shrinkage(&mut f.shapes, &f.block, &f.parts, &frame, [0.01; 3]);
            either(f, body, one)
        });
    }
    table.add("a sheet as a part", "?", |f| parting(&mut f.shapes, &f.sheet, &f.sheet_parts, Vec3::Z, false).map(drop));
    table.add("an empty body", "?", |f| {
        slopes(&f.shapes, &f.empty, &f.parts, Vec3::Z).map(drop)?;
        undercuts(&f.shapes, &f.empty, &f.parts, Vec3::Z).map(drop)
    });
    table.add("another table", "table", |f| slopes(&f.shapes, &f.other, &f.other_parts, Vec3::Z).map(drop));
    table.add("another table, undercuts", "table", |f| {
        undercuts(&f.shapes, &f.other, &f.other_parts, Vec3::Z).map(drop)
    });
    table.add("another table, parting", "table", |f| {
        parting(&mut f.shapes, &f.other, &f.other_parts, Vec3::Z, false).map(drop)
    });
    table.add("a part inside no block", "?", |f| {
        let found = parting(&mut f.shapes, &f.block, &f.parts, Vec3::Z, false)?;
        let end = |z: f64| End { centre: Vec3::new(500.0, 0.0, z), radius: 2.0 };
        let block = cone(&mut f.shapes, end(0.0), end(4.0))?;
        let halves = split_mould(&mut f.shapes, &found, &block, None);
        either(f, halves, |h: &Halves| vec![&h.front, &h.back])
    });
    table.run();
}
