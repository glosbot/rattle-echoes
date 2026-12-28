// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A box of two halves, a hinge between them, and the lid opened by a parameter.

use design::{ComponentId, Input, Joint, Motion, Rattle, Session, Thing, Unit};
use feature::Extrude;
use geom::Frame;
use num::{Matrix, Result, Vec3};
use sketch::{Curve, CurveKind};
use std::rc::Rc;

pub fn main() -> Result<()> {
    let mut session = Session::new(Rc::new(Rattle));
    let root = session.root();
    let height = session.add_parameter("height", Input::Formula("20 mm".to_string()), Unit::MM, "of each half")?;
    let opened = session.add_parameter("opened", Input::Formula("90 deg".to_string()), Unit::DEG, "")?;
    let height = session.parameter_value(height)?;

    let mut halves = Vec::new();
    for (name, z) in [("Case", 0.0), ("Lid", height)] {
        let place = Matrix { origin: Vec3::new(0.0, 0.0, z), ..Matrix::IDENTITY };
        let half = session.add_new_component(root, place)?;
        let component = session.occurrence(half)?.component;
        session.rename(Thing::Component(component), name)?;
        add_block(&mut session, component, height)?;
        halves.push(half);
    }

    // The hinge runs along the upper edge at the back of the case, in the coordinates of the case.
    let hinge = Frame { origin: Vec3::new(0.0, 40.0, height), ..Frame::WORLD };
    let paths = [vec![halves[0]], vec![halves[1]]];
    let places = [session.path_matrix(&paths[0])?, session.path_matrix(&paths[1])?];
    let joint = Joint::as_built([0, 1], places, Motion::revolute(&hinge, -Vec3::X)?)?;
    let joint = session.add_joint(root, "Revolute", paths, joint, true)?;
    let angle = session.parameter_value(opened)?;
    session.change_joint(joint, |joint| joint.motions[0].value = angle)?;

    for entry in session.history() {
        println!("{}", session.name(entry.thing)?);
    }
    for path in session.paths(root)? {
        let place = session.path_matrix(&path)?;
        let [body] = session.component(session.occurrence(path[0])?.component)?.bodies[..] else { continue };
        let measure = session.measure_at(body, &place)?;
        println!("{} from {:?} to {:?}", session.path_name(&path)?, measure.low, measure.high);
    }
    Ok(())
}

/// A rectangle of 60 mm by 40 mm, extruded.
fn add_block(session: &mut Session, component: ComponentId, height: f64) -> Result<()> {
    let sketch = session.add_sketch(component, Frame::WORLD)?;
    session.draw(sketch, |drawing| {
        let corners = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)];
        let points = corners.map(|(x, y)| drawing.point(Vec3::new(x, y, 0.0)));
        for (number, start) in points.into_iter().enumerate() {
            let kind = CurveKind::Line { start, end: points[(number + 1) % 4] };
            drawing.curves.push(Curve { kind, construction: false, reference: false });
        }
    })?;
    let areas = session.areas(sketch)?;
    session.step(component, "Extrude", |session, step| {
        for area in areas.iter() {
            let borders = &area.borders;
            let push = Extrude { place: Frame::WORLD, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
            let kernel = session.kernel.clone();
            let shape = kernel.extrude(&mut session.shapes, &push)?;
            let body = session.add_body(component, shape)?;
            session.feature_mut(step)?.bodies.push(body);
        }
        Ok(())
    })?;
    Ok(())
}
