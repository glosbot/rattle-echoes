// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The boards of the outer wall.
//!
//! The wall is a stack of flat boards. Each one follows the outline as a band; all but the uppermost also carry half of a
//! wall along the seam. The uppermost is a narrow lip, and the panels base fills the step beside it.

use crate::artwork::Size;
use crate::plane::{Point, distance};
use crate::rings::inset;
use crate::seam::beside;
use crate::stack::{SEAM_WALL_WIDTH, WALL_WIDTH, WallLayers};
use cad::python::{round, text};
use cad::{Result, Stop};
use io::json::Json;

/// The names of the two halves of the sign, which are separate things until they are bolted together.
pub const HALVES: [&str; 2] = ["A", "B"];

/// The width of the groove for a panels base with a border of 20 mm and 0.5 mm of play.
pub const GROOVE: f64 = 20.5;

/// How close the end of a drawn board must be to a corner of the outline.
const CORNER: f64 = 2.0;

/// The group of boards that are not in a group.
const NO_GROUP: &str = "default";

/// A board of the wall as it was drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    id: String,
    /// 0 for half A and 1 for half B.
    half: usize,
    /// Boards of one group that follow each other are cut out of one piece.
    group: String,
    /// The side of the outline along which it lies. None for a board along the seam.
    side: Option<usize>,
}

/// The boards that are cut out of one piece of wood.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Along these sides of the outline, which follow each other.
    Outside {
        /// 0 for half A and 1 for half B.
        half: usize,
        /// The numbers of the sides.
        sides: Vec<usize>,
    },
    /// Along the seam.
    Seam {
        /// 0 for half A and 1 for half B.
        half: usize,
    },
}

/// The boards in the `walls` of the plan, drawn for a sign of the size `drawn`, on a sign of another size with this
/// outline. Every side of the outline must have exactly one board.
pub fn boards(walls: &Json, drawn: Size, size: Size, outline: &[Point]) -> Result<Vec<Board>> {
    let scale = (size.width / drawn.width, size.height / drawn.height);
    let mut boards: Vec<Board> = Vec::new();
    for entry in list(walls, "boards")? {
        let ends = list(entry, "endpoints_mm")?.iter().map(|end| scaled(end, scale)).collect::<Result<Vec<Point>>>()?;
        let along_seam = entry.get("kind").and_then(Json::as_text) == Some("seam");
        let side = if along_seam { None } else { Some(side_between(outline, &ends)?) };
        let id = word(entry, "id")?.to_string();
        if let Some(other) = boards.iter().find(|board| board.side.is_some() && board.side == side) {
            return Err(Stop::value(format!(
                "wall_boards_mm: outline edge {} claimed by both '{}' and '{id}'",
                side.unwrap_or_default(),
                other.id
            )));
        }
        let half = word(entry, "half")?;
        let half = HALVES.iter().position(|name| *name == half).ok_or_else(|| Stop::key(half))?;
        let group = entry.get("group").and_then(Json::as_text).filter(|group| !group.is_empty());
        boards.push(Board { id, half, group: group.unwrap_or(NO_GROUP).to_string(), side });
    }
    check_all_there(&boards, outline.len())?;
    check_groups(&boards, walls)?;
    Ok(boards)
}

fn check_all_there(boards: &[Board], sides: usize) -> Result<()> {
    let bare: Vec<usize> = (0..sides).filter(|side| boards.iter().all(|board| board.side != Some(*side))).collect();
    match bare.is_empty() {
        true => Ok(()),
        false => Err(Stop::value(format!(
            "wall_boards_mm: outline edges {bare:?} not covered by any silhouette board (the walls block is incomplete)"
        ))),
    }
}

fn check_groups(boards: &[Board], walls: &Json) -> Result<()> {
    let known: Vec<&str> = match walls.get("groups") {
        Some(_) => list(walls, "groups")?.iter().map(|group| word(group, "id")).collect::<Result<_>>()?,
        None => Vec::new(),
    };
    let strange = boards.iter().find(|board| board.group != NO_GROUP && !known.contains(&board.group.as_str()));
    match strange {
        None => Ok(()),
        Some(board) => {
            Err(Stop::value(format!("wall_boards_mm: boards reference undeclared groups {{'{}'}}", board.group)))
        }
    }
}

