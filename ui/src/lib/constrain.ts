// What holding Shift does to a drag. Each function only adjusts the pointer
// position (or movement); lib/shapes.ts still turns it into a shape.
import type { Box, Pt, Shape } from './core';
import type { Handle, Tool } from './shapes';

/** `to`, projected onto the nearest 45° direction from `from`. */
export function snapDirection(from: Pt, to: Pt): Pt {
  const dx = to[0] - from[0], dy = to[1] - from[1];
  const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
  // Each component is -1, 0 or 1, so horizontal and vertical lines are exact.
  const ux = Math.round(Math.cos(angle)), uy = Math.round(Math.sin(angle));
  const along = (dx * ux + dy * uy) / (ux * ux + uy * uy);
  return [from[0] + along * ux, from[1] + along * uy];
}

/** The corner of a square from `from` towards `to`, as large as the longer side of the drag. */
export function squareCorner(from: Pt, to: Pt): Pt {
  const dx = to[0] - from[0], dy = to[1] - from[1], side = Math.max(Math.abs(dx), Math.abs(dy));
  return [from[0] + (dx < 0 ? -side : side), from[1] + (dy < 0 ? -side : side)];
}

/**
 * Where a corner handle goes to keep the box's proportions: the pointer projected onto
 * the diagonal through the opposite corner. Unlike scaling by the longer side, this
 * passes smoothly through zero when the drag crosses that corner.
 */
export function proportionalCorner([x, y, w, h]: Box, corner: 'nw' | 'ne' | 'se' | 'sw', to: Pt): Pt {
  const west = corner === 'nw' || corner === 'sw', north = corner === 'nw' || corner === 'ne';
  const anchor: Pt = [west ? x + w : x, north ? y + h : y];
  const dx = west ? -w : w, dy = north ? -h : h, length = dx * dx + dy * dy;
  if (length === 0) return to; // an empty box has no proportions to keep
  const scale = ((to[0] - anchor[0]) * dx + (to[1] - anchor[1]) * dy) / length;
  return [anchor[0] + scale * dx, anchor[1] + scale * dy];
}

/** Keep only the larger part of a movement: horizontal or vertical. */
export function dominantAxis(dx: number, dy: number): Pt {
  return Math.abs(dx) >= Math.abs(dy) ? [dx, 0] : [0, dy];
}

/** Pointer position to draw with while Shift is held. */
export function constrainCreate(tool: Tool, from: Pt, to: Pt): Pt {
  if (tool === 'arrow' || tool === 'line') return snapDirection(from, to);
  if (tool === 'rectangle' || tool === 'roundedRectangle' || tool === 'ellipse') return squareCorner(from, to);
  return to;
}

/** Pointer position to drag a handle to while Shift is held; `shape` is the one the drag started from. */
export function constrainHandle(shape: Shape, handle: Handle, to: Pt): Pt {
  if ('start' in shape) return handle === 'start' ? snapDirection(shape.end, to) : handle === 'end' ? snapDirection(shape.start, to) : to;
  if ('rect' in shape && (handle === 'nw' || handle === 'ne' || handle === 'se' || handle === 'sw')) return proportionalCorner(shape.rect, handle, to);
  return to;
}
