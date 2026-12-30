// Editing operations on shape parameters (start/end points, rectangles). The
// painted geometry always comes from the core; these functions only decide which
// parameters a drag produces and whether a point is on a shape.
import type { Box, Pt, Shape, TextStyle } from './core';

export type Tool = 'select' | 'arrow' | 'line' | 'rectangle' | 'roundedRectangle' | 'ellipse' | 'marker' | 'highlighter' | 'stamp' | 'step' | 'text';
export type Handle = 'start' | 'end' | 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';

/** One key per tool; also listed in docs/editor.md. */
export const TOOL_KEYS: Record<string, Tool> = { v: 'select', a: 'arrow', l: 'line', r: 'rectangle', u: 'roundedRectangle', o: 'ellipse', m: 'marker', h: 'highlighter', s: 'stamp', n: 'step', t: 'text' };

export interface Style { color: string; width: number }
export const DEFAULT_STYLE: Style = { color: '#e5194a', width: 6 };
const ARROW_WIDTH_FACTOR = 2; // arrows read best a bit heavier than outlines
const CORNER_RADIUS_FACTOR = 2.5;
/** Text font size is this many times the base width: 6 px gives 24 px text. */
export const FONT_SIZE_FACTOR = 4;

/** A new, empty text element at `at`; the editor opens it for typing. */
export function createText(at: Pt, style: Style, textStyle: TextStyle, attachedTo?: string): Shape {
  return { kind: 'text', origin: at, text: '', style: textStyle, color: style.color, fontSize: style.width * FONT_SIZE_FACTOR, ...(attachedTo ? { attachedTo } : {}) };
}

/** Shape a drag from `from` to `to` produces with a drawing tool. */
export function create(tool: Exclude<Tool, 'select'>, from: Pt, to: Pt, style: Style): Shape {
  switch (tool) {
    case 'text': return createText(to, style, 'plain');
    case 'stamp': return { kind: 'stamp', center: to, stamp: 'signal-check', diameter: style.width * 8 };
    case 'step': return { kind: 'step', center: to, number: 1, color: style.color, diameter: style.width * 8 };
    case 'marker': case 'highlighter': return { kind: 'freehand', tool, points: [from, to], color: style.color.slice(0, 7) + (tool === 'highlighter' ? '66' : ''), width: style.width * (tool === 'highlighter' ? 4 : 1) };
    case 'arrow': return { kind: 'arrow', start: from, end: to, color: style.color, width: style.width * ARROW_WIDTH_FACTOR };
    case 'line': return { kind: 'line', start: from, end: to, color: style.color, width: style.width };
    case 'rectangle': return { kind: 'rectangle', rect: boxFrom(from, to), stroke: style.color, width: style.width };
    case 'roundedRectangle': return { kind: 'rectangle', rect: boxFrom(from, to), stroke: style.color, width: style.width, cornerRadius: style.width * CORNER_RADIUS_FACTOR };
    case 'ellipse': return { kind: 'ellipse', rect: boxFrom(from, to), stroke: style.color, width: style.width };
  }
}

/** A rectangle spanning two corners, in any drag direction. */
export function boxFrom(a: Pt, b: Pt): Box {
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1])];
}

export function translate(shape: Shape, dx: number, dy: number): Shape {
  if (shape.kind === 'text') return { ...shape, origin: [shape.origin[0] + dx, shape.origin[1] + dy] };
  if ('center' in shape) return { ...shape, center: [shape.center[0] + dx, shape.center[1] + dy] };
  if (shape.kind === 'freehand') return { ...shape, points: shape.points.map(([x, y]) => [x + dx, y + dy]) };
  if ('rect' in shape) { const [x, y, w, h] = shape.rect; return { ...shape, rect: [x + dx, y + dy, w, h] }; }
  return { ...shape, start: [shape.start[0] + dx, shape.start[1] + dy], end: [shape.end[0] + dx, shape.end[1] + dy] };
}

/** `box` is the core-measured area of a text shape (see `Core.measure`). */
export function handles(shape: Shape, box?: Box): { handle: Handle; at: Pt }[] {
  if (shape.kind === 'text') return box ? [{ handle: 'e', at: [box[0] + box[2], box[1] + box[3] / 2] }] : [];
  if ('center' in shape) return [{ handle: 'e', at: [shape.center[0] + shape.diameter / 2, shape.center[1]] }];
  if (shape.kind === 'freehand') return [];
  if (!('rect' in shape)) return [{ handle: 'start', at: shape.start }, { handle: 'end', at: shape.end }];
  const [x, y, w, h] = shape.rect, cx = x + w / 2, cy = y + h / 2;
  return [
    { handle: 'nw', at: [x, y] }, { handle: 'n', at: [cx, y] }, { handle: 'ne', at: [x + w, y] }, { handle: 'e', at: [x + w, cy] },
    { handle: 'se', at: [x + w, y + h] }, { handle: 's', at: [cx, y + h] }, { handle: 'sw', at: [x, y + h] }, { handle: 'w', at: [x, cy] },
  ];
}

