// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user can get wrong, for every function that the kernel hands on from this crate: zero, negative, no number,
//! huge and tiny sizes, empty lists, numbers that lead nowhere, a body of another design. Each is an error that says what
//! is wrong, or a harmless value that the function names; nothing panics.

mod chance;
mod files;
mod measures;
mod partition;
mod solids;
mod view;

use body::{Body, Mesh, Shapes};
use feature::{cuboid, sphere};
use geom::Frame;
use num::{Result, Vec3};

/// Values that a size, a place or a tolerance must not be.
pub const NO_NUMBERS: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// A call by its name, its error, and a word that the text has to hold.
pub type Call = (String, Option<num::Error>, &'static str);

/// The error of a result, when it has one.
pub fn error<T>(result: Result<T>) -> Option<num::Error> {
    result.err()
}

pub fn check(table: &[Call]) {
    for (name, found, word) in table {
        match found {
            None => panic!("{name}: an answer instead of an error"),
            Some(error) => assert!(error.text.contains(word), "{name}: `{error}` says nothing about `{word}`"),
        }
    }
}

/// A cube of 10 mm with its middle in the origin.
pub fn cube(shapes: &mut Shapes) -> Body {
    cuboid(shapes, &Frame::WORLD, Vec3::new(10.0, 10.0, 10.0)).unwrap()
}

/// Bodies that nothing can be done with, made from a cube. `foreign` lies on the surfaces of another design, which this
/// table of surfaces has other things under.
pub fn broken(shapes: &mut Shapes) -> Vec<(&'static str, Body)> {
    let good = cube(shapes);
    let mut other = Shapes::default();
    let foreign = sphere(&mut other, Vec3::new(1.0, 2.0, 3.0), 4.0).unwrap();
    let mut list = vec![("foreign", foreign)];
    let mut add = |name, change: &dyn Fn(&mut Mesh)| {
        let mut body = good.clone();
        change(&mut body.mesh);
        list.push((name, body));
    };
    add("corner", &|m| m.triangles[0][0] = 4_000_000_000);
    add("surface", &|m| m.surfaces[0] = u32::MAX);
    add("fewer", &|m| {
        m.surfaces.pop();
    });
    add("nan", &|m| m.points[0].x = f64::NAN);
    add("huge", &|m| m.points.iter_mut().for_each(|p| *p = *p * 1e300));
    list
}
