// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `deform`, `merge_faces`, `extend_to`, `spun_profile`: bodies of another table, wrong numbers, faces that are not there.

use crate::fix::{BAD, Fix, INF, NAN, Table, sound};
use feature::deform::{
    Between, ControlNet, Deformed, Emboss, Stamp, bend, emboss, reshape, scale_along, stretch, taper, transformed,
    twist, wrap,
};
use feature::{Axis, Beyond, Relief, Seat, extend_to, merge_faces, spun_profile};
use geom::{Frame, Surface};
use num::{Error, Matrix, Result, Vec3};

const PART: Between = Between { frame: Frame::WORLD, from: -5.0, to: 5.0 };
const SEAT: Seat = Seat { point: Vec3::new(0.0, 0.0, 10.0), direction: Vec3::X };
const FINE: f64 = 1e-4;

/// The error of the call, or that of an unsound body.
fn good(f: &Fix, made: Result<Deformed>) -> Result<()> {
    let made = made?;
    sound(&f.shapes, &made.body).map_err(Error::broken)
}

/// A relief on a face of the block that looks up or down, whichever has this number.
fn pressed(f: &mut Fix, face: u32, seat: Seat, within: f64) -> Result<()> {
    let stamp = f.block.clone();
    let step = Emboss { face, seat, stamp: Stamp::Solid(&stamp), relief: Relief::Raised };
    let body = f.block.clone();
    let made = emboss(&mut f.shapes, &body, &step, within);
    good(f, made)
}

#[test]
fn bodies_of_another_table() {
    let mut table = Table(Vec::new());
    table.add("bend", "table", |f| bend(&mut f.shapes, &f.other, &PART, 0.1, FINE).map(drop));
    table.add("twist", "table", |f| twist(&mut f.shapes, &f.other, &PART, 0.1, FINE).map(drop));
    table.add("taper", "table", |f| taper(&mut f.shapes, &f.other, &PART, [0.8, 0.9], FINE).map(drop));
    table.add("stretch", "table", |f| stretch(&mut f.shapes, &f.other, &PART, 2.0).map(drop));
    table.add("transformed", "table", |f| {
        transformed(&mut f.shapes, &f.other, &Matrix { x: Vec3::X * 2.0, ..Matrix::IDENTITY }).map(drop)
    });
    table.add("reshape", "table", |f| {
        let mut net = ControlNet::around(&f.other, &Frame::WORLD, [3, 3, 3])?;
        net.pull([1, 1, 2], Vec3::Z)?;
        reshape(&mut f.shapes, &f.other, &net, FINE).map(drop)
    });
    table.add("wrap onto it", "table", |f| wrap(&mut f.shapes, &f.block, &f.other, 0, &SEAT, FINE).map(drop));
    table
        .add("merge_faces", "table", |f| merge_faces(&mut f.shapes, &f.other, &f.other_parts, &[0, 1], 1e-3).map(drop));
    table.add("extend_to", "table", |f| {
        let to = Surface::Plane { frame: Frame { origin: Vec3::X * 40.0, ..Frame::WORLD } };
        extend_to(&mut f.shapes, &f.other, &f.other_parts, &[0], &to, Beyond::Surface).map(drop)
    });
    table.add("spun_profile", "table", |f| {
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        spun_profile(&f.shapes, &f.other, &f.other_parts, &axis, 1e-3).map(drop)
    });
    table.run();
}

#[test]
fn faces_of_another_body() {
    // The block has six faces of two triangles, the sheet one face
    let mut table = Table(Vec::new());
    table.add("merge_faces", "does not belong", |f| {
        merge_faces(&mut f.shapes, &f.sheet, &f.parts, &[0, 1], 1e-3).map(drop)
    });
    table.add("extend_to", "does not belong", |f| {
        let to = Surface::Plane { frame: Frame { origin: Vec3::X * 40.0, ..Frame::WORLD } };
        extend_to(&mut f.shapes, &f.sheet, &f.parts, &[0], &to, Beyond::Surface).map(drop)
    });
    table.add("spun_profile", "does not belong", |f| {
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        spun_profile(&f.shapes, &f.sheet, &f.parts, &axis, 1e-3).map(drop)
    });
    for face in [99, u32::MAX] {
        table.add(format!("wrap onto face {face}"), "face", move |f| {
            wrap(&mut f.shapes, &f.bar, &f.block, face, &SEAT, FINE).map(drop)
        });
        table.add(format!("emboss face {face}"), "face", move |f| pressed(f, face, SEAT, FINE));
    }
    table.run();
}

