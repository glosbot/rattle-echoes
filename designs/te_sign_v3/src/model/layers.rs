// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One layer after the other, from the back to the front, each in a component of its own. That is why a pose can move
//! them without a new build.

use super::facts::Facts;
use crate::body::{Built, into_own_components};
use crate::stack::Span;
use cad::*;

/// How far a layer may begin or end away from where it should, in millimetres.
const NEAR: f64 = 0.5;

/// Bodies that get a component of their own each, so that a browser can hide them one by one. Plates that hold
/// two halves together belong to both and stay in the layer.
#[derive(Clone, Copy, Debug)]
pub enum Apart {
    /// None of them.
    None,
    /// These.
    Named(&'static [&'static str]),
    /// All whose names begin like this.
    Like(&'static str),
}

/// A layer that is built.
#[derive(Clone, Debug)]
pub struct Layer {
    /// Its name in the program, like `back_panel`.
    pub id: String,
    /// Its component as it stands in the sign.
    pub occurrence: Occurrence,
    /// Its bodies.
    pub bodies: Vec<BRepBody>,
    /// Where they really begin and end in z.
    pub span: Span,
    /// What else is told about it.
    pub facts: Facts,
}

/// The bodies of one of these layers. None when it is not among them.
pub fn bodies_of<'a>(layers: &'a [Layer], id: &str) -> Option<&'a [BRepBody]> {
    layers.iter().find(|layer| layer.id == id).map(|layer| layer.bodies.as_slice())
}

/// The layers of a sign while it is built.
#[derive(Debug, Default)]
pub struct Layers {
    /// Those that came out, from the back to the front.
    pub done: Vec<Layer>,
    /// A line of text for each thing that is wrong.
    pub faults: Vec<String>,
}

impl Layers {
    /// Builds one more layer in a component of its own, and checks that it is solid and lies where it should. `make` gets
    /// the new component, as it stands in the sign and by itself, and the layers that are done.
    #[track_caller]
    pub fn add(
        &mut self,
        app: &Application,
        artifact: &Component,
        id: &str,
        apart: Apart,
        make: impl FnOnce(&Occurrence, &Component, &[Layer]) -> Result<Built>,
    ) -> Result<()> {
        do_events(app)?;
        let occurrence = artifact.occurrences()?.add_new_component(&unmoved()?)?;
        occurrence.component()?.set_name(id)?;
        let component = occurrence.component()?;
        let built = make(&occurrence, &component, &self.done)?;
        if !all_solid(&built.bodies)? {
            self.faults.push(format!("{id}: missing or non-solid body"));
            return Ok(());
        }
        let span = span_of(&built.bodies)?;
        self.faults.extend(misplaced(id, span, built.span));

        let bodies = set_apart(&occurrence, built.bodies, apart)?;
        let layer = Layer { id: id.to_string(), occurrence, bodies, span, facts: Facts::from(built.facts) };
        app.log(&told(&layer))?;
        self.done.push(layer);
        do_events(app)
    }
}

fn all_solid(bodies: &[BRepBody]) -> Result<bool> {
    for body in bodies {
        if !body.is_solid()? {
            return Ok(false);
        }
    }
    Ok(!bodies.is_empty())
}

/// Where these bodies together begin and end in z.
fn span_of(bodies: &[BRepBody]) -> Result<Span> {
    let (mut back, mut front) = (f64::INFINITY, f64::NEG_INFINITY);
    for body in bodies {
        back = back.min(body.bounding_box()?.min_point()?.z()?);
    }
    for body in bodies {
        front = front.max(body.bounding_box()?.max_point()?.z()?);
    }
    Ok(Span { back: back * 10.0, front: front * 10.0 })
}

/// The fault of a layer that does not lie where it should.
fn misplaced(id: &str, span: Span, wanted: Span) -> Option<String> {
    let near = (span.back - wanted.back).abs() <= NEAR && (span.front - wanted.front).abs() <= NEAR;
    let text = |span: Span| format!("{:.2}..{:.2}", span.back, span.front);
    (!near).then(|| format!("{id}: z-span {} != expected {} mm", text(span), text(wanted)))
}

/// Moves some bodies into components of their own, and gives all bodies of the layer as they are afterwards.
fn set_apart(layer: &Occurrence, bodies: Vec<BRepBody>, apart: Apart) -> Result<Vec<BRepBody>> {
    let mut like = Vec::new();
    let names: Vec<&str> = match apart {
        Apart::None => Vec::new(),
        Apart::Named(names) => names.to_vec(),
        Apart::Like(start) => {
            for body in &bodies {
                // The original asks for the name a second time when it takes it.
                if body.name()?.starts_with(start) {
                    like.push(body.name()?);
                }
            }
            like.iter().map(String::as_str).collect()
        }
    };
    if names.is_empty() {
        return Ok(bodies);
    }
    let moved = into_own_components(layer, &names)?;
    let now = |body: BRepBody| {
        let name = body.name()?;
        Ok(moved.iter().find(|(moved, _)| *moved == name).map_or(body, |(_, moved)| moved.clone()))
    };
    bodies.into_iter().map(now).collect()
}

/// The line in the log about a layer that is done.
fn told(layer: &Layer) -> String {
    let Layer { id, span, facts, .. } = layer;
    let count = |name: &str| facts.whole(name).map_or("None".to_string(), |count| count.to_string());
    let more = match id.as_str() {
        "top_design" => {
            let clipped = if facts.flag("clipped") == Some(true) { "True" } else { "False" };
            format!(" ({} strips, clipped={clipped})", count("strip_count"))
        }
        "ribs" => format!(" (ribs: {})", facts.names("rib_ids").join(", ")),
        "latch_guides" => format!(" ({} positions)", count("count")),
        _ => String::new(),
    };
    format!("Model: {id} occ built, z {:.2}..{:.2} mm{more}", span.back, span.front)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_must_lie_where_it_should() {
        let wanted = Span { back: 0.0, front: 19.05 };
        assert_eq!(misplaced("back_panel", Span { back: 0.4, front: 19.0 }, wanted), None);
        let fault = misplaced("back_panel", Span { back: -19.05, front: 19.05 }, wanted);
        assert_eq!(fault.unwrap(), "back_panel: z-span -19.05..19.05 != expected 0.00..19.05 mm");
    }
}
