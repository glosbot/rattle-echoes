// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How faces lean, what can be seen and reached, and what hangs over, against numbers worked out by hand.

mod help;

use help::*;
use inspect::Spot;
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A spot that looks up by the angle `lean` from level, as a face with this draft about the z axis.
fn leaning(lean: f64) -> Spot {
    Spot { face: 0, u: 0.0, v: 0.0, point: Vec3::ZERO, normal: v(lean.cos(), 0.0, lean.sin()), area: 0.0 }
}

#[test]
fn every_angle_has_its_slant_and_overhang() -> Result<()> {
    for degrees in -90..=90 {
        let lean = f64::from(degrees).to_radians();
        let spot = leaning(lean);
        for long in [0.5, 1.0, 2e6] {
            let slant = spot.slant(Vec3::Z * long)?;
            assert!((slant - lean).abs() < 1e-12, "{degrees} {slant}");
            assert!((spot.overhang(Vec3::Z * long)? - (-lean).max(0.0)).abs() < 1e-12);
        }
        // Against the other direction the sign turns.
        assert!((spot.slant(-Vec3::Z)? + lean).abs() < 1e-12);
    }
    // Close to 90 degrees the angle keeps its digits.
    let lean = FRAC_PI_2 - 1e-7;
    assert!((leaning(lean).slant(Vec3::Z)? - lean).abs() < 1e-14);
    assert_eq!(leaning(0.0).slant(Vec3::ZERO).unwrap_err().fault, Fault::Argument);
    assert_eq!(leaning(0.0).overhang(v(f64::NAN, 0.0, 0.0)).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn drafts_of_a_tapered_block() -> Result<()> {
    // A frustum of a pyramid: its sides lean out by 10 degrees on the way down, so they look up by 10 degrees.
    let draft = 10f64.to_radians();
    let out = 20.0 * draft.tan();
    let part = made(|s| {
        let step = feature::Extrude {
            place: geom::Frame::WORLD,
            borders: &[polygon(&[[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]])],
            start: 0.0,
            end: 20.0,
            taper: [0.0, -draft],
            solid: true,
        };
        feature::extrude(s, &step)
    })?;
    let subject = part.subject()?;
    let top = 30.0 - 2.0 * out;
    assert!(top > 0.0);
    for spot in subject.spots(3.0, None)? {
        let slant = spot.slant(Vec3::Z)?;
        let expected = if spot.normal.z > 0.9 {
            FRAC_PI_2
        } else if spot.normal.z < -0.9 {
            -FRAC_PI_2
        } else {
            draft
        };
        assert!((slant - expected).abs() < 1e-9, "{spot:?} {slant}");
        assert_eq!(subject.is_seen(&spot, Vec3::Z)?, spot.normal.z > -0.9);
    }
    Ok(())
}

/// A table: a top of 30 x 30 x 5 from z = 20 on a leg of 10 x 10 from z = 0 in its middle.
fn table(s: &mut body::Shapes) -> Result<body::Body> {
    let top = block(s, v(0.0, 0.0, 20.0), v(30.0, 30.0, 25.0))?;
    let leg = block(s, v(10.0, 10.0, 0.0), v(20.0, 20.0, 20.5))?;
    body::join(s, &[&top, &leg])
}

#[test]
fn under_a_ledge() -> Result<()> {
    let part = made(table)?;
    let subject = part.subject()?;
    let under = spot(&subject, v(4.0, 4.0, 20.0), -Vec3::Z)?;
    let above = spot(&subject, v(4.0, 4.0, 25.0), Vec3::Z)?;
    let leg = spot(&subject, v(10.0, 15.0, 5.0), -Vec3::X)?;
    assert!(subject.is_seen(&above, Vec3::Z)? && !subject.is_seen(&under, Vec3::Z)?);
    // From below the ledge is free, and its leg hides nothing there.
    assert!(subject.is_seen(&under, -Vec3::Z)?);
    // The wall of the leg stands under the ledge: hidden from above, seen from the side.
    assert!(!subject.is_seen(&leg, Vec3::Z)? && subject.is_seen(&leg, -Vec3::X)?);
    for radius in [0.01, 1.0, 4.0] {
        assert!(!subject.is_reached(&leg, Vec3::Z, radius)?, "{radius}");
        assert!(subject.is_reached(&under, -Vec3::Z, radius)?, "{radius}");
    }
    assert!(subject.is_reached(&above, Vec3::Z, 100.0)?);
    // The drop: to the floor of the leg for the ledge, nothing for what looks up and for walls.
    assert!((subject.drop(&under, Vec3::Z)? - 20.0).abs() < 1e-9);
    assert_eq!(subject.drop(&above, Vec3::Z)?, 0.0);
    assert_eq!(subject.drop(&leg, Vec3::Z)?, 0.0);
    assert_eq!(under.overhang(Vec3::Z)?, FRAC_PI_2);
    // A wall whose normal has a last digit against the direction has no drop either.
    let tilted = Spot { normal: v(-1.0, 0.0, -1e-15), ..leg };
    assert_eq!(subject.drop(&tilted, Vec3::Z)?, 0.0);
    Ok(())
}

/// A block of 40 x 20 x 20 with a slot of the width `wide` from z = 5 upwards.
fn slot(wide: f64) -> Result<Made> {
    made(|s| {
        let whole = block(s, Vec3::ZERO, v(40.0, 20.0, 20.0))?;
        let cut = block(s, v(20.0 - wide / 2.0, -1.0, 5.0), v(20.0 + wide / 2.0, 21.0, 21.0))?;
        without(s, &whole, &[&cut])
    })
}

#[test]
fn a_ball_as_wide_as_a_slot() -> Result<()> {
    let part = slot(10.0)?;
    let subject = part.subject()?;
    let floor = spot(&subject, v(20.0, 10.0, 5.0), Vec3::Z)?;
    for radius in [0.5, 4.999, 5.0] {
        assert!(subject.is_reached(&floor, Vec3::Z, radius)?, "{radius}");
    }
    for radius in [5.001, 5.01, 7.0] {
        assert!(!subject.is_reached(&floor, Vec3::Z, radius)?, "{radius}");
    }
    // Off the middle a ball of the slot's half width has no room, a smaller one has.
    let beside = spot(&subject, v(18.0, 10.0, 5.0), Vec3::Z)?;
    assert!(subject.is_reached(&beside, Vec3::Z, 2.999)? && !subject.is_reached(&beside, Vec3::Z, 3.01)?);
    // Along the wall of the slot, from above, the ball touches it all the way up.
    let side = spot(&subject, v(15.0, 10.0, 12.0), Vec3::X)?;
    for radius in [0.05, 1.0, 5.0] {
        assert!(subject.is_reached(&side, Vec3::Z, radius)?, "{radius}");
    }
    assert!(!subject.is_reached(&side, Vec3::Z, 5.01)?);
    // Coming at a slant from the side of the slot, the wall stands in the way.
    assert!(!subject.is_reached(&floor, v(1.0, 0.0, 1.0), 1.0)?);
    Ok(())
}

#[test]
fn a_long_way_along_walls_is_quick() -> Result<()> {
    // A plate of 10 m with a step: a mill of 0.5 mm runs along a wall of 8 m.
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(100.0, 100.0, 10.0))?;
        let wall = block(s, v(50.0, 0.0, 9.0), v(100.0, 100.0, 8000.0))?;
        body::join(s, &[&plate, &wall])
    })?;
    let subject = part.subject()?;
    let start = std::time::Instant::now();
    let side = spot(&subject, v(50.0, 50.0, 20.0), -Vec3::X)?;
    for _ in 0..20 {
        assert!(subject.is_reached(&side, Vec3::Z, 0.5)?);
    }
    assert!(start.elapsed().as_secs_f64() < 2.0, "{:?}", start.elapsed());
    Ok(())
}

