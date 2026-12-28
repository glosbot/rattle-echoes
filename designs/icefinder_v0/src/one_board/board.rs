// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The board: shaped like a D, in the half of the pendant that the drawer leaves free.

use super::catalogue::controller;
use crate::base::Base;
use crate::flat::{DRAWER, Ray, Span, Xy, arc, polar, turn_of, without_repeats};
use cad::{Result, Stop};
use num::functions::asin;

/// Thickness of the board [D]. The switch of the MODE button wants 1.6.
pub const THICKNESS: f64 = 1.6;
/// Air between the board and what it passes [D].
pub const AIR: f64 = 0.3;
/// The direction of the USB socket.
pub const USB_DEGREES: f64 = 150.0;

/// The board without its parts.
#[derive(Clone, Debug)]
pub struct Board {
    /// Its edge.
    pub outline: Vec<Xy>,
    /// Its lower and upper face.
    pub z: Span,
    /// The radius of its round edge.
    pub radius: f64,
    /// Its straight edge along the drawer, as a distance across the drawer.
    pub chord: f64,
    /// The notch for the antenna of the controller: along the drawer and across.
    pub notch: [Span; 2],
    /// Where it ends at the USB socket: the socket is flush with it.
    pub usb_edge: f64,
}

/// The tongue of the board under the contacts of the MODE switch [D].
pub mod tongue {
    /// Half its width.
    pub const HALF: f64 = 3.45;
    /// Where it ends, inside the pocket of the shell.
    pub const END: f64 = 34.0;
}

impl Board {
    /// Finds its edge. `air` is how far it stays away from the bore.
    pub fn plan(base: &Base, air: f64) -> Result<Board> {
        /// Beside the antenna, and at its end toward the pads [D].
        const BESIDE_ANTENNA: Xy = [0.5, 0.25];
        let top = base.number("z_stack.z_board_top_datum")?;
        let chord = base.at("drawer.cavity")?.number("t.1")? + AIR;
        let half = controller::WIDTH / 2.0 + BESIDE_ANTENNA[0];
        let board = Board {
            outline: Vec::new(),
            z: [top - THICKNESS, top],
            radius: base.bore - air,
            chord,
            notch: [[-half, half], [chord, chord + controller::ANTENNA + BESIDE_ANTENNA[1]]],
            usb_edge: base.number("usb.nose_R")?,
        };
        Ok(Board { outline: board.edge(base)?, ..board })
    }

    /// Goes once around the board, against the clock.
    fn edge(&self, base: &Base) -> Result<Vec<Xy>> {
        let [before_socket, after_socket] = side_posts(base)?;
        let lobe = base.at("sleeve.lobes")?;
        let mut walk = Walk { edge: self.along_drawer(base)?, radius: self.radius, degrees: 0.0 };

        // From the last hook of the drawer to the socket, around a post of the Lid.
        let corner = walk.edge.last().copied().unwrap_or_default();
        walk.degrees = DRAWER_DEGREES + asin(DRAWER.read(corner)[1] / self.radius).to_degrees();
        walk.rim_to(walk.beside(before_socket.degrees, -before_socket.radius));
        walk.around(before_socket, before_socket.radius);
        let usb = base.at("lid.usb_tongue")?.number("upper_s")? + AIR;
        walk.rim_on_to(walk.beside(USB_DEGREES, -usb));
        walk.straight(USB_DEGREES, self.usb_edge, usb);

        // From the socket to the MODE button, around the next post.
        walk.rim_to(walk.beside(after_socket.degrees, -after_socket.radius));
        walk.around(after_socket, after_socket.radius);
        walk.rim_on_to(walk.beside(base.mode_degrees, -tongue::HALF));
        walk.straight(base.mode_degrees, tongue::END, tongue::HALF);

        // From there to the drawer, around a lobe of the sleeve that stands on no post.
        let lobe = Notch { degrees: LONE_LOBE, away: lobe.number("R")?, radius: lobe.number("r")? + AIR };
        walk.rim_on_to(walk.beside(lobe.degrees, -lobe.radius));
        let hook = base.at("drawer.hook_T+")?;
        let (end, beside) = (hook.number("d.1")? + AIR, hook.number("t.1")? + AIR);
        walk.around_until(lobe, beside)?;
        walk.edge.push(DRAWER.place(end, beside));
        Ok(without_repeats(&walk.edge, 1e-6))
    }

    /// The straight edge, with the notches for the antenna and for two hooks of the drawer.
    fn along_drawer(&self, base: &Base) -> Result<Vec<Xy>> {
        let hook = |name: &str| base.at(name);
        let end = hook("drawer.hook_T+")?.number("d.1")? + AIR;
        let front = hook("drawer.hook_X_f")?;
        let (front_end, front_beside) = (front.number("d.1")? + AIR, front.number("t.1")? + AIR);
        let mouth = hook("drawer.hook_M+")?;
        let (mouth_from, mouth_beside) = (mouth.number("d.0")? - AIR, mouth.number("t.1")? + AIR);
        let [[from, to], [chord, deep]] = self.notch;
        // Between the antenna and the hook next to it, less than 2 mm would be left. So both have one notch.
        let corners = [
            [end, chord],
            [from, chord],
            [from, deep],
            [to, deep],
            [to, front_beside],
            [front_end, front_beside],
            [front_end, chord],
            [mouth_from, chord],
            [mouth_from, mouth_beside],
        ];
        Ok(corners.into_iter().map(|[d, t]| DRAWER.place(d, t)).collect())
    }
}

