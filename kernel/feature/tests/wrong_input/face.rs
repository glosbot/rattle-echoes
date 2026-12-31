// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `face`: shell, draft, faces moved, offset, replaced and divided.

use crate::fix::{BAD, Fix, NAN, PLACES, Table, either};
use body::Body;
use feature::{
    Around, Corners, Draft, FaceKnife, OwnWall, Shell, Slant, Target, delete_face, draft, move_face, offset_face,
    open_face, replace_face, round_face, shell, split_face,
};
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Result, Vec3};

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

fn hollow(f: &mut Fix, step: &Shell) -> Result<()> {
    let body = shell(&mut f.shapes, &f.block, &f.parts, step);
    either(f, body, one)
}

const SHELL: Shell<'static> = Shell { open: &[0], inside: 2.0, outside: 0.0, others: &[], corners: Corners::Sharp };

#[test]
fn work_on_faces() {
    let mut table = Table(Vec::new());
    table.add("shell, ordinary", "", |f| hollow(f, &SHELL));
    table.each("shell inside", "?", &BAD, |f, inside| hollow(f, &Shell { inside, ..SHELL }));
    table.each("shell outside", "?", &BAD, |f, outside| hollow(f, &Shell { outside, ..SHELL }));
    table.each("own wall", "?", &BAD, |f, inside| {
        hollow(f, &Shell { others: &[OwnWall { face: 1, inside, outside: 0.0 }], ..SHELL })
    });
    for face in PLACES {
        let word = if face >= 6 { "face" } else { "?" };
        table.add(format!("shell open {face}"), word, move |f| hollow(f, &Shell { open: &[face], ..SHELL }));
        table.add(format!("own wall of face {face}"), word, move |f| {
            hollow(f, &Shell { others: &[OwnWall { face, inside: 1.0, outside: 0.0 }], ..SHELL })
        });
        table.add(format!("offset_face {face}"), word, move |f| {
            let body = offset_face(&mut f.shapes, &f.block, &f.parts, &[(face, 1.0)]);
            either(f, body, one)
        });
        table.add(format!("round_face {face}"), if face >= 6 { "face" } else { "?" }, move |f| {
            let body = round_face(&mut f.shapes, &f.block, &f.parts, &[face], 2.0);
            either(f, body, one)
        });
        table.add(format!("move_face {face}"), word, move |f| {
            let shift = Matrix { origin: Vec3::Z, ..Matrix::IDENTITY };
            let body = move_face(&mut f.shapes, &f.block, &f.parts, &[face], &shift);
            either(f, body, one)
        });
        table.add(format!("replace_face {face}"), word, move |f| {
            let plane = Surface::Plane { frame: Frame { origin: Vec3::Z * 12.0, ..Frame::WORLD } };
            let body = replace_face(&mut f.shapes, &f.block, &f.parts, &[face], Target::Surface(&plane));
            either(f, body, one)
        });
        table.add(format!("delete_face {face}"), word, move |f| {
            let body = delete_face(&mut f.shapes, &f.block, &f.parts, &[face]);
            either(f, body, one)
        });
        table.add(format!("open_face {face}"), word, move |f| either(f, open_face(&f.block, &f.parts, &[face]), one));
        table.add(format!("split_face {face}"), word, move |f| {
            let body = split_face(&mut f.shapes, &f.block, &f.parts, &[face], FaceKnife::Plane(&Frame::WORLD));
            either(f, body, one)
        });
        table.add(format!("draft face {face}"), word, move |f| {
            let step = Draft {
                faces: &[face],
                pull: Vec3::Z,
                around: Around::Plane(&Frame::WORLD),
                slant: Slant::Whole(0.1),
                tangent: false,
            };
            let body = draft(&mut f.shapes, &f.block, &f.parts, &step);
            either(f, body, one)
        });
    }
    table.add("shell, no face open", "?", |f| hollow(f, &Shell { open: &[], ..SHELL }));
    table.add("shell, a face twice", "?", |f| hollow(f, &Shell { open: &[0, 0], ..SHELL }));
    table.add("shell, all faces open", "?", |f| hollow(f, &Shell { open: &[0, 1, 2, 3, 4, 5], ..SHELL }));
    table.each("offset_face distance", "?", &BAD, |f, by| {
        let body = offset_face(&mut f.shapes, &f.block, &f.parts, &[(0, by)]);
        either(f, body, one)
    });
    table.each("round_face radius", "?", &BAD, |f, radius| {
        let body = round_face(&mut f.shapes, &f.bar, &f.parts, &[0], radius);
        either(f, body, one)
    });
    for (name, matrix) in [
        ("NaN", Matrix { origin: Vec3::X * NAN, ..Matrix::IDENTITY }),
        ("1e300", Matrix { origin: Vec3::Z * 1e300, ..Matrix::IDENTITY }),
        ("flat", Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY }),
        ("none", Matrix::IDENTITY),
    ] {
        table.add(format!("move_face by {name}"), "?", move |f| {
            let body = move_face(&mut f.shapes, &f.block, &f.parts, &[0], &matrix);
            either(f, body, one)
        });
    }
    for (name, frame) in [
        ("NaN", Frame { origin: Vec3::Z * NAN, ..Frame::WORLD }),
        ("1e300", Frame { origin: Vec3::Z * 1e300, ..Frame::WORLD }),
        ("no normal", Frame { z: Vec3::ZERO, ..Frame::WORLD }),
    ] {
        table.add(format!("replace_face by a plane, {name}"), "?", move |f| {
            let plane = Surface::Plane { frame };
            let body = replace_face(&mut f.shapes, &f.block, &f.parts, &[0], Target::Surface(&plane));
            either(f, body, one)
        });
        table.add(format!("split_face by a plane, {name}"), "?", move |f| {
            let body = split_face(&mut f.shapes, &f.block, &f.parts, &[0], FaceKnife::Plane(&frame));
            either(f, body, one)
        });
        table.add(format!("draft around a plane, {name}"), "?", move |f| {
            let step = Draft {
                faces: &[2],
                pull: Vec3::Z,
                around: Around::Plane(&frame),
                slant: Slant::Whole(0.1),
                tangent: false,
            };
            let body = draft(&mut f.shapes, &f.block, &f.parts, &step);
            either(f, body, one)
        });
    }
    table.each("draft angle", "?", &BAD, |f, angle| {
        let step = Draft {
            faces: &[2],
            pull: Vec3::Z,
            around: Around::Plane(&Frame::WORLD),
            slant: Slant::Both([angle, 0.1]),
            tangent: true,
        };
        let body = draft(&mut f.shapes, &f.block, &f.parts, &step);
        either(f, body, one)
    });
    table.each("draft pull", "?", &BAD, |f, x| {
        let step = Draft {
            faces: &[2],
            pull: Vec3::new(x, 0.0, 0.0),
            around: Around::Edges(&[0]),
            slant: Slant::Front(0.1),
            tangent: false,
        };
        let body = draft(&mut f.shapes, &f.block, &f.parts, &step);
        either(f, body, one)
    });
    table.each("split_face by a curve of length", "?", &BAD, |f, end| {
        let curve = Curve::Line { origin: Vec3::new(-20.0, 0.0, 10.0), direction: Vec3::X };
        let curves = [Segment { curve, start: 0.0, end }];
        let body = split_face(&mut f.shapes, &f.block, &f.parts, &[0, 1, 2, 3, 4, 5], FaceKnife::Curves(&curves));
        either(f, body, one)
    });
    table.add("split_face by an empty body", "?", |f| {
        let body = split_face(&mut f.shapes, &f.block, &f.parts, &[0], FaceKnife::Body(&f.empty));
        either(f, body, one)
    });
    table.add("split_face by no curve", "?", |f| {
        let body = split_face(&mut f.shapes, &f.block, &f.parts, &[0], FaceKnife::Curves(&[]));
        either(f, body, one)
    });
    table.add("split_face by no sketch", "?", |f| {
        let body = split_face(&mut f.shapes, &f.block, &f.parts, &[0], FaceKnife::Sketch(&Frame::WORLD, &[]));
        either(f, body, one)
    });
    table.add("shell of another table", "?", |f| {
        let body = shell(&mut f.shapes, &f.other, &f.other_parts, &SHELL);
        either(f, body, one)
    });
    table.add("offset_face of another table", "?", |f| {
        let body = offset_face(&mut f.shapes, &f.other, &f.other_parts, &[(0, 1.0)]);
        either(f, body, one)
    });
    table.add("offset_face of a sheet", "?", |f| {
        let body = offset_face(&mut f.shapes, &f.sheet, &f.sheet_parts, &[(0, 1.0)]);
        either(f, body, one)
    });
    table.run();
}
