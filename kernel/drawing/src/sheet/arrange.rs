// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A front view with its projected views in first or third angle, at one scale, placed automatically.

use super::builder::Sheet;
use super::free::free_place;
use super::number;
use super::rect::Rect;
use super::scale::{STANDARD, scale_text};
use super::sign::Angle;
use super::view::{PartView, Placed};
use num::{Error, Result, Vec2};

/// The side from which a projected view looks at the part, seen from the front view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// From above, [`View::top`](crate::View::top).
    Top,
    /// From below, [`View::bottom`](crate::View::bottom).
    Bottom,
    /// From the left, [`View::left`](crate::View::left).
    Left,
    /// From the right, [`View::right`](crate::View::right).
    Right,
    /// From behind, [`View::back`](crate::View::back). It stands at the right end of the row.
    Back,
}

impl Side {
    /// Its name in messages.
    pub fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
            Side::Left => "left",
            Side::Right => "right",
            Side::Back => "back",
        }
    }
}

/// What [`Sheet::arranged`] is to place. All views look at the part with the same origin, as the views of
/// [`View`](crate::View) do: that is what lines them up.
#[derive(Clone, Debug)]
pub struct Arranged {
    /// The base view.
    pub front: PartView,
    /// The projected views, each side once at most.
    pub views: Vec<(Side, PartView)>,
    /// A view in space, put in a free corner at the same scale.
    pub isometric: Option<PartView>,
    /// First or third angle.
    pub angle: Angle,
    /// The scale; `None`: the largest of ISO 5455 at which all fits.
    pub scale: Option<f64>,
    /// The room between two views, in millimetres.
    pub gap: f64,
}

impl Arranged {
    /// A front view alone in first angle, with 15 mm between views.
    pub fn new(front: PartView) -> Arranged {
        Arranged { front, views: Vec::new(), isometric: None, angle: Angle::First, scale: None, gap: 15.0 }
    }

    /// The same with another projected view.
    pub fn with(mut self, side: Side, view: PartView) -> Arranged {
        self.views.push((side, view));
        self
    }
}

/// Where the views of [`Sheet::arranged`] are.
#[derive(Clone, Debug)]
pub struct Arrangement {
    /// The one scale of all views.
    pub scale: f64,
    /// The base view.
    pub front: Placed,
    /// The projected views in the order in which they were given.
    pub views: Vec<(Side, Placed)>,
    /// The view in space.
    pub isometric: Option<Placed>,
}

impl Arrangement {
    /// The view of a side.
    pub fn view(&self, side: Side) -> Option<&Placed> {
        self.views.iter().find(|(s, _)| *s == side).map(|(_, p)| p)
    }
}

/// Where the point (0, 0) of each view is, relative to that of the front view, and the box of each view there.
struct Group {
    origins: Vec<Vec2>,
    boxes: Vec<Rect>,
}

impl Sheet {
    /// Places a front view and its projected views: each on its side after the projection method, lined up with the
    /// front view, with even gaps, and the view in space in a free corner; the whole group in the free room of the
    /// sheet, as near to its middle as possible. Refused, naming what does not fit, when no scale of ISO 5455 (or not
    /// the given one) makes it fit; then nothing is put on the sheet.
    pub fn arranged(&mut self, request: &Arranged) -> Result<Arrangement> {
        check(request)?;
        let asked = request.scale.map(|s| [s]);
        let scales: &[f64] = match &asked {
            Some(one) => one,
            None => &STANDARD,
        };
        for &scale in scales {
            for group in groups(request, scale)? {
                if let Some(by) = free_place(&group.boxes, self.space, &self.taken) {
                    return self.put(request, scale, &group, by);
                }
            }
        }
        let scale = scales.last().copied().unwrap_or(1.0);
        Err(self.why(request, scale)?)
    }

    fn put(&mut self, request: &Arranged, scale: f64, group: &Group, by: Vec2) -> Result<Arrangement> {
        let mut placed = Vec::new();
        let mut inks = Vec::new();
        for (view, origin) in all(request).zip(&group.origins) {
            let at = view.placed(scale, *origin + by)?;
            inks.push(view.ink_on_paper(&at)?);
            placed.push(at);
        }
        inks.into_iter().for_each(|ink| self.ink.add(ink));
        self.taken.extend(group.boxes.iter().map(|b| b.moved(by)));
        self.scale.get_or_insert(scale);
        let mut placed = placed.into_iter();
        let front = placed.next().ok_or_else(|| Error::broken("no front view was placed"))?;
        let views = request.views.iter().map(|(side, _)| *side).zip(placed.by_ref()).collect();
        Ok(Arrangement { scale, front, views, isometric: placed.next() })
    }

