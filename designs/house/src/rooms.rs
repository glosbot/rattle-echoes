// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Floors, the chimney, and the furniture of the rooms.

use crate::kit::{Axis, Chance, House, Side, Stage, Tag, raise, straight, tag, without};
use crate::kitchen::hanging_lamp;
use crate::looks::Look;
use crate::plan::{BOARD, CHIMNEY, EAVE, Floor, PITCH, ROOMS};
use crate::skin::{layers, wall_of_stones};
use echoes_kernel::{Result, Vec3, cut};

/// The top of the floors.
const FLOOR: f64 = 12.0;
/// The top of the chimney without its cap.
const CHIMNEY_TOP: f64 = 6_250.0;

/// Boards and tiles in all rooms.
pub fn floors(house: &mut House) -> Result<()> {
    for room in ROOMS {
        for (i, [west, south, east, north]) in room.parts.iter().copied().enumerate() {
            // A second part of a room goes on where the floor of the first one ends
            let south = if i > 0 { south - BOARD } else { south + BOARD };
            let area = [west + BOARD, south, east - BOARD, north - BOARD];
            match room.floor {
                Floor::Oak => pieces(house, area, (140.0, 1_800.0), 0.6, ("Floor board", Look::Oak))?,
                Floor::Tile(true) => pieces(house, area, (600.0, 600.0), 2.0, ("Floor tile", Look::Slate))?,
                Floor::Tile(false) => pieces(house, area, (300.0, 600.0), 2.0, ("Floor tile", Look::Tile))?,
            }
        }
    }
    Ok(())
}

