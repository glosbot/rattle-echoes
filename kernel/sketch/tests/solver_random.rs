// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sketches grown at random around a known solution: constraint by constraint, new geometry is drawn where it fits, and
//! dimensions get the value that they measure there. Then everything is moved a little and has to find back.

mod solver_check;

use std::time::Instant;

use num::Vec2;
use sketch::solver::{Along, Constraint, CurveId, Dimension, Entity, Link, PointId, Shape, Size, Sketch};
use solver_check::{Dice, circle, conflict, gap, shake, size};

struct Garden {
    sketch: Sketch,
    dice: Dice,
    lines: Vec<CurveId>,
    circles: Vec<CurveId>,
}

impl Garden {
    fn place(&mut self) -> Vec2 {
        Vec2::new(50.0 * self.dice.next(), 50.0 * self.dice.next())
    }

    fn point(&mut self, at: Vec2) -> PointId {
        self.sketch.point(at.x, at.y)
    }

    fn line(&mut self) -> CurveId {
        self.lines[self.dice.below(self.lines.len())]
    }

    fn circle(&mut self) -> CurveId {
        self.circles[self.dice.below(self.circles.len())]
    }

    fn ends(&self, line: CurveId) -> (Vec2, Vec2) {
        let Shape::Line { start, end } = self.sketch.curves[line].shape else { panic!("not a line") };
        (self.sketch.points[start].at, self.sketch.points[end].at)
    }

    /// A line from a new point in a direction.
    fn draw(&mut self, from: Vec2, way: Vec2) -> CurveId {
        let (a, b) = (self.point(from), self.point(from + way));
        self.sketch.line(a, b)
    }

