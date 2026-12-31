// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the guitar templates: the outline as a spline, the pockets with their depths, holes and dimensions.

use super::guitar_templates::{BRIDGE, CONTROL_DEEP, KNOB_ROW, NECK_DEEP, PICKUP_DEEP, PICKUPS, THICK};
use crate::draw::{at, circle, line, rounded_rectangle};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    file::dxf::{self, Colour, Dimension, Document, Entity, LayerStyle, LineType, Measured, Polyline, Shape},
    sketch::Border,
};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

/// A closed spline through these points.
fn loop_through(points: &[(f64, f64)]) -> Result<Segment> {
    let points: Vec<Vec3> = points.iter().map(|&(x, y)| at(x, y)).collect();
    let spline = Spline::through_closed(&points).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

pub(super) fn outline(length: f64, waist: f64) -> Result<Segment> {
    let k = length / 440.0;
    let points = [
        (0.0, 0.0),
        (18.0, -100.0),
        (85.0, -162.0),
        (170.0, -148.0),
        (232.0, -waist),
        (300.0, -112.0),
        (370.0, -142.0),
        (408.0, -122.0),
        (376.0, -70.0),
        (370.0, 0.0),
        (380.0, 66.0),
        (428.0, 112.0),
        (405.0, 148.0),
        (330.0, 138.0),
        (248.0, waist + 4.0),
        (180.0, 140.0),
        (90.0, 166.0),
        (20.0, 100.0),
    ];
    loop_through(&points.map(|(x, y)| (x * k, y)))
}

/// Everything that goes into the file.
pub(super) fn drawing(length: f64, waist: f64, pickups: u32, knobs: u32) -> Result<Document> {
    let mut document = Document::default();
    for (name, colour) in
        [("BODY", 7), ("NECK", 1), ("PICKUPS", 3), ("CONTROL", 4), ("DRILL", 5), ("CENTRE", 6), ("DIMENSIONS", 8)]
    {
        let mut layer = LayerStyle::new(name);
        layer.colour = Colour::Index(colour);
        if name == "CENTRE" {
            layer.linetype = "DASHED".into();
        }
        document.layers.push(layer);
    }
    document.linetypes.push(LineType { name: "DASHED".into(), about: "dashed __ __".into(), dashes: vec![12.0, -5.0] });
    // A thickness below zero is how deep a tool goes into the wood.
    let mut add = |layer: &str, deep: f64, shape: Shape| {
        document.entities.push(Entity { thickness: -deep, ..Entity::new(layer, shape) });
    };
    let closed = |border: &Border| -> Result<Shape> {
        let corners = dxf::outline(border.iter().map(|(_, piece)| piece))?;
        Ok(Shape::Polyline(Polyline { place: Frame::WORLD, corners, closed: true, width: 0.0 }))
    };
    let body = outline(length, waist)?;
    add("BODY", THICK, Shape::Curve(body));
    let cavity = [(55.0, -64.0), (62.0, -116.0), (128.0, -124.0), (150.0, -88.0), (105.0, -60.0)];
    add("CONTROL", CONTROL_DEEP, Shape::Curve(loop_through(&cavity)?));
    add("NECK", NECK_DEEP, closed(&rounded_rectangle(at(290.0, -28.0), at(400.0, 28.0), 6.0)?)?);
    for &x in PICKUPS[pickups as usize - 1] {
        add("PICKUPS", PICKUP_DEEP, closed(&rounded_rectangle(at(x - 18.0, -46.0), at(x + 18.0, 46.0), 8.0)?)?);
    }
    for i in 0..knobs {
        add("DRILL", THICK - CONTROL_DEEP / 2.0, hole(78.0 + 26.0 * f64::from(i), KNOB_ROW, 5.0));
    }
    for i in 0..6 {
        add("DRILL", 12.0, hole(BRIDGE, -26.25 + 10.5 * f64::from(i), 1.6));
    }
    add("CENTRE", 0.0, Shape::Curve(line(at(6.0, 0.0), at(284.0, 0.0))?));
    Ok(document)
}

fn hole(x: f64, y: f64, radius: f64) -> Shape {
    Shape::Curve(circle(at(x, y), radius)[0].1.clone())
}

/// The points of the outline that lie furthest to the left, right, front and back.
pub(super) fn extremes(body: &Segment) -> Result<[Vec3; 4]> {
    let places = body.facets(1e-5, &[]).map_err(|error| Error::refused(error.to_string()))?;
    let points: Vec<Vec3> = places.iter().map(|&t| body.curve.point(t)).collect();
    let most = |f: fn(Vec3) -> f64| {
        points.iter().copied().max_by(|a, b| f(*a).total_cmp(&f(*b))).ok_or_else(|| Error::broken("an empty outline"))
    };
    Ok([most(|p| -p.x)?, most(|p| p.x)?, most(|p| -p.y)?, most(|p| p.y)?])
}

pub(super) fn dimensions(document: &mut Document, pickups: u32) -> Result<()> {
    let Some(Shape::Curve(body)) = document.entities.first().map(|entity| entity.shape.clone()) else {
        return Err(Error::broken("the outline comes first"));
    };
    let [left, right, front, back] = extremes(&body)?;
    let mut add = |kind: Measured| {
        let (words, style) = (String::new(), "Standard".into());
        let dimension = Dimension { plane: Frame::WORLD, kind, words, words_at: None, style, picture: None };
        document.entities.push(Entity::new("DIMENSIONS", Shape::Dimension(dimension)));
    };
    add(Measured::Linear { from: left, to: right, line: at(0.0, front.y - 45.0), angle: 0.0 });
    add(Measured::Linear { from: front, to: back, line: at(left.x - 45.0, 0.0), angle: FRAC_PI_2 });
    add(Measured::Linear { from: at(400.0, -28.0), to: at(400.0, 28.0), line: at(490.0, 0.0), angle: FRAC_PI_2 });
    let spots = PICKUPS[pickups as usize - 1];
    let (from, to) = if pickups == 1 { (BRIDGE, spots[0]) } else { (spots[0], spots[1]) };
    add(Measured::Linear { from: at(from, 46.0), to: at(to, 46.0), line: at(from, 82.0), angle: 0.0 });
    Ok(())
}
