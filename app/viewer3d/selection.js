// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What is selected and what lies under the cursor: whole parts, single faces and edges, and what a click does to them.
import { entry } from './topology.js';

export class Selection {
  constructor(viewer) {
    this.viewer = viewer;
    this.parts = new Set(); // ids
    this.picked = [];       // faces and edges: { object, kind: 'face' | 'edge', number }
    this.hovered = null;    // the part under the cursor
    this.named = null;      // the part that the page points at
    this.within = null;     // and the face or edge of it: { object, kind, number }, with the tools that select one
    this.telling = false;   // while a `select` event is sent
  }

  /** As `Viewer3D.select`. */
  set(ids, more) {
    const { viewer } = this, selected = new Set(ids.filter((id) => viewer.objects.has(id))), { faces = [], edges = [] } = more ?? {};
    // A page that answers the event with the ids of it alone has not chosen anything else.
    if (this.telling && !more && selected.size === this.parts.size && [...selected].every((id) => this.parts.has(id))) return;
    this.parts = selected;
    this.picked = [...faces.map((f) => [f.id, 'face', f.face]), ...edges.map((e) => [e.id, 'edge', e.edge])]
      .map(([id, kind, number]) => ({ object: viewer.objects.get(id), kind, number })).filter(({ object, kind, number }) => object && entry(object.part, kind, number, object.matrix));
    viewer.measure.note = null;
    viewer.toolbar?.sync();
    viewer._invalidate();
  }

  /** The selected faces or edges, as `select` takes them. */
  list(kind) { return this.picked.filter((p) => p.kind === kind).map(({ object, number }) => ({ id: object.id, [kind]: number })); }

  /** Forget a part that is taken away. */
  drop(o) {
    this.parts.delete(o.id);
    this.picked = this.picked.filter((p) => p.object !== o);
    if (this.hovered === o) this.hovered = this.within = null;
    if (this.named === o) this.named = null;
  }

  click(e) {
    const { viewer } = this, { measure } = viewer;
    if (measure.active) { measure.click(e.clientX, e.clientY); return viewer._invalidate(); }
    const hit = viewer._under(e.clientX, e.clientY), id = hit?.object.id, add = e.ctrlKey || e.metaKey;
    if (measure.tool !== 'select') return this._chooseWithin(hit, add);
    this.take(hit ? [id] : [], hit, add);
  }

  /** Select parts as a click on them does. add: to those that are selected, or away from them when they all are */
  take(ids, hit, add) {
    if (!add) return this._choose(ids, hit);
    if (ids.length) this._choose(ids.every((id) => this.parts.has(id)) ? [...this.parts].filter((s) => !ids.includes(s)) : [...new Set([...this.parts, ...ids])], hit);
  }

  hover(hit) {
    const { viewer } = this, object = hit?.object ?? null, within = hit?.kind ? { object, kind: hit.kind, number: hit.number } : null;
    if (object !== this.hovered || within?.kind !== this.within?.kind || within?.number !== this.within?.number) viewer._invalidate();
    if (object || this.hovered) viewer._emit('hover', object ? { id: object.id, ...told(hit) } : { id: null });
    this.hovered = object;
    this.within = within;
    viewer.surface.style.cursor = object ? 'pointer' : '';
  }

  /**
   * The Escape key: first the measurement that was begun, then the selected faces, then the tool, then the selected parts.
   * @returns {boolean} whether there was one of them to end. The focus is left to the page, and goes before the selected parts
   */
  escape() {
    const { viewer } = this, { measure } = viewer;
    if (measure.first || measure.asked) { measure.cancel(); viewer._invalidate(); } else if (!measure.active && this.picked.length) this._choose([], null);
    else if (measure.tool !== 'select') viewer.setTool('select');
    else if (!viewer.focus.ids && this.parts.size) this._choose([], null);
    else return false;
    return true;
  }

  _choose(ids, hit, more) {
    this.set(ids, more);
    this.telling = true;
    try { this.viewer._emit('select', { ids: [...this.parts], ...told(hit), ...(more && { faces: this.list('face'), edges: this.list('edge') }) }); } finally { this.telling = false; }
  }

  /** Select the face or the edge under the cursor, show its values there and send them. */
  _chooseWithin(hit, add) {
    const { viewer } = this, { measure } = viewer;
    measure.hint = null;
    if (!hit) { if (!add) this._choose([], null, {}); return; }
    if (!hit.kind) { measure.hint = hit; return viewer._invalidate(); }
    const other = (p) => p.object !== hit.object || p.kind !== hit.kind || p.number !== hit.number;
    const rest = add ? this.picked.filter(other) : [], gone = add && rest.length < this.picked.length, all = gone ? rest : [...rest, hit];
    const of = (kind) => all.filter((p) => p.kind === kind).map((p) => ({ id: p.object.id, [kind]: p.number }));
    const info = entry(hit.object.part, hit.kind, hit.number, hit.object.matrix);
    this._choose(all.map((p) => p.object.id), gone ? null : { ...hit, info }, { faces: of('face'), edges: of('edge') });
    if (!gone) measure.note = { ...hit, info };
  }
}

/**
 * What an event says about a place that was picked. `point` lies where the part stands now, `built` where its own scene
 * has that point: they differ while a pose moves the part.
 */
export function told(hit) {
  if (!hit?.point) return {};
  const { object, point, normal, kind, number, info } = hit, face = kind ? number : hit.face;
  const built = point.clone().applyMatrix4(object.matrix.clone().invert()).applyMatrix4(object.scene);
  return { point: point.toArray(), built: built.toArray(), ...(normal && { normal: normal.toArray() }), ...(kind === 'edge' ? { edge: number } : { face }), ...(info && { info }) };
}
