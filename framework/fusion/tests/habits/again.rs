// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a design remembers from one question to the next is forgotten as soon as something changes the answer.

use super::combines::combine;
use super::edges::{fillet, upright};
use super::moves;
use super::places::{moved, turned_part};
use super::*;

/// A plate in a part that stands turned beside the root, with a notch that the root cuts into it, and two bars.
struct Scene {
    app: App,
    root: Component,
    turned: Occurrence,
    plate: BRepBody,
    bars: [BRepBody; 2],
    /// The steps that are asked for their faces.
    features: Vec<Feature>,
    /// Those that the marker of the history has not reached.
    waiting: Vec<Feature>,
    /// How long the history was before the notch.
    before_notch: usize,
}

/// How many things happen to the plate and the bars.
const EVENTS: usize = 17;

impl Scene {
    fn new() -> Result<Scene> {
        let (app, root) = empty()?;
        let turned = turned_part(&root)?;
        let made = block(&turned.component()?, [1.0, 1.0, 4.0, 3.0], 2.0, NewBodyFeatureOperation, None)?;
        let plate = made.bodies()?.item(0)?;
        let before_notch = app.read(|session| Ok(session.marker()))?;
        let notch = block(&root, [6.0, 2.0, 8.0, 3.0], 2.0, CutFeatureOperation, Some(&[plate.clone()]))?;
        let bar = |left: f64| block(&root, [left, 0.0, left + 1.0, 4.0], 1.0, NewBodyFeatureOperation, None);
        let (first, second) = (bar(0.0)?, bar(1.0)?);
        let bars = [first.bodies()?.item(0)?, second.bodies()?.item(0)?];
        let features =
            [made, notch, first, second].iter().map(|step| Feature::cast(step).expect("a feature")).collect();
        Ok(Scene { app, root, turned, plate, bars, features, waiting: Vec::new(), before_notch })
    }

    /// Moves the marker of the history to this entry. Only `left` of the steps are done then.
    fn go_to(&mut self, entry: usize, left: usize) -> Result<()> {
        self.app.change(|session| session.move_marker(entry))?;
        self.features.append(&mut self.waiting);
        self.waiting = self.features.split_off(left);
        Ok(())
    }

    /// Lets something happen and says how many faces each step has made then.
    fn event(&mut self, number: usize) -> Result<&'static [usize]> {
        let home = self.turned.transform2()?;
        let last = |scene: &Scene| scene.features.last().cloned().ok_or_else(|| Error::broken("no step"));
        Ok(match number {
            // The notch cuts one side of the plate in two.
            0 => &[7, 3, 6, 6],
            // A later step changes the body.
            1 => {
                let round = fillet(&self.turned.component()?, &[upright(&self.plate, 1.0, 1.0)?], 0.5, true)?;
                self.features.push(Feature::cast(&round).expect("a feature"));
                &[7, 3, 6, 6, 1]
            }
            // The part stands somewhere else than when the root cut it.
            2 => {
                let away = home.copy()?;
                away.set_translation(&Vector3D::create(10.25, 0.25, 0.0)?)?;
                self.turned.set_transform2(&away)?;
                &[7, 0, 6, 6, 1]
            }
            3 => {
                let back = home.copy()?;
                back.set_translation(&Vector3D::create(10.0, 0.0, 0.0)?)?;
                self.turned.set_transform2(&back)?;
                &[7, 3, 6, 6, 1]
            }
            4 => {
                last(self)?.set_is_suppressed(true)?;
                &[7, 3, 6, 6, 0]
            }
            5 => {
                last(self)?.set_is_suppressed(false)?;
                &[7, 3, 6, 6, 1]
            }
            // The marker goes back over the last step, and forward again.
            6 => {
                let end = self.app.read(|session| Ok(session.history().len()))?;
                self.go_to(end - 1, 4)?;
                &[7, 3, 6, 6]
            }
            7 => {
                let end = self.app.read(|session| Ok(session.history().len()))?;
                self.go_to(end, 5)?;
                &[7, 3, 6, 6, 1]
            }
            8 => {
                assert!(last(self)?.delete_me()? && self.features.pop().is_some());
                &[7, 3, 6, 6]
            }
            // Far back, where the plate has no notch yet, and then another step there.
            9 => {
                self.go_to(self.before_notch, 1)?;
                &[6]
            }
            10 => {
                let round = fillet(&self.turned.component()?, &[upright(&self.plate, 1.0, 1.0)?], 0.25, true)?;
                self.features.push(Feature::cast(&round).expect("a feature"));
                &[6, 1]
            }
            11 => {
                assert!(last(self)?.delete_me()? && self.features.pop().is_some());
                &[6]
            }
            12 => {
                let end = self.app.read(|session| Ok(session.history().len()))?;
                self.go_to(end, 4)?;
                &[7, 3, 6, 6]
            }
            // One bar uses up the other.
            13 => {
                let [first, second] = &self.bars;
                let join = combine(&self.root, first, &[second.clone()], JoinFeatureOperation, false)?;
                self.features.push(Feature::cast(&join).expect("a feature"));
                &[7, 3, 5, 0, 5]
            }
            14 => {
                assert!(last(self)?.delete_me()? && self.features.pop().is_some());
                &[7, 3, 6, 6]
            }
            // The body itself goes away from the notch.
            15 => {
                let bodies = all_of(&[self.plate.clone()])?;
                let step = moves::moved(&self.turned.component()?, &bodies, &moved(0.25, 0.25, 0.0)?)?;
                self.features.push(Feature::cast(&step).expect("a feature"));
                &[2, 0, 6, 6, 0]
            }
            // Its extrusion goes with a bar.
            _ => {
                assert!(self.bars[1].delete_me()? && !self.features.remove(3).is_valid()?);
                &[2, 0, 6, 0]
            }
        })
    }

    /// The faces that each step has made, in order: the name of the body, the place in the list of its faces, and the
    /// area.
    fn made(&self) -> Result<Vec<Vec<(String, usize, f64)>>> {
        let mut made = Vec::new();
        for step in &self.features {
            let mut there = Vec::new();
            for body in step.bodies()?.all()? {
                let name = body.name()?;
                there.extend(
                    body.faces()?.all()?.into_iter().enumerate().map(|(place, face)| (name.clone(), place, face)),
                );
            }
            let of_face = |face: BRepFace| {
                let (name, place, _) = there.iter().find(|(.., other)| *other == face).expect("a face as it is now");
                Ok((name.clone(), *place, face.area()?))
            };
            made.push(step.faces()?.all()?.into_iter().map(of_face).collect::<Result<_>>()?);
        }
        Ok(made)
    }
}

/// A design that is asked for the faces after everything that happens gives the same answers as one that is asked for
/// the first time then.
#[test]
fn the_faces_of_a_feature_after_everything_that_changes_them() -> Result<()> {
    let mut asked = Scene::new()?;
    for last in 0..EVENTS {
        let counts = asked.event(last)?;
        let answer = asked.made()?;
        assert!(asked.waiting.iter().all(|step| step.faces().is_err()), "a step that is not done, after event {last}");
        assert_eq!(answer.iter().map(Vec::len).collect::<Vec<_>>(), counts, "after event {last}");
        assert_eq!(asked.made()?, answer, "asked twice after event {last}");

        let mut fresh = Scene::new()?;
        for event in 0..=last {
            fresh.event(event)?;
        }
        assert_eq!(fresh.made()?, answer, "asked for the first time after event {last}");
    }
    Ok(())
}
