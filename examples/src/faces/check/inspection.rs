// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An inspection tray with five small parts: each is checked, and its lamp shows what the check said.

use super::lamp::lamp;
use crate::draw::{at, block, circle, level, line, polygon, raise, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Matrix, Mesh, Result, Shapes, Vec3, cut, join, moved, topology};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "inspection",
    name: "Inspection tray for five parts",
    about: "Five small parts come from files and are checked before they go on: a flange, a nut, a bracket, a knob and a \
            spacer. A turned triangle, a lost triangle or a lost face leaves edges that do not have two good faces.",
    look_at: "Each part has its own lamp. A red lamp and red lines mark the edges that the check found; the white \
              triangle is the one that was turned over. Switch the faults on and off and watch the lamps.",
    variants: &["closed, every edge with two faces"],
    settings: &[
        Setting::switch("nut", "Nut: one triangle turned over", true),
        Setting::switch("bracket", "Bracket: one triangle lost", true),
        Setting::switch("knob", "Knob: a face lost", true),
        Setting::switch("flange", "Flange: one triangle lost", false),
    ],
    build,
};

#[derive(Clone, Copy)]
enum Fault {
    None,
    Turned,
    Lost,
    Cap,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Tray", "A tray with a rim holds the parts, three at the back and two in front.");
    let plate = block(&mut stage.shapes, Vec3::new(-102.0, -68.0, -5.0), Vec3::new(92.0, 60.0, 0.0))?;
    let rim = block(&mut stage.shapes, Vec3::new(-98.0, -64.0, -2.0), Vec3::new(88.0, 56.0, 1.0))?;
    let tray = cut(&stage.shapes, &plate, &[&rim])?;
    stage.show("Tray", Look::Grey, tray)?;

    stage.step("Parts and faults", "The parts come as their files hold them, some of them damaged.");
    let fault = |on: bool, fault: Fault| if on { fault } else { Fault::None };
    let parts = [
        ("Flange", flange(&mut stage.shapes)?, fault(values.is_on("flange")?, Fault::Lost), Look::Steel, -62.0, 30.0),
        ("Nut", nut(&mut stage.shapes)?, fault(values.is_on("nut")?, Fault::Turned), Look::Brass, 0.0, 30.0),
        ("Bracket", bracket(&mut stage.shapes)?, fault(values.is_on("bracket")?, Fault::Lost), Look::Blue, 62.0, 30.0),
        ("Knob", knob(&mut stage.shapes)?, fault(values.is_on("knob")?, Fault::Cap), Look::Aluminium, -32.0, -32.0),
        ("Spacer", spacer(&mut stage.shapes)?, Fault::None, Look::Copper, 36.0, -32.0),
    ];
    stage.step("Check", "Every edge of the triangles must be used once in each direction. The lamps show the answer.");
    let mut red = 0;
    for (name, body, fault, look, x, y) in parts {
        let place = Matrix { origin: Vec3::new(x, y, 0.0), ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &body, &place)?;
        let (damaged, turned) = damage(&stage.shapes, &body, fault)?;
        // The answer of the kernel decides about the lamp, not the switch.
        let sound = damaged.check().is_ok();
        let bad = bad_edges(&damaged);
        if sound != bad.is_empty() {
            return Err(Error::broken("the check and the count of the edges do not agree"));
        }
        match fault {
            Fault::Turned | Fault::Lost => stage.proof(format!("{name}: bad edges"), bad.len() as f64, "", 3.0),
            Fault::Cap => stage.proof(format!("{name}: bad edges"), bad.len() as f64, "", 8.0),
            Fault::None => stage.proof(format!("{name}: bad edges"), bad.len() as f64, "", 0.0),
        }
        let (mut rest, one) = without(&damaged, turned);
        rest.solid = sound;
        stage.show(name, look, rest)?;
        if let Some(one) = one {
            stage.show(format!("{name}: turned triangle"), Look::White, one)?;
        }
        if !sound {
            let lines = bad.iter().map(|[a, b]| line(*a, *b)).collect::<Result<Vec<_>>>()?;
            let lines = wires(&mut stage.shapes, &lines, 1.6)?;
            stage.show(format!("{name}: bad edges"), Look::Red, lines)?;
            red += 1;
        }
        lamp(stage, name, Vec3::new(x - 26.0, y - 12.0, -2.0), 4.5, sound)?;
    }
    stage.note("Parts with a red lamp", f64::from(red), "");
    Ok(())
}

