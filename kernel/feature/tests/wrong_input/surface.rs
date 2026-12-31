// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `surface`: patches, ruled strips, sewing, trimming, offsets, thick skins and extensions.

use crate::fix::{NAN, PLACES, Table, either, sound};
use body::Body;
use body::faces::Piece;
use feature::surface::{
    Bend, Cutter, Keep, Lean, Meets, Ruled, Stitched, Untrim, delete_faces, divided, patch, patch_border, reverse,
    ruled, ruled_between, stitch, stitch_pieces, trim, unstitch, untrim,
};
use feature::{Beyond, extend, offset, sew, thicken};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Vec3};

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

fn many(bodies: &Vec<Body>) -> Vec<&Body> {
    bodies.iter().collect()
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way / way.length() }, start: 0.0, end: way.length() }
}

fn square(side: f64, z: f64) -> Vec<Segment> {
    let at = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)].map(|(x, y)| Vec3::new(x, y, z));
    (0..4).map(|i| line(at[i], at[(i + 1) % 4])).collect()
}

const NUMBERS: [f64; 9] = [NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, -1.0, 0.0, 1e-300, 1.0];

fn frames() -> [(&'static str, Frame); 4] {
    [
        ("NaN", Frame { origin: Vec3::Z * NAN, ..Frame::WORLD }),
        ("1e300", Frame { origin: Vec3::Z * 1e300, ..Frame::WORLD }),
        ("no axes", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..Frame::WORLD }),
        ("across", Frame::WORLD),
    ]
}

#[test]
fn offsets_thick_skins_and_sewing() {
    let mut table = Table(Vec::new());
    table.each("thicken by", "?", &NUMBERS, |f, by| {
        let body = thicken(&mut f.shapes, &f.sheet, by, false);
        either(f, body, one)?;
        let body = thicken(&mut f.shapes, &f.sheet, by, true);
        either(f, body, one)
    });
    table.add("thicken a solid", "?", |f| {
        let body = thicken(&mut f.shapes, &f.block, 1.0, false);
        either(f, body, one)
    });
    table.add("thicken nothing", "?", |f| {
        let body = thicken(&mut f.shapes, &f.empty, 1.0, false);
        either(f, body, one)
    });
    table.each("offset by", "?", &NUMBERS, |f, by| {
        let body = offset(&mut f.shapes, &f.block, &f.parts, &[0], by);
        either(f, body, one)
    });
    for face in PLACES {
        let word = if face >= 6 { "face" } else { "?" };
        table.add(format!("offset face {face}"), word, move |f| {
            let body = offset(&mut f.shapes, &f.block, &f.parts, &[face], 1.0);
            either(f, body, one)
        });
        table.add(format!("unstitch {face}"), word, move |f| {
            let bodies = unstitch(&mut f.shapes, &f.block, &f.parts, &[face]);
            either(f, bodies, many)
        });
        table.add(format!("delete_faces {face}"), word, move |f| {
            let body = delete_faces(&mut f.shapes, &f.block, &f.parts, &[face]);
            either(f, body, one)
        });
    }
    for faces in [vec![], vec![0, 0], vec![0, 1, 2, 3, 4, 5]] {
        table.add(format!("faces {faces:?}"), "?", move |f| {
            let bodies = unstitch(&mut f.shapes, &f.block, &f.parts, &faces);
            either(f, bodies, many)?;
            let body = delete_faces(&mut f.shapes, &f.block, &f.parts, &faces);
            either(f, body, one)?;
            let body = offset(&mut f.shapes, &f.block, &f.parts, &faces, 1.0);
            either(f, body, one)
        });
    }
    table.each("extend by", "?", &NUMBERS, |f, by| {
        let edge = f.sheet_parts.faces[0].loops[0].edges[0].0;
        for beyond in [Beyond::Surface, Beyond::Straight] {
            let body = extend(&mut f.shapes, &f.sheet, &f.sheet_parts, &[edge], by, beyond);
            either(f, body, one)?;
        }
        Ok(())
    });
    for edge in [12, u32::MAX] {
        table.add(format!("extend edge {edge}"), "edge", move |f| {
            let body = extend(&mut f.shapes, &f.sheet, &f.sheet_parts, &[edge], 1.0, Beyond::Surface);
            either(f, body, one)
        });
    }
    table.add("extend no edge", "?", |f| {
        let body = extend(&mut f.shapes, &f.sheet, &f.sheet_parts, &[], 1.0, Beyond::Surface);
        either(f, body, one)
    });
    table.add("reverse nothing", "?", |f| either(f, reverse(&f.empty), one));
    table.add("reverse a solid", "?", |f| either(f, reverse(&f.block), one));
    table.each("stitch limit", "?", &NUMBERS, |f, limit| {
        let made = stitch(&mut f.shapes, &[&f.sheet], limit, true);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())?;
        let plane = Surface::Plane { frame: Frame::WORLD };
        let pieces = [Piece { surface: plane, borders: vec![square(10.0, 0.0)] }];
        let made = stitch_pieces(&mut f.shapes, &pieces, limit, false);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())
    });
    for number in [NAN, f64::INFINITY, 1e300] {
        table.add(format!("stitch_pieces of a side at {number:e}"), "?", move |f| {
            let plane = Surface::Plane { frame: Frame::WORLD };
            let pieces = [Piece { surface: plane, borders: vec![square(number, 0.0)] }];
            let made = stitch_pieces(&mut f.shapes, &pieces, 0.01, false);
            either(f, made, |s: &Stitched| s.bodies.iter().collect())
        });
    }
    table.add("stitch_pieces without borders", "?", |f| {
        let plane = Surface::Plane { frame: Frame::WORLD };
        let pieces = [Piece { surface: plane, borders: vec![] }];
        let made = stitch_pieces(&mut f.shapes, &pieces, 0.01, false);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())
    });
    table.add("stitch nothing", "?", |f| {
        let made = stitch(&mut f.shapes, &[], 0.01, true);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())?;
        let made = stitch_pieces(&mut f.shapes, &[], 0.01, true);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())
    });
    table.add("stitch the same twice", "?", |f| {
        let made = stitch(&mut f.shapes, &[&f.sheet, &f.sheet], 0.01, true);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())
    });
    table.add("stitch another table", "?", |f| {
        let made = stitch(&mut f.shapes, &[&f.other], 0.01, true);
        either(f, made, |s: &Stitched| s.bodies.iter().collect())
    });
    table.add("sew nothing", "?", |f| {
        let body = sew(&mut f.shapes, &[]);
        either(f, body, one)
    });
    table.add("sew a face without corners", "?", |f| {
        let body = sew(&mut f.shapes, &[vec![]]);
        either(f, body, one)?;
        let body = sew(&mut f.shapes, &[vec![vec![]]]);
        either(f, body, one)
    });
    table.each("sew a corner at", "?", &NUMBERS, |f, x| {
        let face = vec![vec![vec![Vec3::ZERO, Vec3::X * 5.0, Vec3::new(x, 5.0, 0.0)]]];
        let body = sew(&mut f.shapes, &face);
        either(f, body, one)
    });
    table.add("another table", "table", |f| offset(&mut f.shapes, &f.other, &f.other_parts, &[0], 1.0).map(drop));
    table
        .add("another table, unstitch", "table", |f| unstitch(&mut f.shapes, &f.other, &f.other_parts, &[0]).map(drop));
    table.add("another table, delete", "table", |f| {
        delete_faces(&mut f.shapes, &f.other, &f.other_parts, &[0]).map(drop)
    });
    table.add("another table, extend", "table", |f| {
        extend(&mut f.shapes, &f.other, &f.other_parts, &[0], 1.0, Beyond::Surface).map(drop)
    });
    table.run();
}

