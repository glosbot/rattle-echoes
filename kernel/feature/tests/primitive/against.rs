// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cases of the judges.

use crate::judged::{Case, compare};
use crate::ours;
use body::Shapes;
use feature::{
    Axis, End, Wedge, cone_slice, cuboid, elliptical_cone, half_space, pyramid, sphere, sphere_part, torus, torus_part,
    torus_slice, twisted_wedge, wedge,
};
use geom::Frame;
use num::Vec3;

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn place(case: &Case) -> Frame {
    let [at, up, along] = ["at", "up", "along"].map(|name| vector(case.three(name)));
    Frame::new(at, up, along).expect("the cases have an axis and a direction across it")
}

fn block(case: &Case) -> Wedge {
    let [bottom, top, shift] = ["bottom", "top", "shift"].map(|name| case.two(name));
    Wedge { bottom, top, shift, height: case.number("height") }
}

#[test]
fn wedges() {
    compare("basic-bodies_wedge", |case| {
        let mut shapes = Shapes::default();
        let body = wedge(&mut shapes, &place(case), &block(case))?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn twisted_wedges() {
    compare("basic-bodies_twisted", |case| {
        let mut shapes = Shapes::default();
        let body = twisted_wedge(&mut shapes, &place(case), &block(case), case.number("turn").to_radians())?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn pyramids() {
    compare("basic-bodies_pyramid", |case| {
        let mut shapes = Shapes::default();
        let (sides, height) = (case.number("sides") as u32, case.number("height"));
        let body = pyramid(&mut shapes, &place(case), sides, case.two("radii"), height)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn slices_of_cones() {
    compare("basic-bodies_cone", |case| {
        let mut shapes = Shapes::default();
        let (height, angle) = (case.number("height"), case.number("angle").to_radians());
        let body = cone_slice(&mut shapes, &place(case), case.two("radii"), height, angle)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn parts_of_balls() {
    compare("basic-bodies_sphere", |case| {
        let mut shapes = Shapes::default();
        let (radius, angle) = (case.number("radius"), case.number("angle").to_radians());
        let body = sphere_part(&mut shapes, &place(case), radius, case.two("heights"), angle)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn slices_of_rings() {
    compare("basic-bodies_torus", |case| {
        let mut shapes = Shapes::default();
        let [major, minor, angle] = ["major", "minor", "angle"].map(|name| case.number(name));
        let body = torus_slice(&mut shapes, &place(case), major, minor, angle.to_radians())?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn parts_of_tubes() {
    compare("basic-bodies_tube", |case| {
        let mut shapes = Shapes::default();
        let [major, minor, angle] = ["major", "minor", "angle"].map(|name| case.number(name));
        let tube = case.two("tube").map(f64::to_radians);
        let body = torus_part(&mut shapes, &place(case), major, minor, tube, angle.to_radians())?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn elliptical_cones() {
    compare("basic-bodies_elliptical", |case| {
        let mut shapes = Shapes::default();
        let (place, radii) = (place(case), case.two("radii"));
        let bottom = End { centre: place.origin, radius: radii[0] };
        let top = End { centre: place.point(Vec3::Z * case.number("height")), radius: radii[1] };
        let body = elliptical_cone(&mut shapes, bottom, top, place.x, case.number("minor"))?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn half_spaces() {
    compare("basic-bodies_half", |case| {
        let mut shapes = Shapes::default();
        let [x, y, z] = case.three("size");
        let whole = match case.number("kind") as u32 {
            1 => cuboid(&mut shapes, &Frame::WORLD, Vec3::new(x, y, z))?,
            2 => sphere(&mut shapes, Vec3::ZERO, x)?,
            _ => torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, x, y)?,
        };
        let plane = Frame::around(vector(case.three("at")), vector(case.three("up"))).expect("the cases have a normal");
        let below = half_space(&mut shapes, &plane, &[&whole])?;
        let body = if case.number("keep") == 1.0 {
            body::intersect(&shapes, &whole, &below)?
        } else {
            body::cut(&shapes, &whole, &[&below])?
        };
        ours::body(&shapes, &body)
    });
}
