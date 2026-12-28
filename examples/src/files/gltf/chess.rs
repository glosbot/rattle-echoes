// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A chess board: thirty-two pieces and sixty-four squares, but each kind of body is stored in the file only once.

use super::back::read;
use super::{Material, Model, turned};
use crate::draw::{at, block, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, pattern, turn};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "chess",
    name: "Chess set",
    about: "A board with all its pieces, written as a GLB file. The file holds one pawn in each colour and one square \
            of each shade, and says with a matrix where each copy stands. What is drawn here stands where the matrices \
            read back from the file put it.",
    look_at: "Change how many moves have been played: only the matrices in the file change. Compare the notes: many \
              places, few bodies.",
    variants: &["write"],
    settings: &[
        Setting::count("moves", "Moves played", 5, 0, 6),
        Setting::length("square", "Size of a square", 40.0, 34.0, 60.0),
    ],
    build,
};

/// The moves of a quiet opening: from column and row to column and row, counted from 0.
const MOVES: [[usize; 4]; 6] = [[4, 1, 4, 3], [4, 6, 4, 4], [6, 0, 5, 2], [1, 7, 2, 5], [5, 0, 1, 4], [0, 6, 0, 5]];

/// The back row from left to right, as numbers of the kinds: rook, knight, bishop, queen, king.
const BACK: [usize; 8] = [1, 2, 3, 4, 5, 3, 2, 1];
const NAMES: [[&str; 6]; 2] = [
    ["White pawn", "White rook", "White knight", "White bishop", "White queen", "White king"],
    ["Black pawn", "Black rook", "Black knight", "Black bishop", "Black queen", "Black king"],
];

/// The foot that all pieces share, then what goes above it up to the axis.
fn on_foot(shapes: &mut Shapes, top: &[(f64, f64)]) -> Result<Body> {
    let mut outline = vec![(0.0, 0.0), (13.0, 0.0), (13.0, 4.0), (10.0, 7.0)];
    outline.extend_from_slice(top);
    turned(shapes, &outline)
}

