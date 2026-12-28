// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// View cube: shows how the model is turned; faces, edges and corners can be clicked, a drag turns it.
import { el, icon } from './dom.js';

const HALF = 34; // half the side of the cube, CSS pixels
// Label, direction out of the face, and the directions to the right and down as it is read.
const FACES = [
  ['FRONT', [0, -1, 0], [1, 0, 0], [0, 0, -1]],
  ['RIGHT', [1, 0, 0], [0, 1, 0], [0, 0, -1]],
  ['BACK', [0, 1, 0], [-1, 0, 0], [0, 0, -1]],
  ['LEFT', [-1, 0, 0], [0, -1, 0], [0, 0, -1]],
  ['TOP', [0, 0, 1], [1, 0, 0], [0, -1, 0]],
  ['BOTTOM', [0, 0, -1], [1, 0, 0], [0, 1, 0]],
];
const AXES = [['X', [1, 0, 0]], ['Y', [0, 1, 0]], ['Z', [0, 0, 1]]];

export class ViewCube {
  /** @param {{ view(azimuth, elevation), home(), turn(dx, dy) }} actions */
  constructor(host, actions) {
    this.root = el('div', 'v3d-cube', host);
    this.layers = [0, 2].map((z) => { // behind the cube and before it
      const layer = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      layer.setAttribute('viewBox', '-70 -70 140 140');
      layer.style.zIndex = z;
      this.root.append(layer);
      return layer;
    });
    this.arms = AXES.map(([name, d]) => {
      const line = document.createElementNS('http://www.w3.org/2000/svg', 'line');
      const text = document.createElementNS('http://www.w3.org/2000/svg', 'text');
      text.textContent = name;
      for (const n of [line, text]) n.setAttribute('class', `v3d-axis-${name.toLowerCase()}`);
      return { d, line, text };
    });
    this.body = el('div', 'v3d-cube-body', this.root);
    this.faces = FACES.map(([label, out, right, down]) => {
      const face = el('div', 'v3d-cube-face', this.body);
      face.style.transform = `matrix3d(${[...right, 0, ...down, 0, ...out, 0, ...out.map((v) => v * HALF), 1]})`;
      for (const j of [-1, 0, 1]) {
        for (const i of [-1, 0, 1]) {
          const d = out.map((v, k) => v + right[k] * i + down[k] * j);
          const cell = el('button', 'v3d-cube-cell', face);
          cell.type = 'button';
          cell.tabIndex = -1;
          cell.dataset.d = d.join(',');
          cell.setAttribute('aria-label', FACES.filter(([, o]) => o.reduce((s, v, k) => s + v * d[k], 0) > 0).map(([n]) => n.toLowerCase()).join(' '));
        }
      }
      el('span', 'v3d-cube-label', face).textContent = label;
      return { face, out };
    });
    const home = el('button', 'v3d-cube-home', this.root);
    home.type = 'button';
    home.dataset.hint = 'Home view';
    home.setAttribute('aria-label', 'Home view');
    home.append(icon('home'));
    home.addEventListener('click', () => actions.home());

    const mark = (d) => { for (const c of this.body.querySelectorAll('.v3d-cube-cell')) c.classList.toggle('hot', c.dataset.d === d); };
    let drag = null;
    this.body.addEventListener('pointerover', (e) => { if (!drag) mark(e.target.dataset.d); });
    this.body.addEventListener('pointerleave', () => mark(null));
    this.body.addEventListener('pointerdown', (e) => {
      if (e.button) return;
      drag = { x: e.clientX, y: e.clientY, d: e.target.dataset.d, moved: false };
      this.body.setPointerCapture(e.pointerId);
      e.preventDefault();
    });
    this.body.addEventListener('pointermove', (e) => {
      if (!drag) return;
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      if (!drag.moved && Math.hypot(dx, dy) < 3) return;
      Object.assign(drag, { moved: true, x: e.clientX, y: e.clientY });
      mark(null);
      actions.turn(dx * 2.4, dy * 2.4);
    });
    this.body.addEventListener('pointerup', () => {
      if (drag && !drag.moved && drag.d) this._open(drag.d.split(',').map(Number), actions);
      drag = null;
    });
    this.body.addEventListener('pointercancel', () => { drag = null; });
  }

  _open([x, y, z], actions) {
    const flat = Math.hypot(x, y);
    actions.view(flat ? Math.atan2(x, -y) : null, Math.atan2(z, flat));
  }

  /** Its lower left corner in the picture, in pixels, as large as the page draws it, or null while it is not shown. */
  get corner() {
    const host = this.root.offsetParent?.getBoundingClientRect(), { left, bottom } = this.root.getBoundingClientRect();
    return host ? [left - host.left, bottom - host.top] : null;
  }

  /** Follow the camera: `right`, `up` and `toEye` are its axes in the scene. */
  update({ right, up, toEye }) {
    const m = ['x', 'y', 'z'].flatMap((k) => [right[k], -up[k], toEye[k], 0]);
    this.body.style.transform = `matrix3d(${[...m, 0, 0, 0, 1].map((v) => v.toFixed(6))})`;
    for (const { face, out } of this.faces) {
      const x = out[0] * right.x + out[1] * right.y + out[2] * right.z;
      const y = out[0] * up.x + out[1] * up.y + out[2] * up.z;
      const z = out[0] * toEye.x + out[1] * toEye.y + out[2] * toEye.z;
      face.style.setProperty('--light', (0.5 + 0.5 * (-0.35 * x + 0.62 * y + 0.7 * z)).toFixed(3));
      face.style.visibility = z > 0.001 ? 'visible' : 'hidden';
    }
    // The axes start at the lower corner of the cube. Each runs along an edge, and is behind the cube when
    // neither face at that edge is seen.
    const flat = (p) => [p[0] * right.x + p[1] * right.y + p[2] * right.z, -(p[0] * up.x + p[1] * up.y + p[2] * up.z)];
    const o = [-1, -1, -1].map((v) => v * HALF * 1.16);
    const away = [toEye.x, toEye.y, toEye.z].map((v) => v > -0.001);
    const [ox, oy] = flat(o), long = Math.max(Math.hypot(ox, oy), 1);
    for (const { d, line, text } of this.arms) {
      const layer = this.layers[away.every((a, k) => a || d[k]) ? 0 : 1];
      if (line.parentNode !== layer) layer.append(line, text);
      const [x, y] = flat(o.map((v, k) => v + d[k] * HALF * 2.35));
      // The name stands beyond the end; that of an axis seen from its end stands beside the corner.
      const wx = (x - ox) / (HALF * 2.35) + 0.4 * ox / long, wy = (y - oy) / (HALF * 2.35) + 0.4 * oy / long, w = 9 / Math.hypot(wx, wy);
      const [tx, ty] = [x + wx * w, y + wy * w];
      for (const [k, v] of Object.entries({ x1: ox, y1: oy, x2: x, y2: y })) line.setAttribute(k, v.toFixed(2));
      text.setAttribute('x', tx.toFixed(2));
      text.setAttribute('y', ty.toFixed(2));
    }
  }
}
