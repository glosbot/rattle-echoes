// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Slots with round ends that cross in one sketch, all of their areas cut at once, as models engrave the lines of a
//! picture.

use super::*;
use num::functions::hypot;
use std::f64::consts::PI;

/// Half the width of a slot, in centimetres.
const HALF: f64 = 0.02;
const DEEP: f64 = 0.04;
/// The corner of the picture in which most of its lines begin.
const STAR: [f64; 2] = [0.2342247619047621, 0.5448677248677248];

/// Two lines and two arcs around a line, in centimetres.
fn slot(sketch: &Sketch, [a, b]: [[f64; 2]; 2]) -> Result<()> {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let (x, y) = (x / hypot(x, y) * HALF, y / hypot(x, y) * HALF);
    let at = |[p, q]: [f64; 2], along: f64, left: f64| {
        Point3D::create(p + x * along - y * left, q + y * along + x * left, 0.0)
    };
    let curves = sketch.sketch_curves()?;
    let (lines, arcs) = (curves.sketch_lines()?, curves.sketch_arcs()?);
    lines.add_by_two_points(&at(a, 0.0, 1.0)?, &at(b, 0.0, 1.0)?)?;
    arcs.add_by_three_points(&at(b, 0.0, 1.0)?, &at(b, 1.0, 0.0)?, &at(b, 0.0, -1.0)?)?;
    lines.add_by_two_points(&at(b, 0.0, -1.0)?, &at(a, 0.0, -1.0)?)?;
    arcs.add_by_three_points(&at(a, 0.0, -1.0)?, &at(a, -1.0, 0.0)?, &at(a, 0.0, 1.0)?)?;
    Ok(())
}

/// Cuts the slots out of a plate and wants so many planes besides the six of the plate, and so many cylinders. No face
/// may be smaller than a round end.
#[track_caller]
fn cut(slots: &[[[f64; 2]; 2]], planes: usize, cylinders: usize) -> Result<()> {
    let (_, root) = empty()?;
    let plate = body(&root, [-3.0, -3.0, 3.0, 3.0], 1.0)?;
    let sketch = sketch(&root, &[])?;
    slots.iter().try_for_each(|&line| slot(&sketch, line))?;
    let areas = all_of(&sketch.profiles()?.all()?)?;
    extrude(&root, &areas, DEEP, CutFeatureOperation, Some(&[plate.clone()]))?;
    let mut found = [0, 0];
    for face in plate.faces()?.all()? {
        let kind = face.geometry()?.base().object_type()?;
        println!("{kind} {} at {:.6?}", face.area()?, xyz(&face.point_on_face()?)?);
        assert!(face.area()? > 0.99 * PI * HALF * DEEP, "a sliver");
        found[kind.ends_with("Cylinder") as usize] += 1;
    }
    assert_eq!(found, [6 + planes, cylinders]);
    Ok(())
}

/// The middle lines are those of a picture whose corners were rounded. So the second slot of each pair ends up to
/// 0.000005 mm beside the middle line of the first one, and its round end crosses the far wall or does not reach it.
/// Fusion's file of the part has one plane there, and nothing of the round end: a floor, the far wall, the near one in
/// two pieces and two walls of the second slot.
#[test]
fn a_slot_that_ends_on_the_middle_line_of_another_leaves_its_far_wall_whole() -> Result<()> {
    let first = [[0.08034285714285722, -0.05621185185185203], [0.28850645502645506, -1.2546031746031745]];
    cut(&[first, [[-0.3327633862433862, -0.9726190476190476], [0.2060846560846561, -0.7801058201058202]]], 6, 3)?;
    let first = [STAR, [-0.45339026455026443, 1.646666666666667]];
    cut(&[first, [[-0.12968656084656077, 1.7210582010582012], [-0.27270328042328024, 1.3571428571428572]]], 6, 3)?;
    let first = [STAR, [-0.8916971428571427, 1.1701587301587302]];
    cut(&[first, [[-0.011211005291005107, 0.9173119576719577], [-0.45339026455026443, 0.9267415873015873]]], 6, 3)
}

/// Two slots leave a corner in nearly opposite directions, half a degree from a straight line, and a third one covers
/// the outer side. Between the first two the walls meet in an edge, 0.0000023 mm outside of the round ends.
#[test]
fn two_slots_that_nearly_go_on_into_each_other_meet_in_an_edge() -> Result<()> {
    let ends = [
        [-0.45339026455026443, 1.646666666666667],
        [0.6162353439153441, -0.05420931216931215],
        [-0.36508148148148134, 0.3076190476190476],
    ];
    cut(&ends.map(|end| [STAR, end]), 7, 3)
}
