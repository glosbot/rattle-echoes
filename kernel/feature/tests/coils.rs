// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Coils and springs against closed formulas. The judged cases are in `judged_threads_coils.rs`.
use body::{Body, Measure, Shapes, measure};
use feature::*;
use geom::{Curve, Frame, Segment};
use num::{Fault, Vec3};
use std::f64::consts::{PI, TAU};

fn near(got: f64, want: f64, within: f64, what: &str) {
    assert!((got - want).abs() <= within, "{what}: {got} instead of {want}");
}

/// Within 1e-7 of the value.
fn exact(got: f64, want: f64, what: &str) {
    near(got, want, 1e-7 * want.abs(), what);
}

fn step(borders: &[sketch::Border], size: CoilSize, across: Across) -> Coil<'_> {
    Coil { axis: Frame::WORLD, borders, radius: 10.0, size, taper: 0.0, across, left: false }
}

fn turns(turns: f64, pitch: f64) -> CoilSize {
    CoilSize::TurnsPitch { turns, pitch }
}

fn built(shapes: &mut Shapes, coiled: &Coil) -> (Body, Measure) {
    let body = coil(shapes, coiled).unwrap();
    let size = measure(shapes, &body).unwrap();
    (body, size)
}

/// Points spread over the facets stay within 0.002 mm of their surfaces.
fn close(shapes: &Shapes, body: &Body) {
    let step = body.mesh.triangles.len().div_ceil(60);
    for (triangle, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces).step_by(step) {
        let [a, b, c] = triangle.map(|i| body.mesh.points[i as usize]);
        for q in [(a + b + c) / 3.0, (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0] {
            let off = shapes.surfaces[*surface as usize].nearest(q).distance.abs();
            assert!(off <= 0.002, "a facet is {off} mm from its surface");
        }
    }
}

#[test]
fn across_the_axis_the_volume_is_area_times_the_way_of_its_centre() {
    let mut shapes = Shapes::default();
    // Outline, its area and how far its centre lies beside the radius
    let outlines = [
        (Wire::Square(2.0), Beside::On, 4.0, 0.0),
        (Wire::Square(2.0), Beside::Outside, 4.0, 1.0),
        // A triangle on its middle has its centre a sixth of its depth towards the base
        (Wire::TipOut(2.0), Beside::On, 3.0f64.sqrt(), -3.0f64.sqrt() / 6.0),
    ];
    for (kind, beside, area, centre) in outlines {
        let borders = [wire(kind, beside).unwrap()];
        let (body, size) = built(&mut shapes, &step(&borders, turns(1.5, 4.0), Across::Axis));
        let want = area * 1.5 * TAU * (10.0 + centre);
        // `measure` is 1.7e-7 short on the slanted flanks of a triangle; the surfaces themselves give the formula to 3e-8
        let within = if matches!(kind, Wire::TipOut(_)) { 3e-7 } else { 1e-7 };
        near(size.volume, want, within * want, "cylinder");
        close(&shapes, &body);
    }
    let borders = [wire(Wire::Square(2.0), Beside::On).unwrap()];
    // On a cone the radius grows evenly, so the mean radius counts
    let cone = Coil { taper: 0.2, ..step(&borders, turns(1.5, 4.0), Across::Axis) };
    let (body, size) = built(&mut shapes, &cone);
    exact(size.volume, 4.0 * 1.5 * TAU * (10.0 + 4.0 * 0.2f64.tan() * 1.5 / 2.0), "cone");
    close(&shapes, &body);
    let spiral = step(&borders, CoilSize::Spiral { turns: 1.5, pitch: -3.0 }, Across::Axis);
    let (body, size) = built(&mut shapes, &spiral);
    exact(size.volume, 4.0 * 1.5 * TAU * (10.0 - 3.0 * 1.5 / 2.0), "spiral");
    close(&shapes, &body);
    near(size.high.z - size.low.z, 2.0, 1e-9, "a flat spiral is as high as its outline");
}

/// The length of a helix.
fn helix(radius: f64, pitch: f64, turns: f64) -> f64 {
    turns * (TAU * radius).hypot(pitch)
}

#[test]
fn across_the_wire_the_volume_is_area_times_the_length() {
    let mut shapes = Shapes::default();
    let borders = [wire(Wire::Round(2.0), Beside::On).unwrap()];
    let (body, size) = built(&mut shapes, &step(&borders, turns(1.25, 4.0), Across::Wire));
    let length = helix(10.0, 4.0, 1.25);
    exact(size.volume, PI * length, "round volume");
    exact(size.area, TAU * length + TAU, "round area");
    close(&shapes, &body);
    // A square beside the helix: Pappus, with the bend r / (r^2 + c^2) of the helix towards the axis
    let borders = [wire(Wire::Square(2.0), Beside::Outside).unwrap()];
    let (body, size) = built(&mut shapes, &step(&borders, turns(1.5, 4.0), Across::Wire));
    let climb = 4.0 / TAU;
    exact(size.volume, 4.0 * helix(10.0, 4.0, 1.5) * (1.0 + 10.0 / (100.0 + climb * climb)), "square volume");
    close(&shapes, &body);
}

#[test]
fn a_tube_wound_to_a_coil() {
    let mut shapes = Shapes::default();
    // The hole runs the other way round than the outer border
    let back = Frame { y: -Vec3::Y, z: -Vec3::Z, ..Frame::WORLD };
    let hole = sketch::Border::from([(
        9,
        Segment { curve: Curve::Circle { frame: back, radius: 0.5 }, start: 0.0, end: TAU },
    )]);
    let borders = [wire(Wire::Round(2.0), Beside::On).unwrap(), hole];
    let (body, size) = built(&mut shapes, &step(&borders, turns(0.5, 4.0), Across::Wire));
    exact(size.volume, PI * (1.0 - 0.25) * helix(10.0, 4.0, 0.5), "tube");
    close(&shapes, &body);
}

#[test]
fn three_ways_to_give_the_size_are_one_coil() {
    let mut shapes = Shapes::default();
    let borders = [wire(Wire::Square(1.0), Beside::On).unwrap()];
    let sizes = [
        turns(2.5, 4.0),
        CoilSize::TurnsHeight { turns: 2.5, height: 10.0 },
        CoilSize::HeightPitch { height: 10.0, pitch: 4.0 },
    ];
    let found: Vec<Measure> = sizes.iter().map(|&s| built(&mut shapes, &step(&borders, s, Across::Axis)).1).collect();
    for other in &found[1..] {
        exact(other.volume, found[0].volume, "volume");
        exact(other.area, found[0].area, "area");
        near((other.high - found[0].high).length(), 0.0, 1e-9, "box");
    }
}

#[test]
fn a_left_coil_is_the_mirror_image_of_a_right_one() {
    let mut shapes = Shapes::default();
    let borders = [wire(Wire::Square(1.5), Beside::On).unwrap()];
    for across in [Across::Axis, Across::Wire] {
        let right = step(&borders, turns(1.3, 4.0), across);
        let (one, a) = built(&mut shapes, &right);
        let (two, b) = built(&mut shapes, &Coil { left: true, ..right });
        exact(b.volume, a.volume, "volume");
        exact(b.area, a.area, "area");
        near((b.centre - Vec3::new(a.centre.x, -a.centre.y, a.centre.z)).length(), 0.0, 1e-7, "centre");
        near(b.low.y, -a.high.y, 0.002, "box");
        near(b.high.y, -a.low.y, 0.002, "box");
        // Points of the one, mirrored, lie on the surfaces of the other
        let surfaces: Vec<u32> = {
            let mut all = two.mesh.surfaces.clone();
            all.sort();
            all.dedup();
            all
        };
        for p in one.mesh.points.iter().step_by(one.mesh.points.len().div_ceil(40)) {
            let q = Vec3::new(p.x, -p.y, p.z);
            let off = surfaces.iter().map(|&s| shapes.surfaces[s as usize].nearest(q).distance.abs());
            assert!(off.fold(f64::INFINITY, f64::min) < 1e-6, "{p:?} has no mirror image");
        }
    }
}

#[test]
fn the_usual_wires() {
    let height = 0.75f64.sqrt() * 2.0;
    for (kind, depth) in
        [(Wire::Round(2.0), 2.0), (Wire::Square(2.0), 2.0), (Wire::TipOut(2.0), height), (Wire::TipIn(2.0), height)]
    {
        for (beside, middle) in [(Beside::Inside, -depth / 2.0), (Beside::On, 0.0), (Beside::Outside, depth / 2.0)] {
            let border = wire(kind, beside).unwrap();
            let points: Vec<Vec3> = border
                .iter()
                .flat_map(|(_, s)| {
                    (0..=400).map(move |i| s.curve.point(s.start + (s.end - s.start) * i as f64 / 400.0))
                })
                .collect();
            let low = points.iter().fold(f64::INFINITY, |m, p| m.min(p.x));
            let high = points.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p.x));
            near(low, middle - depth / 2.0, 1e-4, "inner place");
            near(high, middle + depth / 2.0, 1e-4, "outer place");
            let tall = points.iter().fold(0.0f64, |m, p| m.max(p.y.abs()));
            near(tall, 1.0, 1e-4, "half height");
            // The tip of a triangle points away from the axis or to it
            let tip: Vec<&Vec3> = points.iter().filter(|p| p.y.abs() < 1e-9).collect();
            match kind {
                Wire::TipOut(_) => assert!(tip.iter().any(|p| (p.x - high).abs() < 1e-9)),
                Wire::TipIn(_) => assert!(tip.iter().any(|p| (p.x - low).abs() < 1e-9)),
                _ => {}
            }
        }
    }
    for size in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(wire(Wire::Round(size), Beside::On).unwrap_err().fault, Fault::Refused);
    }
}

