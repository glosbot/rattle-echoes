// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How a build begins and ends (`base_model.py`).
//!
//! The original catches every error of `clear_all` and `finish_generation`, writes it to a log and builds on. Here only
//! what it catches for a single step is passed over; an error of the whole ends the build.

use crate::calls::*;
use crate::{Place, Result, Stop, attempt};

/// A build at work: the program, the document and what the build has made in it.
#[derive(Clone, Debug)]
pub struct Build {
    /// The running Fusion.
    pub app: Application,
    /// The component in which everything is made.
    pub root: Component,
    /// Where the component of this build stands. None in a document that takes no components.
    pub artifact: Option<Occurrence>,
    /// The number of steps in the history when it began.
    first_step: usize,
}

impl Build {
    /// `BaseModel(root)`
    #[track_caller]
    pub fn open(root: &Component) -> Result<Build> {
        let app = Application::get(root)?;
        app.user_interface()?;
        Ok(Build { app, root: root.clone(), artifact: None, first_step: 0 })
    }

    /// `clear_all()`: deletes everything in the document.
    ///
    /// Components go first, because each takes all that was made in it along, in one step.
    #[track_caller]
    pub fn clear(&mut self) -> Result<()> {
        let design = self.root.parent_design()?;
        if let Some(artifact) = self.artifact.take()
            && artifact.is_valid()?
        {
            attempt(artifact.delete_me())?;
        }
        if self.root.occurrences()?.count()? > 0 {
            for i in (0..self.root.occurrences()?.count()?).rev() {
                let occurrences = self.root.occurrences()?;
                attempt(occurrences.item(i).and_then(|occurrence| occurrence.delete_me()))?;
            }
        }
        if design.design_type()? == DesignTypes::ParametricDesignType {
            let timeline = design.timeline()?;
            for i in (0..timeline.count()?).rev() {
                attempt(delete_step(&timeline, i))?;
            }
        }
        if self.root.b_rep_bodies()?.count()? > 0 {
            for i in (0..self.root.b_rep_bodies()?.count()?).rev() {
                let bodies = self.root.b_rep_bodies()?;
                attempt(bodies.item(i).and_then(|body| body.delete_me()))?;
            }
        }
        if self.root.sketches()?.count()? > 0 {
            for i in (0..self.root.sketches()?.count()?).rev() {
                let sketches = self.root.sketches()?;
                attempt(sketches.item(i).and_then(|sketch| sketch.delete_me()))?;
            }
        }
        Ok(())
    }

    /// `start_generation(name)`: clears the document and makes a component for the build. Where the document takes no
    /// components, the build goes into the root.
    #[track_caller]
    pub fn start(&mut self, name: &str) -> Result<Component> {
        self.clear()?;
        let design = self.root.parent_design()?;
        attempt(take_components(&design))?;
        let has_history = design.design_type()? == DesignTypes::ParametricDesignType;
        self.first_step = if has_history { design.timeline()?.count()? } else { 0 };
        self.root.occurrences()?;
        let made = attempt(self.make_component(name))?;
        if made.is_none() {
            self.artifact = None;
        }
        Ok(made.unwrap_or_else(|| self.root.clone()))
    }

    #[track_caller]
    fn make_component(&mut self, name: &str) -> Result<Component> {
        let artifact = self.root.occurrences()?.add_new_component(&unmoved()?)?;
        self.artifact = Some(artifact.clone());
        artifact.component()?.set_name(name)?;
        artifact.component()
    }

    /// `self.artifact_occ.component`: the component that `start` made, asked for once more. Where the document took none,
    /// this is an error and not the root.
    #[track_caller]
    pub fn component(&self) -> Result<Component> {
        let none = || Stop::new("AttributeError", "'NoneType' object has no attribute 'component'");
        self.artifact.as_ref().ok_or_else(none)?.component()
    }

    /// `finish_generation()`: visits every step that the build made. The original keeps what the steps made for a later
    /// clearing. No design looks at it, so here only the visits are left.
    #[track_caller]
    pub fn finish(&self) -> Result<()> {
        let design = self.root.parent_design()?;
        if design.design_type()? == DesignTypes::ParametricDesignType {
            let timeline = design.timeline()?;
            for i in self.first_step..timeline.count()? {
                attempt(visit_step(&timeline, i))?;
            }
        }
        Ok(())
    }
}

/// A document for one part becomes one that takes components.
#[track_caller]
fn take_components(design: &Design) -> Result<()> {
    design.design_intent()?; // `hasattr` asks for it as well
    if design.design_intent()? == DesignIntentTypes::PartDesignIntentType {
        // The original writes the number and does not say what it is meant to be. For Fusion 1 is an assembly; a hybrid,
        // which takes bodies and components, is 2.
        design.set_design_intent_number(1)?;
    }
    Ok(())
}

#[track_caller]
fn delete_step(timeline: &Timeline, index: usize) -> Result<()> {
    let step = timeline.item(index)?;
    if step.entity()?.is_some()
        && let Some(entity) = step.entity()?
    {
        // Whatever it is: every class whose objects stand in the timeline has `deleteMe`.
        entity.ask::<()>(How::Call, "Base", "deleteMe", Vec::new(), Place::here())?;
    }
    Ok(())
}

#[track_caller]
fn visit_step(timeline: &Timeline, index: usize) -> Result<()> {
    let step = timeline.item(index)?;
    if step.entity()?.is_some() {
        step.entity()?;
    }
    Ok(())
}
