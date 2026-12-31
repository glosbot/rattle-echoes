// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places spread over a body, maps of values on them, and the climb to the best place near one.

mod help;

use help::*;
use inspect::{Map, Toward};
use num::{Fault, Result, Vec3};
use std::f64::consts::PI;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

#[test]
fn places_lie_on_the_faces_and_their_areas_add_up() -> Result<()> {
    let part = made(|s| block(s, Vec3::ZERO, v(10.0, 20.0, 30.0)))?;
    let subject = part.subject()?;
    for spacing in [0.7, 3.0, 100.0] {
        let spots = subject.spots(spacing, None)?;
        let area: f64 = spots.iter().map(|spot| spot.area).sum();
        assert!((area - 2200.0).abs() < 1e-9, "{spacing} {area}");
        for spot in &spots {
            assert!(subject.nearest(spot.point)?.distance < 1e-9);
        }
        for face in 0..6 {
            assert!(spots.iter().any(|spot| spot.face == face), "{spacing} {face}");
        }
    }
    assert!(subject.spots(1.0, Some(&[0]))?.iter().all(|spot| spot.face == 0));
    for spacing in [0.0, -1.0, f64::NAN] {
        assert_eq!(subject.spots(spacing, None).unwrap_err().fault, Fault::Argument);
    }
    assert_eq!(subject.spots(1e-4, None).unwrap_err().fault, Fault::Limit);
    assert_eq!(subject.spots(1.0, Some(&[6])).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn numbers_of_a_map() -> Result<()> {
    // The height of a ball of radius 10 over its surface: from -10 to 10, the mean 0, half the area above 0.
    let part = made(|s| feature::sphere(s, Vec3::ZERO, 10.0))?;
    let subject = part.subject()?;
    let map = subject.map(0.5, None, |spot| Ok((spot.point.z > -11.0).then_some(spot.point.z)))?;
    let full = 4.0 * PI * 100.0;
    assert!((map.area() - full).abs() < 0.002 * full);
    assert!(map.mean().expect("a mean").abs() < 0.05);
    assert!((map.area_between(0.0, 11.0) - full / 2.0).abs() < 0.01 * full);
    assert!((map.least().expect("a place").value + 10.0).abs() < 0.02);
    let top = map.largest(3, 5.0);
    assert!(top[0].value > 9.98 && top.windows(2).all(|pair| pair[0].value >= pair[1].value));
    assert!(top.iter().all(|a| top.iter().all(|b| a == b || (a.spot.point - b.spot.point).length() >= 5.0)));
    assert!(map.smallest(0, 1.0).is_empty());
    let empty = subject.map(5.0, None, |_| Ok(None))?;
    assert!(empty.readings.is_empty() && (empty.without - full).abs() < 0.01 * full);
    assert!(Map::default().mean().is_none() && Map::default().least().is_none() && Map::default().most().is_none());
    Ok(())
}

#[test]
fn a_climb_to_the_top_of_a_ball_and_to_the_edge_of_a_face() -> Result<()> {
    let part = made(|s| feature::sphere(s, Vec3::ZERO, 10.0))?;
    let subject = part.subject()?;
    let start = subject.spot(0, v(6.0, 0.0, 8.0))?;
    let best = subject.climb(&start, 1.0, Toward::Most, |spot| Ok(Some(spot.point.z)))?.expect("a place");
    assert!((best.value - 10.0).abs() < 1e-9, "{}", best.value);
    assert!(subject.climb(&start, 1.0, Toward::Most, |_| Ok(None))?.is_none());
    // On a flat face the search ends at the border and does not leave it.
    let block_ = made(|s| block(s, Vec3::ZERO, v(10.0, 10.0, 2.0)))?;
    let subject = block_.subject()?;
    let start = spot(&subject, v(5.0, 5.0, 2.0), Vec3::Z)?;
    let best = subject.climb(&start, 2.0, Toward::Most, |spot| Ok(Some(spot.point.x + spot.point.y)))?;
    let best = best.expect("a place");
    assert!((best.value - 20.0).abs() < 1e-4, "{best:?}");
    assert!(best.spot.point.z == 2.0);
    Ok(())
}
