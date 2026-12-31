// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the dropout: the outline of the plate, its centre lines and its dimensions.

use super::bicycle_dropout::{CHAIN, HUB, REACH};
use crate::draw::{at, circle, line, polygon};
use echoes_kernel::{
    Error, Frame, Result, Vec3, area,
    file::dxf::{Colour, Dimension, Document, Entity, LayerStyle, LineType, Measured, Shape},
    sketch::Border,
};
use std::f64::consts::FRAC_PI_2;

/// The radius of the hanger lobe and half the width of a tube tab.
const LOBE: f64 = 11.0;
const TAB: f64 = 8.5;

pub(super) fn way(angle: f64) -> Vec3 {
    at(angle.cos(), angle.sin())
}

/// A strip with round ends from one point to another, as closed loops for the union.
fn strip(from: Vec3, to: Vec3, half: f64) -> Result<Vec<Border>> {
    let along = (to - from).unit().ok_or_else(|| Error::argument("a strip without length"))?;
    let side = at(-along.y, along.x) * half;
    let body = polygon(&[from - side, to - side, to + side, from + side])?;
    Ok(vec![body, circle(to, half)])
}

/// Every loop with numbers of its own, as the area functions want them.
fn numbered(loops: Vec<Border>) -> Vec<Border> {
    let mut next = 0;
    loops
        .into_iter()
        .map(|one| {
            one.into_iter()
                .map(|(_, piece)| {
                    next += 1;
                    (next, piece)
                })
                .collect()
        })
        .collect()
}

pub(super) struct Places {
    pub hanger: Vec3,
    pub chain: Vec3,
    pub seat: Vec3,
}

pub(super) fn places(drop: f64, stay: f64) -> Places {
    Places { hanger: at(-6.0, -drop), chain: way(CHAIN.to_radians()) * REACH, seat: way(stay) * REACH }
}

/// The outline of the plate: the union of hub, tabs and hanger, without the slot and the holes.
pub(super) fn outline(slot: f64, p: &Places) -> Result<Vec<Border>> {
    let mut loops = vec![circle(at(0.0, 0.0), HUB), circle(p.hanger, LOBE)];
    loops.extend(strip(at(0.0, 0.0), p.chain, TAB)?);
    loops.extend(strip(at(0.0, 0.0), p.seat, TAB)?);
    loops.extend(strip(at(0.0, 0.0), p.hanger, 9.0)?);
    let union = area::join(&numbered(loops))?;
    let [outer] = &union[..] else { return Err(Error::broken("the parts of the plate hang together")) };
    // The slot opens downwards and forwards, the axle sits at its upper end.
    let out = way(-55f64.to_radians());
    let side = at(-out.y, out.x) * (slot / 2.0);
    let far = out * 40.0;
    let mut holes = vec![polygon(&[side * -1.0, far - side, far + side, side])?, circle(at(0.0, 0.0), slot / 2.0)];
    holes.push(circle(p.hanger, 5.0));
    holes.push(circle(p.chain * (44.0 / REACH), 3.0));
    holes.push(circle(p.seat * (44.0 / REACH), 3.0));
    let areas = area::cut(&numbered(vec![outer.borders[0].clone()]), &numbered(holes))?;
    let [plate] = &areas[..] else { return Err(Error::broken("the plate stays in one piece")) };
    Ok(plate.borders.clone())
}

/// The layers, the centre lines and the dimensions, added to the outline of the face.
pub(super) fn annotate(document: &mut Document, p: &Places, stay: f64) -> Result<()> {
    for (name, colour) in [("CENTRE", 1), ("DIMENSIONS", 8)] {
        let mut layer = LayerStyle::new(name);
        layer.colour = Colour::Index(colour);
        if name == "CENTRE" {
            layer.linetype = "CHAIN".into();
        }
        document.layers.push(layer);
    }
    document.linetypes.push(LineType {
        name: "CHAIN".into(),
        about: "long dash, dot".into(),
        dashes: vec![8.0, -2.0, 1.5, -2.0],
    });
    let chain_hole = p.chain * (44.0 / REACH);
    let seat_hole = p.seat * (44.0 / REACH);
    for (centre, radius) in [(at(0.0, 0.0), 9.0), (p.hanger, 8.0), (chain_hole, 6.0), (seat_hole, 6.0)] {
        for half in [Vec3::X * radius, Vec3::Y * radius] {
            let piece = line(centre - half, centre + half)?;
            document.entities.push(Entity::new("CENTRE", Shape::Curve(piece)));
        }
    }
    let mut add = |kind: Measured, words_at: Option<Vec3>| {
        let dimension = Dimension {
            plane: Frame::WORLD,
            kind,
            words: String::new(),
            words_at,
            style: "Standard".into(),
            picture: None,
        };
        document.entities.push(Entity::new("DIMENSIONS", Shape::Dimension(dimension)));
    };
    let zero = at(0.0, 0.0);
    // Height of the hanger hole below the axle, and the distance to the seat stay hole.
    add(Measured::Linear { from: zero, to: p.hanger, line: at(-34.0, 0.0), angle: FRAC_PI_2 }, None);
    let off = at(-stay.sin(), stay.cos()) * 18.0;
    add(Measured::Aligned { from: zero, to: seat_hole, line: seat_hole + off }, None);
    let chain = CHAIN.to_radians();
    add(Measured::Angle { corner: zero, from: chain_hole, to: seat_hole, arc: way((chain + stay) / 2.0) * 93.0 }, None);
    // The words of the small sizes stand beside the plate, where nothing else is.
    add(Measured::Radius { centre: zero, on: way(170f64.to_radians()) * HUB }, Some(at(-46.0, 12.0)));
    let lean = way(-20f64.to_radians()) * 5.0;
    add(Measured::Diameter { ends: [p.hanger - lean, p.hanger + lean] }, Some(p.hanger + at(26.0, -16.0)));
    // Where the two welding holes lie, counted from the axle.
    add(Measured::Ordinate { zero, point: chain_hole, end: at(chain_hole.x, -25.0), along_x: true }, None);
    add(Measured::Ordinate { zero, point: seat_hole, end: at(seat_hole.x + 17.0, seat_hole.y), along_x: false }, None);
    Ok(())
}
