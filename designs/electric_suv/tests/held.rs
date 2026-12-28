// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The check that every part is held by others: it has to find what stands in the air, and nothing else.

use electric_suv::drawing::at;
use electric_suv::held::{REACH, loose};
use electric_suv::kit::{Car, Stage, Tag, tag};
use electric_suv::looks::Look;

type Done = Result<(), Box<dyn std::error::Error>>;

fn plate(name: &'static str) -> Tag {
    tag(name, Look::Steel, Stage::Frame, 0)
}

/// Two plates, the upper one so far over the lower one, and on both sides a pin in the upper one.
fn stack(gap: f64) -> echoes_kernel::Result<Car> {
    let mut car = Car::default();
    car.block(plate("lower"), (-50.0, -50.0, 0.0), (50.0, 50.0, 10.0))?;
    car.block(plate("upper"), (-50.0, -50.0, 10.0 + gap), (50.0, 50.0, 20.0 + gap))?;
    car.both(|car| car.rod(plate("pin"), at(0.0, 30.0, 20.0 + gap), at(0.0, 30.0, 60.0 + gap), (4.0, 4.0)))?;
    Ok(car)
}

#[test]
fn parts_that_touch_or_almost_touch_are_held() -> Done {
    for gap in [0.0, 0.2, REACH - 0.01] {
        let found = loose(&stack(gap)?)?;
        assert!(found.is_empty(), "{gap}: {found:?}");
    }
    Ok(())
}

#[test]
fn a_part_in_the_air_is_named_with_what_hangs_on_it() -> Done {
    let found = loose(&stack(REACH + 0.01)?)?;
    assert_eq!(found.len(), 1, "{found:?}");
    // The lower plate is less than the upper one with its pins, and the greater net counts as the car
    assert_eq!(found[0].parts, [0], "{found:?}");
    assert!(found[0].names.contains("lower"), "{found:?}");
    Ok(())
}
