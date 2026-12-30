// Rectangle maths for the Crop tool. Rectangles are `[x, y, width, height]` in whole
// image pixels and always lie inside the image. Nothing here touches the DOM.
import type { CanvasOperation, CanvasTransform } from './canvas-transform';
import type { Box, Pt } from './core';
import type { Handle } from './shapes';
import type { Size, Viewport } from './viewport';

export type CropHandle = Exclude<Handle, 'start' | 'end'>;
/** What a drag does: adjust a side or corner, move the rectangle, or draw a new one. */
export type CropGrab = CropHandle | 'move' | 'new';

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** Whole pixels touched by the span from `a` to `b`, at least one, inside `0..size`. */
function span(a: number, b: number, size: number): [number, number] {
  const start = clamp(Math.floor(Math.min(a, b)), 0, size - 1);
  return [start, clamp(Math.ceil(Math.max(a, b)), start + 1, size) - start];
}

/** The rectangle dragged from `a` to `b` in any direction, clamped to the image. */
export function cropBetween(a: Pt, b: Pt, image: Size): Box {
  const [x, width] = span(a[0], b[0], image.width), [y, height] = span(a[1], b[1], image.height);
  return [x, y, width, height];
}

/** Move without changing size; the rectangle stops at the image edges. */
export function moveCrop([x, y, width, height]: Box, dx: number, dy: number, image: Size): Box {
  return [clamp(Math.round(x + dx), 0, image.width - width), clamp(Math.round(y + dy), 0, image.height - height), width, height];
}

const west = (handle: CropHandle) => handle.endsWith('w'), east = (handle: CropHandle) => handle.endsWith('e');
const north = (handle: CropHandle) => handle.startsWith('n'), south = (handle: CropHandle) => handle.startsWith('s');

/** Move the sides `handle` controls by `dx`, `dy`. Dragging past the opposite side flips the rectangle. */
export function resizeCrop([x, y, width, height]: Box, handle: CropHandle, dx: number, dy: number, image: Size): Box {
  // Rounding here moves a side by whole pixels, so the opposite side never shifts.
  const mx = Math.round(dx), my = Math.round(dy);
  return cropBetween(
    [x + (west(handle) ? mx : 0), y + (north(handle) ? my : 0)],
    [x + width + (east(handle) ? mx : 0), y + height + (south(handle) ? my : 0)], image);
}

/** The rectangle a drag from `from` to `to` produces, given the one it started with. */
export function dragCrop(grab: CropGrab, original: Box | null, from: Pt, to: Pt, image: Size): Box {
  if (grab === 'new' || !original) return cropBetween(from, to, image);
  const dx = to[0] - from[0], dy = to[1] - from[1];
  return grab === 'move' ? moveCrop(original, dx, dy, image) : resizeCrop(original, grab, dx, dy, image);
}

/** The eight handles, corners first so they win a tie. */
export function cropHandles([x, y, width, height]: Box): { handle: CropHandle; at: Pt }[] {
  const cx = x + width / 2, cy = y + height / 2, right = x + width, bottom = y + height;
  return [
    { handle: 'nw', at: [x, y] }, { handle: 'ne', at: [right, y] }, { handle: 'se', at: [right, bottom] }, { handle: 'sw', at: [x, bottom] },
    { handle: 'n', at: [cx, y] }, { handle: 'e', at: [right, cy] }, { handle: 's', at: [cx, bottom] }, { handle: 'w', at: [x, cy] },
  ];
}

/** What a press at `p` grabs: the nearest handle in reach, else the inside. `tolerance` is the handle reach in image pixels. */
export function cropGrabAt(rect: Box | null, p: Pt, tolerance: number): CropGrab {
  if (!rect) return 'new';
  const [x, y, width, height] = rect;
  const inside = p[0] >= x && p[0] <= x + width && p[1] >= y && p[1] <= y + height;
  // Inside a small rectangle the handles reach less far, so its middle can still be dragged.
  const reachX = inside ? Math.min(tolerance, width / 4) : tolerance, reachY = inside ? Math.min(tolerance, height / 4) : tolerance;
  const distance = ({ at }: { at: Pt }) => Math.hypot(at[0] - p[0], at[1] - p[1]);
  const [hit] = cropHandles(rect)
    .filter(({ at }) => Math.abs(at[0] - p[0]) <= reachX && Math.abs(at[1] - p[1]) <= reachY)
    .sort((one, other) => distance(one) - distance(other));
  return hit?.handle ?? (inside ? 'move' : 'new');
}

export function cropCursor(grab: CropGrab): string {
  if (grab === 'move') return 'move';
  if (grab === 'new') return 'crosshair';
  return { nw: 'nwse-resize', se: 'nwse-resize', ne: 'nesw-resize', sw: 'nesw-resize', n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize' }[grab];
}

/** Image pixels to viewport pixels. */
export function toScreen([x, y, width, height]: Box, view: Viewport): Box {
  return [x * view.scale + view.x, y * view.scale + view.y, width * view.scale, height * view.scale];
}

/** The same picture area after a quarter turn of an image of size `image`. */
export function turnCrop([x, y, width, height]: Box, clockwise: boolean, image: Size): Box {
  return clockwise ? [image.height - y - height, x, height, width] : [y, image.width - x - width, height, width];
}

export function cropRequest([x, y, width, height]: Box): CanvasTransform {
  return { operation: 'crop', outputWidth: width, outputHeight: height, x, y, deleteHidden: false };
}
export type Turn = Extract<CanvasOperation, 'clockwise' | 'counterclockwise'>;
export function turnRequest(operation: Turn, image: Size): CanvasTransform {
  return { operation, outputWidth: image.width, outputHeight: image.height, x: 0, y: 0, deleteHidden: false };
}
