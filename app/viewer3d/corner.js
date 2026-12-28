// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The lower left corner of the picture: how large a square of the grid is, and what the colours of two builds that lie
// over each other say. Both keep clear of the toolbar and its panels, however narrow the viewer is.
import { el } from './dom.js';

const EDGE = 14, GAP = 8, HIGH = 20; // px: from the edge of the picture, to the toolbar, height of the legend
const FONT = '11px "Segoe UI", system-ui, sans-serif';

export class Corner {
  constructor(viewer, host) {
    this.viewer = viewer;
    this.host = host;
    this.label = el('div', 'v3d-scale', host);
    this.boxes = []; // of the toolbar and its open panels: { left, top }, px from the left and from the lower edge
    this.observer = new ResizeObserver(() => this._measure());
    for (const part of [host, this.label]) this.observer.observe(part);
  }

  /** Keep clear of a toolbar. */
  avoid(toolbar) {
    this.toolbar = toolbar;
    for (const part of [toolbar.root, toolbar.panels]) this.observer.observe(part);
  }

  /** @param {number|null} cell side of a square of the grid in mm, null when there is no grid */
  setGrid(cell) { this.label.textContent = cell ? `Grid ${Number(cell.toPrecision(1))} mm` : ''; }

  _measure() {
    const all = this.host.getBoundingClientRect(), { root, panels } = this.toolbar ?? {};
    this.boxes = (root ? [root, ...panels.children] : []).map((part) => part.getBoundingClientRect()).filter((box) => box.width)
      .map((box) => ({ left: box.left - all.left, top: all.bottom - box.top }));
    this.label.style.bottom = `${this._above(this.label.offsetWidth)}px`;
    this.viewer._invalidate();
  }

  /** How far above the lower edge something of this width stands, px. */
  _above(wide) { return Math.max(EDGE, ...this.boxes.filter((box) => box.left < EDGE + wide + GAP).map((box) => box.top + GAP)); }

  /**
   * Draw what the colours of two builds say.
   * @param {CanvasRenderingContext2D} ctx in px of the picture
   * @param {boolean} alone the picture is not on the page: there are no controls and no label of the grid in it
   */
  legend(ctx, alone = false) {
    const { layers: { main, other }, sameWithin, stage, measure } = this.viewer;
    const words = [[main.color, 'added'], [other.color, 'removed'], [null, `the same within ${Number(sameWithin.toPrecision(2))} mm`]];
    ctx.font = FONT;
    const wide = words.map(([, text]) => ctx.measureText(text).width + 24), all = wide.reduce((a, b) => a + b, 4), { label } = this;
    const low = alone ? EDGE : Math.max(this._above(all), label.offsetHeight ? parseFloat(label.style.bottom) + label.offsetHeight + 5 : 0), y = stage.height - low - HIGH;
    measure._plate(ctx, EDGE, y, all, HIGH);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    const ink = ctx.fillStyle;
    let x = EDGE + 6;
    words.forEach(([color, text], i) => {
      ctx.fillStyle = color ?? '#a7adb4';
      ctx.fillRect(x, y + 5, 10, 10);
      ctx.fillStyle = ink;
      ctx.fillText(text, x + 14, y + 10);
      x += wide[i];
    });
  }

  dispose() { this.observer.disconnect(); }
}
