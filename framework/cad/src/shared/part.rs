// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One component and one closed group in the history for each part of a design (`component_ops.py`).

use crate::calls::*;
use crate::{Result, Stop, attempt};

/// A part that is being built. Everything between `begin` and `end` goes into its group.
#[derive(Clone, Debug)]
pub struct Part {
    /// Where the part is built. A design that keeps it takes a `clone`: Rattle moves no field out of a type of another
    /// crate that also has private ones.
    pub component: Component,
    /// The place of the component in the one above. None when the component stood there before the part.
    occurrence: Option<Occurrence>,
    name: String,
    design: Design,
    /// The group begins with this step in the history. For a new component it is the one that made the occurrence, so
    /// that it is not left outside.
    first: usize,
}

impl Part {
    /// `begin_component(parent, name)`
    #[track_caller]
    pub fn begin(parent: &Component, name: &str) -> Result<Part> {
        if name.is_empty() {
            return Err(Stop::value("begin_component: a component name is required"));
        }
        let (design, has_history, first) = history(parent)?;
        let occurrence = parent.occurrences()?.add_new_component(&unmoved()?)?;
        occurrence.component()?.set_name(name)?;
        if has_history && design.timeline()?.count()? != first + 1 {
            let more = design.timeline()?.count()? - first;
            let text = format!("timeline advanced by {more} items (expected 1)");
            let text = format!("WARNING begin_component({name}): {text} - the group will still start at index {first}");
            log(parent, &text)?;
        }
        let component = occurrence.component()?;
        Ok(Part { component, occurrence: Some(occurrence), name: name.to_string(), design, first })
    }

    /// A part in a component that is there already and has other parts in it (`ComponentContext(comp, None, count, name,
    /// design)`). Its group begins with the next step.
    #[track_caller]
    pub fn more(component: &Component, name: &str) -> Result<Part> {
        let (design, _, first) = history(component)?;
        Ok(Part { component: component.clone(), occurrence: None, name: name.to_string(), design, first })
    }

    /// The place of the component in the one above. A part in a component that stood there before has none.
    #[track_caller]
    pub fn occurrence(&self) -> Result<&Occurrence> {
        self.occurrence.as_ref().ok_or_else(|| {
            let name = &self.name;
            Stop::runtime(format!("the part {name} is in a component that was there before it: it has no occurrence"))
        })
    }

    /// `end_component(part, group_name)`: an empty group name stands for the part's name. None when nothing was built or
    /// when there is no history.
    #[track_caller]
    pub fn end(&self, group_name: &str) -> Result<Option<TimelineGroup>> {
        let name = if group_name.is_empty() { &self.name } else { group_name };
        if self.design.design_type()? != DesignTypes::ParametricDesignType {
            log(
                &self.component,
                &format!("end_component({name}): direct-modelling design has no timeline - no group"),
            )?;
            return Ok(None);
        }
        let timeline = self.design.timeline()?;
        let (first, count) = (self.first, timeline.count()?);
        if count <= first + 1 {
            let range = format!("(range {first}..{})", count as i64 - 1);
            let text = format!("the component produced NO timeline features {range} - no group was created.");
            let why = "An empty part is almost always a build that did nothing.";
            log(&self.component, &format!("WARNING end_component({name}): {text} {why}"))?;
            return Ok(None);
        }
        // A group inside a group would hide the part's own steps.
        for i in first..count {
            let group = attempt(timeline.item(i).and_then(|step| step.parent_group()))?.flatten();
            if let Some(group) = group {
                let text = format!("timeline item {i} is already inside group '{}'", group.name()?);
                return Err(Stop::value(format!("end_component({name}): {text} - refusing to nest groups")));
            }
        }
        let last = count - 1;
        let group = timeline.timeline_groups()?.add(first as i64, last as i64).map_err(|stop| {
            let text = format!("timelineGroups.add({first}, {last}) failed: {}", stop.text);
            Stop { kind: "ValueError".to_string(), text: format!("end_component({name}): {text}"), ..stop }
        })?;
        self.or_log(group.set_name(name), &format!("end_component({name}): could not name the group"))?;
        self.or_log(group.set_is_collapsed(true), &format!("end_component({name}): could not collapse the group"))?;
        // Planes and sketches would stand in pictures as orange areas.
        let hidden = self.component.set_is_construction_folder_light_bulb_on(false);
        let hidden = hidden.and_then(|()| self.component.set_is_sketch_folder_light_bulb_on(false));
        self.or_log(hidden, &format!("end_component({name}): could not hide construction/sketch folders"))?;
        Ok(Some(group))
    }

    /// The original goes on when this step fails, and says so.
    #[track_caller]
    fn or_log(&self, step: Result<()>, what: &str) -> Result<()> {
        match step {
            Err(stop) if !stop.is("NotImplementedError") => log(&self.component, &format!("{what}: {}", stop.text)),
            other => other,
        }
    }
}

/// The design of a component, whether it keeps a history, and how many steps that has.
#[track_caller]
fn history(component: &Component) -> Result<(Design, bool, usize)> {
    let design = component.parent_design()?;
    let has_history = design.design_type()? == DesignTypes::ParametricDesignType;
    let count = if has_history { design.timeline()?.count()? } else { 0 };
    Ok((design, has_history, count))
}

#[track_caller]
fn log(near: &Thing, text: &str) -> Result<()> {
    let line = format!("[component_ops] {text}");
    attempt(Application::get(near).and_then(|app| app.log(&line)))?;
    Ok(())
}