#[test]
fn a_blind_hole_and_a_drilled_through_one() -> Result<()> {
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(30.0, 30.0, 12.0))?;
        let blind = prism(s, &[circle([10.0, 15.0], 4.0, false)], 4.0, 14.0)?;
        let through = prism(s, &[circle([22.0, 15.0], 3.0, false)], -1.0, 14.0)?;
        without(s, &plate, &[&blind, &through])
    })?;
    let subject = part.subject()?;
    let floor = spot(&subject, v(10.0, 15.0, 4.0), Vec3::Z)?;
    assert!(subject.is_seen(&floor, Vec3::Z)? && !subject.is_seen(&floor, v(1.0, 0.0, 1.0))?);
    assert!(subject.is_reached(&floor, Vec3::Z, 3.999)? && subject.is_reached(&floor, Vec3::Z, 4.0)?);
    assert!(!subject.is_reached(&floor, Vec3::Z, 4.01)?);
    // The wall of the through hole: a ball of the hole's radius slides along it.
    let inside = spot(&subject, v(19.0, 15.0, 3.0), Vec3::X)?;
    assert!(subject.is_reached(&inside, Vec3::Z, 3.0)?);
    assert!(!subject.is_reached(&inside, Vec3::Z, 3.01)?);
    // The floor in the corner against the wall cannot be touched by a ball.
    let corner = spot(&subject, v(13.9, 15.0, 4.0), Vec3::Z)?;
    assert!(!subject.is_reached(&corner, Vec3::Z, 1.0)? && subject.is_reached(&corner, Vec3::Z, 0.05)?);
    Ok(())
}

