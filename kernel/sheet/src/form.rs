// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is pressed into a sheet with a tool: louvres, beads, domes, bridges, dimples and collars.
//!
//! The sheet keeps its thickness there: the outer side of a form is its inner side moved by the thickness. Its creases stay
//! sharp, and the flat pattern shows only its border, because pressing stretches the sheet.

use crate::flat::{Axes, Borders, NEAR, circle, less, size, up};
use crate::part::Sheet;
use crate::punch::Punch;
use area2d::Border;
use body::{Body, Shapes};
use feature::{Axis, End, Revolve, cone, cuboid, revolve};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// What is pressed. Sizes are in millimetres; heights count from the side of the sheet out of which the form rises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FormKind {
    /// A hood over a slit, for air. The slit lies along the direction of the form through its place, and the hood to the
    /// left of it, open towards the right.
    Louvre {
        /// Along the slit, from end to end.
        length: f64,
        /// From the slit to the back of the hood.
        width: f64,
        /// Of its outer side.
        height: f64,
    },
    /// A closed ridge that makes the sheet stiff. With a length equal to its width it is a round dome.
    Bead {
        /// From end to end.
        length: f64,
        /// Across.
        width: f64,
        /// Of its outer side.
        height: f64,
    },
    /// A strip that is cut free on both sides and raised in the middle, to pass a cable tie or to hold a part.
    Bridge {
        /// Of the raised strip, along the direction of the form.
        length: f64,
        /// Between its two slits.
        width: f64,
        /// Of its outer side.
        height: f64,
    },
    /// A round cup with a flat bottom and a slanting side, perhaps with a hole in the bottom for a screw.
    Dimple {
        /// Of the outer side where it leaves the sheet.
        radius: f64,
        /// Of its outer side.
        height: f64,
        /// How steep its side is, in radians: up to a quarter turn, which is a straight wall.
        angle: f64,
        /// Radius of the hole in its bottom, 0 for none.
        hole: f64,
    },
    /// A hole with a collar drawn out of the sheet, for a thread or a bearing.
    Collar {
        /// Of the hole.
        radius: f64,
        /// Thickness of the collar, no more than that of the sheet.
        wall: f64,
        /// Of the collar.
        height: f64,
    },
}

/// Something pressed into a panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// The panel, as a place in [`Sheet::panels`].
    pub panel: usize,
    /// Its middle in the flat pattern; of a louvre the middle of its slit.
    pub at: Vec2,
    /// Its direction there.
    pub along: Vec2,
    /// Whether it rises out of the upper side; otherwise out of the underside.
    pub up: bool,
    /// Its shape.
    pub kind: FormKind,
}

/// A round shell that comes out of the sheet: the distance of its axis below the far side of the sheet, and its outer radius.
struct Arch {
    depth: f64,
    radius: f64,
}

/// The arch that is `half` wide on each side where it leaves a sheet of the thickness `t`, and rises by `height`.
fn arch(half: f64, height: f64, t: f64) -> Result<Arch> {
    let below = (half * half - height * height) / (2.0 * height);
    if below < t - 1e-12 {
        return Err(Error::refused(format!(
            "a form {height} mm high has to be at least {:.3} mm wide on each side of its middle in a sheet of {t} mm",
            (height * (height + 2.0 * t)).sqrt()
        )));
    }
    let depth = if below - t < 1e-9 { 0.0 } else { below - t };
    Ok(Arch { depth, radius: depth + t + height })
}

impl FormKind {
    /// Every size that the form has above 0.001 mm and below 1 km: the angle of a dimple in radians.
    fn check_sizes(&self) -> Result<()> {
        let sizes = match *self {
            FormKind::Louvre { length, width, height }
            | FormKind::Bead { length, width, height }
            | FormKind::Bridge { length, width, height } => [length, width, height],
            FormKind::Dimple { radius, height, angle, .. } => [radius, height, angle],
            FormKind::Collar { radius, wall, height } => [radius, wall, height],
        };
        if !sizes.iter().all(|size| *size > 1e-3 && *size < 1e6) {
            return Err(Error::refused("a pressed form needs sizes above 0.001 mm"));
        }
        Ok(())
    }