    fn sprout(&mut self) {
        let place = self.place();
        let far = 10.0 + 8.0 * self.dice.next();
        let line = self.line();
        let (a, b) = self.ends(line);
        let along = (b - a).unit().unwrap();
        let left = Vec2::new(-along.y, along.x);
        match self.dice.below(16) {
            0 => {
                // A new line that begins where another one ends.
                let Shape::Line { end, .. } = self.sketch.curves[line].shape else { panic!("not a line") };
                let tip = self.point(place);
                let new = self.sketch.line(end, tip);
                self.lines.push(new);
            }
            1 => {
                let new = self.draw(place, along * far);
                self.sketch.constrain(Constraint::Parallel(line, new));
                self.lines.push(new);
            }
            2 => {
                let new = self.draw(place, left * far);
                self.sketch.constrain(Constraint::Perpendicular(new, line));
                self.lines.push(new);
            }
            3 => {
                let new = self.draw(place, Vec2::new(far, 0.0));
                self.sketch.constrain(Constraint::Horizontal(new));
                self.lines.push(new);
            }
            4 => {
                let new = self.draw(place, Vec2::new(0.0, -far));
                self.sketch.constrain(Constraint::Vertical(new));
                self.lines.push(new);
            }
            5 => {
                let new = self.draw(place, (place + Vec2::new(60.0, 1.0)).unit().unwrap() * (b - a).length());
                self.sketch.constrain(Constraint::Equal(line, new));
                self.lines.push(new);
            }
            6 => {
                let point = self.point(a + along * far);
                self.sketch.constrain(Constraint::Coincident(point, Entity::Curve(line)));
                let tip = self.point(place);
                let new = self.sketch.line(point, tip);
                self.lines.push(new);
            }
            7 => {
                let centre = self.point(a + along * far + left * (0.6 * far));
                let new = self.sketch.circle(centre, 0.6 * far);
                self.sketch.constrain(Constraint::Tangent(line, new));
                self.circles.push(new);
            }
            8 => {
                let one = self.circle();
                let (centre, radius) = circle(&self.sketch, one);
                let way = (place + Vec2::new(60.0, 1.0)).unit().unwrap();
                let new = self.point(centre + way * (radius + far));
                let new = self.sketch.circle(new, far);
                self.sketch.constrain(Constraint::Tangent(one, new));
                self.circles.push(new);
            }
            9 => {
                let one = self.circle();
                let (centre, radius) = circle(&self.sketch, one);
                let centre = self.point(centre);
                let new = self.sketch.circle(centre, radius + far);
                self.sketch.constrain(Constraint::Concentric(one, new));
                self.circles.push(new);
            }
            10 => {
                let one = self.circle();
                let radius = circle(&self.sketch, one).1;
                let centre = self.point(place);
                let new = self.sketch.circle(centre, radius);
                self.sketch.constrain(Constraint::Equal(one, new));
                self.circles.push(new);
            }
            11 => {
                let middle = self.point((a + b) * 0.5);
                self.sketch.constrain(Constraint::MidPoint(middle, line));
                let tip = self.point(place);
                let new = self.sketch.line(middle, tip);
                self.lines.push(new);
            }
            12 => {
                let beside = left.dot(place - a);
                let (one, two) = (self.point(place), self.point(place - left * (2.0 * beside)));
                self.sketch.constrain(Constraint::Symmetric(Entity::Point(one), Entity::Point(two), line));
                let new = self.sketch.line(one, two);
                self.lines.push(new);
            }
            13 => {
                // An arc that goes on from the end of a line, and a line that goes on from there.
                let Shape::Line { end, .. } = self.sketch.curves[line].shape else { panic!("not a line") };
                let radius = 0.5 * far;
                let sweep = 1.6 + self.dice.next();
                let centre = b + left * radius;
                let turn =
                    |v: Vec2| Vec2::new(v.x * sweep.cos() - v.y * sweep.sin(), v.x * sweep.sin() + v.y * sweep.cos());
                let last = centre + turn(b - centre);
                let (middle, tip) = (self.point(centre), self.point(last));
                let arc = self.sketch.arc(middle, end, tip);
                self.sketch.constrain(Constraint::Tangent(line, arc));
                let after = self.point(last + turn(along) * far);
                let new = self.sketch.line(tip, after);
                self.sketch.constrain(Constraint::Tangent(new, arc));
                self.lines.push(new);
                self.circles.push(arc);
            }
            14 => {
                let new = self.draw(b + along * far, along * far);
                self.sketch.constrain(Constraint::Collinear(line, new));
                self.lines.push(new);
            }
            _ => {
                let one = self.circle();
                let (centre, radius) = circle(&self.sketch, one);
                let way = (place + Vec2::new(60.0, 1.0)).unit().unwrap();
                let point = self.point(centre + way * radius);
                self.sketch.constrain(Constraint::Coincident(point, Entity::Curve(one)));
                let tip = self.point(place);
                let new = self.sketch.line(point, tip);
                self.lines.push(new);
            }
        }
    }

    /// Adds a dimension with the value that it measures, unless it is too small to tell its side.
    fn measure(&mut self) {
        let (line, other) = (self.line(), self.line());
        let (from, to) = (self.dice.below(self.sketch.points.len()), self.dice.below(self.sketch.points.len()));
        let new = match self.dice.below(8) {
            0 => Size::Distance { from, to, along: Along::Aligned },
            1 => Size::Distance { from, to, along: Along::Horizontal },
            2 => Size::Distance { from, to, along: Along::Vertical },
            3 => Size::Offset { line, to: Entity::Point(to) },
            4 => Size::Angle { one: line, two: other, turned: self.dice.next() > 0.0 },
            5 => Size::Radius(self.circle()),
            6 => Size::Diameter(self.circle()),
            _ => {
                let Shape::Line { start, end } = self.sketch.curves[line].shape else { panic!("not a line") };
                Size::Distance { from: start, to: end, along: Along::Aligned }
            }
        };
        let value = size(&self.sketch, &new);
        let clear = if matches!(new, Size::Angle { .. }) { value > 0.2 && value < 2.9 } else { value > 2.0 };
        if clear {
            self.sketch.dimension(new, value);
        }
    }
}

