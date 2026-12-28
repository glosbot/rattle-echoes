// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The axes of a variable font (tables 'fvar' and 'avar') and the place on them. A place is given in the axes' own numbers,
//! such as a weight of 700, and the tables want it between -1 and 1, with 0 at the usual value.

use super::bytes::Bytes;
use super::face::name_of;
use super::{Error, Result, error};

/// One axis of a variable font.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    /// Four letters, such as `wght`, `wdth`, `opsz`, `slnt`, `ital`.
    pub tag: String,
    /// The name that the font gives it.
    pub name: Option<String>,
    /// The lowest value.
    pub least: f64,
    /// The value of the font as it is without a place.
    pub usual: f64,
    /// The highest value.
    pub most: f64,
    /// The font asks not to offer this axis to the user.
    pub hidden: bool,
}

/// A place that the font has given a name, such as 'Bold'.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// Its name in the font.
    pub name: Option<String>,
    /// One value for each axis, in the order of the axes and in their own numbers.
    pub place: Vec<f64>,
}

/// What a variable font says about its axes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Variation {
    pub axes: Vec<Axis>,
    pub instances: Vec<Instance>,
    /// For each axis the pairs of 'avar', from one scale of -1 to 1 to another. Empty: the scale stays.
    maps: Vec<Vec<(f64, f64)>>,
}

fn fixed(data: Bytes<'_>, at: usize) -> Result<f64> {
    Ok(f64::from(data.u32(at)? as i32) / 65536.0)
}

impl Variation {
    pub fn read(fvar: Bytes<'_>, avar: Option<Bytes<'_>>, name: Option<Bytes<'_>>) -> Result<Variation> {
        if fvar.u16(0)? != 1 {
            return error("the font's table 'fvar' has a version that this program doesn't read");
        }
        let (start, count) = (usize::from(fvar.u16(4)?), usize::from(fvar.u16(8)?));
        let (axis_size, instances, instance_size) =
            (usize::from(fvar.u16(10)?), usize::from(fvar.u16(12)?), usize::from(fvar.u16(14)?));
        if count == 0 || axis_size < 20 || instance_size < 4 + 4 * count {
            return Err(fvar.wrong("has axes or instances of a wrong size"));
        }
        let title = |number: u16| match name {
            Some(name) => name_of(name, number),
            None => Ok(None),
        };
        let mut out = Variation::default();
        for i in 0..count {
            let entry = fvar.part(start + i * axis_size, 20)?;
            let tag = String::from_utf8_lossy(entry.part(0, 4)?.all()).into_owned();
            let (least, usual, most) = (fixed(entry, 4)?, fixed(entry, 8)?, fixed(entry, 12)?);
            if !(least <= usual && usual <= most) {
                return Err(fvar.wrong("has an axis whose usual value is outside its limits"));
            }
            let (hidden, name) = (entry.u16(16)? & 1 != 0, title(entry.u16(18)?)?);
            out.axes.push(Axis { tag, name, least, usual, most, hidden });
        }
        for i in 0..instances {
            let entry = fvar.part(start + count * axis_size + i * instance_size, instance_size)?;
            let mut place = Vec::with_capacity(count);
            for a in 0..count {
                place.push(fixed(entry, 4 + 4 * a)?);
            }
            out.instances.push(Instance { name: title(entry.u16(0)?)?, place });
        }
        if let Some(avar) = avar {
            out.maps = maps(avar, count)?;
        }
        Ok(out)
    }

    /// The place on the scale of -1 to 1 for values in the axes' own numbers, after 'avar', in steps of 1/16384.
    pub fn normalized(&self, values: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.axes.len());
        for (i, (axis, &value)) in self.axes.iter().zip(values).enumerate() {
            let mut at = if value < axis.usual {
                (value - axis.usual) / (axis.usual - axis.least)
            } else if value > axis.usual {
                (value - axis.usual) / (axis.most - axis.usual)
            } else {
                0.0
            };
            // The format's way: in 65536ths, then 'avar', then to 16384ths with a half going up.
            at = (at.clamp(-1.0, 1.0) * 65536.0).round() / 65536.0;
            if let Some(map) = self.maps.get(i) {
                at = (follow(map, at) * 65536.0).round() / 65536.0;
            }
            out.push((at.clamp(-1.0, 1.0) * 16384.0 + 0.5).floor() / 16384.0);
        }
        out
    }

    /// The values of a place where the named axes are moved and the others stay at their usual value.
    pub fn values(&self, place: &[(&str, f64)]) -> Result<Vec<f64>> {
        let mut out: Vec<f64> = self.axes.iter().map(|axis| axis.usual).collect();
        for &(tag, value) in place {
            let Some(i) = self.axes.iter().position(|axis| axis.tag == tag) else {
                let tags: Vec<&str> = self.axes.iter().map(|axis| axis.tag.as_str()).collect();
                return error(if tags.is_empty() {
                    format!("the font has no axes, so none named '{tag}'")
                } else {
                    format!("the font has no axis '{tag}'; its axes are {}", tags.join(", "))
                });
            };
            let axis = &self.axes[i];
            if !(value >= axis.least && value <= axis.most) {
                return Err(Error::refused(format!(
                    "the axis '{tag}' goes from {} to {}, not {value}",
                    axis.least, axis.most
                )));
            }
            out[i] = value;
        }
        Ok(out)
    }
}

/// The value of a line of points, continued at its ends with a slope of 1.
fn follow(map: &[(f64, f64)], at: f64) -> f64 {
    let (Some(&first), Some(&last)) = (map.first(), map.last()) else { return at };
    if at <= first.0 {
        return at - first.0 + first.1;
    }
    for pair in map.windows(2) {
        let ((a, x), (b, y)) = (pair[0], pair[1]);
        if at <= b {
            return if b > a { x + (y - x) * (at - a) / (b - a) } else { y };
        }
    }
    at - last.0 + last.1
}

fn maps(avar: Bytes<'_>, axes: usize) -> Result<Vec<Vec<(f64, f64)>>> {
    if avar.u16(0)? != 1 {
        let text = "the font's table 'avar' has a version that is not read yet";
        return Err(Error { fault: num::Fault::Missing, text: text.to_string(), case: None });
    }
    if usize::from(avar.u16(6)?) != axes {
        return Err(avar.wrong("has another number of axes"));
    }
    let mut at = 8;
    let mut out = Vec::with_capacity(axes);
    for _ in 0..axes {
        let count = usize::from(avar.u16(at)?);
        at += 2;
        let mut map: Vec<(f64, f64)> = Vec::new();
        for _ in 0..count {
            let pair = (super::store::fixed14(avar, at)?, super::store::fixed14(avar, at + 2)?);
            if map.last().is_some_and(|last| pair.0 < last.0 || pair.1 < last.1) {
                return Err(avar.wrong("has a map that goes backwards"));
            }
            map.push(pair);
            at += 4;
        }
        out.push(map);
    }
    Ok(out)
}
