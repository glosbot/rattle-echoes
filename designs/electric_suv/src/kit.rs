// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The list of parts: what each is, when it comes, and the short ways to add one.

use crate::drawing::{Axis, Drawing, at, line};
use crate::looks::Look;
use crate::solids::{bent_pipe, bounds, flat, hexagon, lathe, push, round, walls};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, mirror, moved,
    solid::{End, PathCorners, Pipe, PipeSection, cone, pipe},
};
use std::collections::{BTreeMap, BTreeSet};

/// The parts of one trade that arrive together, in the order of the assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Tray of the battery, its cooling plate and its shield.
    Tray,
    /// The cells between the walls of the tray. The group is the number of the module.
    Cells,
    /// Busbars, electronics and lid of the battery.
    Lid,
    /// Subframes, rails and their bolts.
    Frame,
    /// Motors, gears, inverters and half shafts. The group is the axle.
    Drive,
    /// Arms, uprights, air springs, dampers and anti-roll bars. The group is the corner.
    Suspension,
    /// Steering rack, column and tie rods.
    Steering,
    /// Discs, calipers, pads and lines. The group is the corner.
    Brakes,
    /// Radiator, fans, heat pump and hoses.
    Cooling,
    /// Cables of high and low voltage, and the charge port.
    Harness,
    /// Tyres, rims and nuts. The group is the corner.
    Wheels,
    /// The structure of the body.
    Shell,
    /// Carpets, dash, console, screens and linings.
    Cabin,
    /// Seats and belts. The group is the seat.
    Seats,
    /// Everything inside of the doors, bonnet and tailgate. The group is the door.
    Doors,
    /// Panes and their seals.
    Glass,
    /// Painted panels.
    Panels,
    /// Bumpers, arches, sills and skid plates.
    Cladding,
    /// Lamps, mirrors, handles, wipers and rails.
    Trim,
    /// The place where the car stands.
    Ground,
}

/// What a part is, and when it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag {
    /// Its name.
    pub name: &'static str,
    /// Its material.
    pub look: Look,
    /// Its stage.
    pub stage: Stage,
    /// Which parts of the stage move together; 0 where each moves alone.
    pub group: u32,
}

/// A short way to write a tag.
pub fn tag(name: &'static str, look: Look, stage: Stage, group: u32) -> Tag {
    Tag { name, look, stage, group }
}

/// The group of a part on the left is so much larger than that of the same part on the right.
pub const LEFT: u32 = 100;
/// The plane in the middle of the car, between its right and its left side.
pub const MIDDLE: Frame = Frame { origin: Vec3::ZERO, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };

/// One part of the car.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// What it is.
    pub tag: Tag,
    /// The number of its body in `Car::bodies`.
    pub body: usize,
    /// Where the middle of its body goes.
    pub at: Vec3,
}

/// All parts. Parts of the same shape share one body, whose middle is the origin.
#[derive(Clone, Debug, Default)]
pub struct Car {
    /// The surfaces of all bodies.
    pub shapes: Shapes,
    /// The bodies.
    pub bodies: Vec<Body>,
    /// The parts.
    pub parts: Vec<Part>,
    known: BTreeMap<String, usize>,
    /// The mirrored body of a body, once somebody has asked for it.
    pub mirrored: BTreeMap<usize, usize>,
}

impl Car {
    /// A solid with flat faces. Every face is convex and lists its corners in walking order; which way round does not
    /// matter as long as all faces agree. A shape that is there already is used again.
    pub fn facets(&mut self, tag: Tag, points: &[Vec3], faces: &[Vec<usize>]) -> Result<()> {
        let (low, high) = bounds(points);
        let middle = (low + high) / 2.0;
        let local: Vec<Vec3> = points.iter().map(|p| *p - middle).collect();
        let round = |x: f64| (x * 1e3).round() as i64;
        let mut key = format!("{}:", faces.len());
        for p in &local {
            key.push_str(&format!("{},{},{};", round(p.x), round(p.y), round(p.z)));
        }
        self.made(tag, &key, middle, |shapes| flat(shapes, &local, faces))
    }

    /// The low corner and the high one of a box around the car, without its mirrors and the ground.
    pub fn size(&self) -> (Vec3, Vec3) {
        let counts = |part: &&Part| part.tag.stage != Stage::Ground && !part.tag.name.starts_with("mirror ");
        let boxes = self.parts.iter().filter(counts).flat_map(|part| {
            let (low, high) = bounds(&self.bodies[part.body].mesh.points);
            [low + part.at, high + part.at]
        });
        bounds(&boxes.collect::<Vec<_>>())
    }

