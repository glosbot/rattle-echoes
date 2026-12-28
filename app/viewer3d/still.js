// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// A picture of what the viewer shows, for a file: without the controls, and as good as it gets.
import { GREY, fade, matte } from './matte.js';
import { VIEWS } from './navigation.js';

/**
 * As `Viewer3D.screenshot`.
 * @returns {Promise<Uint8Array>} the bytes of a PNG file
 */
export async function still(viewer, { width = viewer.stage.width, height = viewer.stage.height, clear = false, view = null } = {}) {
  const { stage, measure, selection, corner, navigation } = viewer, { hovered, named, within } = selection, { spot } = measure, was = [stage.width, stage.height, stage.ratio], from = navigation.view;
  if (view && !VIEWS[view]) throw new Error(`Unknown view: ${view}`);
  const canvas = document.createElement('canvas'), ctx = canvas.getContext('2d', { willReadFrequently: clear });
  canvas.width = width;
  canvas.height = height;
  const draw = () => {
    viewer._render(true);
    while (stage.refine());
    ctx.drawImage(stage.renderer.domElement, 0, 0, width, height);
  };
  const before = (grey) => {
    stage.setBackdrop(grey);
    draw();
    return ctx.getImageData(0, 0, width, height);
  };
  try {
    stage.backdrop.step(Infinity);
    selection.hovered = selection.named = selection.within = measure.spot = null;
    viewer._size(width, height, 1);
    if (view) {
      const [azimuth, elevation] = VIEWS[view];
      navigation.alone = true;
      navigation.place({ azimuth, elevation, ...navigation.framing(null, azimuth, elevation) });
    }
    if (clear) {
      viewer._settle(); // it lays the grid
      stage.ground.grid.visible = false;
      const picture = before(0);
      matte(picture.data, before(GREY).data);
      if (view) fade(picture.data, width, height);
      ctx.putImageData(picture, 0, 0);
    } else draw();
    measure.draw(ctx);
    if (viewer.comparing) corner.legend(ctx, true); // nothing else explains the colours in a picture of its own
  } finally {
    Object.assign(selection, { hovered, named, within });
    measure.spot = spot;
    if (clear) {
      stage.setBackdrop();
      viewer.dirty.ground = true;
    }
    navigation.alone = false;
    viewer._size(...was);
    navigation.place(from);
    viewer._render(true);
    viewer._invalidate();
  }
  const blob = await new Promise((done) => canvas.toBlob(done, 'image/png'));
  if (!blob) throw new Error(`No picture of ${width} x ${height} could be made.`);
  return new Uint8Array(await blob.arrayBuffer());
}
