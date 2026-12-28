// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Reading the looks of the library, as `GET api/looks` lists them: what of an entry can be drawn, and what it lacks for that.

/** Pattern -> whether it has grooves along its direction, which an anisotropic look needs. */
const PATTERNS = { grain: true, brushed: true, weave: false, board: false, plies: false };
const DIRECTIONS = ['x', 'y', 'z', 'longest', 'shortest'], COLOUR = /^#[0-9a-f]{6}$/i;
/** mm; sides of a body that differ by less are equally long. */
export const EVEN = 0.01;

/**
 * @param {object} entry a look of the library
 * @returns {object} what the materials take, and `lacks`: a sentence for everything in the entry that is not drawn. That
 *   part of the look is left out, never guessed
 */
export function readLook(entry) {
  const { id, colour, roughness, metalness, ior, transmission, coat, sheen, anisotropy, absorption, emission, textures, layers, pattern } = entry, lacks = [];
  if (typeof id !== 'string' || !COLOUR.test(colour)) throw new Error(`A look needs an id and a colour like #c8c8c8: ${JSON.stringify({ id, colour })}`);
  const directed = (name, value) => { // a pattern or layers with all they need, or null
    if (value === undefined) lacks.push(`${name}: not stated`);
    if (!value) return null;
    if (!DIRECTIONS.includes(value.direction)) { lacks.push(`${name}: no direction`); return null; }
    return value;
  };
  const rows = directed('layers', layers);
  let drawn = directed('pattern', pattern);
  if (drawn && !(drawn.kind in PATTERNS)) { lacks.push(`pattern: the viewer cannot draw "${drawn.kind}"`); drawn = null; }
  for (const [name, value, size] of [['layers', rows, rows?.heightMm], ['pattern', drawn, drawn?.scaleMm]]) if (value && !(size > 0)) throw new Error(`${id}: the size of its ${name} is not a length in mm.`);
  if (drawn && !((drawn.strength ?? 1) >= 0 && (drawn.strength ?? 1) <= 1)) throw new Error(`${id}: the strength of its pattern is not between 0 and 1.`);
  if (drawn?.darkColour !== undefined && !COLOUR.test(drawn.darkColour)) throw new Error(`${id}: the dark colour of its pattern is not a colour like #c8c8c8.`);
  const grooved = !!rows || PATTERNS[drawn?.kind];
  if (anisotropy > 0 && !grooved) lacks.push('anisotropy: no layers, grain or strokes that it could follow');
  if (transmission > 0 && absorption === undefined) lacks.push('absorption: not stated');
  if (['colour', 'normal', 'roughness'].some((name) => textures?.[name])) lacks.push('textures: the viewer draws no pictures');
  return {
    color: colour, opacity: 1, roughness, metalness, transmission, ior, coat, sheen, anisotropy: grooved ? anisotropy : 0,
    absorption: absorption ?? null, emission: emission ?? null, layers: rows, pattern: drawn, lacks,
  };
}

/** The axis (0, 1 or 2) that a direction means for a body with this box. Of equally long sides the first one counts. */
export function axisOf(direction, box) {
  const at = DIRECTIONS.indexOf(direction);
  if (at < 3) return at;
  const sides = box.max.clone().sub(box.min).toArray(), short = direction === 'shortest', end = short ? Math.min(...sides) : Math.max(...sides);
  return sides.findIndex((side) => (short ? side < end + EVEN : side > end - EVEN));
}

/**
 * The looks of parts in the scene that are not drawn as they are stated.
 * @param {Iterable<{ id, material, faceLooks: Map, part }>} objects
 * @param {Map<string, object>} looks by the name of the material, from `readLook`
 * @returns {{ id: string, lacks: string[] }[]} per look, what is left out and why
 */
export function unfinished(objects, looks) {
  const found = new Map(), add = (id, lack) => found.set(id, (found.get(id) ?? new Set()).add(lack));
  for (const { id, material, faceLooks, part } of objects) for (const name of [material, ...part.looks]) {
    const own = looks.get(name);
    if (!own && name && looks.size) add(name, 'no look is given for this material');
    if (!own && name !== material && !faceLooks.has(name)) add(name, `a face of ${id} has it, but the scene does not say what it is: the face looks as its part`);
    for (const lack of own?.lacks ?? []) add(name, lack);
    if (own?.absorption && own.transmission > 0 && part.open) add(name, `absorption: the mesh of ${id} is open, so no way through it is known`);
  }
  return [...found].map(([id, lacks]) => ({ id, lacks: [...lacks] }));
}