    /// A body that the kernel makes, unless one with this key is there already. It goes to `at`.
    pub fn made(
        &mut self,
        tag: Tag,
        key: &str,
        at: Vec3,
        make: impl FnOnce(&mut Shapes) -> Result<Body>,
    ) -> Result<()> {
        let body = match self.known.get(key) {
            Some(number) => *number,
            None => {
                let body = make(&mut self.shapes)
                    .map_err(|error| Error::refused(format!("{} at {at:?}: {error}", tag.name)))?;
                self.bodies.push(body);
                self.known.insert(key.to_string(), self.bodies.len() - 1);
                self.bodies.len() - 1
            }
        };
        self.parts.push(Part { tag, body, at });
        Ok(())
    }

    /// A box by its low corner and its high one.
    pub fn block(&mut self, tag: Tag, low: (f64, f64, f64), high: (f64, f64, f64)) -> Result<()> {
        self.prism(tag, Axis::Z, &[(low.0, low.1), (high.0, low.1), (high.0, high.1), (low.0, high.1)], low.2, high.2)
    }

    /// A convex outline pushed along an axis from one place to another.
    pub fn prism(&mut self, tag: Tag, axis: Axis, outline: &[(f64, f64)], from: f64, to: f64) -> Result<()> {
        let point = |(u, v): (f64, f64), w: f64| match axis {
            Axis::X => Vec3::new(w, u, v),
            Axis::Y => Vec3::new(u, w, v),
            Axis::Z => Vec3::new(u, v, w),
        };
        let low = outline.iter().map(|p| point(*p, from));
        let high = outline.iter().map(|p| point(*p, to));
        self.facets(tag, &low.chain(high).collect::<Vec<_>>(), &walls(outline.len()))
    }

    /// A round bar between two points, or a cone.
    pub fn rod(&mut self, tag: Tag, from: Vec3, to: Vec3, radii: (f64, f64)) -> Result<()> {
        let middle = (from + to) / 2.0;
        let half = (to - from) / 2.0;
        let key = format!("rod {:.3} {:.3} {:.3} {:.3} {:.3}", half.x, half.y, half.z, radii.0, radii.1);
        self.made(tag, &key, middle, |shapes| {
            cone(shapes, End { centre: -half, radius: radii.0 }, End { centre: half, radius: radii.1 })
        })
    }

    /// A pipe along straight pieces, cut to fit at the corners.
    pub fn pipe(&mut self, tag: Tag, path: &[Vec3], size: f64) -> Result<()> {
        let (low, high) = bounds(path);
        let middle = (low + high) / 2.0;
        let local: Vec<Vec3> = path.iter().map(|p| *p - middle).collect();
        let key = format!("pipe {size} {local:?}");
        self.made(tag, &key, middle, |shapes| {
            let path: Vec<Segment> = local.windows(2).map(|w| line(w[0], w[1])).collect::<Result<_>>()?;
            pipe(
                shapes,
                &Pipe {
                    path: &path,
                    section: PipeSection::Round,
                    size,
                    wall: None,
                    corners: PathCorners::Cut,
                    part: 1.0,
                },
            )
        })
    }

    /// A body where it is. It moves to the origin, and its part back to its place.
    pub fn add(&mut self, tag: Tag, body: &Body) -> Result<()> {
        let (low, high) = bounds(&body.mesh.points);
        // The way is a multiple of 1/1024 mm, so that hardly any place is rounded when it is taken
        let middle = (low + high) / 2.0;
        let whole = |x: f64| (x * 1_024.0).round() / 1_024.0;
        let middle = Vec3::new(whole(middle.x), whole(middle.y), whole(middle.z));
        let by = Matrix { origin: -middle, ..Matrix::IDENTITY };
        let body = moved(&mut self.shapes, body, &by)
            .map_err(|error| Error::refused(format!("{} at {middle:?}: {error}", tag.name)))?;
        self.bodies.push(body);
        self.parts.push(Part { tag, body: self.bodies.len() - 1, at: middle });
        Ok(())
    }

    /// The body of a part that is there already, once more at another place.
    pub fn again(&mut self, tag: Tag, body: usize, at: Vec3) {
        self.parts.push(Part { tag, body, at });
    }

