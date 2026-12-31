// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scanned bath duck: the table under it and loose specks are taken out of the scan, and the bottom is closed.

use super::{border, by_size, part};
use crate::draw::wires;
use crate::meshes::mesh_repair::skin::volume;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::lattice::{join_round, mesh};
use echoes_kernel::meshes::{
    groups,
    repair::{Repair, repair},
};
use echoes_kernel::{Error, Mesh, Result, Vec3, measures::Tree};

pub(super) const EXAMPLE: Example = Example {
    key: "scanned_duck",
    name: "Scanned duck, freed from its table",
    about: "A scanner sees everything: the duck, the table on which it stands, and specks in the air that are not there. The \
            table is one flat group that grows from one point on it, the specks are the small pieces. Both are taken \
            away, and the hole that the table leaves is closed.",
    look_at: "Left the scan: the group that is the table in blue, the specks in red, the line where the duck stands in \
              black. Right what is left, leaned back: the white bottom is new and closes it. A larger angle lets \
              the table climb a little up the duck.",
    variants: &["separate pieces, groups of faces by angle, remove some"],
    settings: &[
        Setting::angle("angle", "Largest angle to the table", 10.0, 5.0, 30.0),
        Setting::count("specks", "Specks in the air", 8, 0, 14),
        Setting::length("table", "Radius of the table that was seen", 48.0, 44.0, 56.0),
    ],
    build,
};

/// How far apart the scanner sees points.
const STEP: f64 = 5.0;

/// A ball that is stretched along the axes, about as far away as it is from a point.
fn egg(middle: [f64; 3], half: [f64; 3]) -> impl Fn(Vec3) -> f64 + Sync {
    move |p| {
        let d = [p.x - middle[0], p.y - middle[1], p.z - middle[2]];
        let one = [0, 1, 2].map(|k| d[k] / half[k]);
        let two = [0, 1, 2].map(|k| d[k] / half[k] / half[k]);
        let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let (k, slope) = (length(one), length(two));
        if slope < 1e-9 { -half[0].min(half[1]).min(half[2]) } else { k * (k - 1.0) / slope }
    }
}

