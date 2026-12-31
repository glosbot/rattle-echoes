// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turned parts: the foot of a boss on an almost flat cone, and cups made of a rod with a rounded rim.

use crate::parts::*;
use body::Shapes;
use feature::{BevelSize, End, Shell, cone, shell};
use std::f64::consts::{PI, TAU};

const BOSS: f64 = 15.0;

/// A disc with a cone on it that rises by this angle, and a boss. The height of the edge where it stands on the cone.
fn lid(slope: f64) -> (Part, f64) {
    let mut shapes = Shapes::default();
    let high = |radius: f64| 6.0 + (60.0 - radius) * slope.tan();
    let disc = prism(&mut shapes, &[circle(0.0, 0.0, 60.0)], 0.0, 6.0);
    let boss = prism(&mut shapes, &[circle(0.0, 0.0, BOSS)], 3.0, high(0.0) + 10.0);
    let ends = [60.0, 8.0].map(|radius| End { centre: v(0.0, 0.0, high(radius)), radius });
    let top = cone(&mut shapes, ends[0], ends[1]).expect("a cone");
    let all = body::join(&shapes, &[&disc, &boss, &top]).expect("a lid");
    (Part::new(shapes, all), high(BOSS))
}

/// Once a corner of the edge that lies 0.00002 mm beside its place counted as something in the way: bevels were refused.
#[test]
fn the_foot_of_a_boss_on_a_flat_cone() {
    for degrees in [3.0f64, 10.0, 30.0] {
        let slope = degrees.to_radians();
        let (mut part, high) = lid(slope);
        let foot = part.edges(|p| (p.z - high).abs() < 1e-4 && (p.x.hypot(p.y) - BOSS).abs() < 1e-4);
        // The way of the middle of a triangle
        let bevel = part.try_bevel(foot.clone(), BevelSize::Equal(3.0)).expect("a bevel");
        let wanted = TAU * (BOSS + slope.cos()) * 4.5 * slope.cos();
        let got = bevel.volume() - part.volume();
        assert!((got - wanted).abs() < 2e-3, "bevel at {degrees} degrees: {got} and {wanted}");
        // The ball between both, cut into thin rings
        let radius = 6.0f64;
        let (from, to) = (BOSS, BOSS + radius - radius * slope.sin());
        let up = |x: f64| {
            let middle = -radius * slope.tan() + radius / slope.cos();
            let ball = middle - (radius * radius - (x - BOSS - radius).powi(2)).max(0.0).sqrt();
            TAU * x * (ball + (x - BOSS) * slope.tan())
        };
        // Finer towards the boss, where the ball stands upright
        let wanted = sum(0.0, 1.0, |s| up(from + (to - from) * s * s) * 2.0 * s * (to - from));
        let round = part.round(foot, radius);
        let got = round.volume() - part.volume();
        assert!((got - wanted).abs() < 5e-3, "ball at {degrees} degrees: {got} and {wanted}");
    }
}

/// The foot of a pin, rounded more than the pin is high: the level end of the pin cuts the ring. With a radius of 0.5 mm
/// the pin is as thick as the layer in which the kernel looks for things in the way. Its ends counted as round then.
#[test]
fn a_foot_wider_than_its_pin_is_high() {
    let high = 15.0;
    for pin in [0.3, 0.5, 4.0] {
        let mut shapes = Shapes::default();
        let plate = prism(&mut shapes, &[rectangle(100.0, 100.0)], 0.0, 10.0);
        let post = prism(&mut shapes, &[circle(0.0, 0.0, pin)], 5.0, 10.0 + high);
        let all = body::join(&shapes, &[&plate, &post]).expect("a pin on a plate");
        let mut part = Part::new(shapes, all);
        let foot = part.edges(|p| p.z == 10.0 && p.x.hypot(p.y) < 2.0 * pin);
        assert_eq!(foot.len(), 1);
        for radius in [14.0f64, 15.5, 20.0, 30.0] {
            let out = |z: f64| pin + radius - (radius * radius - (radius - z).max(0.0).powi(2)).sqrt();
            // Finer towards the plate, where the ball lies flat
            let up = |s: f64| PI * (out(high.min(radius) * s * s).powi(2) - pin * pin) * 2.0 * s * high.min(radius);
            let wanted = sum(0.0, 1.0, up);
            let round = part.round(foot.clone(), radius);
            let got = round.volume() - part.volume();
            assert!((got - wanted).abs() < 5e-3, "{radius} at a pin of {pin}: {got} and {wanted}");
        }
    }
}

/// A rod with a round rim below, and what is left of it inside a wall.
fn cup(radius: f64, high: f64, rim: f64) -> f64 {
    let inner = radius - rim;
    PI * radius * radius * (high - rim)
        + PI * inner * inner * rim
        + PI * PI * rim * rim * inner / 2.0
        + 2.0 / 3.0 * PI * rim.powi(3)
}

/// The wall behind the rounding was once measured 0.00002 mm too thin.
#[test]
fn cups_with_a_wall_thinner_than_the_rounding() {
    for (radius, rim, inside, outside) in
        [(10.0, 2.0, 1.0, 0.0), (26.0, 1.5, 0.8, 0.0), (20.0, 4.0, 2.0, 0.0), (26.0, 1.5, 0.0, 2.0)]
    {
        let mut part = Part::prism(&[circle(0.0, 0.0, radius)], 0.0, 10.0);
        let edge = part.edges(|p| p.z == 0.0);
        let mut part = part.round(edge, rim);
        let mesh = &part.body.mesh;
        let above = |t: &u32| mesh.triangles[*t as usize].iter().all(|p| mesh.points[*p as usize].z == 10.0);
        let open = part.topology.faces.iter().position(|face| face.triangles.iter().all(above)).expect("a top") as u32;
        let step = Shell { open: &[open], inside, outside, ..Shell::default() };
        let made = shell(&mut part.shapes, &part.body, &part.topology, &step).expect("a cup");
        let made = Part::new(part.shapes, made);
        let wanted =
            cup(radius + outside, 10.0 + outside, rim + outside) - cup(radius - inside, 10.0 - inside, rim - inside);
        let off = (made.volume() - wanted).abs() / wanted;
        assert!(off < 1e-6, "radius {radius}, rim {rim}: {} and {wanted}", made.volume());
    }
}