    /// Takes in the parts of another car. What both have made by the same key is there once.
    pub fn join(&mut self, other: Car) {
        let Car { shapes, bodies, parts, known, mirrored } = other;
        let surfaces: Vec<u32> = shapes.surfaces.into_iter().map(|one| self.shapes.number(one)).collect();
        for mut border in shapes.borders {
            border.surfaces = border.surfaces.map(|number| surfaces[number as usize]);
            border.surfaces.sort_unstable();
            self.shapes.borders.push(border);
        }
        let mut here: Vec<Option<usize>> = vec![None; bodies.len()];
        for (key, number) in &known {
            here[*number] = self.known.get(key).copied();
        }
        for (body, other) in &mirrored {
            here[*other] = here[*other].or(here[*body].and_then(|body| self.mirrored.get(&body).copied()));
        }
        let mut numbers = Vec::new();
        for (mut body, here) in bodies.into_iter().zip(here) {
            numbers.push(here.unwrap_or(self.bodies.len()));
            if here.is_none() {
                body.mesh.surfaces.iter_mut().for_each(|number| *number = surfaces[*number as usize]);
                self.bodies.push(body);
            }
        }
        for (key, number) in known {
            self.known.entry(key).or_insert(numbers[number]);
        }
        for (body, other) in mirrored {
            self.mirrored.entry(numbers[body]).or_insert(numbers[other]);
        }
        self.parts.extend(parts.into_iter().map(|part| Part { body: numbers[part.body], ..part }));
    }

    /// Builds the right side of something, and all of it once more on the left.
    pub fn both(&mut self, build: impl FnOnce(&mut Car) -> Result<()>) -> Result<()> {
        let from = self.parts.len();
        build(self)?;
        let other = mirror(&MIDDLE)?;
        for number in from..self.parts.len() {
            let Part { mut tag, body, at } = self.parts[number];
            let body = match self.mirrored.get(&body).copied() {
                Some(known) => known,
                None => {
                    let made = moved(&mut self.shapes, &self.bodies[body], &other)?;
                    let number = if same(&made, &self.bodies[body]) {
                        body
                    } else {
                        self.bodies.push(made);
                        self.bodies.len() - 1
                    };
                    self.mirrored.insert(body, number);
                    number
                }
            };
            tag.group += if tag.group > 0 { LEFT } else { 0 };
            self.parts.push(Part { tag, body, at: Vec3::new(at.x, -at.y, at.z) });
        }
        Ok(())
    }

    /// Builds something as if it stood on the right side, and puts only its mirror image into the car, on the left.
    pub fn left(&mut self, build: impl FnOnce(&mut Car) -> Result<()>) -> Result<()> {
        let from = self.parts.len();
        self.both(build)?;
        let built = (self.parts.len() - from) / 2;
        self.parts.drain(from..from + built);
        Ok(())
    }

