// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user can get wrong, for every function that the kernel hands on from this crate: sizes that are zero,
//! negative, no number, huge or tiny, empty lists, numbers of points that are not there, a body with another table of
//! surfaces. Each is an error that says what is wrong, or a harmless value that the function names; nothing panics.

use body::{Body, Mesh, Shapes};
use feature::cuboid;
use geom::Frame;
use lattice::{
    Bar, Lattice, Skin, Struts, Wall, bars, bars_everywhere, common, cut, fill, fill_body, inside, join, join_round,
    mesh, repeat, skin, skin_by, struts,
};
use num::{Matrix, Result, Vec3};

type Call = (String, Option<num::Error>, &'static str);

fn check(table: &[Call]) {
    for (name, found, word) in table {
        match found {
            None => panic!("{name}: an answer instead of an error"),
            Some(error) => assert!(error.text.contains(word), "{name}: `{error}` says nothing about `{word}`"),
        }
    }
}

fn error<T>(result: Result<T>) -> Option<num::Error> {
    result.err()
}

const WRONG: [f64; 5] = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn ball(p: Vec3) -> f64 {
    p.length() - 3.0
}

fn cube(shapes: &mut Shapes) -> Body {
    cuboid(shapes, &Frame::WORLD, Vec3::new(10.0, 10.0, 10.0)).unwrap()
}

/// Four triangles around the corner of the axes.
fn corner() -> Lattice {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
    Lattice { points, triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]] }
}

#[test]
fn sizes_that_are_none() {
    let (low, high) = (Vec3::new(-4.0, -4.0, -4.0), Vec3::new(4.0, 4.0, 4.0));
    let cell = Vec3::new(8.0, 8.0, 8.0);
    let mut shapes = Shapes::default();
    let block = cube(&mut shapes);
    let bar = Bar { from: Vec3::ZERO, to: Vec3::X, radius: [1.0, 1.0] };
    let mut table: Vec<Call> = Vec::new();
    for x in WRONG {
        let flat = Vec3::new(8.0, x, 8.0);
        let calls = [
            ("mesh step", error(mesh(&ball, low, high, x, 0.1)), "above 0"),
            ("mesh limit", error(mesh(&ball, low, high, 1.0, x)), "above 0"),
            ("skin cell", error(skin(Skin::Gyroid, flat, Wall::Below)), "cells"),
            ("skin wall", error(skin(Skin::Gyroid, cell, Wall::Thick(x))), "wall"),
            ("struts cell", error(struts(Struts::Octet, flat, 1.0)), "larger than 0"),
            ("struts radius", error(struts(Struts::Cubic, cell, x)), "larger than 0"),
            ("everywhere cell", error(bars_everywhere(&[bar], flat)), "cell"),
            ("repeat cell", error(repeat(&[bar], flat, [1, 1, 1])), "larger than 0"),
            ("fill step", error(fill(&shapes, &block, &ball, 0.5, x, 0.2)), "above 0"),
            ("fill limit", error(fill(&shapes, &block, &ball, 0.5, 2.0, x)), "above 0"),
        ];
        table.extend(calls.map(|(call, error, word)| (format!("{call} {x}"), error, word)));
        if x != 0.0 {
            let found = fill_body(&mut shapes.clone(), &block, &ball, x, 2.0, 0.2);
            table.push((format!("fill skin {x}"), error(found), "skin"));
        }
    }
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let far = Bar { to: Vec3::X * x, ..bar };
        let thick = Bar { radius: [x, 1.0], ..bar };
        let calls = [
            ("mesh low", error(mesh(&ball, Vec3::X * x, high, 1.0, 0.1)), "box"),
            ("mesh high", error(mesh(&ball, low, Vec3::X * x, 1.0, 0.1)), "box"),
            ("mesh function", error(mesh(&move |_| x, low, high, 1.0, 0.1)), "finite"),
            ("bars end", error(bars(&[far])), "no numbers"),
            ("bars radius", error(bars(&[thick])), "no numbers"),
            ("everywhere end", error(bars_everywhere(&[far], cell)), "no numbers"),
            ("repeat end", error(repeat(&[far], cell, [1, 1, 1])), "no numbers"),
            ("repeat radius", error(repeat(&[thick], cell, [1, 1, 1])), "no numbers"),
        ];
        table.extend(calls.map(|(call, error, word)| (format!("{call} {x}"), error, word)));
    }
    table.push(("no bars".into(), error(bars(&[])), "empty"));
    table.push(("no bars everywhere".into(), error(bars_everywhere(&[], cell)), "empty"));
    table.push(("a bar without thickness".into(), error(bars(&[Bar { radius: [0.0; 2], ..bar }])), "radii"));
    table.push(("repeat no times".into(), error(repeat(&[bar], cell, [1, 0, 1])), "counts"));
    table.push(("repeat too often".into(), error(repeat(&[bar], cell, [u32::MAX; 3])), "ten million"));
    let small = Vec3::new(1e-300, 1e-300, 1e-300);
    table.push(("a tiny cell for long bars".into(), error(bars_everywhere(&[bar], small)), "too long"));
    let large = Vec3::new(1e300, 0.0, 0.0);
    table.push(("a huge box".into(), error(mesh(&ball, low, large + high, 1.0, 0.1)), "lost in numbers"));
    table.push(("a huge box of cells".into(), error(mesh(&ball, low, Vec3::new(1e6, 1e6, 1e6), 1.0, 0.1)), "cells"));
    check(&table);
    // No bars give no bars, however often
    assert!(repeat(&[], cell, [u32::MAX; 3]).unwrap().is_empty());
}

