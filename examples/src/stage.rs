// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where an example puts what it makes: steps, parts with their looks, and what it measured.

use echoes_kernel::{Body, Error, Result, Shapes};

/// Everything that an example makes, in the order of its steps.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// The surfaces and curves of all bodies of this example.
    pub shapes: Shapes,
    steps: Vec<Step>,
    parts: Vec<Part>,
    notes: Vec<Note>,
}

/// One step of the work. A viewer can show the steps one after the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Short: "Drill the four screw holes".
    pub name: String,
    /// One sentence: what is done here, with which sizes, and why.
    pub about: String,
}

/// A body that one can see, hide and choose.
#[derive(Clone, Debug)]
pub struct Part {
    /// Its own among all parts.
    pub name: String,
    /// What it is there for.
    pub role: Role,
    /// Its colour and surface.
    pub look: Look,
    /// Its shape as it is at the end.
    pub body: Body,
    /// The numbers of the steps that made or changed it.
    pub steps: Vec<usize>,
}

/// What a part is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// What the example is about. Visible.
    Result,
    /// A line, a point or an arrow that explains something. Visible.
    Mark,
    /// How something was before the operation. Hidden until somebody switches it on.
    Before,
    /// What the operation worked with: a cutting body, a section, a path. Hidden until somebody switches it on.
    Tool,
}

/// Looks for parts. A few that go well with each other, so that all examples belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // They are what their names say.
pub enum Look {
    Steel,
    Aluminium,
    Brass,
    Copper,
    Blue,
    Green,
    Red,
    Yellow,
    White,
    Grey,
    Black,
    Wood,
    /// Clear plastic: one sees what is inside.
    Clear,
    /// For lines, points and arrows that explain something.
    Mark,
}

/// Something that the example worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// "Volume of the oil".
    pub name: String,
    /// In its unit.
    pub value: f64,
    /// "mm", "mm²", "mm³", "deg" or "".
    pub unit: &'static str,
    /// What a formula or a second way gives, when there is one. Both have to agree to a millionth.
    pub expected: Option<f64>,
}

impl Stage {
    /// Begins a step. What is made after this belongs to it.
    pub fn step(&mut self, name: impl Into<String>, about: impl Into<String>) {
        self.steps.push(Step { name: name.into(), about: about.into() });
    }

    /// Shows a body of the result.
    pub fn show(&mut self, name: impl Into<String>, look: Look, body: Body) -> Result<()> {
        self.put(name.into(), Role::Result, look, body)
    }

    /// Shows a body that explains something: a line, a point, an arrow.
    pub fn mark(&mut self, name: impl Into<String>, body: Body) -> Result<()> {
        self.put(name.into(), Role::Mark, Look::Mark, body)
    }

    /// Keeps a body as it was before the operation. The user can switch it on.
    pub fn before(&mut self, name: impl Into<String>, body: Body) -> Result<()> {
        self.put(name.into(), Role::Before, Look::Grey, body)
    }

    /// Keeps what the operation worked with. The user can switch it on.
    pub fn tool(&mut self, name: impl Into<String>, body: Body) -> Result<()> {
        self.put(name.into(), Role::Tool, Look::Yellow, body)
    }

    /// Gives a part a new shape in the step that runs now.
    pub fn change(&mut self, name: &str, body: Body) -> Result<()> {
        let step = self.now()?;
        let part = self.parts.iter_mut().find(|part| part.name == name);
        let part = part.ok_or_else(|| Error::argument(format!("there is no part {name}")))?;
        part.body = body;
        if part.steps.last() != Some(&step) {
            part.steps.push(step);
        }
        Ok(())
    }

    /// Takes a part out of the result in the step that runs now. The user can still switch it on, among what was there
    /// before.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        let step = self.now()?;
        let part = self.parts.iter_mut().find(|part| part.name == name && part.role != Role::Before);
        let part = part.ok_or_else(|| Error::argument(format!("there is no part {name} to take out")))?;
        part.role = Role::Before;
        if part.steps.last() != Some(&step) {
            part.steps.push(step);
        }
        Ok(())
    }

    /// Writes down something that was worked out.
    pub fn note(&mut self, name: impl Into<String>, value: f64, unit: &'static str) {
        self.notes.push(Note { name: name.into(), value, unit, expected: None });
    }

    /// Writes down something that was worked out, beside what a formula or a second way gives.
    pub fn proof(&mut self, name: impl Into<String>, value: f64, unit: &'static str, expected: f64) {
        self.notes.push(Note { name: name.into(), value, unit, expected: Some(expected) });
    }

    /// The steps in their order.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The parts in the order in which they came.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// What was worked out.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    fn put(&mut self, name: String, role: Role, look: Look, body: Body) -> Result<()> {
        if self.parts.iter().any(|part| part.name == name) {
            return Err(Error::argument(format!("there are two parts called {name}")));
        }
        let step = self.now()?;
        self.parts.push(Part { name, role, look, body, steps: vec![step] });
        Ok(())
    }

    fn now(&self) -> Result<usize> {
        self.steps.len().checked_sub(1).ok_or_else(|| Error::argument("a part before the first step"))
    }
}

impl Role {
    /// Whether one sees it without switching it on.
    pub fn is_visible(self) -> bool {
        matches!(self, Role::Result | Role::Mark)
    }
}