/// Pawn, rook, knight, bishop, queen and king, standing at the origin and looking along +y.
fn pieces(shapes: &mut Shapes) -> Result<[Body; 6]> {
    let pawn =
        on_foot(shapes, &[(5.0, 22.0), (8.0, 24.0), (4.0, 26.0), (7.5, 30.0), (7.5, 35.0), (3.0, 40.0), (0.0, 40.0)])?;
    let tower = on_foot(shapes, &[(8.0, 34.0), (11.0, 37.0), (11.0, 46.0), (0.0, 46.0)])?;
    let inside = rod(shapes, Vec3::Z * 41.0, Vec3::Z * 50.0, 7.0)?;
    let across = block(shapes, Vec3::new(-14.0, -2.5, 41.0), Vec3::new(14.0, 2.5, 50.0))?;
    let along = block(shapes, Vec3::new(-2.5, -14.0, 41.0), Vec3::new(2.5, 14.0, 50.0))?;
    let rook = cut(shapes, &tower, &[&inside, &across, &along])?;

    let neck = on_foot(shapes, &[(9.0, 12.0), (0.0, 12.0)])?;
    let head = [(-9.0, 11.0), (7.0, 11.0), (6.0, 24.0), (14.0, 31.0), (12.0, 38.0), (3.0, 37.0), (1.0, 45.0)];
    let mut head: Vec<Vec3> = head.iter().map(|(y, z)| at(*y, *z)).collect();
    head.extend([at(-2.0, 50.0), at(-8.0, 40.0), at(-11.0, 26.0)]);
    let side = Frame { origin: Vec3::X * -4.5, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let head = raise(shapes, &side, &[polygon(&head)?], 9.0)?;
    let knight = join(shapes, &[&neck, &head])?;

    let bishop = on_foot(
        shapes,
        &[(4.5, 33.0), (8.5, 35.0), (4.0, 37.0), (8.0, 44.0), (6.0, 51.0), (2.0, 55.0), (3.0, 58.0), (0.0, 59.0)],
    )?;
    let slit = block(shapes, Vec3::new(-10.0, 2.0, 43.0), Vec3::new(10.0, 4.5, 60.0))?;
    let bishop = cut(shapes, &bishop, &[&slit])?;

    let crown = on_foot(shapes, &[(5.0, 44.0), (10.0, 46.0), (6.0, 49.0), (11.0, 62.0), (0.0, 62.0)])?;
    let notch = block(shapes, Vec3::new(-2.0, 4.0, 56.0), Vec3::new(2.0, 14.0, 66.0))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let mut notches = Vec::new();
    for place in pattern::circle(&axis, 6, TAU, false)? {
        notches.push(echoes_kernel::moved(shapes, &notch, &place)?);
    }
    let crown = cut(shapes, &crown, &notches.iter().collect::<Vec<_>>())?;
    let knob = turned(shapes, &[(0.0, 60.0), (3.5, 63.0), (3.5, 66.0), (0.0, 69.0)])?;
    let queen = join(shapes, &[&crown, &knob])?;

    let body = on_foot(shapes, &[(5.0, 46.0), (10.5, 48.0), (6.5, 50.0), (10.0, 62.0), (0.0, 62.0)])?;
    let upright = block(shapes, Vec3::new(-2.0, -2.0, 60.0), Vec3::new(2.0, 2.0, 76.0))?;
    let bar = block(shapes, Vec3::new(-6.0, -1.8, 68.0), Vec3::new(6.0, 1.8, 72.0))?;
    let king = join(shapes, &[&body, &upright, &bar])?;
    Ok([pawn, rook, knight, bishop, queen, king])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let moves = values.count("moves")? as usize;
    let square = values.number("square")?;
    let mut model = Model::default();

    stage.step("Looks", "Wood and green lacquer for the board, ivory and ebony for the pieces.");
    let material = |name, drawn, rgb, roughness| Material { name, drawn, rgb, opacity: 1.0, metalness: 0.0, roughness };
    let light = model.material(material("light wood", Look::Wood, [0.85, 0.68, 0.45], 0.6));
    let dark = model.material(material("green lacquer", Look::Green, [0.12, 0.35, 0.2], 0.6));
    let ivory = model.material(material("ivory", Look::White, [0.93, 0.91, 0.84], 0.3));
    let ebony = model.material(material("ebony", Look::Black, [0.08, 0.07, 0.07], 0.3));

    stage.step("Bodies", "One square of each shade, one frame, and each piece once in each colour.");
    let half = square / 2.0;
    let tile = block(&mut stage.shapes, Vec3::new(-half, -half, -6.0), Vec3::new(half, half, 0.0))?;
    let edge = 4.0 * square + 14.0;
    let frame = block(&mut stage.shapes, Vec3::new(-edge, -edge, -12.0), Vec3::new(edge, edge, -1.0))?;
    let room = block(
        &mut stage.shapes,
        Vec3::new(-4.0 * square, -4.0 * square, -6.0),
        Vec3::new(4.0 * square, 4.0 * square, 2.0),
    )?;
    let frame = cut(&stage.shapes, &frame, &[&room])?;
    let tiles = [model.part("Light square", tile.clone(), light), model.part("Dark square", tile, dark)];
    let frame = model.part("Frame", frame, dark);
    let shapes = pieces(&mut stage.shapes)?;
    let mut kinds = [[0; 6]; 2];
    for (colour, look) in [ivory, ebony].into_iter().enumerate() {
        for (kind, body) in shapes.iter().enumerate() {
            kinds[colour][kind] = model.part(NAMES[colour][kind], body.clone(), look);
        }
    }

    stage.step("Places", format!("64 squares, the frame and 32 pieces, after {moves} moves."));
    let spot = |column: usize, row: usize| Vec3::new((column as f64 - 3.5) * square, (row as f64 - 3.5) * square, 0.0);
    let shift = |to: Vec3| Matrix { origin: to, ..Matrix::IDENTITY };
    model.place(frame, Matrix::IDENTITY);
    for row in 0..8 {
        for column in 0..8 {
            model.place(tiles[(column + row + 1) % 2], shift(spot(column, row)));
        }
    }
    // Black pieces look back at the white ones.
    let around = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, PI)?;
    let mut followed = None;
    for (colour, row, kind_of) in [(0, 0, None), (0, 1, Some(0)), (1, 6, Some(0)), (1, 7, None)] {
        for (column, back) in BACK.into_iter().enumerate() {
            let kind = kind_of.unwrap_or(back);
            let mut field = [column, row];
            for step in &MOVES[..moves] {
                if field == [step[0], step[1]] {
                    field = [step[2], step[3]];
                }
            }
            let facing = if colour == 0 { Matrix::IDENTITY } else { around };
            model.place(kinds[colour][kind], facing.then(&shift(spot(field[0], field[1]))));
            if colour == 0 && row == 1 && column == 4 {
                followed = Some((model.items.len() - 1, spot(field[0], field[1])));
            }
        }
    }

    stage.step("Write the GLB file", "Each body once, each place as a matrix, then everything is read back.");
    let data = model.write("Chess set", &stage.shapes)?;
    let file = read(&data)?;
    file.proofs(stage, &model)?;
    if let Some((number, wanted)) = followed {
        let found = file.nodes()?[number].2.origin;
        stage.proof("King's pawn in the file, along the files", found.x, "mm", wanted.x);
        stage.proof("King's pawn in the file, along the ranks", found.y, "mm", wanted.y);
    }
    let [low, high] = file.bounds()?;
    stage.proof("Width of everything in the file", high.x - low.x, "mm", 2.0 * edge);

    stage.step("Show what the file holds", "Every body at the places read from the file.");
    file.show(stage, &model)
}
