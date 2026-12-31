// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Do bodies overlap.

mod gears;
mod plant_room;
mod tight_bearing;

use crate::Example;
use echoes_kernel::{
    Body, Error, Result, Shapes, common, join, measure,
    measures::{Overlap, Tree},
};

pub(super) const ABOUT: &str = "Tells whether two bodies want to be in the same place, and gives the room that both of them \
                                take, as a body with its volume. Bodies that only touch share nothing. \
                                A whole list of parts can be asked at once.";

pub(super) const EXAMPLES: &[Example] = &[tight_bearing::EXAMPLE, gears::EXAMPLE, plant_room::EXAMPLE];

/// The room that two solids share, if there is any.
fn shared(shapes: &Shapes, one: &Body, two: &Body) -> Result<Option<Body>> {
    let trees = (Tree::new(&one.mesh)?, Tree::new(&two.mesh)?);
    // The boxes and the distance are asked first. Only where the bodies come together is their common room computed.
    let overlap = trees.0.overlap(&trees.1, || common(shapes, &[one, two]).map(|body| body.mesh))?;
    Ok(match overlap {
        Overlap::Apart | Overlap::Touching => None,
        Overlap::Common { body, .. } => Some(Body { mesh: body, solid: true }),
    })
}

/// The volume of a room that may not be there.
fn volume(shapes: &Shapes, room: Option<&Body>) -> Result<f64> {
    room.map_or(Ok(0.0), |body| measure(shapes, body).map(|size| size.volume))
}

/// The same volume in another way: what the two have together, less what they have when they are joined to one.
fn missing(shapes: &Shapes, one: &Body, two: &Body) -> Result<f64> {
    let whole = join(shapes, &[one, two]).map_err(|error| Error::broken(error.text))?;
    Ok(measure(shapes, one)?.volume + measure(shapes, two)?.volume - measure(shapes, &whole)?.volume)
}
