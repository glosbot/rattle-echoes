// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The parts list after ISO 7573 and the collecting of equal parts.

use super::builder::Sheet;
use super::rect::Rect;
use super::table::{Align, Column, Reading, Table};
use super::title::WIDTH;
use num::{Error, Result, Vec2};
use std::collections::BTreeMap;

/// The height of a row and of the header of a parts list, in millimetres.
const ROWS: [f64; 2] = [7.0, 8.0];

/// One piece of an assembly, before equal ones are collected.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    /// Its name.
    pub name: String,
    /// What makes pieces equal; `None`: the name does.
    pub key: Option<String>,
    /// Its material.
    pub material: String,
    /// The standard it is made after, or a note.
    pub note: String,
}

/// A line of a parts list.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The item number, as in the balloons.
    pub item: u32,
    /// How many pieces there are.
    pub pieces: u32,
    /// Its name (designation).
    pub name: String,
    /// Its material.
    pub material: String,
    /// The standard or a note.
    pub note: String,
}

/// A parts list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartsList {
    /// Its lines, item 1 first.
    pub items: Vec<Item>,
}

/// Where a parts list was put.
#[derive(Clone, Debug)]
pub struct PartsPlaced {
    /// The box of each column of the list, the first one at the right.
    pub columns: Vec<Rect>,
    /// What found no room, for another sheet.
    pub left: Option<PartsList>,
}

impl PartsList {
    /// Collects equal pieces and numbers them in the order in which they appear first. Pieces are equal when they have
    /// the same key, or no key and the same name. An argument when equal pieces differ in material, name or note.
    pub fn collect(pieces: &[Piece]) -> Result<PartsList> {
        let mut found: BTreeMap<(bool, &str), usize> = BTreeMap::new();
        let mut items: Vec<Item> = Vec::new();
        for piece in pieces {
            if piece.name.trim().is_empty() {
                return Err(Error::argument("a piece needs a name"));
            }
            let by = match &piece.key {
                Some(key) => (true, key.as_str()),
                None => (false, piece.name.as_str()),
            };
            if let Some(&at) = found.get(&by) {
                let item = &mut items[at];
                if (&item.name, &item.material, &item.note) != (&piece.name, &piece.material, &piece.note) {
                    return Err(Error::argument(format!(
                        "pieces \"{}\" and \"{}\" are said to be equal but differ in name, material or note",
                        item.name, piece.name
                    )));
                }
                item.pieces += 1;
            } else {
                found.insert(by, items.len());
                let item = u32::try_from(items.len() + 1).map_err(|_| Error::limit("too many items"))?;
                items.push(Item {
                    item,
                    pieces: 1,
                    name: piece.name.clone(),
                    material: piece.material.clone(),
                    note: piece.note.clone(),
                });
            }
        }
        Ok(PartsList { items })
    }

    /// The table of the list, 180 mm wide: item, quantity, designation, material, standard or note.
    pub fn table(&self) -> Table {
        let mut table = Table::new(vec![
            Column::new("Item", 13.0, Align::Middle),
            Column::new("Qty", 12.0, Align::Middle),
            Column::new("Designation", 65.0, Align::Left),
            Column::new("Material", 45.0, Align::Left),
            Column::new("Standard / note", 45.0, Align::Left),
        ]);
        [table.row, table.header] = ROWS;
        table.rows = self
            .items
            .iter()
            .map(|i| {
                let numbers = [i.item.to_string(), i.pieces.to_string()];
                numbers.into_iter().chain([i.name.clone(), i.material.clone(), i.note.clone()]).collect()
            })
            .collect();
        table
    }
}

impl Sheet {
    /// Puts a parts list in the lower right corner: reading up from the title block (or from the frame when the sheet
    /// has none yet), or down from the top. When a column is full it goes on in a column left of it; what finds no room is returned for another sheet.
    /// Put the list on the sheet before the views, so that they stay clear of it. Refused when no line has room.
    pub fn parts_list(&mut self, list: &PartsList, reading: Reading) -> Result<PartsPlaced> {
        if list.items.is_empty() {
            return Err(Error::argument("a parts list without parts"));
        }
        let space = self.space();
        let block = self.title_box();
        let mut at = 0;
        let mut columns = Vec::new();
        let mut inks = Vec::new();
        let mut number = 0.0;
        while at < list.items.len() {
            number += 1.0;
            let left = space.high.x - WIDTH * number;
            if left < space.low.x - 1e-6 {
                break;
            }
            let strip = Rect::new(left, space.low.y, left + WIDTH, space.high.y);
            let (mut bottom, mut top) = (space.low.y, space.high.y);
            for taken in self.taken().iter().filter(|t| t.overlaps(&strip)) {
                // A list stands over the title block in both ways of reading
                if *taken == block {
                    bottom = bottom.max(block.high.y);
                } else if reading == Reading::Up {
                    top = top.min(taken.low.y);
                } else {
                    bottom = bottom.max(taken.high.y);
                }
            }
            let room = ((top - bottom - ROWS[1]) / ROWS[0] + 1e-9).floor();
            if room < 1.0 {
                continue;
            }
            let count = (room as usize).min(list.items.len() - at);
            let part = PartsList { items: list.items[at..at + count].to_vec() };
            let table = part.table();
            let height = table.size()?.y;
            let low = match reading {
                Reading::Up => Vec2::new(left, bottom),
                Reading::Down => Vec2::new(left, top - height),
            };
            inks.push(table.ink(low, reading)?);
            columns.push(Rect { low, high: low + Vec2::new(WIDTH, height) });
            at += count;
        }
        if columns.is_empty() {
            return Err(Error::refused("there is no room for one line of the parts list"));
        }
        self.taken.extend(columns.iter().copied());
        inks.into_iter().for_each(|ink| self.add(ink));
        let left = (at < list.items.len()).then(|| PartsList { items: list.items[at..].to_vec() });
        Ok(PartsPlaced { columns, left })
    }
}
