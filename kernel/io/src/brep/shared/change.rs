// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies in another place, and written in the way that other programs expect.

use super::gather;
use crate::Error;
use crate::exact::{Body, Edge, Instance, Loop, Model, Product};
use crate::step::write::upright;
use geom::{Curve, Frame, Segment, Surface};
use num::Matrix;
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

/// A mirrored product of products counts anew for each of its places. More than this are refused.
const MOST: usize = 100_000;

/// The same body with every edge along its curve, every ellipse with the longer axis first, and every cone on the side
/// of its tip where it grows.
pub fn plain(body: &Body) -> Body {
    let mut body = body.clone();
    let mut turned = vec![false; body.edges.len()];
    for (edge, turned) in body.edges.iter_mut().zip(&mut turned) {
        if let Curve::Ellipse { frame, major, minor } = edge.curve.curve
            && major < minor
        {
            let frame = Frame { x: frame.y, y: -frame.x, ..frame };
            edge.curve.curve = Curve::Ellipse { frame, major: minor, minor: major };
            edge.curve.start -= FRAC_PI_2;
            edge.curve.end -= FRAC_PI_2;
        }
        if edge.curve.start > edge.curve.end {
            *turned = true;
            let Segment { curve, start, end } = edge.curve.clone();
            *edge = Edge { curve: Segment { curve, start: end, end: start }, start: edge.end, end: edge.start };
        }
    }
    for border in body.faces.iter_mut().flat_map(|face| &mut face.loops) {
        let Loop::Edges(sides) = border else { continue };
        sides.iter_mut().filter(|side| turned[side.edge as usize]).for_each(|side| side.forward = !side.forward);
    }
    for number in 0..body.faces.len() {
        let face = &body.faces[number];
        if let Surface::Cone { frame, radius, half_angle } = face.surface {
            let (frame, radius, half_angle) = upright(&frame, radius, half_angle, face, &body);
            body.faces[number].surface = Surface::Cone { frame, radius, half_angle };
        }
    }
    body
}

/// The body where a matrix puts it. `None` when the matrix does not keep shapes.
pub fn moved(body: &Body, matrix: &Matrix) -> Option<Body> {
    let is_mirror = matrix.even_scale()? < 0.0;
    let mut body = body.clone();
    for edge in &mut body.edges {
        edge.curve = edge.curve.moved(matrix)?;
    }
    body.corners.iter_mut().for_each(|corner| *corner = matrix.point(*corner));
    for face in &mut body.faces {
        face.surface = face.surface.moved(matrix)?;
        if is_mirror {
            face.loops.iter_mut().for_each(gather::turn);
        }
    }
    body.gap = gather::gap(&body);
    Some(body)
}

/// The same parts with every place that mirrors or enlarges worked into shapes of their own, so that all places only move
/// and turn: other programs refuse the rest, or make bodies that are turned inside out. Each product stands behind those
/// that are in it. The model has to be checked before, also for circles.
pub fn baked(model: &Model) -> Result<Model, Error> {
    let mut result = Model::default();
    let mut known: BTreeMap<(usize, Vec<u64>), usize> = BTreeMap::new();
    for &root in &model.roots {
        // What is waiting, behind what it needs first
        let mut waiting = vec![(root, Matrix::IDENTITY)];
        while let Some(&(number, matrix)) = waiting.last() {
            let key = (number, bits(&matrix));
            if known.contains_key(&key) {
                waiting.pop();
                continue;
            }
            if known.len() + waiting.len() > MOST {
                return Err(Error::new("the parts", "there are too many mirrored ones"));
            }
            let product = &model.products[number];
            let (mut parts, mut needs) = (Vec::new(), Vec::new());
            for part in &product.parts {
                let place = part.place.then(&matrix);
                let wrong = || Error::new(&part.name, "a place that stretches or skews a part cannot be written");
                let is_still = place.even_scale().ok_or_else(wrong)? == 1.0;
                let (place, inner) = if is_still { (place, Matrix::IDENTITY) } else { (Matrix::IDENTITY, place) };
                match known.get(&(part.product, bits(&inner))) {
                    Some(&product) => parts.push(Instance { name: part.name.clone(), product, place }),
                    None => needs.push((part.product, inner)),
                }
            }
            if !needs.is_empty() {
                waiting.extend(needs);
                continue;
            }
            let mut bodies = product.bodies.clone();
            if matrix != Matrix::IDENTITY {
                for body in &mut bodies {
                    let wrong = || Error::new(format!("{}/{}", product.name, body.name), "it cannot be put there");
                    *body = moved(body, &matrix).ok_or_else(wrong)?;
                }
            }
            result.products.push(Product { name: product.name.clone(), bodies, parts });
            known.insert(key, result.products.len() - 1);
            waiting.pop();
        }
        result.roots.push(known[&(root, bits(&Matrix::IDENTITY))]);
    }
    Ok(result)
}

/// A matrix as something that can be looked up.
pub fn bits(matrix: &Matrix) -> Vec<u64> {
    let columns = [matrix.x, matrix.y, matrix.z, matrix.origin];
    // Without the sign of a zero
    columns.iter().flat_map(|v| [v.x, v.y, v.z]).map(|x| (x + 0.0).to_bits()).collect()
}