#[test]
fn meshes_and_bodies_that_cannot_be_followed() {
    let mut shapes = Shapes::default();
    let block = cube(&mut shapes);
    let mut table: Vec<Call> = Vec::new();
    let sheet = Body { solid: false, ..block.clone() };
    let empty = Body { mesh: Mesh::default(), solid: true };
    let mut off = block.clone();
    off.mesh.triangles[0][0] = 99;
    for (name, body, word) in [("a sheet", &sheet, "solid"), ("corner", &off, "not there")] {
        table.push((format!("inside, {name}"), error(inside(&shapes, body)), word));
    }
    table.push(("inside of nothing".into(), error(inside(&shapes, &empty)), "solid"));
    table.push(("inside, another table".into(), error(inside(&Shapes::default(), &block)), "surface"));
    table.push(("fill a sheet".into(), error(fill(&shapes, &sheet, &ball, 0.5, 2.0, 0.2)), "solid"));
    table.push(("fill, another table".into(), error(fill(&Shapes::default(), &block, &ball, 0.5, 2.0, 0.2)), ""));
    table.push(("fill, corner".into(), error(fill(&shapes, &off, &ball, 0.5, 2.0, 0.2)), ""));
    table.push(("of a sheet".into(), error(Lattice::of(&sheet)), "solid"));
    table.push(("of a broken mesh".into(), error(Lattice::of(&off)), "a lattice of a body"));
    let mut wrong = corner();
    wrong.triangles[0][0] = 99;
    let mut far = corner();
    far.points.iter_mut().for_each(|p| *p = *p * 1e300);
    for (name, lattice, word) in [("corner", &wrong, "three points"), ("huge", &far, "no place")] {
        assert!(lattice.check().is_err(), "{name}");
        table.push((format!("body, {name}"), error(lattice.body(&mut shapes)), word));
    }
    table.push(("moved, corner".into(), error(wrong.moved(&Matrix::IDENTITY)), "not there"));
    for x in [0.0, f64::NAN, f64::INFINITY] {
        let flat = Matrix { x: Vec3::X * x, ..Matrix::IDENTITY };
        table.push((format!("moved by {x}"), error(corner().moved(&flat)), "no body"));
    }
    check(&table);
    // Numbers that lead nowhere give no number
    assert!(wrong.volume().is_nan() && wrong.area().is_nan());
    assert_eq!(Lattice::default().volume(), 0.0);
}

/// The functions of functions take any number: what is no number stays one, and `mesh` refuses it.
#[test]
fn functions_put_together_keep_what_is_no_number() {
    let (low, high) = (Vec3::new(-4.0, -4.0, -4.0), Vec3::new(4.0, 4.0, 4.0));
    let none = |_| f64::NAN;
    assert!(join_round(none, none, 1.0)(Vec3::X).is_nan());
    assert!(join_round(ball, ball, f64::NAN)(Vec3::X).is_nan());
    let odd = skin_by(Skin::Gyroid, |p| p, |_| Wall::Thick(f64::NAN));
    assert!(mesh(&odd, low, high, 1.0, 0.1).is_err());
    // These take the one that is a number
    for f in [join(none, ball)(Vec3::X), common(none, ball)(Vec3::X), cut(ball, none)(Vec3::X)] {
        assert_eq!(f, -2.0);
    }
}

/// A small generator of its own (xorshift), so that every run draws the same.
struct Numbers(u64);

impl Numbers {
    fn of(&mut self, list: &[f64]) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        list[(self.0 % list.len() as u64) as usize]
    }
}

#[test]
fn what_comes_back_is_sound() {
    let mut draw = Numbers(0x1234_5678_9abc_def1);
    let (mut answers, mut errors) = (0, 0);
    for round in 0..60 {
        let sizes = [1.0, 2.0, 0.5, 4.0, 1.5, 0.0, -1.0, f64::NAN, f64::INFINITY];
        let (step, limit) = (draw.of(&sizes), draw.of(&[0.1, 0.3, 0.5, 0.0, -0.2, f64::NAN]));
        let radius = draw.of(&[1.0, 2.0, 3.0, 0.5, 0.0, f64::NAN]);
        let ends = [0.0, 1.0, -2.0, 3.0, f64::INFINITY, 1e300];
        let bar = Bar { from: Vec3::ZERO, to: Vec3::new(draw.of(&ends), 0.0, 0.0), radius: [radius, radius] };
        let low = Vec3::new(-6.0, -6.0, -6.0);
        let high = Vec3::new(draw.of(&[6.0, 3.0, -7.0, f64::NAN]), 6.0, 6.0);
        match bars(&[bar]).and_then(|f| mesh(&f, low, high, step, limit)) {
            Ok(made) => {
                answers += 1;
                made.check().unwrap_or_else(|why| panic!("round {round}: {why}"));
                assert!(made.volume() >= 0.0 && made.volume().is_finite(), "round {round}");
            }
            Err(error) => {
                errors += 1;
                assert!(!error.text.is_empty(), "round {round}");
            }
        }
    }
    assert!(answers > 3 && errors > 10, "{answers} answers, {errors} errors");
}
