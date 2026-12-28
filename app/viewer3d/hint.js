// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What a button is called, shown at once on pointing at it and while the keyboard is on it. The `title` of the browser
// comes late, and never for the keyboard.
import { el } from './dom.js';

const GAP = 8, EDGE = 6; // px, to the button and to the edge of the host

export class Hint {
  /** @param {HTMLElement} host the buttons in it with `data-hint` get one; it stays inside of the host */
  constructor(host) {
    this.host = host;
    this.box = el('div', 'v3d-hint', host);
    this.box.hidden = true;
    this.box.setAttribute('aria-hidden', true); // a screen reader has the same words from the button
    this.at = null;
    const of = (e) => e.target.closest('[data-hint]');
    host.addEventListener('pointerover', (e) => { if (e.pointerType !== 'touch' && of(e) !== this.at) this.show(of(e)); });
    host.addEventListener('pointerleave', () => this.show(null));
    host.addEventListener('focusin', (e) => { if (e.target.matches(':focus-visible')) this.show(of(e)); });
    host.addEventListener('focusout', () => this.show(null));
    host.addEventListener('click', () => { this.box.hidden = true; }); // what it opened lies there now; the hint is back when the button is pointed at again
  }

  /** @param {HTMLElement|null} button */
  show(button) {
    const { box, host } = this;
    this.at = button;
    box.hidden = !button;
    if (!button) return;
    box.textContent = button.dataset.hint;
    const b = button.getBoundingClientRect(), h = host.getBoundingClientRect(), above = b.top - h.top - GAP - box.offsetHeight;
    box.style.left = `${Math.max(EDGE, Math.min(h.width - EDGE - box.offsetWidth, b.left - h.left + (b.width - box.offsetWidth) / 2))}px`;
    box.style.top = `${above >= EDGE ? above : b.bottom - h.top + GAP}px`;
  }
}