    /// An outline with round corners pushed along an axis, with holes: the first drawing is the outer one.
    pub fn plate(&mut self, tag: Tag, axis: Axis, drawings: &[Drawing], from: f64, to: f64) -> Result<()> {
        let (low, high) = drawings[0].bounds();
        let (u, v, w) = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0, (from + to) / 2.0);
        let local: Vec<Drawing> = drawings.iter().map(|drawing| drawing.shifted(-u, -v)).collect();
        let half = (to - from).abs() / 2.0;
        let key = format!("plate {axis:?} {half:.3} {local:.3?}");
        let place = match axis {
            Axis::X => at(w, u, v),
            Axis::Y => at(u, w, v),
            Axis::Z => at(u, v, w),
        };
        self.made(tag, &key, place, |shapes| push(shapes, axis, &local, -half, half))
    }

    /// A body turned on a lathe: the outline holds (distance from the axis, place along the axis).
    pub fn spin(&mut self, tag: Tag, centre: Vec3, along: Vec3, profile: &Drawing) -> Result<()> {
        let (low, high) = profile.bounds();
        let middle = (low.1 + high.1) / 2.0;
        let local = profile.shifted(0.0, -middle);
        let key = format!("spin {along:.4?} {local:.3?}");
        self.made(tag, &key, centre + along * middle, |shapes| lathe(shapes, along, &local))
    }

    /// A round tube between two points.
    pub fn tube(&mut self, tag: Tag, from: Vec3, to: Vec3, outer: f64, inner: f64) -> Result<()> {
        let along = (to - from).unit().ok_or_else(|| Error::argument("a tube without a length"))?;
        let length = (to - from).length();
        let ring = Drawing::sharp(&[(inner, 0.0), (outer, 0.0), (outer, length), (inner, length)]);
        self.spin(tag, from, along, &ring)
    }

    /// A pipe along a path with round corners.
    pub fn hose(&mut self, tag: Tag, path: &[Vec3], size: f64, bend: f64) -> Result<()> {
        let (low, high) = bounds(path);
        let middle = (low + high) / 2.0;
        let local: Vec<Vec3> = path.iter().map(|p| *p - middle).collect();
        let key = format!("hose {size} {bend} {local:.3?}");
        self.made(tag, &key, middle, |shapes| bent_pipe(shapes, &local, size, bend, None))
    }

    /// A hexagon bolt whose head lies on a face: `along` looks from the shaft to the head.
    pub fn bolt(&mut self, tag: Tag, face: Vec3, along: Vec3, size: f64, length: f64) -> Result<()> {
        let key = format!("bolt {along:.4?} {size} {length}");
        self.made(tag, &key, face, |shapes| {
            let head = hexagon(shapes, Vec3::ZERO, along, size * 0.92, 0.0, size * 0.65)?;
            if length <= 0.0 {
                return Ok(head);
            }
            let shaft = cone(
                shapes,
                End { centre: along * -length, radius: size / 2.0 },
                End { centre: along * (size * 0.3), radius: size / 2.0 },
            )?;
            join(shapes, &[&head, &shaft])
        })
    }

    /// A screw of `size` with a flat head in a conical hole and a hexagon socket: its face lies at `face`.
    pub fn sunk(&mut self, tag: Tag, face: Vec3, along: Vec3, size: f64, length: f64) -> Result<()> {
        let key = format!("sunk {along:.4?} {size} {length}");
        self.made(tag, &key, face, |shapes| {
            let head = cone(
                shapes,
                End { centre: along * (size * -0.5), radius: size / 2.0 },
                End { centre: Vec3::ZERO, radius: size },
            )?;
            let shaft = cone(
                shapes,
                End { centre: along * -length, radius: size / 2.0 },
                End { centre: along * (size * -0.3), radius: size / 2.0 },
            )?;
            let socket = hexagon(shapes, Vec3::ZERO, along, size * 0.3, size * -0.3, 1.0)?;
            let whole = join(shapes, &[&head, &shaft])?;
            cut(shapes, &whole, &[&socket])
        })
    }

    /// A hexagon nut or a round ring from a face on, with a hole for a shaft of `size`.
    pub fn nut(&mut self, tag: Tag, face: Vec3, along: Vec3, size: f64, height: f64) -> Result<()> {
        let key = format!("nut {along:.4?} {size} {height}");
        self.made(tag, &key, face, |shapes| {
            let body = hexagon(shapes, Vec3::ZERO, along, size * 0.85, 0.0, height)?;
            let hole = cone(
                shapes,
                End { centre: along * -1.0, radius: size / 2.0 + 0.1 },
                End { centre: along * (height + 1.0), radius: size / 2.0 + 0.1 },
            )?;
            cut(shapes, &body, &[&hole])
        })
    }

    /// A body that somebody makes where it is.
    pub fn shape(&mut self, tag: Tag, make: impl FnOnce(&mut Shapes) -> Result<Body>) -> Result<()> {
        let body = make(&mut self.shapes).map_err(|error| Error::refused(format!("{}: {error}", tag.name)))?;
        self.add(tag, &body)
    }

    /// A box with all its edges rounded: a cushion, a cover, a housing.
    pub fn soft(&mut self, tag: Tag, low: (f64, f64, f64), high: (f64, f64, f64), radius: f64) -> Result<()> {
        let (low, high) = (at(low.0, low.1, low.2), at(high.0, high.1, high.2));
        let half = (high - low) / 2.0;
        let key = format!("soft {:.3} {:.3} {:.3} {radius}", half.x, half.y, half.z);
        self.made(tag, &key, (low + high) / 2.0, |shapes| {
            let outline = Drawing::rectangle((-half.x, -half.y), (half.x, half.y), 0.0);
            let body = push(shapes, Axis::Z, &[outline], -half.z, half.z)?;
            round(shapes, &body, radius, |_| true)
        })
    }
}

/// Whether two bodies are one: they have the same surfaces, which the table of the kernel tells within 0.000001 mm, and
/// their corners are in the same places.
fn same(one: &Body, two: &Body) -> bool {
    let surfaces = |body: &Body| body.mesh.surfaces.iter().copied().collect::<BTreeSet<u32>>();
    let number = |x: f64| (x * 1e5).round() as i64;
    let points = |body: &Body| {
        let all = body.mesh.points.iter().map(|p| (number(p.x), number(p.y), number(p.z)));
        all.collect::<BTreeSet<(i64, i64, i64)>>()
    };
    surfaces(one) == surfaces(two) && points(one) == points(two)
}