/// Grows by so many steps. Then as many dimensions as fit, less `free`, and `twice` that repeat others.
fn grow(seed: u64, steps: usize, free: usize, twice: usize) -> Sketch {
    let mut garden = Garden { sketch: Sketch::default(), dice: Dice(seed), lines: Vec::new(), circles: Vec::new() };
    let origin = garden.sketch.fixed_point(0.0, 0.0);
    let tip = garden.place() + Vec2::new(60.0, 0.0);
    let tip = garden.point(tip);
    let first = garden.sketch.line(origin, tip);
    garden.lines.push(first);
    let centre = garden.point(Vec2::new(-20.0, 10.0));
    let first = garden.sketch.circle(centre, 7.0);
    garden.circles.push(first);
    for _ in 0..steps {
        garden.sprout();
    }
    for _ in 0..12 * steps {
        garden.measure();
    }
    let mut repeated = garden.sketch.state().unwrap().repeated;
    repeated.reverse();
    let mut more = Vec::new();
    for link in repeated {
        if let Link::Dimension(i) = link {
            more.push(garden.sketch.dimensions.remove(i));
        }
    }
    let left = garden.sketch.dimensions.len().saturating_sub(free);
    garden.sketch.dimensions.truncate(left);
    garden.sketch.dimensions.extend(more.into_iter().take(twice));
    garden.sketch
}

/// Whether every line is longer than its ends are moved. One that is shorter may be turned around at the start, and the
/// sides that are read from the start are then the wrong ones.
fn sound(sketch: &Sketch) -> bool {
    sketch.curves.iter().all(|curve| match curve.shape {
        Shape::Line { start, end } => (sketch.points[start].at - sketch.points[end].at).length() > 0.2,
        _ => true,
    })
}

/// The squares of all ways, summed up: what the solver keeps small.
fn effort(one: &Sketch, two: &Sketch) -> f64 {
    let points = one.points.iter().zip(&two.points).map(|(a, b)| (a.at - b.at).dot(a.at - b.at));
    let radii = one.curves.iter().zip(&two.curves).map(|(a, b)| match (&a.shape, &b.shape) {
        (Shape::Circle { radius: a, .. }, Shape::Circle { radius: b, .. }) => (a - b) * (a - b),
        _ => 0.0,
    });
    points.chain(radii).sum::<f64>().sqrt()
}

fn find_back(seeds: std::ops::Range<u64>, free: usize, twice: usize, far: f64) {
    let (count, mut tried, mut failed) = (seeds.clone().count(), 0, Vec::new());
    for seed in seeds {
        let known = grow(seed, 3 + (seed % 14) as usize, free, twice);
        assert!(gap(&known) < 1e-9, "sketch {seed} was not drawn right: {:e}", gap(&known));
        if !sound(&known) {
            continue;
        }
        tried += 1;
        let mut start = known.clone();
        shake(&mut start, far, &mut Dice(seed + 1_000_000));
        let mut sketch = start.clone();
        match sketch.solve() {
            Err(trouble) => failed.push(format!("{seed}: {trouble}")),
            Ok(_) => {
                let (went, needed) = (effort(&start, &sketch), effort(&start, &known));
                if !(gap(&sketch) <= 1e-9) {
                    failed.push(format!("{seed}: a gap of {:e}", gap(&sketch)));
                } else if went > needed + 1e-6 {
                    failed.push(format!("{seed}: went {went}, but there is a solution at {needed}"));
                }
            }
        }
    }
    let bad = failed.len();
    assert!(failed.is_empty(), "{bad} of {tried} failed:\n{}", failed[..bad.min(20)].join("\n"));
    println!("{tried} of {count} sketches tried, all found back; the others have a line shorter than 0.2 mm");
}

#[test]
fn sketches_that_can_still_move() {
    find_back(0..400, 4, 0, 0.05);
}

#[test]
fn fully_defined_sketches() {
    find_back(1000..1400, 0, 0, 0.05);
}

#[test]
fn sketches_with_dimensions_said_twice() {
    find_back(2000..2300, 1, 3, 0.05);
}

/// Whether a dimension can get from its value to another one in small steps, without a jump.
fn can_walk(sketch: &Sketch, dimension: usize, value: f64) -> bool {
    let mut sketch = sketch.clone();
    let first = sketch.dimensions[dimension].value;
    (1..=500).all(|step| {
        sketch.dimensions[dimension].value = first + (value - first) * f64::from(step) / 500.0;
        let before = sketch.clone();
        sketch.solve().is_ok() && effort(&before, &sketch) < 20.0
    })
}

