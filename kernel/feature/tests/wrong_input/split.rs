// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `Knife` and `split`.

use crate::fix::{Fix, NAN, Table, sound};
use body::Body;
use feature::{Knife, split};
use geom::Frame;
use num::{Error, Result, Vec3};

fn parts(f: &mut Fix, body: &Body, knife: Knife) -> Result<()> {
    for part in split(&mut f.shapes, body, knife)? {
        sound(&f.shapes, &part).map_err(Error::broken)?;
    }
    Ok(())
}

fn frame(origin: Vec3, z: Vec3) -> Frame {
    Frame { origin, z, ..Frame::WORLD }
}

#[test]
fn knife_and_split() {
    let mut table = Table(Vec::new());
    let planes = [
        ("NaN origin", frame(Vec3::new(NAN, 0.0, 0.0), Vec3::Z), "plane"),
        ("NaN normal", frame(Vec3::ZERO, Vec3::Z * NAN), "plane"),
        ("no normal", frame(Vec3::ZERO, Vec3::ZERO), "plane"),
        ("all axes 0", Frame { origin: Vec3::ZERO, x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO }, "plane"),
        ("1e300 away", frame(Vec3::Z * 1e300, Vec3::Z), ""),
    ];
    for (name, plane, word) in planes {
        table.add(format!("block, {name}"), word, move |f| {
            let block = f.block.clone();
            parts(f, &block, Knife::Plane(&plane))
        });
        table.add(format!("sheet, {name}"), word, move |f| {
            let sheet = f.sheet.clone();
            parts(f, &sheet, Knife::Plane(&plane))
        });
    }
    table.add("an empty body", "no body", |f| {
        let empty = f.empty.clone();
        parts(f, &empty, Knife::Plane(&Frame::WORLD))
    });
    table.add("an empty knife", "", |f| {
        let (block, empty) = (f.block.clone(), f.empty.clone());
        parts(f, &block, Knife::Body { body: &empty, extend: false })
    });
    table.add("an empty knife that goes on", "", |f| {
        let (block, empty) = (f.block.clone(), f.empty.clone());
        parts(f, &block, Knife::Body { body: &empty, extend: true })
    });
    table.add("a sheet by an empty knife", "empty", |f| {
        let (sheet, empty) = (f.sheet.clone(), f.empty.clone());
        parts(f, &sheet, Knife::Body { body: &empty, extend: false })
    });
    table.add("a body of another table", "surface", |f| {
        let other = f.other.clone();
        parts(f, &other, Knife::Plane(&Frame::WORLD))
    });
    table.add("a knife of another table", "surface", |f| {
        let (block, other) = (f.block.clone(), f.other.clone());
        parts(f, &block, Knife::Body { body: &other, extend: false })
    });
    table.add("the block with itself", "", |f| {
        let block = f.block.clone();
        parts(f, &block, Knife::Body { body: &block, extend: false })
    });
    table.add("the sheet with itself", "", |f| {
        let sheet = f.sheet.clone();
        parts(f, &sheet, Knife::Body { body: &sheet, extend: false })
    });
    table.run();
}
