// Movement rules of the round button. Heights are the button's centre, in px from the top.

export const HOLD_MS = 300;
export const SETTLE_MS = 380;
export const SLIDE_MS = 200;
export const START_PX = 6;
export const KEY_STEP = 40;
/** The same margin is used in dock.rs. */
export const MARGIN = 30;
const SNAP = 28;

export const clampCentre = (y: number, height: number) => Math.max(MARGIN, Math.min(Math.max(MARGIN, height - MARGIN), y));

/** Where the button rests after being let go: the middle attracts it. */
export function settle(y: number, height: number): number {
  const middle = height / 2;
  return Math.abs(y - middle) < SNAP ? middle : clampCentre(y, height);
}

/** The button stretches a little with speed, and never more than 16%. */
export const stretch = (pxPerMove: number) => Math.min(0.16, Math.abs(pxPerMove) * 0.012);