fn duck() -> impl Fn(Vec3) -> f64 + Sync {
    let body = egg([0.0, 0.0, 15.0], [34.0, 23.0, 20.0]);
    let tail = egg([-31.0, 0.0, 29.0], [11.0, 9.0, 6.0]);
    let head = egg([19.0, 0.0, 46.0], [16.0, 15.0, 15.5]);
    let beak = egg([37.0, 0.0, 43.0], [10.0, 8.5, 3.6]);
    let wings = join_round(egg([-5.0, 22.0, 20.0], [17.0, 5.0, 9.0]), egg([-5.0, -22.0, 20.0], [17.0, 5.0, 9.0]), 0.1);
    let trunk = join_round(join_round(body, tail, 8.0), head, 7.0);
    join_round(join_round(trunk, wings, 2.0), beak, 1.5)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, specks) = (values.angle("angle")?, values.count("specks")?);
    let table = values.number("table")?;

    stage.step("The scan", "One mesh: duck and table are one skin, and specks float around them.");
    let duck = duck();
    let plate = |p: Vec3| ((p.z + 1.0).abs() - 5.0).max((p.x * p.x + p.y * p.y).sqrt() - table);
    let far = table + 4.0;
    // The top of the table lies at 4 and the duck reaches a little into it
    let seen = join_round(&duck, plate, 1.0);
    let whole = mesh(&seen, Vec3::new(-far, -far, -10.0), Vec3::new(far, far, 66.0), STEP, 0.15)?;
    let mut scan = Mesh { points: whole.points, triangles: whole.triangles, surfaces: Vec::new() };
    for k in 0..specks {
        speck(&mut scan, k, table);
    }
    scan.surfaces = vec![0; scan.triangles.len()];
    stage.note("Triangles in the scan", scan.triangles.len() as f64, "");

    stage.step("Specks", "Pieces by themselves with less skin than 100 mm².");
    let pieces = groups::pieces(&scan)?;
    stage.proof("Pieces", pieces.len() as f64, "", f64::from(specks + 1));
    let [_, small] = by_size(&scan, &pieces, 100.0)?;
    let small = groups::combined(&small);

    stage.step(
        "Table",
        "From one point on the table the group grows as long as the triangles look the way of the first one. Without it the \
         scan falls apart, and the duck is the piece that holds the top of the head.",
    );
    let nearest = |mesh: &Mesh, p: Vec3| -> Result<u32> { Ok(Tree::new(mesh)?.nearest(p).triangle) };
    let top = groups::grow_flat(&scan, nearest(&scan, Vec3::new(0.0, -(table + 32.0) / 2.0, 4.0))?, angle)?;
    // Everything but the table top, as triangles of the scan
    let crown = nearest(&scan, Vec3::new(19.0, 0.0, 62.0))?;
    let is_top = |t: u32| top.binary_search(&t).is_ok();
    let others: Vec<u32> = (0..scan.triangles.len() as u32).filter(|t| !is_top(*t)).collect();
    let duck = groups::pieces(&groups::only(&scan, &others)?)?
        .into_iter()
        .map(|piece| piece.into_iter().map(|t| others[t as usize]).collect::<Vec<_>>())
        .find(|piece| piece.contains(&crown))
        .ok_or_else(|| Error::broken("the duck is lost"))?;
    let kept = groups::only(&scan, &duck)?;
    let away = groups::combined(&[small.clone(), duck]);
    let below: Vec<u32> = (0..scan.triangles.len() as u32).filter(|t| away.binary_search(t).is_err()).collect();
    let left = Vec3::new(-far - 6.0, 0.0, 0.0);
    let every = |mesh: &Mesh| (0..mesh.triangles.len() as u32).collect::<Vec<_>>();
    let shapes = &mut stage.shapes;
    let parts = [part(shapes, &kept, &every(&kept), left)?, part(shapes, &scan, &below, left)?];
    let foot = wires(shapes, &border(&kept, &every(&kept), left)?, 0.9)?;
    let [skin, plate] = parts;
    stage.show("Duck in the scan", Look::Yellow, skin)?;
    stage.show("Table in the scan", Look::Blue, plate)?;
    if !small.is_empty() {
        let dust = part(&mut stage.shapes, &scan, &small, left)?;
        stage.show("Specks", Look::Red, dust)?;
    }
    stage.show("Where the duck stands", Look::Black, foot)?;

    stage.step("Close", "The duck without the table is open below. A flat face closes it.");
    let how = Repair { gap: 0.0, near: 0.0, ..Repair::default() };
    let (closed, report) = repair(&kept, &how)?;
    // Narrow triangles go, too. Now and then two of them hang together so that this is refused; then they stay, and a
    // note says so
    let slim = repair(&closed, &Repair { thin: 0.02, ..how });
    stage.note("Narrow triangles taken out (1 yes, 0 refused)", f64::from(u8::from(slim.is_ok())), "");
    let closed = slim.map_or(closed, |(slim, _)| slim);
    stage.proof("Openings closed", report.closed.len() as f64, "", 1.0);
    stage.note("Volume of the duck", volume(&closed), "mm³");
    // Leaned back, so that one sees it from below
    let (sin, cos) = (-70.0_f64).to_radians().sin_cos();
    let mut leaned = closed.clone();
    for p in &mut leaned.points {
        *p = Vec3::new(p.x + far - 4.0, p.y * cos - p.z * sin, p.y * sin + p.z * cos + 20.0);
    }
    let body = part(&mut stage.shapes, &leaned, &every(&leaned), Vec3::ZERO)?;
    stage.show("Duck, one closed solid", Look::Yellow, body)?;
    // The triangles that closed the hole have a surface number of their own. They are drawn a little in front of it
    let new: Vec<u32> = every(&leaned).into_iter().filter(|t| leaned.surfaces[*t as usize] != 0).collect();
    let foot = part(&mut stage.shapes, &leaned, &new, Vec3::new(0.0, sin, -cos) * 0.1)?;
    stage.show("New bottom", Look::White, foot)
}

/// Adds a small pyramid in the air, at a place that looks like chance.
fn speck(mesh: &mut Mesh, k: u32, table: f64) {
    let turn = 2.4 * f64::from(k);
    let far = table - 4.0 - f64::from(k * 5 % 7);
    let middle = Vec3::new(turn.cos() * far, turn.sin() * far, 16.0 + f64::from(k * 11 % 40));
    let size = 1.5 + 0.25 * f64::from(k * 3 % 5);
    let first = mesh.points.len() as u32;
    for corner in [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]] {
        mesh.points.push(middle + Vec3::new(corner[0], corner[1], corner[2]) * size);
    }
    mesh.triangles.extend([[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]].map(|t| t.map(|i| i + first)));
}
