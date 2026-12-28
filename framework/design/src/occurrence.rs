// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where components stand in each other. A path names the occurrences from the root downwards; the last one is the one
//! that is meant.

use crate::history::Entry;
use crate::{BodyId, ComponentId, Intent, OccurrenceId, Session, SketchId, Thing};
use body::{Body, Measure};
use num::{Error, Matrix, Result, Vec3};
use std::rc::Rc;

/// One place where a component stands in another one. The same component can stand in many places; a change in it is
/// then seen in all of them.
#[derive(Clone, Debug)]
pub struct OccurrenceNode {
    /// The component around it.
    pub parent: ComponentId,
    /// The component that stands here.
    pub component: ComponentId,
    /// The number after the colon in its name.
    pub number: u32,
    /// Where it stands in the parent.
    pub place: Matrix,
    /// Its own switch. What is in it is seen when all occurrences around it are shown too.
    pub visible: bool,
    /// Joints do not move it.
    pub grounded: bool,
    /// False once it was deleted.
    pub alive: bool,
}

/// Fusion's words when a part shall get another component.
const ONE_COMPONENT: &str = "3 : Failed to create component: Part Design documents can only contain one component, \
    please add this Part to an Assembly to add multiple components.";

impl Session {
    /// What the design is for.
    pub fn intent(&self) -> Intent {
        self.intent
    }

    /// Says what the design is for. As Fusion's definitions have it, a design with components cannot become a part, and
    /// one with bodies in its root that shall become an assembly becomes a hybrid.
    pub fn set_intent(&mut self, intent: Intent) -> Result<()> {
        let root = self.component(self.root())?;
        if intent == Intent::Part && !root.occurrences.is_empty() {
            return Err(Error::refused("a design with components cannot become a part"));
        }
        let mixed = intent == Intent::Assembly && !root.bodies.is_empty();
        self.intent = if mixed { Intent::Hybrid } else { intent };
        Ok(())
    }

    /// Makes an empty component, called `Component1`, `Component2`, ..., and places it in another one. A part takes none.
    pub fn add_new_component(&mut self, parent: ComponentId, place: Matrix) -> Result<OccurrenceId> {
        self.component(parent)?;
        if self.intent == Intent::Part {
            return Err(Error::refused(ONE_COMPONENT));
        }
        self.named_components += 1;
        let name = format!("Component{}", self.named_components);
        let component = self.add_component(&name);
        self.add_occurrence(parent, component, place)
    }

    /// Places a component in another one, once more if it stands somewhere already.
    pub fn add_occurrence(
        &mut self,
        parent: ComponentId,
        component: ComponentId,
        place: Matrix,
    ) -> Result<OccurrenceId> {
        if component == parent || self.paths(component)?.iter().any(|path| self.last(path) == Some(parent)) {
            return Err(Error::refused("a component cannot stand in itself"));
        }
        self.component(parent)?;
        let id = OccurrenceId(self.occurrences.len() as u32);
        // Those further on in the history keep their numbers too.
        let ids = (0..id.0).map(OccurrenceId).filter(|o| self.occurrences[o.0 as usize].component == component);
        let others = ids.filter(|o| self.occurrence(*o).is_ok() || self.entry(Thing::Occurrence(*o)).is_some());
        let number = 1 + others.map(|o| self.occurrences[o.0 as usize].number).max().unwrap_or(0);
        self.occurrences.push(OccurrenceNode {
            parent,
            component,
            number,
            place,
            visible: true,
            grounded: false,
            alive: true,
        });
        self.component_mut(parent)?.occurrences.push(id);
        self.enter_history(Thing::Occurrence(id));
        Ok(id)
    }

    fn last(&self, path: &[OccurrenceId]) -> Option<ComponentId> {
        path.last().map(|id| self.occurrences[id.0 as usize].component)
    }

