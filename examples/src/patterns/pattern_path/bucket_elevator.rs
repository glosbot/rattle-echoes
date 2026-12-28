// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bucket elevator: the links of the chain turn with the wheels, the buckets hang upright all the way round.

use crate::draw::{at, block, line, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join, measure, moved,
    pattern::{self, Along, Distance, along, copies},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bucket_elevator",
    name: "Bucket elevator",
    about: "An endless chain over two wheels carries buckets up. The same path is used twice: the links of the chain \
            are copies that turn with it, and the buckets are copies that keep their direction, so that nothing falls \
            out when they go over the top.",
    look_at: "The yellow bucket and the yellow link are the ones that are drawn. Run the chain with its slider: links \
              tip over the wheels, buckets never do.",
    variants: &["along a curve or a chain of edges, turning with it or not"],
    settings: &[
        Setting::length("height", "From wheel to wheel", 360.0, 280.0, 460.0),
        Setting::count("buckets", "Buckets", 9, 6, 11),
        Setting::length("run", "Run of the chain", 0.0, 0.0, 200.0),
    ],
    build,
};

/// The radius of the chain around the wheels, and the wanted length of a link.
const R: f64 = 90.0;
const LINK: f64 = 26.0;

/// The chain: up on the right, over the top wheel, down and under the bottom wheel. It faces the front.
fn chain(height: f64) -> Result<Vec<Segment>> {
    let round = |z: f64, from: f64| {
        let frame = Frame { origin: Vec3::Z * z, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        Segment { curve: Curve::Circle { frame, radius: R }, start: from, end: from + PI }
    };
    let up = |x: f64, from: f64, to: f64| line(Vec3::new(x, 0.0, from), Vec3::new(x, 0.0, to));
    Ok(vec![up(R, 0.0, height)?, round(height, 0.0), up(-R, height, 0.0)?, round(0.0, PI)])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let height = values.number("height")?;
    let buckets = values.count("buckets")?;
    let run = values.number("run")?;
    let path = chain(height)?;
    let length: f64 = path.iter().map(Segment::length).sum();
    stage.proof("Length of the chain", length, "mm", 2.0 * height + TAU * R);
    // A whole number of links from bucket to bucket, so that every bucket hangs on a pin.
    let each = (length / f64::from(buckets) / LINK).round();
    let links = buckets * each as u32;
    let pitch = length / f64::from(links);

    stage.step("Stand", "A foot, a post behind the chain and the two wheels on their axles.");
    stand(stage, height)?;

    let straight = |way: f64, turns: bool| -> Result<Matrix> {
        if way.rem_euclid(length) < 0.001 {
            return Ok(Matrix::IDENTITY);
        }
        let one = Along { path: &path, count: 2, distance: Distance::Step(way), start: 0.0, symmetric: false, turns };
        Ok(along(&one)?[1])
    };
    let around = |count: u32, start: f64, turns: bool| {
        along(&Along { path: &path, count, distance: Distance::Whole, start, symmetric: false, turns })
    };

    stage.step("One link", "Two flat plates, one in front of the chain's middle and one behind it, and a pin.");
    let (plates, pin) = link(&mut stage.shapes, pitch)?;
    let first = straight(run, true)?;
    let link_one = moved(&mut stage.shapes, &plates, &first)?;
    let pin_one = moved(&mut stage.shapes, &pin, &first)?;
    stage.show("The link that is drawn", Look::Yellow, link_one.clone())?;

    stage.step("Chain", format!("{links} links, {pitch:.1} mm long, share the path. Each turns with it."));
    let places = around(links, run.rem_euclid(length), true)?;
    let made = copies(&mut stage.shapes, &link_one, &places[1..])?;
    stage.show("Links", Look::Steel, together(&made)?)?;
    let pins = copies(&mut stage.shapes, &pin_one, &places)?;
    stage.show("Pins", Look::Brass, together(&pins)?)?;

    stage.step("One bucket", "A tapered box with two straps that hang on a long pin.");
    let bucket = bucket(&mut stage.shapes)?;
    let start = Vec3::new(R, 0.0, 0.0);
    let hang = measure(&stage.shapes, &bucket)?.centre.z;
    // The bucket is only shifted to the pin, never turned.
    let first = straight(run, false)?;
    let bucket = moved(&mut stage.shapes, &bucket, &first)?;
    stage.show("The bucket that is drawn", Look::Yellow, bucket.clone())?;

    stage.step("Buckets", format!("{buckets} places on the same path, this time without turning."));
    let places = around(buckets, run.rem_euclid(length), false)?;
    let made = copies(&mut stage.shapes, &bucket, &places[1..])?;
    let one = measure(&stage.shapes, &bucket)?.volume;
    let turned = around(buckets, run.rem_euclid(length), true)?;
    // A second way to the same: where the pins go when they turn, and every bucket hangs as deep below its pin.
    let pin_at = straight(run, false)?.point(start);
    let pins = turned.iter().map(|place| place.point(pin_at).z + hang);
    let expected = pins.sum::<f64>() / f64::from(buckets);
    let mut heights = measure(&stage.shapes, &bucket)?.centre.z;
    for body in &made {
        heights += measure(&stage.shapes, body)?.centre.z;
    }
    stage.proof("Mean height of the middles of the buckets", heights / f64::from(buckets), "mm", expected);
    let made = together(&made)?;
    stage.proof("Volume of the copies", measure(&stage.shapes, &made)?.volume, "mm³", f64::from(buckets - 1) * one);
    stage.show("Buckets", Look::Red, made)
}

/// A link at the start of the path, going up, and the pin at its lower end.
fn link(shapes: &mut Shapes, pitch: f64) -> Result<(Body, Body)> {
    let half = pitch / 2.0 - 1.0;
    let outline = polygon(&[
        at(R - 6.0, -half + 4.0),
        at(R - 2.0, -half),
        at(R + 2.0, -half),
        at(R + 6.0, -half + 4.0),
        at(R + 6.0, half - 4.0),
        at(R + 2.0, half),
        at(R - 2.0, half),
        at(R - 6.0, half - 4.0),
    ])?;
    let mut plates = Vec::new();
    for y in [-4.0, 7.0] {
        let place = Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        plates.push(raise(shapes, &place, std::slice::from_ref(&outline), 3.0)?);
    }
    let low = Vec3::new(R, 0.0, -pitch / 2.0);
    let pin = rod(shapes, low - Vec3::Y * 8.0, low + Vec3::Y * 8.0, 2.8)?;
    Ok((together(&plates)?, pin))
}

/// The bucket below the start of the path, in front of the chain.
fn bucket(shapes: &mut Shapes) -> Result<Body> {
    let side = |shapes: &mut Shapes, y: f64, deep: f64, corners: [(f64, f64); 4]| -> Result<Body> {
        let corners: Vec<Vec3> = corners.iter().map(|(x, z)| at(R + x, *z)).collect();
        let place = Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        raise(shapes, &place, &[polygon(&corners)?], deep)
    };
    let outside = side(shapes, -11.0, 46.0, [(-19.0, -68.0), (19.0, -68.0), (29.0, -22.0), (-29.0, -22.0)])?;
    let inside = side(shapes, -15.0, 38.0, [(-16.0, -64.0), (16.0, -64.0), (26.0, -18.0), (-26.0, -18.0)])?;
    let shell = cut(shapes, &outside, &[&inside])?;
    let mut parts = vec![shell];
    for y in [-57.0, -14.0] {
        parts.push(block(shapes, Vec3::new(R - 3.0, y, -26.0), Vec3::new(R + 3.0, y + 3.0, 3.0))?);
    }
    parts.push(rod(shapes, Vec3::new(R, -60.0, 0.0), Vec3::new(R, -7.0, 0.0), 3.6)?);
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

fn stand(stage: &mut Stage, height: f64) -> Result<()> {
    let floor = -R - 90.0;
    let shapes = &mut stage.shapes;
    let foot = block(shapes, Vec3::new(-130.0, -75.0, floor - 14.0), Vec3::new(130.0, 70.0, floor))?;
    let post = block(shapes, Vec3::new(-26.0, 26.0, floor), Vec3::new(26.0, 44.0, height + 30.0))?;
    stage.show("Foot", Look::Grey, foot)?;
    stage.show("Post", Look::Green, post)?;
    let (mut wheels, mut axles) = (Vec::new(), Vec::new());
    for z in [0.0, height] {
        let middle = Vec3::Z * z;
        let shapes = &mut stage.shapes;
        let disc = rod(shapes, middle - Vec3::Y * 2.0, middle + Vec3::Y * 2.0, R - 8.0)?;
        let window = rod(shapes, middle + Vec3::new(42.0, -4.0, 0.0), middle + Vec3::new(42.0, 4.0, 0.0), 20.0)?;
        let round = echoes_kernel::Axis { origin: middle, direction: Vec3::Y };
        let windows = copies(shapes, &window, &pattern::circle(&round, 5, TAU, false)?)?;
        wheels.push(cut(shapes, &disc, &windows.iter().collect::<Vec<_>>())?);
        axles.push(rod(shapes, middle - Vec3::Y * 9.0, middle + Vec3::Y * 46.0, 10.0)?);
    }
    stage.show("Wheels", Look::Blue, together(&wheels)?)?;
    stage.show("Axles", Look::Black, together(&axles)?)
}
