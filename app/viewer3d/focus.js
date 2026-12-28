// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The focus on some parts: the camera goes to them, they stay solid, and all other parts become ghosts around them.
// It lies over what the page has set for the parts, so when it ends each one is again as before.
const ROOM = 1.5; // times the distance at which the parts fill the picture: what is beside them is seen too
const VEIL = 0.35; // times the opacity of the ghosts before the parts in the focus, which are to look solid
const SMALL = 0.3; // how much of the way to the view of the whole the camera stays back from a small part, 0 to 1: one 20 times smaller than the whole is seen over about a third of the height

export class Focus {
  constructor(viewer) {
    this.viewer = viewer;
    this.ids = null;  // Set of the parts that stay solid
    this.rest = 0.15; // opacity of all others
    this.back = null; // the view before
  }

  /** As `Viewer3D.setFocus`; `ids` is a list or null. */
  set(ids, rest = this.rest) {
    const { viewer } = this, { navigation } = viewer, found = new Set((ids ?? []).filter((id) => viewer.objects.has(id)));
    if (!Number.isFinite(rest)) throw new Error('The rest around the focus takes an opacity from 0 to 1.');
    if (ids != null && !found.size) throw new Error(`There is no part ${ids.join(', ')} to focus on.`);
    this.rest = Math.min(1, Math.max(0, rest));
    const same = found.size === (this.ids?.size ?? 0) && [...found].every((id) => this.ids.has(id));
    if (!same && found.size) this.back ??= navigation.view;
    this.ids = found.size ? found : null;
    viewer._dressAll();
    if (same) return;
    if (this.ids) return viewer.fit();
    navigation.go(this.back, true);
    this.back = null;
  }

  /** End it, and leave the camera where it is. */
  drop() { this.ids = this.back = null; }

  /** After another build was loaded: go on with the parts that are still there. */
  keep() {
    if (!this.ids) return;
    this.ids = new Set([...this.ids].filter((id) => this.viewer.objects.has(id)));
    if (!this.ids.size) this.drop();
  }

  has(o) { return !!this.ids && (this.ids.has(o.id) || this.ids.has(o.base)); }

  /** How strong ghosts are before other parts, times their opacity. */
  get veil() { return this.ids ? VEIL : 1; }

  /** As `getState().focus`. cutAway: all of the parts lie in the half that the section takes away, so nothing of them is seen. */
  get state() {
    const { viewer, ids, rest } = this, { plane } = viewer;
    return ids && { ids: [...ids], rest, cutAway: !!plane && viewer._corners([...ids]).every((p) => plane.distanceToPoint(p) < 0) };
  }

  /** Whether a part is a ghost because others have the focus. */
  fades(o) { return !!this.ids && this.rest < 1 && !this.has(o); }

  /** The distance from which the parts are looked at, when they fill the picture from `near` and all parts do from `all`. */
  distance(near, all) { return Math.min(Math.max(near * ROOM, near ** (1 - SMALL) * all ** SMALL), Math.max(near, all)); }
}