#[test]
fn patches_strips_and_trimming() {
    let mut table = Table(Vec::new());
    table.add("patch, ordinary", "", |f| {
        let body = patch(&mut f.shapes, &square(10.0, 0.0), &[]);
        either(f, body, one)
    });
    table.each("patch of side", "?", &NUMBERS, |f, side| {
        let body = patch(&mut f.shapes, &square(side, 0.0), &[]);
        either(f, body, one)
    });
    table.add("patch of nothing", "?", |f| {
        let body = patch(&mut f.shapes, &[], &[]);
        either(f, body, one)
    });
    table.add("patch with an empty hole", "?", |f| {
        let body = patch(&mut f.shapes, &square(10.0, 0.0), &[vec![]]);
        either(f, body, one)
    });
    table.add("patch with itself as a hole", "?", |f| {
        let body = patch(&mut f.shapes, &square(10.0, 0.0), &[square(10.0, 0.0)]);
        either(f, body, one)
    });
    table.add("patch of one line", "?", |f| {
        let body = patch(&mut f.shapes, &[line(Vec3::ZERO, Vec3::X)], &[]);
        either(f, body, one)
    });
    table.each("ruled_between at", "?", &NUMBERS, |f, z| {
        let body = ruled_between(&mut f.shapes, &line(Vec3::ZERO, Vec3::X * 5.0), &square(5.0, z)[2]);
        either(f, body, one)
    });
    table.add("ruled_between a curve and itself", "?", |f| {
        let a = line(Vec3::ZERO, Vec3::X * 5.0);
        let body = ruled_between(&mut f.shapes, &a, &a);
        either(f, body, one)
    });
    table.each("ruled length", "?", &NUMBERS, |f, length| {
        let edge = f.parts.faces[0].loops[0].edges[0].0;
        for lean in [Lean::Along, Lean::Square, Lean::Direction(Vec3::new(1.0, 1.0, 1.0)), Lean::Angle(0.3)] {
            let what = Ruled { face: 0, edges: &[edge], lean, length, bend: Bend::Round };
            let bodies = ruled(&mut f.shapes, &f.block, &f.parts, &what);
            either(f, bodies, many)?;
        }
        Ok(())
    });
    table.each("ruled lean", "?", &NUMBERS, |f, v| {
        let edge = f.parts.faces[0].loops[0].edges[0].0;
        for lean in [Lean::Angle(v), Lean::Direction(Vec3::X * v)] {
            let what = Ruled { face: 0, edges: &[edge], lean, length: 2.0, bend: Bend::Sharp };
            let bodies = ruled(&mut f.shapes, &f.block, &f.parts, &what);
            either(f, bodies, many)?;
        }
        Ok(())
    });
    for (face, edge) in [(99, 0), (u32::MAX, 0), (0, 99), (0, u32::MAX)] {
        let word = if face > 5 { "face" } else { "edge" };
        table.add(format!("ruled face {face} edge {edge}"), word, move |f| {
            let what = Ruled { face, edges: &[edge], lean: Lean::Square, length: 2.0, bend: Bend::Sharp };
            ruled(&mut f.shapes, &f.block, &f.parts, &what).map(drop)
        });
    }
    table.add("ruled, no edge", "?", |f| {
        let what = Ruled { face: 0, edges: &[], lean: Lean::Square, length: 2.0, bend: Bend::Sharp };
        let bodies = ruled(&mut f.shapes, &f.block, &f.parts, &what);
        either(f, bodies, many)
    });
    for edge in [0, 3, 12, u32::MAX] {
        table.add(format!("patch_border at {edge}"), if edge >= 12 { "edge" } else { "?" }, move |f| {
            let body = patch_border(&mut f.shapes, &f.sheet, &f.sheet_parts, edge, Meets::Tangent);
            either(f, body, one)
        });
    }
    table.add("patch_border of a solid", "?", |f| {
        let body = patch_border(&mut f.shapes, &f.block, &f.parts, 0, Meets::Edge);
        either(f, body, one)
    });
    for (name, frame) in frames() {
        table.add(format!("divided by a plane, {name}"), "?", move |f| {
            let pieces = divided(&mut f.shapes, &f.sheet, &[Cutter::Plane(&frame)])?;
            pieces.iter().try_for_each(|p| sound(&f.shapes, &p.body).map_err(Error::broken))
        });
        table.add(format!("trim by a plane, {name}"), "?", move |f| {
            let body = trim(&mut f.shapes, &f.sheet, &[Cutter::Plane(&frame)], &Keep::Front);
            either(f, body, one)
        });
    }
    table.add("trim by nothing", "?", |f| {
        let body = trim(&mut f.shapes, &f.sheet, &[], &Keep::Back);
        either(f, body, one)?;
        divided(&mut f.shapes, &f.sheet, &[]).map(drop)
    });
    table.add("trim by an empty body", "?", |f| {
        let body = trim(&mut f.shapes, &f.sheet, &[Cutter::Body(&f.empty)], &Keep::Back);
        either(f, body, one)
    });
    table.add("trim by an empty sketch", "?", |f| {
        let cutter = Cutter::Sketch { place: &Frame::WORLD, chains: &[] };
        let body = trim(&mut f.shapes, &f.sheet, &[cutter], &Keep::Back);
        either(f, body, one)
    });
    table.each("trim at", "?", &NUMBERS, |f, x| {
        for keep in [Keep::At(&[Vec3::X * x]), Keep::Without(&[Vec3::X * x])] {
            let body = trim(&mut f.shapes, &f.sheet, &[Cutter::Plane(&Frame::WORLD)], &keep);
            either(f, body, one)?;
        }
        Ok(())
    });
    for face in PLACES {
        table.add(format!("untrim face {face}"), if face >= 1 { "face" } else { "?" }, move |f| {
            let body = untrim(&mut f.shapes, &f.sheet, &f.sheet_parts, face, &Untrim::Holes);
            either(f, body, one)
        });
    }
    table.each("untrim beyond", "?", &NUMBERS, |f, beyond| {
        let body = untrim(&mut f.shapes, &f.sheet, &f.sheet_parts, 0, &Untrim::All { beyond });
        either(f, body, one)
    });
    table.each("untrim holes at", "?", &NUMBERS, |f, x| {
        let body = untrim(&mut f.shapes, &f.sheet, &f.sheet_parts, 0, &Untrim::HolesAt(&[Vec3::X * x]));
        either(f, body, one)
    });
    table.add("another table, ruled", "table", |f| {
        let what = Ruled { face: 0, edges: &[0], lean: Lean::Square, length: 2.0, bend: Bend::Sharp };
        ruled(&mut f.shapes, &f.other, &f.other_parts, &what).map(drop)
    });
    table.add("another table, patch_border", "table", |f| {
        patch_border(&mut f.shapes, &f.other, &f.other_parts, 0, Meets::Edge).map(drop)
    });
    table.add("another table, untrim", "table", |f| {
        untrim(&mut f.shapes, &f.other, &f.other_parts, 0, &Untrim::Holes).map(drop)
    });
    table.add("another table, trim", "?", |f| {
        let body = trim(&mut f.shapes, &f.other, &[Cutter::Plane(&Frame::WORLD)], &Keep::Back);
        either(f, body, one)
    });
    table.run();
}