#[test]
fn what_cannot_be_is_refused() {
    let mut shapes = Shapes::default();
    let borders = [wire(Wire::Round(2.0), Beside::On).unwrap()];
    let good = step(&borders, turns(3.0, 4.0), Across::Wire);
    let mut bad = vec![
        ("turns cross", Coil { size: turns(3.0, 1.5), ..good.clone() }),
        ("turns touch", Coil { size: turns(3.0, 2.0), across: Across::Axis, ..good.clone() }),
        ("no turns", Coil { size: turns(0.0, 4.0), ..good.clone() }),
        ("turns below zero", Coil { size: turns(-1.0, 4.0), ..good.clone() }),
        ("too many turns", Coil { size: turns(3000.0, 4.0), ..good.clone() }),
        ("climbing down", Coil { size: turns(3.0, -4.0), ..good.clone() }),
        ("reaches the axis", Coil { radius: 0.8, size: turns(2.0, 10.0), across: Across::Axis, ..good.clone() }),
        ("no radius", Coil { radius: 0.0, ..good.clone() }),
        ("a flat cone", Coil { taper: PI / 2.0, ..good.clone() }),
        ("a cone to the axis", Coil { taper: -1.3, ..good.clone() }),
        ("a spiral on a cone", Coil { size: CoilSize::Spiral { turns: 2.0, pitch: 3.0 }, taper: 0.1, ..good.clone() }),
        ("a spiral to the axis", Coil { size: CoilSize::Spiral { turns: 4.0, pitch: -3.0 }, ..good.clone() }),
    ];
    bad.push(("no outline", Coil { borders: &[], ..good.clone() }));
    for (name, coiled) in bad {
        let error = coil(&mut shapes, &coiled).expect_err(name);
        assert_eq!(error.fault, Fault::Refused, "{name}: {}", error.text);
    }
}

