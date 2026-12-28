// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What goes wrong with a skin is said with its reason, and not carried on as a place that is no number.

use echoes_kernel::{Shapes, Vec3};
use electric_suv::drawing::at;
use electric_suv::form::sill;
use electric_suv::skin::{meet, panel, ray};

#[test]
fn a_ray_that_misses_says_why() {
    let text = |from: Vec3, way: Vec3| meet(sill, &ray(from, way), 0.0).err().map(|error| error.to_string());
    let says = |answer: Option<String>, words: &str| {
        assert!(answer.as_deref().unwrap_or("no error").contains(words), "{answer:?}")
    };
    says(text(at(1_500.0, 2_000.0, 600.0), Vec3::Y), "begins outside of the form");
    says(text(at(f64::NAN, 600.0, 600.0), Vec3::Y), "without a beginning");
    says(text(at(1_500.0, 600.0, 600.0), Vec3::ZERO), "without a direction");
}

#[test]
fn a_panel_whose_net_leaves_the_form_is_an_error() {
    // The upper half of this net begins beside the car
    let rays = |u: f64, v: f64| ray(at(1_000.0 + 500.0 * u, 600.0 + 900.0 * v, 600.0), Vec3::Y);
    let answer = panel(&mut Shapes::default(), sill, (0.0, -3.0), &[], &rays);
    let text = answer.err().map(|error| error.to_string()).unwrap_or_default();
    assert!(text.contains("begins outside of the form"), "{text:?}");
}
