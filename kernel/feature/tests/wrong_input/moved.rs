// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `moved`, `scale`, `turn`, `mirror` with `Axis`.

use crate::fix::{Fix, INF, NAN, Table, sound};
use feature::{Axis, mirror, moved, scale, turn};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

/// The block by a matrix, and the result is sound.
fn put(f: &mut Fix, matrix: &Matrix) -> Result<()> {
    let body = moved(&mut f.shapes, &f.block, matrix)?;
    sound(&f.shapes, &body).map_err(Error::broken)
}

#[test]
fn moved_scale_turn_mirror() {
    let mut table = Table(Vec::new());
    table.each("turn by", "angle", &[NAN, INF, -INF], |_, angle| turn(&Z, angle).map(drop));
    table.each("turn by", "", &[0.0, 1e-300, -1.0, 1e300], |f, angle| put(f, &turn(&Z, angle)?));
    let axes = [
        ("no direction", Vec3::ZERO, Vec3::ZERO),
        ("long direction", Vec3::ZERO, Vec3::Z * 2.0),
        ("NaN direction", Vec3::ZERO, Vec3::new(NAN, 0.0, 1.0)),
        ("NaN origin", Vec3::new(NAN, 0.0, 0.0), Vec3::Z),
    ];
    for (name, origin, direction) in axes {
        table.add(name, "axis", move |_| turn(&Axis { origin, direction }, 1.0).map(drop));
    }
    table.each("scale by", "scale", &[NAN, INF, -INF, -1.0, 0.0], |_, by| scale(Vec3::ZERO, by).map(drop));
    table.each("scale at", "scale", &[NAN, INF], |_, x| scale(Vec3::new(x, 0.0, 0.0), 2.0).map(drop));
    table.each("block scaled by", "", &[1e-2, 3.0, 1e3], |f, by| put(f, &scale(Vec3::ZERO, by)?));
    table.add("block scaled by 1e300", "1000000000", |f| put(f, &scale(Vec3::ZERO, 1e300)?));
    table.add("block scaled by 1e9", "1000000000", |f| put(f, &scale(Vec3::ZERO, 1e9)?));
    table.add("block scaled by 1e-300", "smaller", |f| put(f, &scale(Vec3::ZERO, 1e-300)?));
    for (name, z) in [("no normal", Vec3::ZERO), ("long normal", Vec3::Z * 2.0), ("NaN normal", Vec3::Z * NAN)] {
        table.add(name, "mirror", move |_| mirror(&Frame { z, ..Frame::WORLD }).map(drop));
    }
    table.add("mirror far", "", |f| put(f, &mirror(&Frame { origin: Vec3::X * 1000.0, ..Frame::WORLD })?));
    table.each("moved to", "move", &[NAN, INF, -INF], |f, x| {
        put(f, &Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY })
    });
    table.each("moved to", "1000000000", &[1e300, -1e300], |f, x| {
        put(f, &Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY })
    });
    table.each("moved to", "", &[0.0, -1.0, 1e6], |f, x| put(f, &Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY }));
    table.add("moved 1e300", "1000000000", |f| put(f, &Matrix { origin: Vec3::X * 1e300, ..Matrix::IDENTITY }));
    table.add("moved, NaN matrix", "move", |f| put(f, &Matrix { x: Vec3::X * NAN, ..Matrix::IDENTITY }));
    table.add("moved, flat", "move", |f| put(f, &Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY }));
    table.add("moved, stretched", "move", |f| put(f, &Matrix { z: Vec3::Z * 2.0, ..Matrix::IDENTITY }));
    table.add("a body of another table", "table", |f| moved(&mut f.shapes, &f.other, &turn(&Z, 1.0)?).map(drop));
    table.add("an empty body", "", |f| moved(&mut f.shapes, &f.empty, &turn(&Z, 1.0)?).map(drop));
    table.run();
}