fn spring(left: bool) -> Spring {
    Spring { axis: Frame::WORLD, wire: 1.0, diameter: 10.0, left }
}

#[test]
fn a_compression_spring_is_as_high_as_asked() {
    let mut shapes = Shapes::default();
    for end in [SpringEnd::Open, SpringEnd::Closed { turns: 1.0, gap: 0.05 }] {
        for ground in [false, true] {
            let body = compression(&mut shapes, &spring(false), 1.5, 9.0, end, ground).unwrap();
            let size = measure(&shapes, &body).unwrap();
            // Ground ends are flat; otherwise the box is that of the facets, up to 0.002 mm inside
            let within = if ground { 1e-9 } else { 0.004 };
            near(size.low.z, 0.0, within, "bottom");
            near(size.high.z, 9.0, within, "top");
            close(&shapes, &body);
        }
    }
}

#[test]
fn a_tension_spring_has_the_volume_of_its_wire() {
    let mut shapes = Shapes::default();
    // Two turns with air between them: the pitch of close turns is a little more than wire and gap
    let turns = 2.0;
    let plain = tension(&mut shapes, &spring(false), turns, 0.05, [Hook::None; 2]).unwrap();
    let size = measure(&shapes, &plain).unwrap();
    let length = size.volume / (PI / 4.0);
    let pitch = ((length / turns).powi(2) - (TAU * 5.0).powi(2)).sqrt();
    assert!((1.05..1.06).contains(&pitch), "pitch {pitch}");
    exact(size.area, PI * length + PI / 2.0, "area");
    // Each hook adds the length of its middle
    for (hook, more) in [(Hook::Leg(7.0), 7.0), (Hook::Side(4.0), 5.0 * 4.0)] {
        let body = tension(&mut shapes, &spring(false), turns, 0.05, [hook, Hook::None]).unwrap();
        exact(measure(&shapes, &body).unwrap().volume, PI / 4.0 * (length + more), "with a hook");
    }
}

