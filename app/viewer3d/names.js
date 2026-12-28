// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The names at the parts while the assembly is apart: in a column on each side, each with a line to its part. No name
// lies on another one. Parts that are alike and go together have one name with their number. In a narrow picture only
// the large parts have a name there; any other one gets it beside it as long as somebody points at the part.
import * as THREE from '../vendor/three/build/three.module.js';
import { AWAY, EDGE, LINE, beside, columns, large } from './columns.js';
import { el } from './dom.js';
import { extremes } from './extremes.js';

const WIDE = 200;   // px, the longest name; what is longer has dots in its middle, as its end tells it from others
const SHARE = 0.22; // of the width of the picture, that the names on one side may take
const NARROW = 800; // px, a picture in which names for all of many parts would leave too little of it for the parts
const ALIKE = 1e-4; // of the surface: parts whose surfaces differ by less are copies of each other
const WORD = 3;     // letters, from which on the common beginning of two words says something
const SVG = 'http://www.w3.org/2000/svg';

export class Names {
  /** @param {HTMLElement} host holds the names, over the picture */
  constructor(viewer, host) {
    this.viewer = viewer;
    this.on = true;
    this.texts = {};    // id -> what the page calls a part; without it its own name
    this.root = el('div', 'v3d-names', host);
    this.lines = document.createElementNS(SVG, 'svg');
    this.root.append(this.lines);
    this.of = [];       // the parts that have a name
    this.list = [];     // { objects, label, path, size, wide, side } of each name, the largest part first
    this.many = 0;      // of them have a place in the columns, if there is room
    this.missing = 0;   // names that are not there, except on pointing
  }

  /** @param {Record<string, string>} texts what the parts are called from now on, by id */
  call(texts) {
    this.texts = texts;
    this.of = [];
  }

  /** Pixels that a name may be wide. */
  get most() { return Math.min(WIDE, Math.round(this.viewer.stage.width * SHARE)); }

  get shown() { return this.on && this.viewer.apart.now > 0; }

  /** Pixels that the names take on each side of the parts, now. */
  get room() {
    if (!this.shown) return 0;
    this._list();
    return this.list.length ? (Math.max(...this.list.slice(0, this.many).map((n) => n.wide)) + AWAY + EDGE) * this.viewer.apart.named : 0;
  }

  /** Make a label for each name. */
  _list() {
    const { viewer, most } = this;
    const of = [...viewer.objects.values()].filter((o) => viewer._shown(o) && !viewer._ghosted(o));
    if (most === this.wide && of.length === this.of.length && of.every((o, i) => o === this.of[i])) return;
    this.of = of;
    this.wide = most;
    const groups = Object.groupBy(of, (o) => alike(viewer, o));
    const list = Object.values(groups).flatMap((objects) => together(objects.map((o) => ({ object: o, text: this.texts[o.id] ?? this.texts[o.base] ?? o.name }))));
    for (const { label, path } of this.list) { label.remove(); path.remove(); }
    this.list = list.map(({ text, objects }) => {
      const label = el('button', 'v3d-name', this.root), path = document.createElementNS(SVG, 'path');
      label.type = 'button';
      label.tabIndex = -1; // the keyboard has the list of the page
      label.textContent = label.title = text;
      this.lines.append(path);
      label.addEventListener('pointerenter', () => viewer.selection.hover({ object: objects[0] }));
      label.addEventListener('pointerleave', () => viewer.selection.hover(null));
      label.addEventListener('click', (e) => viewer.selection.take(objects.map((o) => o.id), null, e.ctrlKey || e.metaKey));
      label.addEventListener('dblclick', () => viewer._emit('open', { id: objects[0].id }));
      return { objects, label, path, side: 0, size: Math.sqrt(surface(objects[0])) };
    });
    this.list.sort((a, b) => b.size - a.size);
    this.many = viewer.stage.width < NARROW ? large(this.list.map((n) => n.size)) : this.list.length;
    this.root.hidden = false;
    // The page is laid out only once for all of them, and a few times more for the long ones.
    const measure = (some) => { for (const n of some) n.wide = n.label.offsetWidth; return some.filter((n) => n.wide > most); };
    let long = measure(this.list);
    for (const n of long) n.whole = n.wide;
    for (let left = 1; long.length && left > 0.1; left *= 0.92) {
      for (const n of long) n.label.textContent = shorter(n.label.title, left * most / n.whole);
      long = measure(long);
    }
  }