/// Whether a circle or a line has all but vanished. It would have to go through nothing for the shortest way, so there
/// is no nearest solution.
fn vanishes(sketch: &Sketch) -> bool {
    sketch.curves.iter().any(|curve| match curve.shape {
        Shape::Circle { radius, .. } => radius < 0.01,
        Shape::Line { start, end } => (sketch.points[start].at - sketch.points[end].at).length() < 0.01,
        _ => false,
    })
}

/// One dimension gets another value. No solution that is found close to the result may be nearer to the start, and what
/// is called a contradiction cannot be reached in small steps either.
#[test]
fn a_new_value_moves_as_little_as_possible() {
    let (mut count, mut impossible, mut vanished, mut failed) = (0, 0, 0, Vec::new());
    for seed in 4000..4400 {
        let known = grow(seed, 3 + (seed % 14) as usize, 3, 0);
        let mut dice = Dice(seed);
        if known.dimensions.is_empty() || !sound(&known) {
            continue;
        }
        count += 1;
        let changed = dice.below(known.dimensions.len());
        let mut start = known.clone();
        start.dimensions[changed].value *= 1.0 + 0.02 * dice.next();
        let mut sketch = start.clone();
        if let Err(trouble) = sketch.solve() {
            impossible += 1;
            if can_walk(&known, changed, start.dimensions[changed].value) {
                failed.push(format!("{seed}: can be reached, but {trouble}"));
            }
            continue;
        }
        assert!(gap(&sketch) <= 1e-9);
        if vanishes(&sketch) {
            vanished += 1;
            continue;
        }
        let went = effort(&start, &sketch);
        for _ in 0..5 {
            let mut other = sketch.clone();
            shake(&mut other, 1e-3 * went, &mut dice);
            if other.solve().is_ok() && effort(&start, &other) < went * (1.0 - 1e-6) - 1e-6 {
                failed.push(format!("{seed}: went {went}, but there is a solution at {}", effort(&start, &other)));
            }
        }
    }
    println!(
        "{count} sketches with a new value, {impossible} of them cannot have it, in {vanished} a circle or a line vanishes"
    );
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn the_same_input_gives_the_same_bits() {
    for seed in 3000..3040 {
        let mut one = grow(seed, 10, 2, 0);
        shake(&mut one, 0.5, &mut Dice(seed));
        let mut two = one.clone();
        assert_eq!(one.solve(), two.solve());
        assert_eq!(one, two);
    }
}

#[test]
fn time_for_a_large_sketch() {
    let mut steps = 60;
    let mut known = grow(7, steps, 0, 0);
    while known.points.len() < 200 || known.constraints.len() + known.dimensions.len() < 300 {
        steps += 5;
        known = grow(7, steps, 0, 0);
    }
    let clock = Instant::now();
    known.state().unwrap();
    println!("the state alone: {:.0} ms", clock.elapsed().as_secs_f64() * 1e3);
    let mut start = known.clone();
    shake(&mut start, 0.02, &mut Dice(7));
    let clock = Instant::now();
    let state = start.solve().unwrap();
    println!(
        "{} points, {} curves, {} constraints, {} dimensions, {} directions free: {:.0} ms",
        known.points.len(),
        known.curves.len(),
        known.constraints.len(),
        known.dimensions.len(),
        state.free,
        clock.elapsed().as_secs_f64() * 1e3
    );
    assert!(gap(&start) <= 1e-9);

    // The same with a contradiction in the middle of it.
    let Dimension { size, value, .. } = known.dimensions[100];
    known.dimension(size, value + 1.0);
    let clock = Instant::now();
    let links = conflict(&mut known);
    println!("a contradiction: {:.0} ms, {} named", clock.elapsed().as_secs_f64() * 1e3, links.len());
    assert!(links.contains(&Link::Dimension(100)) && links.contains(&Link::Dimension(known.dimensions.len() - 1)));
}