    fn check(&self, t: f64) -> Result<()> {
        self.check_sizes()?;
        let open = |height: f64| {
            let low = "a louvre or a bridge that is no higher than the sheet is thick does not open";
            if height > t + 1e-3 { Ok(()) } else { Err(Error::refused(low)) }
        };
        match *self {
            FormKind::Louvre { length, width, height } => {
                open(height)?;
                arch(width, height, t)?;
                if length < 2.0 * width - NEAR {
                    return Err(Error::refused("a louvre is at least twice as long as it is wide"));
                }
            }
            FormKind::Bead { length, width, height } => {
                arch(width / 2.0, height, t)?;
                if length < width - NEAR {
                    return Err(Error::refused("a bead is at least as long as it is wide"));
                }
            }
            FormKind::Bridge { length, height, .. } => {
                open(height)?;
                arch(length / 2.0, height, t)?;
            }
            FormKind::Dimple { radius, height, angle, hole } => {
                if angle > FRAC_PI_2 + 1e-9 {
                    return Err(Error::refused("the side of a dimple is no steeper than a quarter turn"));
                }
                let [_, inner] = dimple(radius, height, angle, t);
                if inner[1] <= 1e-3 {
                    return Err(Error::refused("the sides of the dimple meet before its bottom"));
                }
                if !(hole >= 0.0 && (hole == 0.0 || hole > 1e-3) && hole < inner[1] - 1e-3) {
                    return Err(Error::refused("the hole of a dimple has to lie within its flat bottom"));
                }
            }
            FormKind::Collar { wall, .. } => {
                if wall > t + 1e-9 {
                    return Err(Error::refused("the wall of a collar cannot be thicker than the sheet"));
                }
            }
        }
        Ok(())
    }

    /// Its solids in a frame whose origin lies on the far side of the sheet and whose z leads the way it is pressed: what is
    /// added and what is taken away.
    fn tools(&self, shapes: &mut Shapes, frame: &Frame, t: f64) -> Result<[Body; 2]> {
        // The upper half of the sheet belongs to both, so that no face of the tool lies on a side of the sheet
        let half = t / 2.0;
        let round = |z: f64, radius: f64| End { centre: frame.point(Vec3::Z * z), radius };
        match *self {
            FormKind::Louvre { length, width, height } => {
                let Arch { depth, radius } = arch(width, height, t)?;
                let straight = (length - 2.0 * width).max(0.0);
                Ok([
                    capsule(shapes, frame, straight, radius, depth, half, FRAC_PI_2)?,
                    capsule(shapes, frame, straight, radius - t, depth, 0.0, FRAC_PI_2)?,
                ])
            }
            FormKind::Bead { length, width, height } => {
                let Arch { depth, radius } = arch(width / 2.0, height, t)?;
                let straight = (length - width).max(0.0);
                Ok([
                    capsule(shapes, frame, straight, radius, depth, half, PI)?,
                    capsule(shapes, frame, straight, radius - t, depth, 0.0, PI)?,
                ])
            }
            FormKind::Bridge { length, width, height } => {
                let Arch { depth, radius } = arch(length / 2.0, height, t)?;
                Ok([
                    vault(shapes, frame, width, radius, depth, half)?,
                    vault(shapes, frame, width, radius - t, depth, 0.0)?,
                ])
            }
            FormKind::Dimple { radius, height, angle, hole } => {
                let [outer, inner] = dimple(radius, height, angle, t);
                let slope = (outer[1] - outer[0]) / height;
                let added = cone(shapes, round(half, outer[0] - slope * half), round(t + height, outer[1]))?;
                let mut taken = cone(shapes, round(0.0, inner[0]), round(height, inner[1]))?;
                if hole > 0.0 {
                    let drill = cone(shapes, round(height - half, hole), round(t + height + half, hole))?;
                    taken = body::join(shapes, &[&taken, &drill])?;
                }
                Ok([added, taken])
            }
            FormKind::Collar { radius, wall, height } => Ok([
                cone(shapes, round(half, radius + wall), round(t + height, radius + wall))?,
                cone(shapes, round(0.0, radius), round(t + height, radius))?,
            ]),
        }
    }

    /// By how much the volume grows.
    fn growth(&self, t: f64) -> Result<f64> {
        // Of a round body cut off at the height a above its axis: the cap of a cylinder, for each millimetre, and of a ball
        let flat = |r: f64, a: f64| r * r * (a / r).clamp(-1.0, 1.0).acos() - a * (r * r - a * a).max(0.0).sqrt();
        let ball = |r: f64, a: f64| PI * (r - a).powi(2) * (2.0 * r + a) / 3.0;
        let caps = |arch: &Arch, of: &dyn Fn(f64, f64) -> f64| {
            of(arch.radius, arch.depth + t) - of(arch.radius - t, arch.depth)
        };
        let cut = |[a, b]: [f64; 2], h: f64| PI * h * (a * a + a * b + b * b) / 3.0;
        Ok(match *self {
            FormKind::Louvre { length, width, height } => {
                let arch = arch(width, height, t)?;
                (caps(&arch, &flat) * (length - 2.0 * width) + caps(&arch, &ball)) / 2.0
            }
            FormKind::Bead { length, width, height } => {
                let arch = arch(width / 2.0, height, t)?;
                caps(&arch, &flat) * (length - width) + caps(&arch, &ball)
            }
            FormKind::Bridge { length, width, height } => caps(&arch(length / 2.0, height, t)?, &flat) * width,
            FormKind::Dimple { radius, height, angle, hole } => {
                let [outer, inner] = dimple(radius, height, angle, t);
                cut(outer, height) - cut(inner, height) - PI * hole * hole * t
            }
            FormKind::Collar { radius, wall, height } => {
                PI * ((radius + wall).powi(2) - radius * radius) * height - PI * radius * radius * t
            }
        })
    }
}

