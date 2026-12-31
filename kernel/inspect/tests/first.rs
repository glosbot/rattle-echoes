// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rays, bends and walls on bodies whose numbers are known by hand.

use body::{Body, Shapes, cut, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use inspect::{Passes, Subject, Walls};
use num::{Result, Vec3};

fn block(shapes: &mut Shapes, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)
}

#[test]
fn a_ray_through_a_drilled_block() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(40.0, 30.0, 10.0))?;
    let end = |z| End { centre: Vec3::new(20.0, 15.0, z), radius: 5.0 };
    let bar = cone(&mut shapes, end(-1.0), end(11.0))?;
    let body = cut(&shapes, &plate, &[&bar])?;
    let faces = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &faces)?;
    let meets = subject.ray(Vec3::new(-10.0, 12.0, 5.0), Vec3::X * 3.0)?;
    let half = (25.0f64 - 9.0).sqrt();
    let expected = [10.0, 30.0 - half, 30.0 + half, 50.0];
    assert_eq!(meets.len(), 4, "{meets:?}");
    for (meet, t) in meets.iter().zip(expected) {
        assert!((meet.t - t).abs() < 1e-12, "{} {t}", meet.t);
    }
    let passes: Vec<Passes> = meets.iter().map(|meet| meet.passes).collect();
    assert_eq!(passes, [Passes::In, Passes::Out, Passes::In, Passes::Out]);
    // Along the top face, through the hole
    let along = subject.ray(Vec3::new(-10.0, 15.0, 10.0), Vec3::X)?;
    assert_eq!(along.len(), 2, "{along:?}");
    assert!((along[0].t - 10.0).abs() < 2e-6 && (along[0].until.unwrap() - 25.0).abs() < 2e-6, "{along:?}");
    // Along the axis of the hole nothing is met; tangent to the hole it touches
    assert!(subject.ray(Vec3::new(20.0, 15.0, -10.0), Vec3::Z)?.is_empty());
    let touch = subject.ray(Vec3::new(-10.0, 20.0, 5.0), Vec3::X)?;
    let passes: Vec<Passes> = touch.iter().map(|meet| meet.passes).collect();
    assert_eq!(passes, [Passes::In, Passes::Touches, Passes::Out], "{touch:?}");
    // Through a corner to the opposite one
    let corner = subject.ray(Vec3::new(-4.0, -3.0, -1.0), Vec3::new(4.0, 3.0, 1.0))?;
    assert_eq!((corner[0].faces.len(), corner[0].passes), (3, Passes::In), "{corner:?}");
    // The hole leaves 15 - 5 = 10 mm above and below, and 15 mm to the ends
    for by in [Walls::Ray, Walls::Ball] {
        let thin = subject.thinnest(by, 1.5, Subject::TURN, 3, 5.0)?;
        assert!((thin[0].thickness - 10.0).abs() < 1e-7, "{by:?} {thin:?}");
    }
    Ok(())
}

#[test]
fn bends_and_walls_of_round_bodies() -> Result<()> {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::new(1.0, 2.0, 3.0), 7.0)?;
    let inner = sphere(&mut shapes, Vec3::new(1.5, 2.0, 3.0), 5.0)?;
    let body = cut(&shapes, &ball, &[&inner])?;
    let faces = topology(&shapes, &body)?;
    let subject = Subject::new(&shapes, &body, &faces)?;
    let map = subject.map(1.0, None, |spot| Ok(subject.bend(spot)?.map(|bend| bend.mean())))?;
    assert!((map.most().unwrap().value - 1.0 / 7.0).abs() < 1e-12);
    assert!((map.least().unwrap().value + 1.0 / 5.0).abs() < 1e-12);
    for by in [Walls::Ray, Walls::Ball] {
        let thin = subject.thinnest(by, 1.0, Subject::TURN, 1, 1.0)?;
        assert!((thin[0].thickness - 1.5).abs() < 1e-7, "{by:?} {thin:?}");
    }
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0)?;
    let faces = topology(&shapes, &ring)?;
    let subject = Subject::new(&shapes, &ring, &faces)?;
    let map = subject.map(1.0, None, |spot| Ok(subject.wall(spot, Walls::Ball)?.map(|wall| wall.thickness)))?;
    assert!((map.least().unwrap().value - 6.0).abs() < 1e-6, "{:?}", map.least());
    assert!((map.most().unwrap().value - 6.0).abs() < 1e-6, "{:?}", map.most());
    let gauss = map.readings.iter().map(|r| subject.bend(&r.spot).map(|b| b.unwrap().gauss() * r.spot.area));
    // Gauss and Bonnet: the bend of a whole ring adds up to nothing
    let sum: f64 = gauss.sum::<Result<f64>>()?;
    assert!(sum.abs() < 0.05, "{sum}");
    let sun = subject.ray(Vec3::new(-20.0, 0.5, 0.25), Vec3::X)?;
    assert_eq!(sun.len(), 4);
    Ok(())
}
