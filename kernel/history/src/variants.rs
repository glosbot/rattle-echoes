// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The table of variants: one line for each size of a part, one column for each value that is different.

use num::{Error, Result};

/// A table of variants. The line that is chosen puts its values in the place of those in the design; an empty cell leaves
/// the design as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    columns: Vec<Varied>,
    lines: Vec<(String, Vec<Option<String>>)>,
    chosen: Option<String>,
}

/// What a column of the table changes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Varied {
    /// The formula of a parameter.
    Parameter(String),
    /// What is written into a setting of a step: a formula, a word or a name.
    Setting(u32, String),
    /// Whether a step is on: a formula that gives 0 for off.
    IsOn(u32),
}

impl Table {
    /// The columns.
    pub fn columns(&self) -> &[Varied] {
        &self.columns
    }

    /// The names of the lines.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|(name, _)| name.as_str())
    }

    /// The cells of a line, in the order of the columns.
    pub fn line(&self, name: &str) -> Result<&[Option<String>]> {
        let line = self.lines.iter().find(|(own, _)| own == name);
        line.map(|(_, cells)| &cells[..]).ok_or_else(|| Error::name(format!("there is no variant {name}")))
    }

    /// Adds a column with empty cells. Refused when it is there.
    pub fn add_column(&mut self, varied: Varied) -> Result<()> {
        if self.columns.contains(&varied) {
            return Err(Error::argument("the table has this column already"));
        }
        self.columns.push(varied);
        self.lines.iter_mut().for_each(|(_, cells)| cells.push(None));
        Ok(())
    }

    /// Adds a line. An empty text is an empty cell, and so are cells that are missing at the end.
    pub fn add_line(&mut self, name: &str, cells: &[&str]) -> Result<()> {
        if name.trim().is_empty() || self.names().any(|own| own == name) {
            return Err(Error::argument(format!("a variant needs a name of its own, not {name}")));
        }
        if cells.len() > self.columns.len() {
            return Err(Error::argument(format!("the table has only {} columns", self.columns.len())));
        }
        let mut all: Vec<_> = cells.iter().map(|cell| (!cell.is_empty()).then(|| cell.to_string())).collect();
        all.resize(self.columns.len(), None);
        self.lines.push((name.into(), all));
        Ok(())
    }

    /// Writes into a cell; an empty text empties it.
    pub fn set(&mut self, line: &str, column: &Varied, cell: &str) -> Result<()> {
        let column = self.columns.iter().position(|own| own == column);
        let column = column.ok_or_else(|| Error::name("the table has no such column"))?;
        let line = self.lines.iter_mut().find(|(own, _)| own == line);
        let (_, cells) = line.ok_or_else(|| Error::name("there is no such variant"))?;
        cells[column] = (!cell.is_empty()).then(|| cell.to_string());
        Ok(())
    }

    /// Takes a line out. When it was the chosen one, the design counts as it is written.
    pub fn remove_line(&mut self, name: &str) -> Result<()> {
        self.line(name)?;
        self.lines.retain(|(own, _)| own != name);
        self.chosen = self.chosen.take().filter(|chosen| chosen != name);
        Ok(())
    }

    /// Chooses a line, or with `None` the design as it is written.
    pub fn choose(&mut self, name: Option<&str>) -> Result<()> {
        if let Some(name) = name {
            self.line(name)?;
        }
        self.chosen = name.map(Into::into);
        Ok(())
    }

    /// The line that is chosen.
    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    /// What the chosen line says about something. `None` when nothing.
    pub fn says(&self, varied: &Varied) -> Option<&str> {
        let column = self.columns.iter().position(|own| own == varied)?;
        let (_, cells) = self.lines.iter().find(|(name, _)| Some(name) == self.chosen.as_ref())?;
        cells[column].as_deref()
    }

    /// Goes through the cells of the columns that hold formulas.
    pub(crate) fn each_formula(
        &mut self,
        is_formula: &dyn Fn(&Varied) -> bool,
        each: &mut dyn FnMut(&str, &mut String) -> Result<()>,
    ) -> Result<()> {
        for (name, cells) in &mut self.lines {
            for (column, cell) in self.columns.iter().zip(cells) {
                if let Some(cell) = cell
                    && is_formula(column)
                {
                    each(&format!("variant {name}"), cell)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn rename_parameter(&mut self, old: &str, new: &str) {
        for column in &mut self.columns {
            if *column == Varied::Parameter(old.into()) {
                *column = Varied::Parameter(new.into());
            }
        }
    }

    pub(crate) fn forget_parameter(&mut self, name: &str) {
        self.keep(|column| *column != Varied::Parameter(name.into()));
    }

    pub(crate) fn forget_step(&mut self, step: u32) {
        self.keep(|column| !matches!(column, Varied::Setting(id, _) | Varied::IsOn(id) if *id == step));
    }

    fn keep(&mut self, stays: impl Fn(&Varied) -> bool) {
        let kept: Vec<bool> = self.columns.iter().map(stays).collect();
        let mut at = kept.iter();
        self.columns.retain(|_| *at.next().unwrap_or(&true));
        for (_, cells) in &mut self.lines {
            let mut at = kept.iter();
            cells.retain(|_| *at.next().unwrap_or(&true));
        }
    }
}
