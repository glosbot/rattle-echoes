// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Work for the time in which nothing else is to do. Safari has no `requestIdleCallback`, on no iPhone in any browser; there
// the work gets a short piece of time behind each picture, so that turning the parts stays smooth.
const PICTURE = 12; // ms after a picture began in which the work may go on
const LEAST = 4;    // ms it has also after a slow picture, or it would never end

/** What waits behind a picture. A window that is not shown makes no pictures, so it waits as well. */
function behindPicture(work) {
  const waits = {};
  waits.picture = requestAnimationFrame((began) => {
    waits.timer = setTimeout(() => {
      const end = Math.max(began + PICTURE, performance.now() + LEAST);
      work({ timeRemaining: () => Math.max(0, end - performance.now()) });
    });
  });
  return waits;
}

/**
 * Do the work when there is time for it.
 * @param {(left: { timeRemaining(): number }) => void} work it asks how many ms are left, and asks again for more time
 * @returns what `notWhenIdle` takes
 */
export const whenIdle = globalThis.requestIdleCallback ? (work) => requestIdleCallback(work) : behindPicture;

/** Leave out what waits; nothing waits when it is undefined. */
export function notWhenIdle(waits) {
  if (waits === undefined) return;
  if (globalThis.requestIdleCallback) return void cancelIdleCallback(waits);
  cancelAnimationFrame(waits.picture);
  clearTimeout(waits.timer);
}