/// The radii of a dimple: of its outer side at the sheet and at its end, of its inner side at the far side of the sheet and
/// at its bottom.
fn dimple(radius: f64, height: f64, angle: f64, t: f64) -> [[f64; 2]; 2] {
    let (sin, cos) = if (angle - FRAC_PI_2).abs() < 1e-9 { (1.0, 0.0) } else { angle.sin_cos() };
    let back = cos / sin;
    let inner = radius - t * (angle / 2.0).tan();
    [[radius, radius - height * back], [inner, inner - height * back]]
}

/// A cylinder with two half balls, its axis along x at the height -`depth`, from its left side round by `angle`, and cut off
/// at the height `from`.
fn capsule(
    shapes: &mut Shapes,
    frame: &Frame,
    straight: f64,
    radius: f64,
    depth: f64,
    from: f64,
    angle: f64,
) -> Result<Body> {
    let end = straight / 2.0;
    let arc = |x: f64, start: f64| {
        let middle = Frame { origin: Vec3::X * x, ..Frame::WORLD };
        let curve = Curve::Circle { frame: middle, radius };
        (0, Segment { curve, start, end: start + FRAC_PI_2 })
    };
    let line = |a: Vec2, b: Vec2| Ok::<_, Error>((0, crate::flat::line(up(a), up(b))?));
    let far = end + radius;
    let mut border = vec![arc(end, 0.0), arc(-end, FRAC_PI_2), line(Vec2::new(-far, 0.0), Vec2::new(far, 0.0))?];
    if straight > NEAR {
        border.insert(1, line(Vec2::new(end, radius), Vec2::new(-end, radius))?);
    }
    let place = Frame { origin: frame.point(Vec3::Z * -depth), ..*frame };
    let axis = Axis { origin: place.origin, direction: place.x };
    let whole = revolve(shapes, &Revolve { place, borders: &[border], axis, start: 0.0, end: angle, solid: true })?;
    above(shapes, frame, &whole, [far, radius], depth, radius, from)
}

/// A cylinder across the form, cut off at the height `from`.
fn vault(shapes: &mut Shapes, frame: &Frame, width: f64, radius: f64, depth: f64, from: f64) -> Result<Body> {
    let end = |y: f64| End { centre: frame.point(Vec3::new(0.0, y, -depth)), radius };
    let whole = cone(shapes, end(-width / 2.0), end(width / 2.0))?;
    above(shapes, frame, &whole, [radius, width], depth, radius, from)
}

/// What of a round body lies above the height `from`. Nothing is cut where it begins there.
fn above(
    shapes: &mut Shapes,
    frame: &Frame,
    whole: &Body,
    half: [f64; 2],
    depth: f64,
    radius: f64,
    from: f64,
) -> Result<Body> {
    let bounds = body::measure(shapes, whole)?;
    let lowest = (bounds.low - frame.origin).dot(frame.z).min((bounds.high - frame.origin).dot(frame.z));
    let aligned = [frame.z.x, frame.z.y, frame.z.z].iter().filter(|x| x.abs() > 1e-12).count() == 1;
    if depth == 0.0 && from == 0.0 && aligned && lowest > -1e-9 {
        return Ok(whole.clone());
    }
    let height = 2.0 * radius;
    let middle = Frame { origin: frame.point(Vec3::Z * (from + height / 2.0)), ..*frame };
    let room = cuboid(shapes, &middle, Vec3::new(4.0 * half[0], 4.0 * half[1], height))?;
    body::intersect(shapes, whole, &room)
}

impl Form {
    fn axes(&self) -> Result<Axes> {
        Axes::new(self.at, self.along)
    }

