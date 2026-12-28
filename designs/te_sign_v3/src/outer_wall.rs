// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outer wall: flat boards of 3/4" plywood, one on the other, glued and set on dowels.
//!
//! Each board is a band along the outline, cut in two on the seam. All but the uppermost also carry half of a wall along
//! the seam, so that each half of the sign is closed when it stands alone. The uppermost is only the outer lip: the step
//! beside it is the groove for the panels base.

use crate::body::{Built, Names, combine, only_body, prism, split_by_seam};
use crate::dowels;
use crate::holes::Holes;
use crate::layer::{draw, inward, polygon, ring_profile, sketch_at};
use crate::parameters::Parts;
use crate::plane::{Point, contains};
use crate::screws::CLEARANCE;
use crate::sign::Sign;
use crate::stack::{BACK_PANEL, Span, WALL_LAYER, WALL_WIDTH, WallLayers};
use crate::walls::{HALVES, Layer, layers, seam_wall};
use cad::python::{Value, text};
use cad::shared::Extrude;
use cad::*;

/// Builds all boards for a groove of this width: first those of half A from the lowest on, then those of half B.
pub fn build(component: &Component, sign: &Sign, parts: &Parts, groove: f64) -> Result<Built> {
    if !sign.wall.have_groove() {
        return Err(Stop::value(format!(
            "outer wall needs n>=2 wall layers (n={} has no lip layer above a seat layer for the emergent panels_base \
             groove)",
            sign.wall.count()
        )));
    }
    let lip = WALL_WIDTH - groove;
    if lip <= 0.0 {
        return Err(Stop::value(format!(
            "wall groove width {} mm >= wall thickness {} mm — no outer lip remains to conceal the panels_base (lip = {} \
             mm)",
            text(groove),
            text(WALL_WIDTH),
            text(lip)
        )));
    }
    let boards = Boards { component, sign, inside: sign.inside()? };
    let (dowels, screws) = (sign.dowels(groove)?, sign.screws()?.base);
    let [mut bodies, mut half_b] = [Vec::new(), Vec::new()];
    for layer in layers(sign.wall, groove)? {
        let halves = boards.build(layer)?;
        for (half, body) in halves.iter().enumerate() {
            boards.cut_holes(layer, half, body, &dowels[half], &screws[half])?;
        }
        let [a, b] = halves;
        bodies.push(a);
        half_b.push(b);
    }
    bodies.extend(half_b);
    let span = Span { back: BACK_PANEL.front, front: sign.wall.flush() };
    let mut facts = span.facts().to_vec();
    facts.extend([
        ("z_spans", heights(sign.wall)?),
        ("wall_layer_count", Value::Int(sign.wall.count())),
        ("seam_mode", Value::Text(parts.seam_mode.clone())),
        ("groove_width_mm", Value::Float(groove)),
        ("lip_width_mm", Value::Float(lip)),
        // Discs that would widen the wall around the screws. None is ever needed.
        ("boss_width_mm", Value::Float(parts.wall_boss_width_mm)),
        ("boss_required", Value::Bool(false)),
    ]);
    Ok(Built { bodies, span, facts })
}

/// The heights in the wall, as the original tells them.
fn heights(wall: WallLayers) -> Result<Value> {
    let board = |number: i64| {
        let Span { back, front } = wall.layer(number);
        (number.to_string(), Value::List(vec![Value::Float(back), Value::Float(front)]))
    };
    let heights = [
        ("wall_z0_mm", Value::Float(BACK_PANEL.front)),
        ("wall_z1_mm", Value::Float(wall.flush())),
        ("flush_top_z_mm", Value::Float(wall.flush())),
        ("wall_groove_z0_mm", Value::Float(wall.groove_floor()?)),
        ("layer_thickness_mm", Value::Float(WALL_LAYER)),
        ("wall_layer_count", Value::Int(wall.count())),
        ("per_layer", Value::Map((1..=wall.count()).map(board).collect())),
    ];
    Ok(Value::Map(heights.into_iter().map(|(name, height)| (name.to_string(), height)).collect()))
}

struct Boards<'a> {
    component: &'a Component,
    sign: &'a Sign,
    /// A point well inside of the sign.
    inside: Point,
}