#[test]
fn radius_and_direction_have_to_make_sense() -> Result<()> {
    let part = slot(10.0)?;
    let subject = part.subject()?;
    let floor = spot(&subject, v(20.0, 10.0, 5.0), Vec3::Z)?;
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(subject.is_reached(&floor, Vec3::Z, radius).unwrap_err().fault, Fault::Argument);
    }
    assert_eq!(subject.is_reached(&floor, Vec3::ZERO, 1.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(subject.is_seen(&floor, Vec3::ZERO).unwrap_err().fault, Fault::Argument);
    assert_eq!(subject.drop(&floor, Vec3::ZERO).unwrap_err().fault, Fault::Argument);
    // Down from a face that looks away from the direction: not seen, not reached.
    assert!(!subject.is_seen(&floor, -Vec3::Z)? && !subject.is_reached(&floor, -Vec3::Z, 1.0)?);
    Ok(())
}

#[test]
fn a_ball_in_the_middle_of_a_sphere() -> Result<()> {
    let ball = made(|s| feature::sphere(s, Vec3::ZERO, 10.0))?;
    let subject = ball.subject()?;
    for turn in [0.0, 0.5, 1.2, PI / 2.0] {
        let spot = subject.spot(0, v(10.0 * turn.sin(), 0.0, 10.0 * turn.cos()))?;
        assert!((spot.slant(Vec3::Z)? - (FRAC_PI_2 - turn)).abs() < 1e-12);
        assert!(subject.is_seen(&spot, Vec3::Z)?);
        assert!(subject.is_reached(&spot, Vec3::Z, 3.0)?);
    }
    // On the lower half only from below.
    let low = subject.spot(0, v(0.0, 0.0, -10.0))?;
    assert!(!subject.is_seen(&low, Vec3::Z)? && subject.is_seen(&low, -Vec3::Z)?);
    assert!((subject.drop(&low, Vec3::Z)?).abs() < 1e-9);
    let side = subject.spot(0, v(6.0, 0.0, -8.0))?;
    assert!((subject.drop(&side, Vec3::Z)? - 2.0).abs() < 2e-3);
    Ok(())
}

#[test]
fn the_overhang_of_a_cone() -> Result<()> {
    // A cone that widens upwards from r = 5 to r = 15 on 10 mm: its wall hangs over by 45 degrees.
    let cone = made(|s| {
        let end = |z: f64, radius: f64| feature::End { centre: v(0.0, 0.0, z), radius };
        feature::cone(s, end(0.0, 5.0), end(10.0, 15.0))
    })?;
    let subject = cone.subject()?;
    for spot in subject.spots(2.0, None)? {
        let expected = if spot.normal.z > 0.99 {
            0.0
        } else if spot.normal.z < -0.99 {
            FRAC_PI_2
        } else {
            PI / 4.0
        };
        assert!((spot.overhang(Vec3::Z)? - expected).abs() < 1e-9, "{spot:?}");
    }
    let wall = spot(&subject, v(10.0, 0.0, 5.0), v(1.0, 0.0, -1.0))?;
    // Under the wall is only the floor on which the cone stands.
    assert!((subject.drop(&wall, Vec3::Z)? - 5.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_gap_of_less_than_a_hundredth_hides_what_lies_in_it() -> Result<()> {
    // Two blocks 0.015 mm apart, one above the other: the face below is seen only from the side.
    let part = made(|s| {
        let low = block(s, Vec3::ZERO, v(10.0, 10.0, 2.0))?;
        let high = block(s, v(0.0, 0.0, 2.015), v(10.0, 10.0, 4.0))?;
        let post = block(s, v(8.0, 0.0, 1.0), v(10.0, 10.0, 3.0))?;
        body::join(s, &[&low, &high, &post])
    })?;
    let subject = part.subject()?;
    let face = spot(&subject, v(4.0, 5.0, 2.0), Vec3::Z)?;
    assert!(!subject.is_seen(&face, Vec3::Z)?);
    assert!(subject.is_seen(&face, -Vec3::X)?);
    assert!((subject.drop(&spot(&subject, v(4.0, 5.0, 2.015), -Vec3::Z)?, Vec3::Z)? - 0.015).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_drop_on_a_slanted_face_and_over_nothing() -> Result<()> {
    let part = made(|s| prism(s, &[polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])], 0.0, 4.0))?;
    let subject = part.subject()?;
    // The prism stands on the edge y = 0 ... 10, built up along y: the slope faces up.
    let slope = spot(&subject, v(5.0, 5.0, 2.0), v(-1.0, 1.0, 0.0))?;
    assert_eq!(subject.drop(&slope, Vec3::Y)?, 0.0);
    // Built up the other way the slope hangs over by 45 degrees and drops to the floor of the body.
    assert!((slope.overhang(-Vec3::Y)? - PI / 4.0).abs() < 1e-12);
    assert!((subject.drop(&slope, -Vec3::Y)? - 5.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_ball_that_passes_a_sharp_edge() -> Result<()> {
    // A floor with a step 2 mm high, 3 mm from the place: a ball of radius r stands 3 mm beside its edge and r - 2 mm
    // above it, so it has room up to r = 13 / 4.
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(30.0, 10.0, 2.0))?;
        let step = block(s, v(10.0, 0.0, 1.0), v(20.0, 10.0, 4.0))?;
        body::join(s, &[&plate, &step])
    })?;
    let subject = part.subject()?;
    let floor = spot(&subject, v(7.0, 5.0, 2.0), Vec3::Z)?;
    assert!(subject.is_reached(&floor, Vec3::Z, 2.0)? && subject.is_reached(&floor, Vec3::Z, 3.249)?);
    assert!(!subject.is_reached(&floor, Vec3::Z, 3.26)?);
    // Coming at 45 degrees over the step: the ball's centre passes the upper edge (10, 4) at the distance
    // (1 + r) / sqrt 2, and has room as long as that is at least r.
    let way = v(1.0, 0.0, 1.0);
    let passes = |r: f64| (1.0 + r) / 2f64.sqrt() >= r;
    for r in [0.5, 1.0, 2.4, 2.45, 2.9] {
        assert_eq!(subject.is_reached(&floor, way, r)?, passes(r), "{r}");
    }
    Ok(())
}