#[test]
fn springs_that_cannot_be_are_refused() {
    let mut shapes = Shapes::default();
    let closed = SpringEnd::Closed { turns: 1.0, gap: 0.05 };
    let good = spring(false);
    let found = [
        ("too short", compression(&mut shapes, &good, 5.0, 5.0, SpringEnd::Open, false)),
        ("too short when closed", compression(&mut shapes, &good, 5.0, 7.0, closed, true)),
        ("few turns", compression(&mut shapes, &good, 0.5, 20.0, closed, false)),
        ("no gap", compression(&mut shapes, &good, 5.0, 25.0, SpringEnd::Closed { turns: 1.0, gap: 0.0 }, false)),
        ("thick wire", compression(&mut shapes, &Spring { wire: 10.0, ..good }, 5.0, 80.0, SpringEnd::Open, false)),
        ("no turns", tension(&mut shapes, &good, 0.0, 0.05, [Hook::None; 2])),
        ("turns that touch", tension(&mut shapes, &good, 3.0, 0.0, [Hook::None; 2])),
        ("hook into the coil", tension(&mut shapes, &good, 3.0, 0.05, [Hook::Side(6.1), Hook::None])),
        ("a whole turn", tension(&mut shapes, &good, 3.0, 0.05, [Hook::Side(TAU), Hook::None])),
        (
            "a tight bend",
            tension(&mut shapes, &good, 3.0, 0.05, [Hook::None, Hook::Centre { bend: 0.5, rise: 5.0, angle: 4.0 }]),
        ),
        ("no leg", tension(&mut shapes, &good, 3.0, 0.05, [Hook::Leg(0.0), Hook::None])),
    ];
    for (name, result) in found {
        let error = result.map(|_| ()).expect_err(name);
        assert_eq!(error.fault, Fault::Refused, "{name}: {}", error.text);
    }
}
