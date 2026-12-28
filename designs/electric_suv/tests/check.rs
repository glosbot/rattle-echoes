// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The check itself: it has to find what is wrong, and nothing else.

use echoes_kernel::{Matrix, Vec3, moved};
use electric_suv::check::{check, overlap};
use electric_suv::drawing::at;
use electric_suv::kit::{Car, Stage, Tag, tag};
use electric_suv::looks::Look;
use electric_suv::solids::one;

type Done = Result<(), Box<dyn std::error::Error>>;

fn plate(name: &'static str) -> Tag {
    tag(name, Look::Steel, Stage::Frame, 0)
}

/// Two plates of 100 x 100 x 10, the upper one `deep` in the lower one.
fn pressed(deep: f64) -> echoes_kernel::Result<Car> {
    let mut car = Car::default();
    car.block(plate("lower"), (0.0, 0.0, 0.0), (100.0, 100.0, 10.0))?;
    car.block(plate("upper"), (0.0, 0.0, 10.0 - deep), (100.0, 100.0, 20.0 - deep))?;
    Ok(car)
}

#[test]
fn plates_that_touch_share_nothing() -> Done {
    let found = check(&pressed(0.0)?)?;
    assert!(found.shared.is_empty(), "{}", found.text);
    Ok(())
}

#[test]
fn a_flat_overlap_is_found() -> Done {
    for deep in [0.04, 0.002, 0.000_2] {
        let found = check(&pressed(deep)?)?;
        assert_eq!(found.shared.len(), 1, "{deep}: {}", found.text);
        let volume = found.shared[0].volume;
        assert!((volume - 10_000.0 * deep).abs() < 0.05, "{deep}: {volume}");
    }
    Ok(())
}

#[test]
fn an_overlap_on_the_left_is_the_mirror_image() -> Done {
    let mut car = Car::default();
    car.both(|car| {
        // Neither wedge is its own mirror image, and what they share lies aside of both middles
        let low = [(0.0, 200.0), (100.0, 200.0), (0.0, 260.0)];
        car.prism(plate("one"), electric_suv::drawing::Axis::Z, &low, 0.0, 10.0)?;
        let high = [(0.0, 250.0), (100.0, 320.0), (0.0, 330.0)];
        car.prism(plate("two"), electric_suv::drawing::Axis::Z, &high, 0.0, 10.0)
    })?;
    let found = check(&car)?;
    assert_eq!(found.shared.len(), 2, "{}", found.text);
    let places: Vec<Vec3> = found.shared.iter().map(|shared| shared.at).collect();
    assert!((places[0] - at(places[1].x, -places[1].y, places[1].z)).length() < 1e-9, "{places:?}");
    assert!(places.iter().all(|place| (250.0..260.0).contains(&place.y.abs())), "{places:?}");
    Ok(())
}

#[test]
fn an_open_body_is_refused() -> Done {
    let mut car = pressed(0.0)?;
    car.bodies[0].mesh.triangles.pop();
    car.bodies[0].mesh.surfaces.pop();
    let error = check(&car).err().ok_or("an open body went through")?;
    assert!(error.to_string().contains("open"), "{error}");
    Ok(())
}

/// Two plates that do not touch are two solids in the STEP file, and must not count as one part. Equal parts share
/// their body, so both are named.
#[test]
fn a_part_of_two_pieces_is_named() -> Done {
    let mut car = pressed(0.0)?;
    let far = moved(&mut car.shapes, &car.bodies[0], &Matrix { origin: at(500.0, 0.0, 0.0), ..Matrix::IDENTITY })?;
    car.bodies[0] = one(&car.shapes, &[car.bodies[0].clone(), far])?;
    let found = check(&car)?;
    assert_eq!(found.scattered, [0, 1], "{}", found.text);
    assert!(found.text.contains("SCATTERED lower: 2 pieces"), "{}", found.text);
    Ok(())
}

/// Round edges store the curves where they end, by the numbers of their surfaces. What one pair leaves behind must not
/// reach the next one, also when the first one ends with an error.
#[test]
fn a_pair_leaves_nothing_behind_for_the_next_one() -> Done {
    let mut car = Car::default();
    for i in 0..3 {
        let (x, size) = (200.0 * f64::from(i), 30.0 + f64::from(i));
        car.soft(plate("cushion"), (x, 0.0, 0.0), (x + 90.0, size, size), 6.0)?;
        car.soft(plate("pad"), (x + 20.0, 5.0, size - 9.0), (x + 70.0, size + 15.0, size + 20.0), 5.0)?;
    }
    let mut shapes = car.shapes.clone();
    let before = (shapes.surfaces.len(), shapes.borders.clone());
    // To move a pad takes new surfaces and new curves
    let mut more = shapes.clone();
    let by = Matrix { origin: at(0.0, 0.0, 5.0), ..Matrix::IDENTITY };
    moved(&mut more, &car.bodies[car.parts[3].body], &by)?;
    assert!(
        more.surfaces.len() > before.0 && more.borders.len() > before.1.len(),
        "{} surfaces and {} curves, nothing to leave behind",
        more.surfaces.len() - before.0,
        more.borders.len() - before.1.len()
    );
    // The pad of the second pair is open, so that this pair ends with an error after the pad was moved
    let pad = car.parts[3].body;
    car.bodies[pad].mesh.triangles.pop();
    car.bodies[pad].mesh.surfaces.pop();
    for i in 0..3 {
        let pair = (2 * i, 2 * i + 1);
        let found = overlap(&car, &mut shapes, pair);
        assert_eq!(shapes.surfaces.len(), before.0, "surfaces after pair {i}");
        assert!(shapes.borders == before.1, "{} curves after pair {i}, not {}", shapes.borders.len(), before.1.len());
        if i == 1 {
            assert!(found.is_err(), "an open pad went through");
            continue;
        }
        let alone = overlap(&car, &mut car.shapes.clone(), pair)?;
        assert!(alone.0 > 1_000.0 && found? == alone, "pair {i}");
    }
    Ok(())
}
