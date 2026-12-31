// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions, tolerances and datums (product manufacturing information, AP242).

mod kinds;
mod read;
mod read_dimensions;
mod read_notes;
mod read_tolerances;
mod write;
mod write_notes;
mod write_tolerances;

pub use kinds::{AngleSide, DatumModifier, DimensionKind, SizeModifier, ToleranceKind, ToleranceModifier, Unit};
pub use kinds::{ValuedModifier, Zone};
pub(super) use read::read;
pub(super) use write::write;

use super::extra::Spot;
use geom::{Frame, Segment};

/// Dimensions, tolerances and datums of a model. Lengths are in millimetres, angles in radians.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pmi {
    /// The faces and edges from which others are measured.
    pub datums: Vec<Datum>,
    /// Sizes and distances with their limits.
    pub dimensions: Vec<Dimension>,
    /// How far a shape may differ from the ideal one (ISO 1101).
    pub tolerances: Vec<Tolerance>,
    /// What is drawn for a reader beside the model: frames, arrows, letters and notes as curves in space.
    pub notes: Vec<Note>,
}

impl Pmi {
    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.datums.is_empty() && self.dimensions.is_empty() && self.tolerances.is_empty() && self.notes.is_empty()
    }

    /// Puts other spots for each of the old ones: a part may be there several times now. The notes are drawn in a part and
    /// have to be moved, too, which is left to the caller.
    pub(super) fn spread(&mut self, all: &dyn Fn(&Spot) -> Vec<Spot>) {
        let new = |spots: &mut Vec<Spot>| *spots = spots.iter().flat_map(all).collect();
        for datum in &mut self.datums {
            new(&mut datum.on);
            datum.targets.iter_mut().for_each(|target| new(&mut target.on));
        }
        for dimension in &mut self.dimensions {
            new(&mut dimension.from);
            new(&mut dimension.to);
        }
        self.tolerances.iter_mut().for_each(|tolerance| new(&mut tolerance.on));
    }
}

/// A datum: a letter for faces, edges or points from which others are measured (ISO 5459).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Datum {
    /// Its letter, such as "A".
    pub letter: String,
    /// What it is.
    pub on: Vec<Spot>,
    /// The places that stand for it, where the whole face is not meant.
    pub targets: Vec<Target>,
}

/// A place that stands for a datum: a point, a line or a small area.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// Its number, which is shown behind the letter of its datum.
    pub number: u32,
    /// What is touched there.
    pub shape: TargetShape,
    /// Where it is: the shape lies in x and y of this frame, around its origin, and a line runs along x.
    pub frame: Frame,
    /// The faces on which it lies.
    pub on: Vec<Spot>,
}

/// The kind of a `Target`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetShape {
    /// One point.
    Point,
    /// A line of this length.
    Line(f64),
    /// A rectangle: along x and along y.
    Rectangle(f64, f64),
    /// A disc of this diameter.
    Circle(f64),
    /// The face that `Target::on` names.
    Area,
}

/// A size or a distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    /// Free text, mostly empty.
    pub name: String,
    /// What is measured.
    pub kind: DimensionKind,
    /// What has this size, or from where the distance is measured.
    pub from: Vec<Spot>,
    /// To where a distance is measured. Empty for a size.
    pub to: Vec<Spot>,
    /// In millimetres, or in radians where `kind` is an angle. `None` where the file leaves it to the model.
    pub value: Option<f64>,
    /// How far the real part may differ from it.
    pub limits: Limits,
    /// Further rules, such as the envelope requirement.
    pub modifiers: Vec<SizeModifier>,
    /// How many digits are shown before and behind the point. `None` where the file does not say it.
    pub digits: Option<(u8, u8)>,
    /// Which angle is meant; `Equal` for all that is no angle.
    pub angle: AngleSide,
}

/// How far a real size may differ from the one that is meant.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Limits {
    /// The dimension says nothing: what the drawing says for all counts.
    #[default]
    Open,
    /// From the value plus `below`, which is mostly negative, to the value plus `above`.
    Around {
        /// See `Around`.
        below: f64,
        /// See `Around`.
        above: f64,
    },
    /// The least and the largest size.
    Between {
        /// The least size.
        low: f64,
        /// The largest size.
        high: f64,
    },
    /// Not smaller than the value.
    Least,
    /// Not larger than the value.
    Most,
    /// A class of ISO 286, such as H7 for a hole or g6 for a shaft.
    Fit {
        /// The letters: "H" for a hole, "g" for a shaft.
        letters: String,
        /// The grade: "7".
        grade: String,
        /// Whether it is a hole.
        hole: bool,
    },
    /// Exact as a theoretical value, without a tolerance of its own: a frame stands around it (ISO 1101).
    Exact,
    /// Only for information: it stands in brackets.
    Reference,
}

/// What a tolerance allows.
#[derive(Clone, Debug, PartialEq)]
pub struct Tolerance {
    /// Free text, mostly empty.
    pub name: String,
    /// Which property it limits.
    pub kind: ToleranceKind,
    /// The width of the zone, or its diameter, in millimetres.
    pub value: f64,
    /// The shape of the zone.
    pub zone: Zone,
    /// What has to lie in the zone.
    pub on: Vec<Spot>,
    /// Maximum and least material condition and further rules for the value.
    pub modifiers: Vec<ToleranceModifier>,
    /// The first, second and third datum from which it is measured.
    pub datums: Vec<DatumReference>,
    /// How far the zone sticks out of the part, in millimetres.
    pub projected: Option<f64>,
    /// The largest value that it may take together with what a material condition adds, in millimetres.
    pub most: Option<f64>,
    /// How far the zone of a profile tolerance is shifted out of the material, in millimetres (UZ). `None` where it
    /// lies with its middle on the ideal shape.
    pub unequal: Option<f64>,
    /// The piece for which the value holds. `None` for the whole.
    pub per: Option<Unit>,
    /// Whether it holds for all faces around a border that `on` belongs to (the circle on the leader).
    pub all_around: bool,
}

/// One compartment of the frame of a tolerance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DatumReference {
    /// The numbers of its datums in `Pmi::datums`. Several are one common datum, such as A-B.
    pub datums: Vec<usize>,
    /// Rules for this datum in this tolerance.
    pub modifiers: Vec<DatumModifier>,
    /// Rules that come with a number, in millimetres.
    pub valued: Vec<(ValuedModifier, f64)>,
}

/// Something that is drawn beside the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// What the file calls it, such as "flatness.1".
    pub name: String,
    /// To what it belongs.
    pub on: Vec<Spot>,
    /// Its lines, in the coordinates of its product.
    pub lines: Vec<Segment>,
    /// The number of its product.
    pub product: usize,
}
