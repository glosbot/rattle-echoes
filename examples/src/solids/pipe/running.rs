// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the bicycle that turn or carry the rider: wheels, cranks and saddle.

use super::bicycle::{CRANK, FRONT, REAR, SEAT, p, tube};
use super::{plain, section_area};
use crate::draw::{arc, at, border, line, raise, rod, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    measure,
    solid::{Pipe, PipeSection, pipe, torus},
};
use std::f64::consts::{PI, TAU};

pub(super) fn wheels(stage: &mut Stage) -> Result<()> {
    stage.step("Wheels", "Rims are hollow square pipes along circles, tyres full round ones; spokes are thin rods.");
    for (name, centre) in [("Rear", REAR), ("Front", FRONT)] {
        let centre = p(centre, 0.0);
        let frame = Frame::new(centre, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("the plane of a wheel"))?;
        let circle = |radius| [Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }];
        let way = -Vec3::Y;
        let tyre = torus(&mut stage.shapes, &Axis { origin: centre, direction: way }, 322.0, 17.0)?;
        stage.show(format!("{name} tyre"), Look::Black, tyre)?;
        let rim = circle(293.0);
        let rim = Pipe { wall: Some(2.0), ..plain(&rim, PipeSection::Square, 22.0) };
        let rim = pipe(&mut stage.shapes, &rim)?;
        let volume = measure(&stage.shapes, &rim)?.volume;
        let area = section_area(PipeSection::Square, 22.0, Some(2.0));
        stage.proof(format!("Volume of the {} rim", name.to_lowercase()), volume, "mm³", area * TAU * 293.0);
        stage.show(format!("{name} rim"), Look::Aluminium, rim)?;
        let mut spokes = Vec::new();
        for i in 0..10 {
            let angle = TAU * f64::from(i) / 10.0;
            let way = Vec3::new(angle.cos(), 0.0, angle.sin());
            let side = Vec3::Y * if i % 2 == 0 { 24.0 } else { -24.0 };
            spokes.push(rod(&mut stage.shapes, centre + way * 30.0 + side, centre + way * 281.0, 1.8)?);
        }
        stage.show(format!("{name} spokes"), Look::Steel, together(&spokes)?)?;
        let axle = rod(&mut stage.shapes, centre - Vec3::Y * 68.0, centre + Vec3::Y * 68.0, 6.0)?;
        stage.show(format!("{name} axle"), Look::Steel, axle)?;
        let mut flanges = Vec::new();
        for side in [-1.0, 1.0] {
            let flange = centre + Vec3::Y * 24.0 * side;
            flanges.push(rod(&mut stage.shapes, flange - Vec3::Y * 3.0, flange + Vec3::Y * 3.0, 33.0)?);
        }
        stage.show(format!("{name} hub"), Look::Aluminium, together(&flanges)?)?;
    }
    Ok(())
}

pub(super) fn drive_and_saddle(stage: &mut Stage) -> Result<()> {
    stage.step("Cranks", "A chain wheel as a square ring with arms, and square cranks with a pedal each.");
    let hub = p(CRANK, -46.0);
    let frame = Frame::new(hub, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("the plane of the chain wheel"))?;
    let ring = [Segment { curve: Curve::Circle { frame, radius: 90.0 }, start: 0.0, end: TAU }];
    let ring = pipe(&mut stage.shapes, &plain(&ring, PipeSection::Square, 8.0))?;
    stage.show("Chain wheel", Look::Steel, ring)?;
    let mut arms = Vec::new();
    for i in 0..5 {
        let angle = TAU * f64::from(i) / 5.0 + 0.3;
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        arms.push(rod(&mut stage.shapes, hub + way * 14.0, hub + way * 86.0, 5.0)?);
    }
    stage.show("Arms of the chain wheel", Look::Steel, together(&arms)?)?;
    let mut cranks = Vec::new();
    for (side, way) in [(-1.0, Vec3::new(0.55, 0.0, -0.835)), (1.0, Vec3::new(-0.55, 0.0, 0.835))] {
        let start = p(CRANK, 62.0 * side);
        let end = start + way * 165.0;
        cranks.push(tube(&mut stage.shapes, start, end, PipeSection::Square, 18.0)?);
        let pedal = end + Vec3::Y * 40.0 * side;
        cranks.push(rod(&mut stage.shapes, end + Vec3::Y * 9.0 * side, pedal, 9.0)?);
    }
    cranks.push(rod(&mut stage.shapes, p(CRANK, -71.0), p(CRANK, 71.0), 8.0)?);
    for crank in cranks.iter().enumerate().take(4) {
        let (i, body) = (crank.0, crank.1.clone());
        stage.show(format!("Crank part {}", i + 1), if i % 2 == 0 { Look::Aluminium } else { Look::Black }, body)?;
    }
    stage.show("Crank axle", Look::Steel, cranks.remove(4))?;

    stage.step("Saddle", "A post, a round pipe in the seat tube, and a saddle pushed up from its outline.");
    let top = p((250.0, 835.0), 0.0);
    let post = tube(&mut stage.shapes, p(SEAT, 0.0), top, PipeSection::Round, 25.0)?;
    stage.show("Seat post", Look::Aluminium, post)?;
    let outline = border([
        arc(at(195.0, 0.0), 68.0, PI / 2.0, 1.5 * PI),
        line(at(195.0, -68.0), at(345.0, -16.0))?,
        arc(at(345.0, 0.0), 16.0, -PI / 2.0, PI / 2.0),
        line(at(345.0, 16.0), at(195.0, 68.0))?,
    ]);
    let level = Frame { origin: Vec3::new(0.0, 0.0, 835.0), ..Frame::WORLD };
    let saddle = raise(&mut stage.shapes, &level, &[outline], 26.0)?;
    stage.show("Saddle", Look::Red, saddle)
}