/// The mesh of a part as its file holds it, and the number of the triangle that was turned over.
fn damage(shapes: &Shapes, body: &Body, fault: Fault) -> Result<(Mesh, Option<usize>)> {
    let mut mesh = body.mesh.clone();
    let area = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        (b - a).cross(c - a)
    };
    // The largest triangle that looks up, so that one sees the fault.
    let up =
        (0..mesh.triangles.len()).max_by(|&i, &j| area(&mesh.triangles[i]).z.total_cmp(&area(&mesh.triangles[j]).z));
    let up = up.ok_or_else(|| Error::argument("a part without triangles"))?;
    let mut turned = None;
    match fault {
        Fault::None => {}
        Fault::Turned => {
            mesh.triangles[up].swap(1, 2);
            turned = Some(up);
        }
        Fault::Lost => {
            mesh.triangles.remove(up);
            mesh.surfaces.remove(up);
        }
        Fault::Cap => {
            let own = topology(shapes, body)?;
            let top = own.faces.iter().max_by(|a, b| a.centre.z.total_cmp(&b.centre.z));
            let top = top.ok_or_else(|| Error::argument("a part without faces"))?;
            for &t in top.triangles.iter().rev() {
                mesh.triangles.remove(t as usize);
                mesh.surfaces.remove(t as usize);
            }
        }
    }
    Ok((mesh, turned))
}

/// The sides of the triangles that do not have exactly one partner running the other way.
fn bad_edges(mesh: &Mesh) -> Vec<[Vec3; 2]> {
    let mut used: BTreeMap<(u32, u32), [u32; 2]> = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            used.entry((a.min(b), a.max(b))).or_default()[usize::from(a > b)] += 1;
        }
    }
    let bad = used.into_iter().filter(|(_, ways)| *ways != [1, 1]);
    bad.map(|((a, b), _)| [a, b].map(|i| mesh.points[i as usize])).collect()
}

/// The part without one triangle, and that triangle alone, both as surfaces.
fn without(mesh: &Mesh, one: Option<usize>) -> (Body, Option<Body>) {
    let mut rest = Body { mesh: mesh.clone(), solid: false };
    let Some(one) = one else { return (rest, None) };
    let triangle = rest.mesh.triangles.remove(one);
    let surface = rest.mesh.surfaces.remove(one);
    let points = triangle.map(|i| mesh.points[i as usize]).to_vec();
    let alone = Mesh { points, triangles: vec![[0, 1, 2]], surfaces: vec![surface] };
    (rest, Some(Body { mesh: alone, solid: false }))
}

fn flange(shapes: &mut Shapes) -> Result<Body> {
    let mut borders = vec![circle(Vec3::ZERO, 19.0), round_hole(Vec3::ZERO, 7.0)];
    for i in 0..4 {
        let a = TAU * (f64::from(i) + 0.5) / 4.0;
        borders.push(round_hole(at(13.0 * a.cos(), 13.0 * a.sin()), 2.5));
    }
    let disc = raise(shapes, &level(0.0), &borders, 5.0)?;
    let collar = raise(shapes, &level(4.0), &[circle(Vec3::ZERO, 10.0), round_hole(Vec3::ZERO, 7.0)], 9.0)?;
    join(shapes, &[&disc, &collar])
}

fn nut(shapes: &mut Shapes) -> Result<Body> {
    let corners: Vec<Vec3> =
        (0..6).map(|i| TAU * f64::from(i) / 6.0).map(|a| at(17.0 * a.cos(), 17.0 * a.sin())).collect();
    raise(shapes, &level(0.0), &[polygon(&corners)?, round_hole(Vec3::ZERO, 8.0)], 11.0)
}

fn bracket(shapes: &mut Shapes) -> Result<Body> {
    let foot = raise(
        shapes,
        &level(0.0),
        &[
            polygon(&[at(-17.0, -16.0), at(17.0, -16.0), at(17.0, 14.0), at(-17.0, 14.0)])?,
            round_hole(at(-10.0, -6.0), 3.5),
            round_hole(at(10.0, -6.0), 3.5),
        ],
        6.0,
    )?;
    let wall = block(shapes, Vec3::new(-17.0, 7.0, 0.0), Vec3::new(17.0, 14.0, 24.0))?;
    join(shapes, &[&foot, &wall])
}

/// An eight-sided knob: a neck and a head.
fn knob(shapes: &mut Shapes) -> Result<Body> {
    let eight = |radius: f64| -> Result<_> {
        let corners: Vec<Vec3> =
            (0..8).map(|i| TAU * (f64::from(i) + 0.5) / 8.0).map(|a| at(radius * a.cos(), radius * a.sin())).collect();
        polygon(&corners)
    };
    let neck = raise(shapes, &level(0.0), &[eight(9.0)?], 9.0)?;
    let head = raise(shapes, &level(8.0), &[eight(17.0)?], 14.0)?;
    join(shapes, &[&neck, &head])
}

fn spacer(shapes: &mut Shapes) -> Result<Body> {
    let ring = [circle(Vec3::ZERO, 14.0), round_hole(Vec3::ZERO, 9.0)];
    let ring = raise(shapes, &level(0.0), &ring, 18.0)?;
    let flange = raise(shapes, &level(0.0), &[circle(Vec3::ZERO, 17.0), round_hole(Vec3::ZERO, 9.0)], 4.0)?;
    join(shapes, &[&ring, &flange])
}
