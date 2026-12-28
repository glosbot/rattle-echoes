// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The toolbar inside the viewport. It only calls the public methods of the viewer.
import { el, icon } from './dom.js';
import { Hint } from './hint.js';

const MODES = [['real', 'Realistic'], ['shaded', 'Shaded'], ['shaded-edges', 'Shaded with edges'], ['wireframe', 'Wireframe'], ['hidden-line', 'Hidden line'], ['xray', 'X-ray']];
const STANDARD = [['iso', 'Isometric'], ['front', 'Front'], ['back', 'Back'], ['left', 'Left'], ['right', 'Right'], ['top', 'Top'], ['bottom', 'Bottom']];

const TOOLS = [['select-face', 'Select faces'], ['select-edge', 'Select edges'], ['measure-distance', 'Measure distance'], ['measure-angle', 'Measure angle'], ['measure-radius', 'Measure radius']];

// What is asked for most has a word beside its picture, as long as the viewer is wide enough for it.
const WORDS = { 'see-through': 'See-through', explode: 'Exploded', section: 'Section' };

const CLEAR = 'See-through: the chosen parts, or all';
const APART = 1200, FOLLOW = 90; // ms in which the parts go apart, and in which they follow the slider

export class Toolbar {
  constructor(viewer, host) {
    this.viewer = viewer;
    const dock = this.dock = el('div', 'v3d-dock', host);
    this.panels = el('div', 'v3d-panels', dock);
    this.root = el('div', 'v3d-toolbar', dock);
    this.root.setAttribute('role', 'toolbar');
    this.root.setAttribute('aria-label', 'View');
    this.menus = [];
    new Hint(host);

    this._button(this._group(), 'fit', 'Fit to view', () => viewer.fit());
    this._menu(this.root.lastChild, 'views', 'Standard views', (menu) => {
      for (const [id, name] of STANDARD) this._item(menu, name, () => viewer.setView(id));
      el('hr', 'v3d-rule', menu);
      this.perspective = this._switch(menu, 'Perspective', () => viewer.setDisplay({ projection: viewer.display.projection === 'perspective' ? 'orthographic' : 'perspective' }));
    });

    const look = this._group();
    this.technical = this._button(look, 'technical', 'Technical view, with edges', () => viewer.setDisplay({ mode: viewer.display.mode === 'real' ? 'shaded-edges' : 'real' }));
    this.modes = {};
    this.toggles = {};
    this._menu(look, 'display', 'Display mode', (menu) => {
      for (const [id, name] of MODES) this.modes[id] = this._item(menu, name, () => viewer.setDisplay({ mode: id }));
      el('hr', 'v3d-rule', menu);
      for (const [key, name] of [['grid', 'Grid'], ['shadows', 'Ground shadow']]) this.toggles[key] = this._switch(menu, name, () => viewer.setDisplay({ [key]: !this._on(key) }));
      this.theme = this._switch(menu, 'Dark background', () => viewer.setDisplay({ theme: viewer.display.theme === 'dark' ? 'light' : 'dark' }));
    });

    const inside = this._group();
    this.clearButton = this._button(inside, 'see-through', CLEAR, () => { if (!viewer.focus.ids) viewer._emit('ask', { what: 'see-through' }); });
    this.explodeButton = this._button(inside, 'explode', 'Exploded: pull the parts apart', () => { this.apart = !this.apart; viewer.setExplode(this.apart ? 1 : 0, { over: APART }); });
    this.sectionButton = this._button(inside, 'section', 'Section: cut through the parts', () => (viewer.section.enabled ? viewer.setSection({ enabled: false }) : this._cutAcross(viewer.section.axis)));
    this._comparePanel();
    this._sectionPanel();
    this._explodePanel();

    const tools = this._group();
    this.tools = {};
    for (const [id, name] of TOOLS) this.tools[id] = this._button(tools, id, name, () => viewer.setTool(viewer.measure.tool === id ? 'select' : id));

    this._outside = (e) => { if (!this.root.contains(e.target)) this._close(); };
    document.addEventListener('pointerdown', this._outside, true);
    this.root.addEventListener('keydown', (e) => { if (e.key === 'Escape' && this._close()) e.stopPropagation(); }); // the page has a use for it too
    this.sync();
  }

  _on(key) { return key === 'grid' ? this.viewer.grid : this.viewer.display[key]; }

