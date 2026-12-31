// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bearing block from a file of triangles: its faces are found again as groups, and two of them are taken away.

use super::{as_file, border, part};
use crate::draw::wires;
use crate::meshes::mesh_boolean::facet::{block, ngon, prism};
use crate::meshes::mesh_repair::skin::volume;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::{
    groups,
    repair::{Repair, repair},
};
use echoes_kernel::{Mesh, Result, Shapes, Vec3, cut, join, measures::Tree};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing_block",
    name: "Bearing block, faces found again",
    about: "A file of triangles knows no faces. Neighbours whose directions differ by less than an angle become one group, and \
            the groups are the faces that a person sees: the wall of a bore is one, however many flat strips it has. Any \
            of them can be chosen, moved or taken away.",
    look_at: "In front the block with each group in one of six colours and the lines between the groups in black. In the \
              middle the groups moved apart. Behind, the walls of both screw holes were taken away and the openings \
              closed. Set the angle below that between two strips, and every strip becomes a group.",
    variants: &["separate pieces, groups of faces by angle, remove some"],
    settings: &[
        Setting::angle("angle", "Largest angle within a group", 30.0, 3.0, 60.0),
        Setting::count("sides", "Strips around a round wall", 48, 24, 72),
        Setting::length("bore", "Diameter of the bore", 30.0, 20.0, 36.0),
        Setting::length("apart", "How far the groups move apart", 14.0, 4.0, 20.0),
    ],
    build,
};

/// The base from its middle, how high the axis lies, and the round part around it.
const BASE: Vec3 = Vec3::new(65.0, 22.0, 14.0);
const AXIS: f64 = 44.0;
const ROUND: f64 = 28.0;
/// Radius and place of the screw holes.
const SCREW: (f64, f64) = (6.5, 48.0);
const LOOKS: [(&str, Look); 6] = [
    ("Blue", Look::Blue),
    ("Yellow", Look::Yellow),
    ("Red", Look::Red),
    ("Green", Look::Green),
    ("White", Look::White),
    ("Copper", Look::Copper),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, sides) = (values.angle("angle")?, values.count("sides")?);
    let apart = values.number("apart")?;

    stage.step("The file", "Triangles only. A round wall is a row of flat strips.");
    let file = file(&mut stage.shapes, sides, values.number("bore")? / 2.0)?;
    stage.note("Triangles in the file", file.triangles.len() as f64, "");
    let every: Vec<u32> = (0..file.triangles.len() as u32).collect();
    let raw = part(&mut stage.shapes, &file, &every, Vec3::Y * -70.0)?;
    stage.before("The file, one skin", raw)?;

    stage.step("Groups", "Neighbours that differ by less than the angle hang together.");
    let found = groups::by_angle(&file, angle)?;
    if angle > TAU / f64::from(sides) + 1e-6 {
        // Base 6, screw holes 2, arch 3, collars 4, bore 1, oil cup 2
        stage.proof("Groups", found.len() as f64, "", 18.0);
    } else {
        stage.note("Groups", found.len() as f64, "");
    }
    let front = Vec3::Y * -70.0;
    let mut lines = Vec::new();
    for group in &found {
        lines.extend(border(&file, group, front)?);
    }
    let lines = wires(&mut stage.shapes, &lines, 0.5)?;
    for (k, (name, look)) in LOOKS.into_iter().enumerate() {
        let own: Vec<_> = found.iter().skip(k).step_by(LOOKS.len()).cloned().collect();
        let body = part(&mut stage.shapes, &file, &groups::combined(&own), front)?;
        stage.show(format!("{name} groups"), look, body)?;
    }
    stage.show("Lines between the groups", Look::Black, lines)?;

    stage.step("Move apart", "Each group goes the way in which it looks on the whole. A closed round wall stays.");
    for (k, (name, look)) in LOOKS.into_iter().enumerate() {
        let mut moved = Vec::new();
        for group in found.iter().skip(k).step_by(LOOKS.len()) {
            let mut own = groups::only(&file, group)?;
            let way = looks_to(&own) * apart + Vec3::Y * 40.0;
            own.points.iter_mut().for_each(|p| *p = *p + way);
            moved.push(own);
        }
        let own = as_file(&moved);
        let every: Vec<u32> = (0..own.triangles.len() as u32).collect();
        let body = part(&mut stage.shapes, &own, &every, Vec3::ZERO)?;
        stage.show(format!("{name} groups, apart"), look, body)?;
    }

    stage.step("Take away", "The walls of the two screw holes are found from one point on each and taken away.");
    let tree = Tree::new(&file)?;
    let mut walls = Vec::new();
    for x in [-SCREW.1, SCREW.1] {
        let seed = tree.nearest(Vec3::new(x + SCREW.0, 0.0, BASE.z / 2.0)).triangle;
        // The strips differ by at most 15 degrees, wall and base by 90
        walls.push(groups::grow(&file, seed, PI / 6.0)?);
    }
    let open = groups::without(&file, &groups::combined(&walls))?;
    let (closed, report) = repair(&open, &Repair::default())?;
    stage.proof("Openings closed", report.closed.len() as f64, "", 4.0);
    let hole = f64::from(sides) / 2.0 * (TAU / f64::from(sides)).sin() * SCREW.0 * SCREW.0 * BASE.z;
    stage.proof("Volume without the screw holes", volume(&closed), "mm³", volume(&file) + 2.0 * hole);
    let every: Vec<u32> = (0..closed.triangles.len() as u32).collect();
    let body = part(&mut stage.shapes, &closed, &every, Vec3::Y * 150.0)?;
    stage.show("Block without screw holes", Look::Aluminium, body)
}