impl Boards<'_> {
    /// The two halves of one board, without holes.
    fn build(&self, layer: Layer) -> Result<[BRepBody; 2]> {
        let (number, span) = (layer.number, self.sign.wall.layer(layer.number));
        let band = self.band(layer, span)?;
        let pieces = split_by_seam(self.component, &band, &self.sign.seam.line, span, &format!("wall_L{number}"))?;
        let halves = self.which_is_which(number, pieces)?;
        if layer.seat {
            let along_seam = [self.along_seam(number, 0, span)?, self.along_seam(number, 1, span)?];
            for (body, wall) in halves.iter().zip(&along_seam) {
                let join = FeatureOperations::JoinFeatureOperation;
                combine(self.component, body, std::slice::from_ref(wall), join, false)?;
            }
        }
        for (body, half) in halves.iter().zip(HALVES) {
            body.set_name(&format!("wall_L{number}_{half}"))?;
        }
        for body in &halves {
            if !is_sound(body)? {
                return Err(Stop::runtime(format!("{} invalid/non-solid after seam split/slab", body.name()?)));
            }
        }
        Ok(halves)
    }

    /// The band along the whole outline.
    fn band(&self, layer: Layer, span: Span) -> Result<BRepBody> {
        let name = format!("wall_L{}_ring", layer.number);
        let sketch = sketch_at(self.component, &format!("{name}_sk"), span.back)?;
        let outer = draw(&sketch, || polygon(&sketch, &self.sign.outline, span.back))?;
        inward(&sketch, &outer, self.inside, span.back, layer.width)?;
        let area = ring_profile(&sketch, &format!("{name} ring"))?;
        let how = format!("{name}_extrude");
        only_body(&self.component.extrude_mm(&area, span.front - span.back, Extrude::body(&how))?, &name)
    }

    /// Sorts the pieces of a band into half A and half B, by their centres of mass.
    fn which_is_which(&self, number: i64, pieces: Vec<BRepBody>) -> Result<[BRepBody; 2]> {
        let [mut a, mut b] = [None, None];
        for piece in pieces {
            let middle = piece.physical_properties()?.center_of_mass()?;
            let middle = (middle.x()? * 10.0, middle.y()? * 10.0);
            let in_half = |half: usize| contains(&self.sign.halves[half], middle);
            let (half, name) = match (in_half(0), in_half(1)) {
                (true, false) => (&mut a, "poly_A"),
                (false, true) => (&mut b, "poly_B"),
                (in_a, in_b) => {
                    let python = |yes: bool| if yes { "True" } else { "False" };
                    return Err(Stop::runtime(format!(
                        "wall L{number}: ring-half centroid ({:.1},{:.1}) not cleanly inside exactly one silhouette half \
                         (A={}, B={})",
                        middle.0,
                        middle.1,
                        python(in_a),
                        python(in_b)
                    )));
                }
            };
            if half.replace(piece).is_some() {
                return Err(Stop::runtime(format!("wall L{number}: both ring halves fell in {name}")));
            }
        }
        match (a, b) {
            (Some(a), Some(b)) => Ok([a, b]),
            _ => Err(Stop::runtime(format!("wall L{number}: could not assign both ring halves to A/B"))),
        }
    }

    /// The wall along the seam that belongs to one half, clipped to the outline of the half.
    fn along_seam(&self, number: i64, half: usize, span: Span) -> Result<BRepBody> {
        let name = format!("wall_L{number}_slab_{}", HALVES[half]);
        let wall = self.prism(&seam_wall(&self.sign.seam.line, self.sign.insides[half])?, span, &name)?;
        let clip = self.prism(&self.sign.halves[half], span, &format!("{name}_clip"))?;
        combine(self.component, &wall, &[clip], FeatureOperations::IntersectFeatureOperation, false)?;
        if !is_sound(&wall)? {
            return Err(Stop::runtime(format!("{name}: seam slab invalid/non-solid after silhouette intersect")));
        }
        Ok(wall)
    }

    fn prism(&self, corners: &[Point], span: Span, name: &str) -> Result<BRepBody> {
        let sketch = sketch_at(self.component, &format!("{name}_sk"), span.back)?;
        let names = Names { feature: &format!("{name}_extrude"), body: name, what: name };
        prism(self.component, &sketch, corners, span.back, span.front - span.back, names)
    }

    /// The dowels go through every board, the base screws through all but the lip, where there is no wood for them.
    fn cut_holes(&self, layer: Layer, half: usize, body: &BRepBody, dowels: &[Point], screws: &[Point]) -> Result<()> {
        let board = format!("wall_L{}_{}", layer.number, HALVES[half]);
        let span = self.sign.wall.layer(layer.number);
        let cut = |kind: &str, places: &[Point], diameter: f64| {
            let name = format!("{board}_{kind}");
            let holes = Holes { name: &name, what: &name, z: span.back, diameter, depth: span.front - span.back };
            holes.cut_from(&format!("{name}_sk"), self.component, places, std::slice::from_ref(body))
        };
        cut("dowel", dowels, dowels::DIAMETER)?;
        if layer.seat {
            cut("base_screw", screws, CLEARANCE)?;
        }
        match is_sound(body)? {
            true => Ok(()),
            false => Err(Stop::runtime(format!("{board} invalid/non-solid after holes/boss"))),
        }
    }
}

fn is_sound(body: &BRepBody) -> Result<bool> {
    Ok(body.is_valid()? && body.is_solid()?)
}