  /** Put the names where the parts are now. */
  update() {
    const { viewer, shown, root } = this;
    root.hidden = !shown;
    if (!shown) return;
    this._list();
    const { stage, selection } = viewer, marked = new Set(selection.parts);
    for (const n of this.list) n.ends = this._ends(n.objects);
    const pointed = (o) => o === selection.hovered || o === selection.named;
    const free = { width: stage.width, bottom: stage.height - (viewer.toolbar?.height ?? 0), cube: viewer.cube?.corner }, there = this.list.filter((n) => n.ends);
    for (const n of there) n.at = null;
    columns(this.list.slice(0, this.many).filter((n) => n.ends), free);
    const without = there.filter((n) => !n.at), missing = without.length;
    for (const n of without) {
      const ends = this._ends(n.objects.filter(pointed));
      if (ends) beside(Object.assign(n, { ends }), free); // of copies the one that is pointed at
    }
    if (missing !== this.missing) { this.missing = missing; viewer.toolbar?.sync(); }
    for (const n of this.list) {
      const at = n.ends && n.at, hot = n.objects.some((o) => pointed(o) || marked.has(o.id));
      n.label.hidden = !at;
      n.path.style.display = at ? '' : 'none';
      n.label.classList.toggle('hot', hot);
      n.path.classList.toggle('hot', hot);
      if (!at) continue;
      const [x, y] = n.ends[n.side < 0 ? 0 : 1], to = n.side < 0 ? at[0] + n.wide : at[0];
      n.label.style.transform = `translate(${at[0].toFixed(1)}px, ${at[1].toFixed(1)}px)`;
      n.path.setAttribute('d', `M${to.toFixed(1)} ${(at[1] + LINE / 2).toFixed(1)}L${x.toFixed(1)} ${y.toFixed(1)}m-1.500 0a1.500 1.500 0 1 0 3 0a1.500 1.500 0 1 0-3 0`);
    }
    root.style.opacity = viewer.apart.named;
  }

  /** The points of some parts that are seen the furthest to the left and to the right, px; null when nothing of them is left by the section. */
  _ends(objects) {
    const { stage, navigation: { camera }, plane } = this.viewer, p = new THREE.Vector3();
    let ends = null;
    for (const o of objects) {
      for (const point of extremes(o.part)) {
        p.copy(point).applyMatrix4(o.mesh.matrixWorld);
        if (plane && plane.distanceToPoint(p) < 0) continue;
        p.project(camera);
        const x = (p.x + 1) / 2 * stage.width, y = (1 - p.y) / 2 * stage.height;
        ends ??= [[x, y], [x, y]];
        if (x < ends[0][0]) ends[0] = [x, y];
        if (x > ends[1][0]) ends[1] = [x, y];
      }
    }
    return ends;
  }
}

/** A text without its middle. @param {number} share of its letters that stay */
function shorter(text, share) {
  const stay = Math.max(2, Math.floor(text.length * share) - 1);
  return `${text.slice(0, Math.ceil(stay / 2)).trimEnd()}…${text.slice(text.length - Math.floor(stay / 2)).trimStart()}`;
}

/** The surface of a part, mm². */
const surface = (o) => o.part.topology.area.reduce((sum, a) => sum + a, 0);

/** The same for parts that are copies of each other and go the same way. */
function alike({ apart }, o) {
  const { part: { topology: { area } }, base, layer } = o;
  apart.find();
  return [layer, area.length, Math.round(Math.log(surface(o)) / ALIKE), ...(apart.paths.get(base) ?? []).flatMap((leg) => leg.toArray().map((v) => v.toFixed(3)))].join();
}

/**
 * One name for copies of a part: their number and the words that all of their names have at the same place, also when only
 * the end of a word differs. Copies without such a word keep their own names.
 * @param {{ object: object, text: string }[]} items
 * @returns {{ objects: object[], text: string }[]}
 */
export function together(items) {
  const objects = items.map((i) => i.object), words = items.map(({ text }) => text.split(/(?<=[\s_-])(?=[^\s_-])/)), [first, ...others] = words;
  const text = items.length > 1 && first.map((word, i) => {
    if (others.every((w) => w[i] === word)) return word;
    const same = others.reduce((begin, w) => { let n = 0; while (n < begin.length && begin[n] === w[i]?.[n]) n++; return begin.slice(0, n); }, word).replace(/[\d\s_-]+$/, '');
    return same.length < WORD ? '' : same + word.match(/[\s_-]*$/)[0];
  }).join('').replace(/[\s_-]+$/, '');
  return text ? [{ objects, text: `${items.length} × ${text}` }] : items.map(({ object, text }) => ({ objects: [object], text }));
}