/// The side of the outline between two of its corners. Side k goes from corner k to the next one.
fn side_between(outline: &[Point], ends: &[Point]) -> Result<usize> {
    let corner = |end: Point| {
        let mut best = (0, f64::INFINITY);
        for (index, corner) in outline.iter().enumerate() {
            let away = distance(end, *corner);
            if away < best.1 {
                best = (index, away);
            }
        }
        match best.1 > CORNER {
            true => Err(Stop::value(format!(
                "wall board endpoint ({}, {}) is {:.3} mm from any outline vertex (> {} mm) — not on the outline",
                text(end.0),
                text(end.1),
                best.1,
                text(CORNER)
            ))),
            false => Ok(best.0),
        }
    };
    let [first, second] = ends else {
        return Err(Stop::value("wall board needs two endpoints"));
    };
    let (first, second) = (corner(*first)?, corner(*second)?);
    let follows = |a: usize, b: usize| (a + 1) % outline.len() == b;
    match (follows(first, second), follows(second, first)) {
        (true, _) => Ok(first),
        (_, true) => Ok(second),
        _ => Err(Stop::value(format!("wall board endpoints map to non-adjacent outline vertices {first},{second}"))),
    }
}

/// The boards by the pieces of wood out of which they are cut: along the outline in the order of its sides, then along
/// the seam. Neighbours without a group count as one group too, although the original describes them as single pieces.
pub fn pieces(boards: &[Board]) -> Result<Vec<Piece>> {
    let mut outside: Vec<(usize, &Board)> =
        boards.iter().filter_map(|board| board.side.map(|side| (side, board))).collect();
    outside.sort_by_key(|(side, _)| *side);
    let mut runs: Vec<Vec<(usize, &Board)>> = Vec::new();
    for board in outside {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|last| last.1.group == board.1.group) => run.push(board),
            _ => runs.push(vec![board]),
        }
    }
    // The outline begins somewhere: the last run goes on as the first one when both are of one group.
    if runs.len() >= 2 && runs[0][0].1.group == runs[runs.len() - 1][0].1.group {
        let first = std::mem::take(&mut runs[0]);
        let mut last = runs.pop().unwrap_or_default();
        last.extend(first);
        runs[0] = last;
    }
    if let [run] = &runs[..]
        && run[0].1.group != NO_GROUP
    {
        return Err(Stop::value(
            "board_runs: a single named group covers the ENTIRE ring — a wall ring cannot be one board; split into >= 2 \
             groups",
        ));
    }
    let mut pieces = Vec::new();
    for run in runs {
        let (half, group) = (run[0].1.half, &run[0].1.group);
        let sides: Vec<usize> = run.iter().map(|(side, _)| *side).collect();
        if run.iter().any(|(_, board)| board.half != half) {
            return Err(Stop::value(format!(
                "board_runs: group '{group}' run {sides:?} spans both halves — halves are physically separate fixtures"
            )));
        }
        pieces.push(Piece::Outside { half, sides });
    }
    pieces.extend(boards.iter().filter(|board| board.side.is_none()).map(|board| Piece::Seam { half: board.half }));
    Ok(pieces)
}

/// The line along some sides of the outline that follow each other, moved to the inside by `by`.
pub fn line_along(outline: &[Point], sides: &[usize], by: f64) -> Result<Vec<Point>> {
    let moved = inset(outline, by)?;
    let first = sides.first().copied().unwrap_or(0);
    Ok((0..=sides.len()).map(|step| moved[(first + step) % moved.len()]).collect())
}

/// The part of the wall along the seam that belongs to one half of the sign: from the seam towards `inside`.
pub fn seam_wall(seam: &[Point], inside: Point) -> Result<Vec<Point>> {
    let mut corners = seam.to_vec();
    corners.extend(beside(seam, SEAM_WALL_WIDTH, inside)?.into_iter().rev());
    Ok(corners)
}

/// What a board of the wall is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// 1 is the lowest.
    pub number: i64,
    /// How wide the band along the outline is.
    pub width: f64,
    /// Whether it carries the panels base, and with it has a wall along the seam. The uppermost is only the lip beside it.
    pub seat: bool,
}

