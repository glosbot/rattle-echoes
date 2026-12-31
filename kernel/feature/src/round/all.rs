// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A whole body with round outer edges and corners.

use super::missing;
use super::rule::{Rule, edges_by_rule};
use super::shrunk::{is_pointed, rolled};
use crate::fillet::{Radius, Rounding, fillet};
use body::{Body, Shapes, Topology, topology};
use num::{Error, Fault, Result};

/// Every outer edge and corner, as if a ball of this radius had rolled inside over the whole body. Inner edges stay as they
/// are.
///
/// - Along an edge the ball leaves a round face that touches both faces beside it, in a corner a part of itself: also in
///   one of four and more faces, beside a round face and in the tip of a cone.
/// - Where an outer edge ends at an inner one, two round faces meet in a crease that runs into the inner edge, as [`fillet`]
///   makes it with all outer edges at once. A ball that only rolled inside would not reach into the end of that crease;
///   this rule is chosen.
/// - For a body without inner edges the volume is that of Steiner: V' + S' r + M' r² + 4/3 π r³, where the body with a dash
///   is the old one with all faces moved inwards by r.
///
/// Refused: a body without outer edges, a radius of 0, and a ball that does not fit everywhere: a wall thinner than twice
/// the radius, or a face that is narrower than the ball needs. Where the ball just fits, a face or an edge vanishes and the
/// round ones beside it go on into each other. Missing: corners with outer and inner edges that `fillet`
/// does not make, edges that lose their angle, and corners of four or more faces that part when the faces go inwards, as
/// the ends of the ridge of a roof would.
pub fn round_all(shapes: &mut Shapes, body: &Body, topology: &Topology, radius: f64) -> Result<Body> {
    if !(radius.is_finite() && radius > 0.0) {
        return Err(Error::argument("the radius of a rounding is a number above 0"));
    }
    if !body.solid {
        return Err(missing("rounding the whole of a surface body"));
    }
    let edges = edges_by_rule(shapes, topology, &Rule::Outer)?;
    // `fillet` knows edges only
    let pointed = is_pointed(shapes, body, topology);
    if edges.is_empty() && !pointed {
        return Err(Error::refused("the body has no outer edge that could become round"));
    }
    // A trial that fails leaves nothing behind in the table
    let mut table = shapes.clone();
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let first = if pointed {
        Err(missing("rounding the tip of a cone"))
    } else {
        fillet(&mut table, body, topology, &[rounding], true)
    };
    let first = first.and_then(|made| {
        // Roundings that overlap leave an edge: there the ball has no room
        if is_round(&table, &made)? { Ok(made) } else { Err(Error::refused("the roundings leave a sharp edge")) }
    });
    let why = match first {
        Ok(made) => {
            *shapes = table;
            return Ok(made);
        }
        Err(why) => why,
    };
    let mut table = shapes.clone();
    match rolled(&mut table, body, topology, radius) {
        Ok(made) if is_round(&table, &made)? => {
            *shapes = table;
            Ok(made)
        }
        Ok(_) => Err(Error::broken("a body rolled over by a ball has a sharp edge")),
        Err(other) if other.fault == Fault::Refused || why.fault != Fault::Refused => Err(other),
        Err(_) => Err(why),
    }
}

fn is_round(shapes: &Shapes, body: &Body) -> Result<bool> {
    let after = topology(shapes, body)?;
    Ok(edges_by_rule(shapes, &after, &Rule::Outer)?.is_empty())
}