/// Pieces of one size in rows along x, every row moved, with gaps between them.
fn pieces(
    house: &mut House,
    [west, south, east, north]: [f64; 4],
    (wide, long): (f64, f64),
    gap: f64,
    (name, look): (&'static str, Look),
) -> Result<()> {
    let chimney = ((CHIMNEY[0], CHIMNEY[1]), (CHIMNEY[2], CHIMNEY[3]));
    for row in 0..((north - south) / wide).ceil() as u32 {
        let y = south + wide * f64::from(row);
        let mut x = west - long * [0.0, 0.5, 0.25, 0.75][row as usize % 4];
        while x < east {
            let (a, b) = (x.max(west), (x + long).min(east));
            let (c, d) = (y, (y + wide).min(north));
            x += long;
            if b - a < 30.0 || d - c < 10.0 {
                continue;
            }
            let outline = [(a, c), (b - gap, c), (b - gap, d - gap), (a, d - gap)];
            for piece in without(&outline, chimney) {
                house.prism(tag(name, look, Stage::Floor, 0), Axis::Z, &piece, 0.0, FLOOR)?;
            }
        }
    }
    Ok(())
}

/// The chimney from the slab to above the roof, with its fire and its stones.
pub fn chimney(house: &mut House) -> Result<()> {
    let [west, south, east, north] = CHIMNEY;
    let of = |name, look| tag(name, look, Stage::Fixtures, 5);
    let middle = Vec3::new((west + east) / 2.0, (south + north) / 2.0, CHIMNEY_TOP / 2.0);
    let (fire, sill, lintel) = ((south + 100.0, north - 100.0), 330.0, 960.0);
    house.made(of("Chimney", Look::Concrete), "chimney", middle, |shapes| {
        let half = ((east - west) / 2.0, (north - south) / 2.0, CHIMNEY_TOP / 2.0);
        let block = |x: (f64, f64), y: f64| straight(&[(x.0, -y), (x.1, -y), (x.1, y), (x.0, y)]);
        let whole = raise(shapes, &[block((-half.0, half.0), half.1)?], -half.2, half.2)?;
        let hollow = [block((-half.0 - 10.0, half.0 - 200.0), half.1 - 100.0)?];
        let hollow = raise(shapes, &hollow, sill - half.2, lintel - half.2)?;
        let flue = raise(shapes, &[block((-120.0, 120.0), 150.0)?], lintel - half.2 - 1.0, half.2 + 10.0)?;
        cut(shapes, &whole, &[&hollow, &flue])
    })?;
    for (i, (x, z, r)) in
        [(8_990.0, 385.0, 52.0), (9_110.0, 380.0, 48.0), (9_050.0, 472.0, 45.0)].into_iter().enumerate()
    {
        let look = if i == 2 { Look::Bark } else { Look::Ember };
        let at = |y: f64| Vec3::new(x, y, z);
        house.rod(of("Log", look), at(fire.0 + 110.0), at(fire.1 - 110.0), (r, r))?;
    }
    // The face in the great room, seen from the west
    let face = Side { at: (west, south), along: (0.0, 1.0), out: (-1.0, 0.0) };
    let wide = north - south;
    let any = |_: f64, _: f64| true;
    wall_of_stones(house, &face, (0.0, wide), (FLOOR, sill), 0.0, any, &[])?;
    wall_of_stones(house, &face, (0.0, 100.0), (sill, lintel), 0.0, any, &[])?;
    wall_of_stones(house, &face, (wide - 100.0, wide), (sill, lintel), 0.0, any, &[])?;
    wall_of_stones(house, &face, (0.0, wide), (lintel, 2_870.0), 0.0, any, &[])?;
    let area = |u: (f64, f64), n: (f64, f64)| face.area(u, n);
    house.over(of("Hearth", Look::Slate), area((-150.0, wide + 150.0), (64.0, 420.0)), FLOOR, 90.0)?;
    house.over(of("Mantel", Look::Walnut), area((-120.0, wide + 120.0), (64.0, 260.0)), 1_180.0, 1_270.0)?;
    house.over(of("Television", Look::Black), area((-140.0, wide + 140.0), (66.0, 100.0)), 1_420.0, 2_090.0)?;

    // Above the roof there are stones on all four sides
    let around = [(west, south), (east, south), (east, north), (west, north)];
    for (i, layer) in layers(&around, (0.0, 62.0)).into_iter().enumerate() {
        let (side, way) = (layer.side, layer.side.along.1);
        let roof = |y: f64| EAVE + PITCH * y + 46.0;
        let low = match i {
            0 => roof(south),
            2 => roof(north + 62.0),
            _ => roof(south - 62.0),
        };
        let cuts = [(-PITCH * way, 1.0, -roof(side.at.1))];
        let cuts = if way == 0.0 { &[][..] } else { &cuts[..] };
        wall_of_stones(house, &side, layer.along, (low, CHIMNEY_TOP), 0.0, any, cuts)?;
    }
    let of = |name, look| tag(name, look, Stage::Stones, 6);
    let (low, high) = ((west - 110.0, south - 110.0), (east + 110.0, north + 110.0));
    let middle = Vec3::new((west + east) / 2.0, (south + north) / 2.0, CHIMNEY_TOP + 45.0);
    house.made(of("Chimney cap", Look::Cap), "chimney cap", middle, |shapes| {
        let half = ((high.0 - low.0) / 2.0, (high.1 - low.1) / 2.0);
        let outer = straight(&[(-half.0, -half.1), (half.0, -half.1), (half.0, half.1), (-half.0, half.1)])?;
        let hole = straight(&[(-120.0, -150.0), (-120.0, 150.0), (120.0, 150.0), (120.0, -150.0)])?;
        raise(shapes, &[outer, hole], -45.0, 45.0)
    })?;
    for y in [-1.0, 1.0] {
        for x in [-1.0, 1.0] {
            let foot = middle + Vec3::new(x * 200.0, y * 260.0, 45.0);
            house.rod(of("Rain cap post", Look::Black), foot, foot + Vec3::Z * 180.0, (10.0, 10.0))?;
        }
    }
    let low = (middle.x - 260.0, middle.y - 330.0, CHIMNEY_TOP + 270.0);
    house.block(of("Rain cap", Look::Black), low, (middle.x + 260.0, middle.y + 330.0, low.2 + 12.0))
}

/// The furniture. Every piece of it has a group of its own.
pub fn furniture(house: &mut House) -> Result<()> {
    great_room(house)?;
    primary(house)?;
    second(house)?;
    closets(house)
}

/// Gives names and looks to the parts of one piece of furniture.
fn piece(group: u32) -> impl Fn(&'static str, Look) -> Tag {
    move |name, look| tag(name, look, Stage::Furniture, group)
}

/// Four legs under a rectangle.
fn legs(house: &mut House, of: Tag, (low, high): crate::kit::Plan, (foot, top): (f64, f64), wide: f64) -> Result<()> {
    for x in [low.0, high.0 - wide] {
        for y in [low.1, high.1 - wide] {
            house.block(of, (x, y, foot), (x + wide, y + wide, top))?;
        }
    }
    Ok(())
}

/// A chair by the middle of its seat. The side runs along its back; `out` is where one looks.
fn chair(house: &mut House, group: u32, side: &Side) -> Result<()> {
    let of = piece(group);
    let area = |u: (f64, f64), n: (f64, f64)| side.area(u, n);
    legs(house, of("Chair leg", Look::Walnut), area((-215.0, 215.0), (-215.0, 215.0)), (FLOOR, 430.0), 32.0)?;
    house.over(of("Chair seat", Look::Walnut), area((-225.0, 225.0), (-225.0, 225.0)), 430.0, 452.0)?;
    let (low, high) = area((-212.0, 212.0), (-195.0, 215.0));
    house.soft(of("Chair cushion", Look::Linen), (low.0, low.1, 452.0), (high.0, high.1, 490.0), 12.0)?;
    for u in [-215.0, 189.0] {
        house.over(of("Chair back", Look::Walnut), area((u, u + 26.0), (-225.0, -199.0)), 452.0, 880.0)?;
    }
    house.over(of("Chair back", Look::Walnut), area((-189.0, 189.0), (-222.0, -202.0)), 660.0, 860.0)
}

/// A sofa or an armchair, by the middle of its back edge on the floor.
fn sofa(house: &mut House, group: u32, side: &Side, (wide, deep): (f64, f64), seats: u32, look: Look) -> Result<()> {
    let of = piece(group);
    let half = wide / 2.0;
    let mut soft = |name, u: (f64, f64), n: (f64, f64), z: (f64, f64), radius| {
        let (low, high) = side.area(u, n);
        house.soft(of(name, look), (low.0, low.1, z.0), (high.0, high.1, z.1), radius)
    };
    soft("Sofa base", (-half + 161.0, half - 161.0), (0.0, deep), (90.0, 260.0), 15.0)?;
    soft("Sofa arm", (-half, -half + 160.0), (0.0, deep), (90.0, 600.0), 35.0)?;
    soft("Sofa arm", (half - 160.0, half), (0.0, deep), (90.0, 600.0), 35.0)?;
    let step = (wide - 322.0) / f64::from(seats);
    for i in 0..seats {
        let u = (-half + 161.0 + step * f64::from(i), -half + 161.0 + step * f64::from(i + 1));
        soft("Sofa cushion", (u.0 + 2.0, u.1 - 2.0), (232.0, deep + 12.0), (261.0, 440.0), 40.0)?;
        soft("Sofa cushion", (u.0 + 2.0, u.1 - 2.0), (4.0, 230.0), (261.0, 830.0), 50.0)?;
    }
    let feet = side.area((-half + 30.0, half - 30.0), (30.0, deep - 30.0));
    legs(house, of("Sofa foot", Look::Walnut), feet, (20.0, 90.0), 45.0)
}

/// A lamp that stands on something.
fn table_lamp(house: &mut House, group: u32, (x, y, z): (f64, f64, f64)) -> Result<()> {
    let of = piece(group);
    let at = |up: f64| Vec3::new(x, y, z + up);
    house.rod(of("Lamp foot", Look::Brass), at(0.0), at(16.0), (75.0, 70.0))?;
    house.rod(of("Lamp stem", Look::Brass), at(16.0), at(260.0), (9.0, 9.0))?;
    house.rod(of("Lamp", Look::Lamp), at(260.0), at(470.0), (150.0, 110.0))
}

/// A bed with its head at the beginning of the side.
fn bed(house: &mut House, group: u32, side: &Side, (wide, long): (f64, f64), head: f64, blanket: Look) -> Result<()> {
    let of = piece(group);
    let half = wide / 2.0;
    let mut soft = |name, look, u: (f64, f64), n: (f64, f64), z: (f64, f64), radius| {
        let (low, high) = side.area(u, n);
        house.soft(of(name, look), (low.0, low.1, z.0), (high.0, high.1, z.1), radius)
    };
    soft("Headboard", Look::Sofa, (-half - 60.0, half + 60.0), (0.0, 80.0), (FLOOR, head), 20.0)?;
    soft("Mattress", Look::Linen, (-half + 15.0, half - 15.0), (90.0, long - 15.0), (300.0, 520.0), 45.0)?;
    for u in [-1.0, 1.0] {
        let middle = u * half / 2.0;
        soft("Pillow", Look::Linen, (middle - 330.0, middle + 330.0), (120.0, 500.0), (521.0, 640.0), 50.0)?;
    }
    soft("Blanket", blanket, (-half + 5.0, half - 5.0), (640.0, long - 30.0), (521.0, 575.0), 24.0)?;
    soft("Folded blanket", Look::Navy, (-half + 1.0, half - 1.0), (long - 700.0, long - 200.0), (576.0, 606.0), 14.0)?;
    let frame = side.area((-half, half), (81.0, long));
    house.over(of("Bed frame", Look::Walnut), frame, 130.0, 299.0)?;
    let feet = side.area((-half + 60.0, half - 60.0), (150.0, long - 60.0));
    legs(house, of("Bed foot", Look::Walnut), feet, (FLOOR, 130.0), 60.0)
}

/// A chest with drawers at a wall.
fn chest(
    house: &mut House,
    group: u32,
    side: &Side,
    (u, deep): ((f64, f64), f64),
    (low, high): (f64, f64),
    (columns, rows): (u32, u32),
) -> Result<()> {
    let of = piece(group);
    house.over(of("Chest", Look::Walnut), side.area(u, (0.0, deep - 20.0)), low, high)?;
    let feet = side.area((u.0 + 20.0, u.1 - 20.0), (18.0, deep - 40.0));
    legs(house, of("Chest foot", Look::Black), feet, (FLOOR, low), 35.0)?;
    let (wide, tall) = ((u.1 - u.0) / f64::from(columns), (high - low) / f64::from(rows));
    for i in 0..columns {
        for j in 0..rows {
            let (a, z) = (u.0 + wide * f64::from(i), low + tall * f64::from(j));
            let front = side.area((a + 6.0, a + wide - 6.0), (deep - 20.0, deep));
            house.over(of("Drawer", Look::Walnut), front, z + 6.0, z + tall - 6.0)?;
            let middle = a + wide / 2.0;
            let knob = side.area((middle - 50.0, middle + 50.0), (deep, deep + 18.0));
            house.over(of("Handle", Look::Brass), knob, z + tall / 2.0 - 6.0, z + tall / 2.0 + 6.0)?;
        }
    }
    Ok(())
}

/// A picture on a wall.
fn picture(
    house: &mut House,
    group: u32,
    side: &Side,
    (from, to): (f64, f64),
    (low, high): (f64, f64),
    look: Look,
) -> Result<()> {
    let of = piece(group);
    house.over(of("Picture", look), side.area((from + 25.0, to - 25.0), (2.0, 14.0)), low + 25.0, high - 25.0)?;
    let frame = of("Picture frame", Look::Black);
    let reach = (2.0, 26.0);
    house.over(frame, side.area((from, from + 25.0), reach), low, high)?;
    house.over(frame, side.area((to - 25.0, to), reach), low, high)?;
    house.over(frame, side.area((from + 25.0, to - 25.0), reach), low, low + 25.0)?;
    house.over(frame, side.area((from + 25.0, to - 25.0), reach), high - 25.0, high)
}

fn great_room(house: &mut House) -> Result<()> {
    let east = |at: (f64, f64)| Side { at, along: (0.0, 1.0), out: (1.0, 0.0) };
    let west = |at: (f64, f64)| Side { at, along: (0.0, 1.0), out: (-1.0, 0.0) };
    let south = |at: (f64, f64)| Side { at, along: (1.0, 0.0), out: (0.0, -1.0) };
    house.block(piece(10)("Rug", Look::Rug), (6_350.0, 1_000.0, FLOOR), (8_340.0, 3_400.0, FLOOR + 8.0))?;
    sofa(house, 11, &east((5_950.0, 2_200.0)), (2_300.0, 950.0), 3, Look::Sofa)?;
    sofa(house, 12, &south((7_050.0, 4_330.0)), (860.0, 820.0), 1, Look::Blanket)?;
    sofa(house, 13, &south((8_050.0, 4_330.0)), (860.0, 820.0), 1, Look::Blanket)?;
    // The low table
    let of = piece(14);
    house.block(of("Coffee table", Look::Walnut), (7_300.0, 1_600.0, 380.0), (7_900.0, 2_800.0, 415.0))?;
    legs(house, of("Table leg", Look::Black), ((7_340.0, 1_640.0), (7_860.0, 2_760.0)), (20.0, 380.0), 40.0)?;
    house.rod(
        of("Bowl", Look::Ceramic),
        Vec3::new(7_600.0, 2_050.0, 415.0),
        Vec3::new(7_600.0, 2_050.0, 480.0),
        (70.0, 140.0),
    )?;
    // A standing lamp beside the armchairs
    let of = piece(15);
    let at = |z: f64| Vec3::new(8_800.0, 3_600.0, z);
    house.rod(of("Lamp foot", Look::Black), at(FLOOR), at(FLOOR + 20.0), (150.0, 140.0))?;
    house.rod(of("Lamp stem", Look::Black), at(FLOOR + 20.0), at(1_450.0), (12.0, 12.0))?;
    house.rod(of("Lamp", Look::Lamp), at(1_450.0), at(1_760.0), (220.0, 160.0))?;
    // The table with six chairs
    let of = piece(16);
    house.block(of("Dining table", Look::Walnut), (8_100.0, 5_150.0, 712.0), (9_000.0, 7_050.0, 752.0))?;
    legs(house, of("Table leg", Look::Walnut), ((8_140.0, 5_190.0), (8_960.0, 7_010.0)), (FLOOR, 712.0), 70.0)?;
    house.rod(
        of("Bowl", Look::Brass),
        Vec3::new(8_550.0, 6_100.0, 752.0),
        Vec3::new(8_550.0, 6_100.0, 820.0),
        (80.0, 150.0),
    )?;
    for (i, y) in [5_500.0, 6_100.0, 6_700.0].into_iter().enumerate() {
        chair(house, 17 + i as u32, &east((7_960.0, y)))?;
        chair(house, 20 + i as u32, &west((9_140.0, y)))?;
    }
    for y in [5_700.0, 6_500.0] {
        hanging_lamp(house, (8_550.0, y), 1_650.0)?;
    }
    // Books on the west wall
    let wall = east((4_561.5, 420.0));
    let of = piece(23);
    let (wide, deep) = (2_200.0, 300.0);
    house.over(of("Shelf back", Look::Oak), wall.area((30.0, wide - 30.0), (0.0, 8.0)), 60.0, 2_170.0)?;
    for i in 0..4 {
        let u = (wide - 30.0) * f64::from(i) / 3.0;
        house.over(of("Shelf side", Look::Oak), wall.area((u, u + 30.0), (8.0, deep)), FLOOR, 2_200.0)?;
    }
    let books =
        [Look::Navy, Look::Blanket, Look::Linen, Look::Walnut, Look::Leaf, Look::White, Look::Sofa, Look::Black];
    let mut chance = Chance(77);
    for i in 0..3 {
        let u = (wide - 30.0) * f64::from(i) / 3.0 + 30.0;
        let end = (wide - 30.0) * f64::from(i + 1) / 3.0;
        house.over(of("Shelf base", Look::Oak), wall.area((u, end), (8.0, deep - 20.0)), FLOOR, 60.0)?;
        for j in 0..6 {
            let z = 60.0 + 422.0 * f64::from(j);
            house.over(of("Shelf", Look::Oak), wall.area((u, end), (8.0, deep)), z, z + 28.0)?;
            if j == 5 || (i + j) % 4 == 3 {
                continue;
            }
            let mut place = u + 6.0;
            let stop = end - chance.between(20.0, 260.0);
            while place < stop - 45.0 {
                let thick = (chance.between(18.0, 46.0) / 4.0).round() * 4.0;
                let tall = (chance.between(200.0, 310.0) / 10.0).round() * 10.0;
                let look = books[chance.between(0.0, 7.99) as usize];
                let book = wall.area((place, place + thick), (40.0, 220.0));
                house.over(of("Book", look), book, z + 28.0, z + 28.0 + tall)?;
                place += thick + 0.8;
            }
        }
    }
    // Between the passage and the kitchen
    picture(house, 24, &wall, (2_255.0, 2_505.0), (1_300.0, 1_900.0), Look::Navy)
}

fn primary(house: &mut House) -> Result<()> {
    let back = Side { at: (11_800.0, 7_780.0), along: (1.0, 0.0), out: (0.0, -1.0) };
    bed(house, 30, &back, (1_900.0, 2_120.0), 620.0, Look::Blanket)?;
    house.block(piece(31)("Rug", Look::Rug), (10_350.0, 4_900.0, FLOOR), (13_250.0, 5_600.0, FLOOR + 8.0))?;
    for (group, u) in [(32, -1_500.0), (33, 1_020.0)] {
        chest(house, group, &back, ((u, u + 480.0), 420.0), (140.0, 560.0), (1, 2))?;
        table_lamp(house, group, (back.at.0 + u + 240.0, back.at.1 - 210.0, 560.0))?;
    }
    let of = piece(34);
    house.soft(of("Bench", Look::Navy), (11_150.0, 5_080.0, 380.0), (12_450.0, 5_500.0, 470.0), 25.0)?;
    legs(house, of("Bench leg", Look::Black), ((11_190.0, 5_110.0), (12_410.0, 5_470.0)), (20.0, 380.0), 35.0)?;
    let west = Side { at: (9_627.0, 5_500.0), along: (0.0, 1.0), out: (1.0, 0.0) };
    chest(house, 35, &west, ((0.0, 1_600.0), 480.0), (120.0, 860.0), (3, 3))?;
    picture(house, 36, &west, (400.0, 1_200.0), (1_250.0, 2_050.0), Look::Leaf)?;
    // An armchair in the corner beside the window
    let corner = Side { at: (13_300.0, 4_050.0), along: (1.0, 0.0), out: (0.0, 1.0) };
    sofa(house, 37, &corner, (820.0, 780.0), 1, Look::Sofa)
}

fn second(house: &mut House) -> Result<()> {
    let west = Side { at: (215.0, 0.0), along: (0.0, 1.0), out: (1.0, 0.0) };
    bed(house, 40, &west, (1_450.0, 2_100.0), 700.0, Look::Navy)?;
    house.block(piece(41)("Rug", Look::Rug), (2_420.0, -1_000.0, FLOOR), (3_440.0, 1_000.0, FLOOR + 8.0))?;
    for (group, u) in [(42, -1_240.0), (43, 800.0)] {
        chest(house, group, &west, ((u, u + 440.0), 400.0), (140.0, 560.0), (1, 2))?;
        table_lamp(house, group, (415.0, u + 220.0, 560.0))?;
    }
    let of = piece(44);
    house.block(of("Desk", Look::Oak), (3_847.0, -1_150.0, 712.0), (4_447.0, 250.0, 742.0))?;
    legs(house, of("Desk leg", Look::Black), ((3_880.0, -1_120.0), (4_430.0, 220.0)), (FLOOR, 712.0), 35.0)?;
    house.block(of("Screen", Look::Black), (4_250.0, -800.0, 860.0), (4_275.0, -100.0, 1_270.0))?;
    house.block(of("Screen foot", Look::Black), (4_275.0, -500.0, 742.0), (4_300.0, -400.0, 1_050.0))?;
    house.block(of("Keyboard", Look::White), (3_950.0, -650.0, 742.0), (4_080.0, -230.0, 754.0))?;
    chair(house, 45, &Side { at: (3_700.0, -450.0), along: (0.0, 1.0), out: (1.0, 0.0) })?;
    let east = Side { at: (4_447.0, 700.0), along: (0.0, 1.0), out: (-1.0, 0.0) };
    picture(house, 46, &east, (0.0, 700.0), (1_300.0, 2_000.0), Look::Blanket)
}

/// Shelves, rods and clothes in both closets.
fn closets(house: &mut House) -> Result<()> {
    let north = Side { at: (152.5, 2_398.0), along: (1.0, 0.0), out: (0.0, -1.0) };
    clothes(house, 50, &north, (0.0, 2_735.0), 480.0, 5)?;
    let west = Side { at: (9_627.0, 180.0), along: (0.0, 1.0), out: (1.0, 0.0) };
    clothes(house, 51, &west, (0.0, 2_760.0), 520.0, 6)?;
    let east = Side { at: (11_543.0, 180.0), along: (0.0, 1.0), out: (-1.0, 0.0) };
    clothes(house, 52, &east, (0.0, 3_500.0), 520.0, 9)
}

fn clothes(house: &mut House, group: u32, side: &Side, (from, to): (f64, f64), deep: f64, seed: u64) -> Result<()> {
    let of = piece(group);
    let area = |u: (f64, f64), n: (f64, f64)| side.area(u, n);
    house.over(of("Shelf", Look::Oak), area((from, to), (0.0, deep - 60.0)), 1_800.0, 1_825.0)?;
    house.over(of("Shelf", Look::Oak), area((from, to), (0.0, deep - 160.0)), 180.0, 205.0)?;
    let count = ((to - from) / 1_300.0).ceil();
    for i in 0..=count as u32 {
        let u = from + (to - from - 25.0) * f64::from(i) / count;
        house.over(of("Shelf side", Look::Oak), area((u, u + 25.0), (0.0, deep - 160.0)), FLOOR, 180.0)?;
        house.over(of("Shelf side", Look::Oak), area((u, u + 25.0), (0.0, deep - 60.0)), 205.0, 1_800.0)?;
    }
    let (looks, mut chance) =
        ([Look::Navy, Look::Linen, Look::Blanket, Look::Sofa, Look::White, Look::Black, Look::Leaf], Chance(seed));
    for i in 0..count as u32 {
        let at = |i: u32| from + (to - from - 25.0) * f64::from(i) / count;
        let (a, b) = (at(i) + 25.0, at(i + 1));
        let rod = |u: f64| side.over(u, 235.0, 1_700.0);
        house.rod(of("Clothes rod", Look::Stainless), rod(a), rod(b), (14.0, 14.0))?;
        let mut u = a + 40.0;
        while u < b - 90.0 {
            let thick = (chance.between(25.0, 55.0) / 5.0).round() * 5.0;
            let long = (chance.between(650.0, 1_150.0) / 50.0).round() * 50.0;
            let look = looks[chance.between(0.0, 6.99) as usize];
            house.over(of("Clothes", look), area((u, u + thick), (30.0, deep - 75.0)), 1_684.0 - long, 1_684.0)?;
            u += thick + chance.between(12.0, 45.0);
        }
        let mut u = a + 30.0;
        while u < b - 330.0 {
            let tall = (chance.between(120.0, 260.0) / 20.0).round() * 20.0;
            let look = [Look::White, Look::Linen, Look::Walnut, Look::Rug][chance.between(0.0, 3.99) as usize];
            house.over(of("Box", look), area((u, u + 300.0), (40.0, 380.0)), 1_825.0, 1_825.0 + tall)?;
            u += 330.0;
        }
    }
    Ok(())
}