/// The direction of the drawer as an angle.
const DRAWER_DEGREES: f64 = 60.0;
/// The lobe of the sleeve that has no post under it.
const LONE_LOBE: f64 = 212.0;

/// A round notch in the rim, open to the outside.
#[derive(Clone, Copy, Debug)]
struct Notch {
    degrees: f64,
    /// How far its middle is from the axis.
    away: f64,
    radius: f64,
}

/// The two posts of the Lid that stand at the rim of the board, with air around them.
fn side_posts(base: &Base) -> Result<[Notch; 2]> {
    match base.sleeve_posts()?.as_slice() {
        [_, first, second, ..] => {
            Ok([first, second].map(|post| Notch { degrees: post.degrees, away: post.away, radius: post.radius + AIR }))
        }
        _ => Err(Stop::new("IndexError", "list index out of range")),
    }
}

/// A walk around the board, mostly along its round edge.
struct Walk {
    edge: Vec<Xy>,
    /// Of the round edge.
    radius: f64,
    /// How far it has come there.
    degrees: f64,
}

impl Walk {
    /// Where on the round edge a point lies that is so far to the left of a ray.
    fn beside(&self, degrees: f64, s: f64) -> f64 {
        degrees + asin(s / self.radius).to_degrees()
    }

    /// Along the round edge.
    fn rim_to(&mut self, degrees: f64) {
        self.edge.extend(arc([0.0, 0.0], self.radius, [self.degrees, degrees], 1.0));
        self.degrees = degrees;
    }

    /// The same without the first point. In the original this is so after everything that interrupts the round edge: it
    /// cuts the corner there, by up to 1° of the edge.
    fn rim_on_to(&mut self, degrees: f64) {
        self.edge.extend(arc([0.0, 0.0], self.radius, [self.degrees, degrees], 1.0).split_off(1));
        self.degrees = degrees;
    }

    /// A straight piece across a ray.
    fn straight(&mut self, degrees: f64, r: f64, half: f64) {
        let ray = Ray::at(degrees);
        self.edge.extend([ray.place(r, -half), ray.place(r, half)]);
        self.degrees = self.beside(degrees, half);
    }

    /// Around the inner side of a notch, with the clock.
    fn around(&mut self, notch: Notch, half: f64) {
        let Notch { degrees, away, radius } = notch;
        let centre = polar(away, degrees);
        let ray = Ray::at(degrees);
        self.edge.extend(with_the_clock(centre, radius, [ray.place(away, -half), ray.place(away, half)], 2.0));
        self.degrees = self.beside(degrees, half);
    }

    /// Around the inner side of a notch, up to a line along the drawer.
    fn around_until(&mut self, notch: Notch, line: f64) -> Result<()> {
        let Notch { degrees, away, radius } = notch;
        let centre = polar(away, degrees);
        let [d, t] = DRAWER.read(centre);
        let up = line - t;
        if up.abs() > radius {
            return Err(Stop::value("max() arg is an empty sequence"));
        }
        let meets = DRAWER.place(d + (radius * radius - up * up).sqrt(), line);
        let from = Ray::at(degrees).place(away, -radius);
        self.edge.extend(with_the_clock(centre, radius, [from, meets], 4.0));
        Ok(())
    }
}

fn with_the_clock(centre: Xy, radius: f64, ends: [Xy; 2], step: f64) -> Vec<Xy> {
    let [from, to] = ends.map(|end| turn_of([end[0] - centre[0], end[1] - centre[1]]));
    arc(centre, radius, [from, if to > from { to - 360.0 } else { to }], step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clearance::{is_simple, margin};
    use crate::flat::{area, distance, radius_of};

    #[test]
    fn a_walk_goes_around_a_notch_on_its_inner_side() {
        let notch = Notch { degrees: 90.0, away: 10.0, radius: 2.0 };
        let mut walk = Walk { edge: Vec::new(), radius: 11.0, degrees: 0.0 };
        walk.rim_to(walk.beside(90.0, -2.0));
        walk.around(notch, 2.0);
        walk.rim_on_to(180.0);
        assert!(walk.edge.iter().any(|point| distance(*point, [0.0, 8.0]) < 1e-9), "its deepest point");
        assert!(walk.edge.iter().all(|point| radius_of(*point) < 11.0 + 1e-9));
        walk.edge.push([0.0, 0.0]);
        assert!(is_simple(&walk.edge));
        let whole = std::f64::consts::PI * 121.0 / 2.0;
        assert!(area(&walk.edge) < whole - 4.0 && area(&walk.edge) > whole - 14.0, "{}", area(&walk.edge));
        assert!(margin(&[[1.0, 1.0], [2.0, 1.0], [1.0, 2.0]], &walk.edge) > 0.9);
    }
}