  /** Whether the chosen parts, or all when none is chosen, are see-through. */
  _clear() {
    const { objects, selection } = this.viewer, all = [...objects.values()].filter((o) => o.layer === 'main'), chosen = all.filter((o) => selection.parts.has(o.id)), of = chosen.length ? chosen : all;
    return of.length > 0 && of.every((o) => o.opacity < 1);
  }

  _group() { return el('div', 'v3d-group', this.root); }

  /** @param {string} title what it is called; what comes after a colon says more, and only the hint shows it */
  _button(parent, name, title, action) {
    const b = el('button', 'v3d-button', parent);
    b.type = 'button';
    b.append(icon(name));
    if (WORDS[name]) {
      b.classList.add('v3d-named');
      el('span', 'v3d-word', b).textContent = WORDS[name];
    }
    b.dataset.hint = title;
    b.setAttribute('aria-label', title.split(':')[0]);
    b.addEventListener('click', action);
    return b;
  }

  _menu(parent, name, title, fill) {
    const wrap = el('div', 'v3d-menu-wrap', parent);
    const menu = el('div', 'v3d-menu', wrap);
    menu.hidden = true;
    fill(menu);
    const button = this._button(wrap, name, title, () => {
      const open = menu.hidden;
      this._close();
      menu.hidden = !open;
      button.setAttribute('aria-expanded', open);
    });
    button.classList.add('v3d-more');
    button.setAttribute('aria-expanded', false);
    this.menus.push({ menu, button });
    return menu;
  }

  _item(menu, name, action) {
    const b = el('button', 'v3d-item', menu);
    b.type = 'button';
    b.textContent = name;
    b.addEventListener('click', () => { action(); this._close(); });
    return b;
  }

  /** An item that is on or off by itself; the others of a menu are one choice. */
  _switch(menu, name, action) {
    const b = this._item(menu, name, action);
    b.classList.add('v3d-switch');
    return b;
  }

  _panel(title) {
    const panel = el('div', 'v3d-panel', this.panels);
    panel.setAttribute('role', 'group');
    panel.setAttribute('aria-label', title);
    el('span', 'v3d-panel-title', panel).textContent = title;
    return panel;
  }

  _slider(panel, title, change) {
    const slider = el('input', 'v3d-slider', panel);
    slider.type = 'range';
    slider.step = 'any';
    slider.setAttribute('aria-label', title);
    slider.addEventListener('input', () => change(Number(slider.value)));
    return slider;
  }

  _text(parent, text, action) {
    const b = el('button', 'v3d-text', parent);
    b.type = 'button';
    b.textContent = text;
    b.addEventListener('click', action);
    return b;
  }

  /** Cut across an axis, so that the cut faces the viewer. */
  _cutAcross(axis) { this.viewer.setSection({ enabled: true, axis, flip: this.viewer.navigation.toEye[axis] < 0 }); }

  _sectionPanel() {
    const { viewer } = this, panel = this.sectionPanel = this._panel('Section');
    const axes = el('span', 'v3d-choice', panel);
    this.axes = Object.fromEntries(['x', 'y', 'z'].map((axis) => [axis, this._text(axes, axis.toUpperCase(), () => this._cutAcross(axis))]));
    this.offset = this._slider(panel, 'Position of the section', (v) => viewer.setSection({ offset: Math.round(v * 10) / 10 }));
    this.offsetField = el('input', 'v3d-field', panel);
    this.offsetField.type = 'number';
    this.offsetField.step = 0.1;
    this.offsetField.setAttribute('aria-label', 'Position of the section in mm');
    this.offsetField.addEventListener('change', () => { if (this.offsetField.value !== '') viewer.setSection({ offset: Number(this.offsetField.value) }); this.sync(); });
    el('span', 'v3d-unit', panel).textContent = 'mm';
    this.flip = this._text(panel, 'Flip', () => viewer.setSection({ flip: !viewer.section.flip }));
    this.cap = this._text(panel, 'Fill', () => viewer.setSection({ cap: !viewer.section.cap }));
    this.cap.title = 'Fill the cut faces';
    this.unfilled = el('span', 'v3d-unit', panel);
    this.unfilled.textContent = 'cut face not filled';
    this.unfilled.title = 'The mesh of a part that is cut is open or turned inside out. It encloses no volume, so it has no cut face.';
  }

  /** There as long as another build is laid over this one: each of the two can be put away for a look at the one alone. */
  _comparePanel() {
    const { viewer } = this, panel = this.comparePanel = this._panel('Compare');
    this.builds = Object.fromEntries([['main', 'This build'], ['other', 'Other build']].map(([layer, name]) => [layer, this._text(panel, name, () => viewer.setLayer(layer, { visible: !viewer.layers[layer].visible }))]));
  }