#[test]
fn wrong_numbers() {
    let mut table = Table(Vec::new());
    table.each("bend by", "bend", &[NAN, INF, -INF, -1e300, -1.0, 0.0], |f, by| {
        bend(&mut f.shapes, &f.block, &PART, by, FINE).map(drop)
    });
    table.each("bend by", "?", &[1e300], |f, by| bend(&mut f.shapes, &f.block, &PART, by, FINE).map(drop));
    table.each("twist by", "twist", &[NAN, INF, -INF], |f, by| {
        twist(&mut f.shapes, &f.block, &PART, by, FINE).map(drop)
    });
    table.each("taper by", "taper", &[NAN, INF, -INF, -1.0, 0.0], |f, by| {
        taper(&mut f.shapes, &f.block, &PART, [1.0, by], FINE).map(drop)
    });
    table.each("stretch by", "long", &[NAN, INF, -INF, -1.0, 0.0], |f, by| {
        stretch(&mut f.shapes, &f.block, &PART, by).map(drop)
    });
    table.each("scale_along by", "scale", &[NAN, INF, -INF, -1.0, 0.0], |_, by| {
        scale_along(&Frame::WORLD, [1.0, by, 1.0]).map(drop)
    });
    // Numbers that are not wrong in themselves, but far from anything of use
    table.each("taper by", "?", &[1e300, 1e-300], |f, by| {
        let made = taper(&mut f.shapes, &f.block, &PART, [1.0, by], FINE);
        good(f, made)
    });
    table.each("twist by", "?", &[1e300], |f, by| {
        let made = twist(&mut f.shapes, &f.block, &PART, by, FINE);
        good(f, made)
    });
    table.each("stretch by", "?", &[1e300, 1e-300], |f, by| stretch(&mut f.shapes, &f.block, &PART, by).map(drop));
    table.each("transformed by", "?", &BAD, |f, by| {
        transformed(&mut f.shapes, &f.block, &Matrix { x: Vec3::X * by, ..Matrix::IDENTITY }).map(drop)
    });
    table.each("within", "?", &BAD, |f, within| {
        let made = twist(&mut f.shapes, &f.block, &PART, 0.3, within);
        good(f, made)
    });
    table.each("net pulled by", "?", &BAD, |f, by| {
        let mut net = ControlNet::around(&f.block, &Frame::WORLD, [3, 3, 3])?;
        net.pull([1, 1, 2], Vec3::Z * by)?;
        let made = reshape(&mut f.shapes, &f.block, &net, FINE);
        good(f, made)
    });
    table.each("heights", "?", &BAD, |f, to| {
        let part = Between { to, ..PART };
        let made = twist(&mut f.shapes, &f.block, &part, 0.3, FINE);
        good(f, made)
    });
    for counts in [[0, 3, 3], [1, 3, 3], [3, 3, usize::MAX]] {
        table.add(format!("net of {counts:?}"), "net", move |f| {
            ControlNet::around(&f.block, &Frame::WORLD, counts).map(drop)
        });
    }
    for face in 0..6 {
        for direction in [Vec3::ZERO, Vec3::X * NAN, Vec3::X * INF, Vec3::Z] {
            let seat = Seat { direction, ..SEAT };
            table.add(format!("emboss {face} along {direction:?}"), "?", move |f| pressed(f, face, seat, FINE));
        }
        table.each(&format!("emboss {face} at"), "?", &[NAN, INF, 1e300], move |f, x| {
            pressed(f, face, Seat { point: Vec3::X * x, ..SEAT }, FINE)
        });
    }
    table.run();
}
