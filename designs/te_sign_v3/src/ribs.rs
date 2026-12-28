// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The ribs: 2x2 rods, glued and screwed on the back panel. They stiffen it and mark where the panels meet; they do not
//! reach up to the panels. Usually off, since the panels base does their work.
//!
//! Which strokes carry a rib was chosen when the sign was drawn, see `plan`. For a trial the design can also draw some by
//! lot.

use crate::artwork::{INCH, LINES, Size};
use crate::body::{Built, combination, only_body};
use crate::layer::{draw, inward, only_profile, plane_at, polygon, sketch_on, whole_profiles};
use crate::parameters::Parts;
use crate::plane::{Line, Point, distance_to_border, point_inside};
use crate::sign::Sign;
use crate::stack::{BACK_PANEL, Span, WALL_WIDTH};
use crate::strokes::strip;
use crate::trace::Trace;
use cad::python::Value;
use cad::shared::Extrude;
use cad::*;
use random::Random;

/// The side of a rod.
const RIB: f64 = 1.5 * INCH;
/// Where the rods lie: on the back panel.
const RIBS: Span = Span { back: BACK_PANEL.front, front: BACK_PANEL.front + RIB };

/// Builds the ribs, each rod a body of its own. A stroke that other strokes cross has a rod for each of its pieces.
pub fn build(component: &Component, sign: &Sign, parts: &Parts) -> Result<Built> {
    let (size, border) = (sign.size, &sign.outline);
    let strokes =
        if parts.use_rib_json { sign.plan.ribs()? } else { by_lot(parts.rib_count, parts.rib_seed, size, border)? };
    let trace = Trace::of_strokes(&strokes);
    let plane = plane_at(component, "02_ribs", RIBS.back)?;

    let mut rods = Vec::new();
    for ((from, to), name) in trace.edges.iter().map(|edge| edge.line).zip(names(&trace)) {
        let middle = (size.place(from), size.place(to));
        rods.push((rod(component, &plane, middle, &name)?, name));
    }
    let cavity = cavity(component, &plane, border)?;
    clip(component, &rods, &cavity)?;

    let text = |name: &String| Value::Text(name.clone());
    let shared = trace.nodes.iter().filter(|node| node.degree >= 2).count();
    let mut facts = vec![
        ("rib_ids", Value::List(strokes.iter().map(|stroke| Value::Text(format!("S{stroke:02}"))).collect())),
        ("rib_body_tags", Value::List(rods.iter().map(|(_, name)| text(name)).collect())),
        ("selected_edge_count", Value::Int(trace.edges.len() as i64)),
        ("shared_node_count", Value::Int(shared as i64)),
        ("welded", Value::Bool(true)),
    ];
    facts.extend(RIBS.facts());
    Ok(Built { bodies: rods.into_iter().map(|(body, _)| body).collect(), span: RIBS, facts })
}

/// Some strokes, drawn by lot. The same seed gives the same strokes.
fn by_lot(count: i64, seed: i64, size: Size, border: &[Point]) -> Result<Vec<usize>> {
    if count < 1 {
        return Err(Stop::value(format!("rib_count must be >= 1, got {count}")));
    }
    let inner: Vec<usize> = (1..)
        .zip(LINES)
        .filter(|(_, (from, to))| !follows((size.place(*from), size.place(*to)), border))
        .map(|(stroke, _)| stroke)
        .collect();
    let drawn = Random::new(seed).sample(inner.len() as u64, count as usize);
    let drawn = drawn.ok_or_else(|| {
        let all = inner.len();
        Stop::value(format!("rib_count {count} exceeds the {all} interior candidate segments"))
    })?;
    let mut strokes: Vec<usize> = drawn.iter().map(|place| inner[*place as usize]).collect();
    strokes.sort_unstable();
    Ok(strokes)
}

/// Whether a line runs along the border, where the wall stands and no rib is needed. One that only ends there does not.
fn follows(line: Line, border: &[Point]) -> bool {
    let middle = ((line.0.0 + line.1.0) / 2.0, (line.0.1 + line.1.1) / 2.0);
    [line.0, middle, line.1].iter().all(|point| distance_to_border(*point, border) <= RIB)
}