  _explodePanel() {
    const panel = this.explodePanel = this._panel('Explode');
    this.way = this._slider(panel, 'How far the parts are apart', (v) => this.viewer.setExplode(v, { over: FOLLOW }));
    this.way.max = 1;
    this.wayText = el('span', 'v3d-unit', panel);
    this.names = this._text(panel, 'Names', () => this.viewer.showNames(!this.viewer.names.on));
    this.nameless = el('span', 'v3d-unit', panel);
    this.nameless.dataset.hint = 'Point at a part to see its name. A larger picture has room for more of them.';
  }

  /** Close the menus. True: one was open. */
  _close() {
    const open = this.menus.some(({ menu }) => !menu.hidden);
    for (const { menu, button } of this.menus) { menu.hidden = true; button.setAttribute('aria-expanded', false); }
    return open;
  }

  /** Pixels at the lower edge of the picture that the toolbar and its open panels cover. */
  get height() {
    const { dock, panels, root } = this;
    return dock.offsetParent ? dock.offsetParent.clientHeight - dock.offsetTop - (panels.offsetHeight ? 0 : root.offsetTop) : 0;
  }

  /** Show the state of the viewer. */
  sync() {
    const { mode, projection, theme } = this.viewer.display;
    this.perspective.setAttribute('aria-pressed', projection === 'perspective');
    this.technical.setAttribute('aria-pressed', mode !== 'real');
    for (const [id, item] of Object.entries(this.modes)) item.setAttribute('aria-pressed', id === mode);
    for (const [key, b] of Object.entries(this.toggles)) b.setAttribute('aria-pressed', this._on(key));
    this.theme.setAttribute('aria-pressed', theme === 'dark');

    this.comparePanel.hidden = !this.viewer.about.other;
    for (const [layer, b] of Object.entries(this.builds)) b.setAttribute('aria-pressed', this.viewer.layers[layer].visible);

    const { section, explode, box, measure } = this.viewer, { axis } = section;
    this.clearButton.hidden = !this.viewer.listeners.get('ask')?.size; // only the page can answer
    this.clearButton.setAttribute('aria-pressed', this._clear());
    // The parts looked at closely are solid and the others as faint as asked. The button keeps its place, and its hint says why it does nothing.
    this.clearButton.setAttribute('aria-disabled', !!this.viewer.focus.ids);
    this.clearButton.dataset.hint = this.viewer.focus.ids ? 'See-through: not while you look closely at a part' : CLEAR;
    this.sectionButton.setAttribute('aria-pressed', section.enabled);
    if (section.enabled) this.sectionPanel.hidden = false; // the view stays: one looks at the place that is cut
    else if (!this.sectionPanel.hidden) this.viewer.apart.along(() => { this.sectionPanel.hidden = true; }, { fitted: true, animate: true });
    for (const [id, b] of Object.entries(this.axes)) b.setAttribute('aria-pressed', id === axis);
    this.flip.setAttribute('aria-pressed', section.flip);
    this.cap.setAttribute('aria-pressed', section.cap);
    this.unfilled.hidden = !this.viewer.cutter.unfilled;
    if (!box.isEmpty()) { this.offset.min = box.min[axis]; this.offset.max = box.max[axis]; }
    this.offset.value = section.offset ?? 0;
    if (document.activeElement !== this.offsetField) this.offsetField.value = Number((section.offset ?? 0).toFixed(2));
    const { offered } = this.viewer.apart;
    this.explodeButton.hidden = !offered;
    this.apart = offered && (this.apart || explode > 0);
    this.explodeButton.setAttribute('aria-pressed', this.apart);
    if (this.explodePanel.hidden === this.apart) this.viewer.apart.along(() => { this.explodePanel.hidden = !this.apart; }, { animate: true }); // it takes room from the parts
    this.way.value = explode;
    this.wayText.textContent = `${Math.round(explode * 100)} %`;
    const { on, shown, missing } = this.viewer.names;
    this.names.setAttribute('aria-pressed', on);
    this.nameless.hidden = !shown || !missing;
    this.nameless.textContent = `${missing} more on pointing`;
    for (const [id, b] of Object.entries(this.tools)) b.setAttribute('aria-pressed', id === measure.tool);
  }

  dispose() { document.removeEventListener('pointerdown', this._outside, true); }
}
