// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Where the names at the parts stand: in a column on the left and one on the right of them, none on another one.
export const LINE = 19;  // px, from one name to the next below it
export const AWAY = 26;  // px, between the parts and the names
export const EDGE = 8;   // px, free at the edge of the picture
const BESIDE = 12;       // px, between a part and the name that comes on pointing at it
const MIDDLE = 0.04;     // of the width of all parts: with its middle so near to theirs a part may have its name on both sides
const TURNS = 12;        // at the most, to take crossed lines apart
const FEW = 8, MOST = 16; // names in a narrow picture; with more parts only the large ones have one, at least the few

/**
 * Give each name its side and its place.
 * @param {{ ends: number[][], wide: number, side: number }[]} names ends: the points of its part furthest left and right, px;
 *   wide: of the text, px; side: where it was before, -1 left, 1 right, 0 nowhere yet
 * @param {{ width: number, bottom: number, cube?: number[] }} free the picture, px: its width, its lower end, and the lower
 *   left corner of what lies in its upper right corner
 * Sets `side` and `at`: the upper left corner of the text, or null when there is no room for it: then the names of the
 * smallest parts are missing.
 */
export function columns(names, { width, bottom, cube }) {
  if (!names.length) return;
  const left = Math.min(...names.map((n) => n.ends[0][0])), right = Math.max(...names.map((n) => n.ends[1][0]));
  const widest = Math.max(...names.map((n) => n.wide));
  const edge = { [-1]: Math.max(left - AWAY, widest + EDGE), 1: Math.min(right + AWAY, width - widest - EDGE) };
  const top = { [-1]: EDGE, 1: cube && edge[1] + widest > cube[0] ? cube[1] + EDGE : EDGE };
  const room = { [-1]: rows(bottom - top[-1]), 1: rows(bottom - top[1]) };
  const size = (n) => Math.hypot(n.ends[1][0] - n.ends[0][0], n.ends[1][1] - n.ends[0][1]);
  const there = new Set([...names].sort((a, b) => size(b) - size(a)).slice(0, room[-1] + room[1]));
  for (const n of names) n.at = null;
  const sides = share([...there], (left + right) / 2, (right - left) * MIDDLE, room);
  for (const side of [-1, 1]) {
    const own = sides[side], anchor = (n) => n.ends[side < 0 ? 0 : 1], place = (list) => stand(list.map((n) => anchor(n)[1] - LINE / 2), top[side], bottom - EDGE - LINE);
    own.sort((a, b) => anchor(a)[1] - anchor(b)[1]);
    let y = place(own);
    for (let turn = 0; turn < TURNS; turn++) {
      let any = false;
      for (let i = 0; i + 1 < own.length; i++) {
        if (!cross(anchor(own[i]), [edge[side], y[i]], anchor(own[i + 1]), [edge[side], y[i + 1]])) continue;
        [own[i], own[i + 1]] = [own[i + 1], own[i]];
        any = true;
      }
      if (!any) break;
      y = place(own);
    }
    own.forEach((n, i) => { n.side = side; n.at = [side < 0 ? edge[side] - n.wide : edge[side], y[i]]; });
  }
}

/**
 * How many parts have a name in a narrow picture. Of too many the large ones, up to the place where the size drops the
 * most, so that of parts about as large not one has a name and another none.
 * @param {number[]} sizes of all of them, the largest first
 */
export function large(sizes) {
  if (sizes.length <= MOST) return sizes.length;
  const drop = (n) => sizes[n] / sizes[n - 1];
  let many = FEW;
  for (let n = FEW + 1; n <= MOST; n++) if (drop(n) < drop(many)) many = n;
  return many;
}

/** Give a name without a place in a column one right beside its part, inside the picture. As `columns`. */
export function beside(n, { width, bottom }) {
  const [[left, low], [right, high]] = n.ends;
  n.side = right + BESIDE + n.wide <= width - EDGE ? 1 : -1;
  const x = n.side > 0 ? right + BESIDE : left - BESIDE - n.wide, y = (n.side > 0 ? high : low) - LINE / 2;
  n.at = [Math.max(EDGE, Math.min(width - EDGE - n.wide, x)), Math.max(EDGE, Math.min(bottom - EDGE - LINE, y))];
}

const rows = (high) => Math.max(0, Math.floor((high - EDGE) / LINE));

/** Each name on the side of its part; those in the middle where they were, or where there are fewer. */
function share(names, middle, near, room) {
  const off = (n) => (n.ends[0][0] + n.ends[1][0]) / 2 - middle, sides = { [-1]: [], 1: [] };
  const free = names.filter((n) => Math.abs(off(n)) <= near).sort((a, b) => a.ends[0][1] - b.ends[0][1]);
  for (const n of names) if (Math.abs(off(n)) > near) sides[Math.sign(off(n))].push(n);
  for (const n of free) sides[n.side || (sides[-1].length < sides[1].length ? -1 : 1)].push(n);
  // What has no room in one column goes to the other: first what is the least far on this side.
  for (const side of [-1, 1]) {
    const over = sides[side].sort((a, b) => Math.abs(off(b)) - Math.abs(off(a))).splice(room[side]);
    sides[-side].push(...over);
  }
  return sides;
}

/** Places in a row, each as near as it can be to the wished one, with room between them. */
function stand(wished, top, end) {
  const blocks = []; // names that touch each other: { from, many, sum of what each wants for the first one }
  wished.forEach((y) => {
    let block = { many: 1, sum: y };
    while (blocks.length && start(blocks.at(-1)) + blocks.at(-1).many * LINE > start(block)) {
      const above = blocks.pop();
      block = { many: above.many + block.many, sum: above.sum + block.sum - block.many * above.many * LINE };
    }
    blocks.push(block);
  });
  function start({ many, sum }) { return Math.max(top, Math.min(end - (many - 1) * LINE, sum / many)); }
  const places = blocks.flatMap((block) => Array.from({ length: block.many }, (_, i) => start(block) + i * LINE));
  // At the lower and the upper end the blocks were moved into the picture, one maybe onto the next.
  for (let i = places.length - 2; i >= 0; i--) places[i] = Math.min(places[i], places[i + 1] - LINE);
  for (let i = 1; i < places.length; i++) places[i] = Math.max(places[i], places[i - 1] + LINE);
  return places;
}

/** Whether the lines from a to b and from c to d cross. */
function cross(a, b, c, d) {
  const turn = (p, q, r) => Math.sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
  return turn(a, b, c) !== turn(a, b, d) && turn(c, d, a) !== turn(c, d, b);
}