    /// All occurrences below a component, each followed by those inside it, as paths that begin in this component.
    pub fn paths(&self, component: ComponentId) -> Result<Vec<Vec<OccurrenceId>>> {
        let mut out = Vec::new();
        for id in &self.component(component)?.occurrences {
            out.push(vec![*id]);
            for path in self.paths(self.occurrence(*id)?.component)? {
                out.push([*id].into_iter().chain(path).collect());
            }
        }
        Ok(out)
    }

    /// `Case:1+Lid:1`
    pub fn path_name(&self, path: &[OccurrenceId]) -> Result<String> {
        let names = path.iter().map(|id| self.name(Thing::Occurrence(*id))).collect::<Result<Vec<String>>>()?;
        Ok(names.join("+"))
    }

    /// It is shown when neither it nor an occurrence around it is hidden.
    pub fn path_visible(&self, path: &[OccurrenceId]) -> Result<bool> {
        for id in path {
            if !self.occurrence(*id)?.visible {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Takes the coordinates inside the last occurrence of a path to those in which the path begins, which is not always
    /// the root. What brings two things together needs `between` or `between_seen`.
    pub fn path_matrix(&self, path: &[OccurrenceId]) -> Result<Matrix> {
        let mut matrix = Matrix::IDENTITY;
        for id in path.iter().rev() {
            matrix = matrix.then(&self.occurrence(*id)?.place);
        }
        Ok(matrix)
    }

    /// Moves the last occurrence of a path so that `path_matrix` becomes this matrix. Everywhere else where the
    /// component around it stands, it moves along. The history does not know of it until `add_snapshot`,
    /// and the next step undoes it.
    pub fn set_path_matrix(&mut self, path: &[OccurrenceId], matrix: Matrix) -> Result<()> {
        let (id, before) = self.put_at(path, matrix)?;
        self.note_move(id, before);
        Ok(())
    }

    /// The same without remembering it. Gives the occurrence that has moved, and its place before.
    pub(crate) fn put_at(&mut self, path: &[OccurrenceId], matrix: Matrix) -> Result<(OccurrenceId, Matrix)> {
        let Some((last, around)) = path.split_last() else {
            return Err(Error::refused("the root cannot be moved"));
        };
        let place = matrix.then(&inverse(&self.path_matrix(around)?)?);
        Ok((*last, std::mem::replace(&mut self.occurrence_mut(*last)?.place, place)))
    }

    /// Takes the coordinates of a component to those of the root. The component must stand in one place only: with
    /// several, the caller has to say which one is meant, with a path.
    pub fn place_of(&self, component: ComponentId) -> Result<Matrix> {
        let name = &self.component(component)?.name;
        match self.places(component, false)?[..] {
            [place] => Ok(place),
            [] => Err(Error::refused(format!("the component {name} is not placed in the design"))),
            _ => Err(Error::refused(format!("the component {name} has several places; say which one is meant"))),
        }
    }

    /// The different places of a component in the root, or only those where it is shown.
    fn places(&self, component: ComponentId, shown: bool) -> Result<Vec<Matrix>> {
        if component == self.root() {
            return Ok(vec![Matrix::IDENTITY]);
        }
        let mut places = Vec::new();
        for path in self.paths(self.root())? {
            if self.last(&path) == Some(component) && (!shown || self.path_visible(&path)?) {
                put_once(&mut places, self.path_matrix(&path)?);
            }
        }
        Ok(places)
    }

    /// Where a component is seen from another one: the different places in which it is shown, each as the matrix from the
    /// coordinates of `from` to those of `to`. When `to` stands in several places, it is seen from each of them. Where
    /// both stand in the same place the matrix is exactly `Matrix::IDENTITY`.
    pub fn places_seen(&self, from: ComponentId, to: ComponentId) -> Result<Vec<Matrix>> {
        let mut seen = Vec::new();
        for here in self.places(to, false)? {
            let back = inverse(&here)?;
            for there in self.places(from, true)? {
                put_once(&mut seen, plain(there.then(&back)));
            }
        }
        Ok(seen)
    }

    /// Takes the coordinates of the component `from` to those of the component `to`. `through` leads down to the
    /// occurrence of `from` that is meant. It may begin in any component, not only in the root; that one, or `from` itself
    /// when there is no path, must stand in one place only, unless it is `to`.
    /// Components that stand in the same place get exactly `Matrix::IDENTITY`, without a rest in the last digits.
    pub fn between(&self, from: ComponentId, through: &[OccurrenceId], to: ComponentId) -> Result<Matrix> {
        self.between_seen(from, through, to, &[])
    }

    /// As `between`, for a component `to` that is seen through occurrences as well: `there` leads down to the one that is
    /// meant. Only when both paths begin in the same component may that one stand in several places.
    pub fn between_seen(
        &self,
        from: ComponentId,
        through: &[OccurrenceId],
        to: ComponentId,
        there: &[OccurrenceId],
    ) -> Result<Matrix> {
        let (begin, end) = (self.beginning(from, through)?, self.beginning(to, there)?);
        let mut between = self.path_matrix(through)?;
        if begin != end {
            between = between.then(&self.place_of(begin)?).then(&inverse(&self.place_of(end)?)?);
        }
        if !there.is_empty() {
            between = between.then(&inverse(&self.path_matrix(there)?)?);
        }
        Ok(plain(between))
    }

    /// The component in which a path begins. Without one it is `component` itself.
    fn beginning(&self, component: ComponentId, path: &[OccurrenceId]) -> Result<ComponentId> {
        path.first().map_or(Ok(component), |first| Ok(self.occurrence(*first)?.parent))
    }

    /// The shape of a body where a matrix puts it.
    pub fn shape_at(&mut self, id: BodyId, matrix: &Matrix) -> Result<Rc<Body>> {
        let shape = self.body(id)?.shape.clone();
        if same(matrix, &Matrix::IDENTITY) {
            return Ok(shape);
        }
        Ok(Rc::new(self.kernel.clone().moved(&mut self.shapes, &shape, matrix)?))
    }

    /// The measures of a body where a matrix puts it. Faces and edges are not made again for this: their numbers stay,
    /// and `geom` moves their surfaces and curves.
    pub fn measure_at(&mut self, id: BodyId, matrix: &Matrix) -> Result<Measure> {
        let measure = self.measure(id)?;
        if same(matrix, &Matrix::IDENTITY) {
            return Ok(measure);
        }
        let scale = matrix.even_scale().ok_or_else(|| Error::refused("the matrix changes the shape of the body"))?;
        let points = &self.body(id)?.shape.mesh.points;
        let mut placed = points.iter().map(|p| matrix.point(*p));
        let first = placed.next().ok_or_else(|| Error::broken("a body without points was measured"))?;
        let (low, high) = placed.fold((first, first), |(low, high), p| {
            (
                Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
                Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
            )
        });
        let scale = scale.abs();
        Ok(Measure {
            volume: measure.volume * scale * scale * scale,
            area: measure.area * scale * scale,
            centre: matrix.point(measure.centre),
            low,
            high,
        })
    }

    /// Copies a body into a component so that it stays in its place in space, with its name and looks. `from` is the path
    /// through which the body is seen and `to` the one through which the component is seen, as in `between_seen`.
    pub fn copy_body(
        &mut self,
        id: BodyId,
        from: &[OccurrenceId],
        component: ComponentId,
        to: &[OccurrenceId],
    ) -> Result<BodyId> {
        let matrix = self.between_seen(self.component_of(id)?, from, component, to)?;
        let name = self.body(id)?.name.clone();
        let mut copy = id;
        self.step(component, "CopyPasteBodies", |session, feature| {
            let shape = session.shape_at(id, &matrix)?;
            copy = session.add_named_body(component, &name, shape)?;
            session.dress_like(copy, id, true)?;
            session.feature_mut(feature)?.bodies.push(copy);
            Ok(())
        })?;
        Ok(copy)
    }

    /// Takes away the components that no longer stand anywhere, with everything in them. They are lost when no occurrence
    /// further on in the history can bring them back.
    pub(crate) fn forget_unused(&mut self) {
        let occurrence = |entry: &Entry| if let Thing::Occurrence(id) = entry.thing { Some(id) } else { None };
        let later: Vec<OccurrenceId> = self.history[self.marker..].iter().filter_map(occurrence).collect();
        let (used, kept) = (self.reached(&[]), self.reached(&later));
        let gone = |id: ComponentId| !used[id.0 as usize];
        self.occurrences.iter_mut().filter(|n| gone(n.parent)).for_each(|n| n.alive = false);
        self.bodies.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.planes.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.axes.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.points.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.sketches.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.features.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        self.canvases.iter_mut().filter(|n| gone(n.component)).for_each(|n| n.alive = false);
        for (number, node) in self.components.iter_mut().enumerate() {
            node.alive = used[number];
            node.lost = !kept[number];
        }
        // A formula somewhere else that used one of these has no value from now on, and says so.
        let lost = |id: SketchId| self.components[self.sketches[id.0 as usize].component.0 as usize].lost;
        self.parameters.iter_mut().filter(|n| n.sketch.is_some_and(lost)).for_each(|n| n.alive = false);
        if gone(self.active) {
            self.active = ComponentId(0);
        }
        self.forget_loose_joints();
        self.leave_history_if_gone();
    }

    /// Which components can be reached from the root, by their place in the list, when these occurrences are there too.
    fn reached(&self, more: &[OccurrenceId]) -> Vec<bool> {
        let mut reached = vec![false; self.components.len()];
        let mut next = vec![self.root()];
        while let Some(id) = next.pop() {
            if !std::mem::replace(&mut reached[id.0 as usize], true) {
                let more = more.iter().filter(|other| self.occurrences[other.0 as usize].parent == id);
                let inside = self.components[id.0 as usize].occurrences.iter().chain(more);
                next.extend(inside.map(|other| self.occurrences[other.0 as usize].component));
            }
        }
        reached
    }
}

/// Goes back where the matrix came from.
pub fn inverse(matrix: &Matrix) -> Result<Matrix> {
    let determinant = matrix.determinant();
    if determinant == 0.0 || !determinant.is_finite() {
        return Err(Error::refused("the matrix cannot be turned around"));
    }
    let row = |a: Vec3, b: Vec3| a.cross(b) / determinant;
    let (x, y, z) = (row(matrix.y, matrix.z), row(matrix.z, matrix.x), row(matrix.x, matrix.y));
    let back = Matrix {
        x: Vec3::new(x.x, y.x, z.x),
        y: Vec3::new(x.y, y.y, z.y),
        z: Vec3::new(x.z, y.z, z.z),
        origin: Vec3::ZERO,
    };
    Ok(Matrix { origin: -back.vector(matrix.origin), ..back })
}

/// Without a rest in the last digits where nothing moves.
fn plain(matrix: Matrix) -> Matrix {
    if same(&matrix, &Matrix::IDENTITY) { Matrix::IDENTITY } else { matrix }
}

fn put_once(places: &mut Vec<Matrix>, place: Matrix) {
    if !places.iter().any(|known| same(known, &place)) {
        places.push(place);
    }
}

/// Equal but for the last digits: things up to 100 m away move by less than 1e-6 mm.
pub(crate) fn same(a: &Matrix, b: &Matrix) -> bool {
    let near = |a: Vec3, b: Vec3, limit: f64| (a - b).length() <= limit;
    near(a.x, b.x, 1e-12) && near(a.y, b.y, 1e-12) && near(a.z, b.z, 1e-12) && near(a.origin, b.origin, 1e-9)
}