/** Move one handle to `to`. Boxes stay normalised when dragged past the far edge. */
export function dragHandle(shape: Shape, handle: Handle, to: Pt): Shape {
  // Text's one handle sets the wrapping width; at least one em so a word still fits.
  if (shape.kind === 'text') return { ...shape, wrapWidth: Math.max(shape.fontSize, to[0] - shape.origin[0]) };
  if ('center' in shape) return { ...shape, diameter: Math.max(2, 2 * Math.hypot(to[0] - shape.center[0], to[1] - shape.center[1])) };
  if (shape.kind === 'freehand') return shape;
  if (!('rect' in shape)) return handle === 'start' ? { ...shape, start: to } : handle === 'end' ? { ...shape, end: to } : shape;
  const [x, y, w, h] = shape.rect;
  let x0 = x, y0 = y, x1 = x + w, y1 = y + h;
  if (handle.includes('w')) x0 = to[0];
  if (handle.includes('e')) x1 = to[0];
  if (handle === 'n' || handle === 'nw' || handle === 'ne') y0 = to[1];
  if (handle === 's' || handle === 'sw' || handle === 'se') y1 = to[1];
  return { ...shape, rect: boxFrom([x0, y0], [x1, y1]) };
}

/** Whether `p` is on the shape, within `tolerance` image pixels of its outline. */
export function hitTest(shape: Shape, p: Pt, tolerance: number, box?: Box): boolean {
  if (shape.kind === 'text') return !!box && p[0] >= box[0] - tolerance && p[0] <= box[0] + box[2] + tolerance && p[1] >= box[1] - tolerance && p[1] <= box[1] + box[3] + tolerance;
  if ('center' in shape) return Math.hypot(p[0] - shape.center[0], p[1] - shape.center[1]) <= shape.diameter / 2 + tolerance;
  if (shape.kind === 'freehand') return shape.points.some((point, i) => distanceToSegment(p, i ? shape.points[i - 1] : point, point) <= shape.width / 2 + tolerance);
  if (!('rect' in shape)) return distanceToSegment(p, shape.start, shape.end) <= shape.width / 2 + tolerance;
  const [x, y, w, h] = shape.rect, band = shape.width / 2 + tolerance;
  if (shape.kind === 'ellipse') {
    const rx = w / 2, ry = h / 2, cx = x + rx, cy = y + ry;
    const inside = (ax: number, ay: number) => ax > 0 && ay > 0 && ((p[0] - cx) / ax) ** 2 + ((p[1] - cy) / ay) ** 2 <= 1;
    const nearOutline = inside(rx + band, ry + band) && !inside(rx - band, ry - band);
    return nearOutline || (!!shape.fill && inside(rx, ry));
  }
  const within = (m: number) => p[0] >= x - m && p[0] <= x + w + m && p[1] >= y - m && p[1] <= y + h + m;
  const nearOutline = within(band) && !(w > 2 * band && h > 2 * band && within(-band));
  return nearOutline || (!!shape.fill && within(0));
}

/** Topmost element under `p` (elements are bottom-most first). */
export function topmostAt(elements: { id: string; shape: Shape; box?: Box }[], p: Pt, tolerance: number): string | null {
  for (let i = elements.length - 1; i >= 0; i--) if (hitTest(elements[i].shape, p, tolerance, elements[i].box)) return elements[i].id;
  return null;
}

function distanceToSegment(p: Pt, a: Pt, b: Pt): number {
  const dx = b[0] - a[0], dy = b[1] - a[1], length = dx * dx + dy * dy;
  const t = length === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length));
  return Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy);
}

/** Badge colours of the stamps in the palette, as the core paints them. */
export const STAMP_COLORS: Record<string, string> = { 'signal-check': '#147062', 'signal-alert': '#9b490c', 'signal-spark': '#6245aa' };

/** Apply the chosen tool style to an existing annotation. */
export function restyle(shape: Shape, style: Style): Shape {
  if (shape.kind === 'text') return { ...shape, color: style.color, fontSize: style.width * FONT_SIZE_FACTOR };
  if (shape.kind === 'stamp') return { ...shape, diameter: style.width * 8 };
  if (shape.kind === 'step') return { ...shape, color: style.color, diameter: style.width * 8 };
  if (shape.kind === 'freehand') return { ...shape, color: style.color + (shape.tool === 'highlighter' ? '66' : ''), width: style.width * (shape.tool === 'highlighter' ? 4 : 1) };
  if ('stroke' in shape) return { ...shape, stroke: style.color, width: style.width };
  return { ...shape, color: style.color, width: style.width * (shape.kind === 'arrow' ? 2 : 1) };
}

/** Bounds of editable parameters, for keyboard resizing (painting stays in core). */
export function bounds(shape: Shape, box?: Box): Box {
  if (shape.kind === 'text') return box ?? [shape.origin[0], shape.origin[1], shape.wrapWidth ?? shape.fontSize, shape.fontSize];
  if ('rect' in shape) return shape.rect;
  if ('center' in shape) return [shape.center[0] - shape.diameter / 2, shape.center[1] - shape.diameter / 2, shape.diameter, shape.diameter];
  const points = shape.kind === 'freehand' ? shape.points : [shape.start, shape.end];
  const xs = points.map(p => p[0]), ys = points.map(p => p[1]);
  const x = Math.min(...xs), y = Math.min(...ys);
  return [x, y, Math.max(...xs) - x, Math.max(...ys) - y];
}

/** Text takes `width` as its wrapping width; its height follows from the layout. */
export function resizeShape(shape: Shape, width: number, height: number): Shape {
  if (shape.kind === 'text') return { ...shape, wrapWidth: Math.max(shape.fontSize, width) };
  const [x, y, w, h] = bounds(shape);
  const point = ([px, py]: Pt): Pt => [x + (px - x) * width / (w || 1), y + (py - y) * height / (h || 1)];
  if ('rect' in shape) return { ...shape, rect: [x, y, width, height] };
  if ('center' in shape) return { ...shape, diameter: width, center: [x + width / 2, y + width / 2] };
  if (shape.kind === 'freehand') return { ...shape, points: shape.points.map(point) };
  return { ...shape, start: point(shape.start), end: point(shape.end) };
}