    /// Its border in the flat pattern: where it leaves the sheet.
    pub fn outline(&self) -> Result<Border> {
        let axes = self.axes()?;
        self.kind.check_sizes()?;
        match self.kind {
            FormKind::Louvre { length, width, .. } => {
                let whole = Punch::Rectangle { length, width: 2.0 * width, corner: width };
                let whole = whole.outline(self.at, self.along)?;
                let left = axes.rectangle([-length, length], [0.0, 2.0 * width])?;
                let half = crate::flat::both(&[vec![whole]], &[left])?;
                let border = half.into_iter().flatten().next();
                border.ok_or_else(|| Error::broken("a louvre without a border"))
            }
            FormKind::Bead { length, width, .. } if length > width + NEAR => {
                Punch::Slot { length, width }.outline(self.at, self.along)
            }
            FormKind::Bead { width, .. } => Ok(circle(self.at, width / 2.0)),
            FormKind::Bridge { length, width, .. } => {
                axes.rectangle([-length / 2.0, length / 2.0], [-width / 2.0, width / 2.0])
            }
            FormKind::Dimple { radius, .. } => Ok(circle(self.at, radius)),
            FormKind::Collar { radius, wall, .. } => Ok(circle(self.at, radius + wall)),
        }
    }
}

impl Sheet {
    /// The sheet with something pressed into its panels. The forms stay where they are in the flat pattern and move with their
    /// panels when the sheet is folded.
    ///
    /// Refused: sizes that give no even thickness, a form that reaches over the border of its panel, over a hole, a bend or
    /// another form. When the body is made it is refused, too, that a form runs into another part of the folded sheet.
    pub fn press(&self, forms: &[Form]) -> Result<Sheet> {
        let mut sheet = self.clone();
        for form in forms {
            form.kind.check(self.rule.thickness)?;
            let along = form.axes()?.along;
            if form.panel >= sheet.panels.len() {
                return Err(Error::refused(format!("the sheet has no panel {}", form.panel)));
            }
            sheet.forms.push(Form { along, ..*form });
        }
        sheet.checked()
    }

    /// What was pressed into it.
    pub fn forms(&self) -> &[Form] {
        &self.forms
    }

    /// Every form lies within its panel, and none on another one.
    pub(crate) fn forms_fit(&self) -> Result<()> {
        let outlines = self.forms.iter().map(Form::outline).collect::<Result<Vec<_>>>()?;
        let axes = Axes { at: Vec2::ZERO, along: Vec2::new(1.0, 0.0) };
        let spans: Vec<_> = outlines.iter().map(|border| axes.span([border])).collect();
        for (i, form) in self.forms.iter().enumerate() {
            let own: Borders = vec![outlines[i].clone()];
            let loops: Vec<Border> = self.panels[form.panel].areas.iter().flatten().cloned().collect();
            if size(&less(std::slice::from_ref(&own), &loops)?)? > 1e-6 {
                return Err(Error::refused("a pressed form reaches over the border of its panel"));
            }
            for j in 0..i {
                let apart = (0..2).any(|k| spans[i][k][1] < spans[j][k][0] || spans[j][k][1] < spans[i][k][0]);
                if !apart && size(&crate::flat::both(std::slice::from_ref(&own), &outlines[j..=j])?)? > 1e-6 {
                    return Err(Error::refused("two pressed forms lie on each other"));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn formed(&self, shapes: &mut Shapes, body: Body, frames: &[Frame]) -> Result<Body> {
        if self.forms.is_empty() {
            return Ok(body);
        }
        let t = self.rule.thickness;
        let (mut added, mut taken, mut growth) = (Vec::new(), Vec::new(), 0.0);
        for form in &self.forms {
            let panel = &frames[form.panel];
            let axes = form.axes()?;
            let (along, across) = (panel.vector(up(axes.along)), panel.vector(up(crate::flat::left(axes.along))));
            let at = |height: f64| panel.point(up(form.at) + Vec3::Z * height);
            let frame = if form.up {
                Frame { origin: at(0.0), x: along, y: across, z: panel.z }
            } else {
                Frame { origin: at(t), x: -along, y: across, z: -panel.z }
            };
            let [more, less] = form.kind.tools(shapes, &frame, t)?;
            added.push(more);
            taken.push(less);
            growth += form.kind.growth(t)?;
        }
        let before = body::measure(shapes, &body)?.volume;
        let mut all = vec![&body];
        all.extend(&added);
        let whole = body::join(shapes, &all)?;
        let whole = body::cut(shapes, &whole, &taken.iter().collect::<Vec<_>>())?;
        let after = body::measure(shapes, &whole)?.volume;
        if (after - before - growth).abs() > 1e-6 * before.max(1.0) {
            return Err(Error::refused("a pressed form runs into another part of the folded sheet"));
        }
        Ok(whole)
    }
}