/// The middle of all directions, each as heavy as its triangle: about 1 long for a flat group, 0 for a closed wall.
fn looks_to(mesh: &Mesh) -> Vec3 {
    let mut sum = (Vec3::ZERO, 0.0);
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let across = (b - a).cross(c - a);
        sum = (sum.0 + across, sum.1 + across.length());
    }
    sum.0 / sum.1
}

fn file(shapes: &mut Shapes, sides: u32, bore: f64) -> Result<Mesh> {
    let step = TAU / f64::from(sides);
    // Seen from the front, with the corners of round walls half a step beside the axes
    let round = |radius: f64, y: f64| -> Vec<Vec3> {
        let flat = ngon(Vec3::ZERO, radius, sides, step / 2.0);
        flat.iter().map(|p| Vec3::new(p.x, y, AXIS + p.y)).collect()
    };
    let base = block(shapes, Vec3::new(-BASE.x, -BASE.y, 0.0), BASE)?;
    let mut arch: Vec<Vec3> = round(ROUND, 15.0).into_iter().filter(|p| p.z > AXIS).collect();
    let side = arch.iter().fold(0.0_f64, |most, p| most.max(p.x));
    arch.extend([Vec3::new(-side, 15.0, BASE.z - 2.0), Vec3::new(side, 15.0, BASE.z - 2.0)]);
    let arch = prism(shapes, &arch, Vec3::Y * -30.0)?;
    let collar = prism(shapes, &round(21.0, 19.0), Vec3::Y * -38.0)?;
    let cup = prism(shapes, &ngon(Vec3::Z * (AXIS + 20.0), 5.0, sides, 0.0), Vec3::Z * 14.0)?;
    let whole = join(shapes, &[&base, &arch, &collar, &cup])?;
    let bore = prism(shapes, &round(bore, 30.0), Vec3::Y * -60.0)?;
    let screw = |x: f64| ngon(Vec3::new(x, 0.0, -1.0), SCREW.0, sides, 0.0);
    let screws = [prism(shapes, &screw(-SCREW.1), Vec3::Z * 20.0)?, prism(shapes, &screw(SCREW.1), Vec3::Z * 20.0)?];
    let whole = cut(shapes, &whole, &[&bore, &screws[0], &screws[1]])?;
    Ok(as_file([&whole.mesh]))
}