    /// Says what keeps the views from fitting at the smallest scale that was tried.
    fn why(&self, request: &Arranged, scale: f64) -> Result<Error> {
        let inner = self.space.grown(-super::free::CLEAR);
        let text = scale_text(scale)?;
        for (i, view) in all(request).enumerate() {
            let area = view.area(scale)?;
            if area.width() > inner.width() || area.height() > inner.height() {
                let name = match i.checked_sub(1) {
                    None => "front".to_string(),
                    Some(i) => request.views.get(i).map_or("isometric".to_string(), |v| v.0.name().to_string()),
                };
                return Ok(Error::refused(format!(
                    "the {name} view is {} × {} mm at {text}, more than the drawing space of {} × {} mm",
                    number(area.width()),
                    number(area.height()),
                    number(inner.width()),
                    number(inner.height())
                )));
            }
        }
        let group = groups(request, scale)?.into_iter().next();
        let group = group.ok_or_else(|| Error::broken("views without an arrangement"))?;
        let all = group.boxes.iter().skip(1).fold(group.boxes[0], |a, b| a.join(b));
        Ok(Error::refused(format!(
            "the views together are {} × {} mm at {text} and don't fit between the frame, the title block and what is \
             on the sheet",
            number(all.width()),
            number(all.height())
        )))
    }
}

/// The front view, the projected ones and the one in space, in this order.
fn all(request: &Arranged) -> impl Iterator<Item = &PartView> {
    std::iter::once(&request.front).chain(request.views.iter().map(|v| &v.1)).chain(&request.isometric)
}

fn check(request: &Arranged) -> Result<()> {
    if !(request.gap >= 0.0 && request.gap.is_finite()) {
        return Err(Error::argument("the gap between views is 0 or more"));
    }
    for (i, (side, view)) in request.views.iter().enumerate() {
        if request.views[..i].iter().any(|v| v.0 == *side) {
            return Err(Error::argument(format!("the {} view is given twice", side.name())));
        }
        // Views from one origin share the extent along the direction in which they are lined up
        let (a, b) = match side {
            Side::Top | Side::Bottom => {
                ([request.front.bounds.low.x, request.front.bounds.high.x], [view.bounds.low.x, view.bounds.high.x])
            }
            _ => ([request.front.bounds.low.y, request.front.bounds.high.y], [view.bounds.low.y, view.bounds.high.y]),
        };
        if a[0] > b[1] + 1e-6 || b[0] > a[1] + 1e-6 {
            return Err(Error::argument(format!(
                "the {} view does not line up with the front view: they are not from one origin",
                side.name()
            )));
        }
    }
    Ok(())
}

/// The places of the views among each other at a scale: one group for each corner that the view in space may take, the
/// smallest first; one alone without it.
fn groups(request: &Arranged, scale: f64) -> Result<Vec<Group>> {
    let gap = request.gap;
    let front = request.front.area(scale)?;
    let mut origins = vec![Vec2::ZERO; 1 + request.views.len()];
    let mut boxes = vec![front; origins.len()];
    // Which side of the paper a view takes: above, below, left or right
    let place = |side: Side| match (side, request.angle) {
        (Side::Top, Angle::Third) | (Side::Bottom, Angle::First) => 0,
        (Side::Top, Angle::First) | (Side::Bottom, Angle::Third) => 1,
        (Side::Left, Angle::Third) | (Side::Right, Angle::First) => 2,
        _ => 3,
    };
    let mut column = front;
    for (i, (side, view)) in request.views.iter().enumerate() {
        let area = view.area(scale)?;
        let y = match place(*side) {
            0 => front.high.y + gap - area.low.y,
            1 => front.low.y - gap - area.high.y,
            _ => continue,
        };
        origins[i + 1] = Vec2::new(0.0, y);
        boxes[i + 1] = area.moved(origins[i + 1]);
        column = column.join(&boxes[i + 1]);
    }
    let (mut left, mut right) = (column.low.x, column.high.x);
    // The view from behind comes last in the row
    let mut row: Vec<(usize, &(Side, PartView))> = request.views.iter().enumerate().collect();
    row.sort_by_key(|(_, v)| v.0 == Side::Back);
    for (i, (side, view)) in row {
        let area = view.area(scale)?;
        let x = match place(*side) {
            2 => left - gap - area.high.x,
            3 => right + gap - area.low.x,
            _ => continue,
        };
        origins[i + 1] = Vec2::new(x, 0.0);
        boxes[i + 1] = area.moved(origins[i + 1]);
        left = left.min(boxes[i + 1].low.x);
        right = right.max(boxes[i + 1].high.x);
    }
    let Some(view) = &request.isometric else {
        return Ok(vec![Group { origins, boxes }]);
    };
    let area = view.area(scale)?;
    let row_boxes = request.views.iter().zip(&boxes[1..]).filter(|(v, _)| place(v.0) > 1).map(|p| *p.1);
    let row = row_boxes.fold(front, |a, b| a.join(&b));
    let (above, below) = (row.high.y + gap - area.low.y, row.low.y - gap - area.high.y);
    let (after, before) = (column.high.x + gap - area.low.x, column.low.x - gap - area.high.x);
    // Right above first, as is usual
    let corners = [(after, above), (before, above), (after, below), (before, below)];
    let mut found: Vec<(f64, Group)> = Vec::new();
    for (x, y) in corners {
        let at = Vec2::new(x, y);
        let moved = area.moved(at);
        if boxes.iter().any(|b| b.overlaps(&moved)) {
            continue;
        }
        let (mut origins, mut boxes) = (origins.clone(), boxes.clone());
        origins.push(at);
        boxes.push(moved);
        let whole = boxes.iter().skip(1).fold(boxes[0], |a, b| a.join(b));
        found.push((whole.width() * whole.height(), Group { origins, boxes }));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(found.into_iter().map(|f| f.1).collect())
}