/// All boards of a wall, from the lowest on, for a groove of this width.
pub fn layers(wall: WallLayers, groove: f64) -> Result<Vec<Layer>> {
    let count = wall.count();
    if !wall.have_groove() {
        return Err(Stop::value(format!(
            "layer_specs needs n>=2 (n={count} has no lip layer); the layered wall's groove is emergent from >=2 layers"
        )));
    }
    let lip = WALL_WIDTH - groove;
    if lip <= 0.0 {
        return Err(Stop::value(format!(
            "layer_specs: lip width = wall_thk({}) - groove_w({}) = {} mm must be > 0 (an outer lip must remain to \
             conceal the panels_base border)",
            text(WALL_WIDTH),
            text(groove),
            text(lip)
        )));
    }
    let layer = |number| match number < count {
        true => Layer { number, width: round(WALL_WIDTH, 6), seat: true },
        false => Layer { number, width: round(lip, 6), seat: false },
    };
    Ok((1..=count).map(layer).collect())
}

fn scaled(end: &Json, scale: (f64, f64)) -> Result<Point> {
    let place = |part: usize| end.as_list().and_then(|end| end.get(part)).and_then(Json::as_number);
    match (place(0), place(1)) {
        (Some(x), Some(y)) => Ok((x * scale.0, y * scale.1)),
        _ => Err(Stop::value("wall board endpoint is not [x, y]")),
    }
}

fn list<'a>(entry: &'a Json, key: &str) -> Result<&'a [Json]> {
    entry.get(key).and_then(Json::as_list).ok_or_else(|| Stop::key(key))
}

fn word<'a>(entry: &'a Json, key: &str) -> Result<&'a str> {
    entry.get(key).and_then(Json::as_text).ok_or_else(|| Stop::key(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Point; 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    const DRAWN: Size = Size { width: 10.0, height: 10.0 };
    const SIZE: Size = Size { width: 100.0, height: 100.0 };

    /// The four sides of a square in these halves and groups, drawn ten times smaller.
    fn walls(sides: [(&str, &str); 4]) -> Json {
        let ends = ["[[0,0],[10,0]]", "[[10,10],[10,0]]", "[[10,10],[0,10]]", "[[0,10],[0,0]]"];
        let boards: Vec<String> = (0..4)
            .map(|side| {
                let (half, group) = sides[side];
                let ends = ends[side];
                format!(r#"{{"id":"W{side}","half":"{half}","group":"{group}","endpoints_mm":{ends}}}"#)
            })
            .collect();
        let seam = r#"{"id":"WA","half":"A","kind":"seam","endpoints_mm":[[5,0],[5,10]]}"#;
        let text = format!(r#"{{"boards":[{},{seam}],"groups":[{{"id":"G1"}},{{"id":"G2"}}]}}"#, boards.join(","));
        Json::read(text.as_bytes()).unwrap()
    }

    #[test]
    fn neighbours_of_one_group_are_one_piece() {
        let walls = walls([("A", "G1"), ("B", "G2"), ("B", "G2"), ("A", "G1")]);
        let boards = boards(&walls, DRAWN, SIZE, &SQUARE).unwrap();
        let expected = [
            Piece::Outside { half: 0, sides: vec![3, 0] },
            Piece::Outside { half: 1, sides: vec![1, 2] },
            Piece::Seam { half: 0 },
        ];
        assert_eq!(pieces(&boards).unwrap(), expected);
        let line = line_along(&SQUARE, &[3, 0], 10.0).unwrap();
        let near = |a: Point, b: Point| distance(a, b) < 1e-9;
        assert!(near(line[0], (10.0, 90.0)) && near(line[1], (10.0, 10.0)) && near(line[2], (90.0, 10.0)));
    }

    #[test]
    fn a_wall_that_cannot_be_built_is_refused() {
        let made = |sides| boards(&walls(sides), DRAWN, SIZE, &SQUARE);
        assert!(made([("A", "G3"); 4]).is_err(), "G3 is not declared");
        assert!(pieces(&made([("A", "G1"); 4]).unwrap()).is_err(), "a ring cannot be one board");
        assert!(pieces(&made([("A", "G1"), ("B", "G1"), ("B", "G2"), ("A", "G2")]).unwrap()).is_err());
        assert!(boards(&walls([("A", "G1"); 4]), DRAWN, SIZE, &SQUARE[..3]).is_err());
    }

    #[test]
    fn only_the_uppermost_layer_is_a_lip() {
        // A lip of 17.6 mm beside a groove of 20.5 mm.
        let wall = |count| WallLayers::new(count).unwrap();
        let five = layers(wall(5), GROOVE).unwrap();
        assert!(five[..4].iter().all(|layer| layer.seat && layer.width == 38.1));
        assert_eq!(five[4], Layer { number: 5, width: 17.6, seat: false });
        assert!(layers(wall(1), GROOVE).is_err() && layers(wall(5), 38.1).is_err());
    }
}
