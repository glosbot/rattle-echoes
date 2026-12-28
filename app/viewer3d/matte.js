// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// A picture without its ground: from the same one before black and before grey. What lets the grey through is clear there.

/** How bright the grey is, as a value of the file from 0 to 1. The tone curve leaves this and all below it as it is. */
export const GREY = 0.88;
/** Of width and height: the margin in which `fade` lets a picture end. A standard view leaves more than this free of parts. */
export const MARGIN = 0.06;
const LEVEL = 1.5 / 255; // a step of the file and its rounding: less than this is no difference

/**
 * Colour and opacity of each pixel. Laid over black or over the grey the picture is again what it was there; between them
 * see-through parts are up to a tenth darker than the viewer shows them, because a page mixes the values of the file and the
 * viewer the light. Clear parts that dye the light are not exact on either: a file has one opacity for all three colours, so their tint is halved between both grounds.
 * @param {Uint8ClampedArray} onBlack red, green, blue and one byte more for each pixel; gets the picture
 * @param {Uint8ClampedArray} onGrey the same picture before the grey
 */
export function matte(onBlack, onGrey) {
  const through = [0, 0, 0], light = [0, 0, 0];
  for (let i = 0; i < onBlack.length; i += 4) {
    let mean = 0;
    for (let k = 0; k < 3; k++) mean += (through[k] = Math.min(1, Math.max(0, (onGrey[i + k] - onBlack[i + k]) / 255 / GREY))) / 3;
    let solid = mean < LEVEL ? 1 : mean > 1 - LEVEL ? 0 : 1 - mean;
    for (let k = 0; k < 3; k++) {
      light[k] = Math.max(0, onBlack[i + k] / 255 + (solid < 1 ? (through[k] - mean) / 2 : 0));
      if (light[k] > LEVEL) solid = Math.max(solid, Math.min(1, light[k])); // light on nothing, as a shine on glass
    }
    for (let k = 0; k < 3; k++) onBlack[i + k] = solid ? light[k] / solid * 255 : 0;
    onBlack[i + 3] = solid * 255;
  }
}

/** Let the picture end softly at its border, or a long shadow would be cut off there in a straight line. */
export function fade(data, width, height) {
  const across = (at, size) => { const t = Math.min(1, (Math.min(at, size - 1 - at) + 0.5) / (size * MARGIN)); return t * t * (3 - 2 * t); };
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data[(y * width + x) * 4 + 3] *= across(x, width) * across(y, height);
}