/// A name for each rod: `S02`, and `S02_2` for the second piece of the same stroke.
fn names(trace: &Trace) -> Vec<String> {
    let mut names = Vec::new();
    for (i, edge) in trace.edges.iter().enumerate() {
        let before = trace.edges[..i].iter().filter(|other| other.stroke == edge.stroke).count();
        let stroke = edge.stroke;
        names.push(if before == 0 { format!("S{stroke:02}") } else { format!("S{stroke:02}_{}", before + 1) });
    }
    names
}

/// A rod along a line, from end to end.
fn rod(component: &Component, plane: &ConstructionPlane, line: Line, name: &str) -> Result<BRepBody> {
    let corners = strip(line, RIB / 2.0, (0.0, 0.0));
    let corners = corners.ok_or_else(|| Stop::value(format!("Rib segment {name} sub-edge is degenerate")))?;
    let sketch = sketch_on(component, plane, &format!("02_rib_{name}"))?;
    draw(&sketch, || polygon(&sketch, &corners, RIBS.back))?;
    let profile = only_profile(&sketch, &format!("rib {name}"))?;
    let feature = component.extrude_mm(&profile, RIB, Extrude::body(&format!("02_rib_{name}_extrude")))?;
    only_body(&feature, &format!("rib_{name}"))
}

/// The room between the walls as a body.
fn cavity(component: &Component, plane: &ConstructionPlane, border: &[Point]) -> Result<BRepBody> {
    let inside = point_inside(border, 2.0 * WALL_WIDTH)?;
    let sketch = sketch_on(component, plane, "02_ribs_clip")?;
    let loops = draw(&sketch, || polygon(&sketch, border, RIBS.back))?;
    inward(&sketch, &loops, inside, RIBS.back, WALL_WIDTH)?;
    let areas = whole_profiles(&sketch)?;
    let [area] = areas.as_slice() else {
        let count = areas.len();
        return Err(Stop::runtime(format!(
            "Expected exactly 1 single-loop cavity profile in 02_ribs_clip, found {count}"
        )));
    };
    only_body(&component.extrude_mm(area, RIB, Extrude::body("02_ribs_clip_extrude"))?, "ribs_clip")
}

/// Leaves of each rod what lies between the walls. The last one uses the room up.
fn clip(component: &Component, rods: &[(BRepBody, String)], cavity: &BRepBody) -> Result<()> {
    let combines = component.features()?.combine_features()?;
    for (i, (body, name)) in rods.iter().enumerate() {
        let keep = i + 1 < rods.len();
        let common = FeatureOperations::IntersectFeatureOperation;
        let input = combination(&combines, body, std::slice::from_ref(cavity), common, keep)?;
        combines.add(&input).map_err(|stop| {
            let outside = "segment likely lies entirely outside the wall cavity";
            let text = format!("Rib {name} clip failed ({outside}): {}", stop.text);
            Stop { kind: "RuntimeError".to_string(), text, ..stop }
        })?;
    }
    for (body, name) in rods {
        if !body.is_valid()? || !body.is_solid()? || body.volume()? <= 0.0 {
            return Err(Stop::runtime(format!(
                "Rib {name} degenerate after wall-cavity clip (fully clipped away / non-solid)"
            )));
        }
        body.set_name(&format!("rib_{name}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::outline;

    const SIZE: Size = Size { width: 1972.6274999999998, height: 2509.52 };

    fn drawn(count: i64, seed: i64) -> Result<Vec<usize>> {
        by_lot(count, seed, SIZE, &outline(SIZE))
    }

    #[test]
    fn the_lot_falls_as_in_python() {
        assert_eq!(drawn(8, 42).unwrap(), [4, 32, 35, 37, 43, 44, 46, 69]);
        assert_eq!(drawn(3, 7).unwrap(), [38, 49, 54]);
        assert_eq!(drawn(0, 7).unwrap_err().text, "rib_count must be >= 1, got 0");
        assert_eq!(drawn(99, 7).unwrap_err().text, "rib_count 99 exceeds the 45 interior candidate segments");
    }

    #[test]
    fn the_pieces_of_a_stroke_are_counted() {
        assert_eq!(names(&Trace::of_strokes(&[2, 27, 40])), ["S02", "S27", "S40", "S40_2", "S40_3"]);
    }
}
