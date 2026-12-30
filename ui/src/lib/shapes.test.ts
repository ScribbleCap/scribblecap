import { describe, expect, it } from 'vitest';
import type { Shape } from './core';
import { boxFrom, create, createText, dragHandle, handles, hitTest, resizeShape, restyle, topmostAt, translate, DEFAULT_STYLE, TOOL_KEYS } from './shapes';

describe('shape editing', () => {
  it('keeps freehand strokes selectable and movable with translucent highlighter colour', () => {
    const marker = create('marker', [0, 0], [20, 10], DEFAULT_STYLE);
    expect(marker).toMatchObject({ kind: 'freehand', tool: 'marker', width: 6 });
    expect(create('highlighter', [0, 0], [20, 10], DEFAULT_STYLE)).toMatchObject({ color: '#e5194a66', width: 24 });
    expect(hitTest(marker, [10, 5], 1)).toBe(true);
    expect(hitTest(marker, [0, 50], 1)).toBe(false);
    expect(translate(marker, 5, 2)).toMatchObject({ points: [[5, 2], [25, 12]] });
  });
  it('creates every tool shape from a drag in any direction', () => {
    expect(boxFrom([50, 40], [10, 10])).toEqual([10, 10, 40, 30]);
    expect(create('arrow', [0, 0], [10, 5], DEFAULT_STYLE)).toMatchObject({ kind: 'arrow', start: [0, 0], end: [10, 5] });
    expect(create('line', [0, 0], [10, 5], DEFAULT_STYLE)).toMatchObject({ kind: 'line', width: DEFAULT_STYLE.width });
    expect(create('rectangle', [20, 20], [0, 0], DEFAULT_STYLE)).toMatchObject({ kind: 'rectangle', rect: [0, 0, 20, 20] });
    expect(create('roundedRectangle', [0, 0], [9, 9], DEFAULT_STYLE)).toMatchObject({ kind: 'rectangle', cornerRadius: 15 });
    expect(create('ellipse', [0, 0], [9, 9], DEFAULT_STYLE)).toMatchObject({ kind: 'ellipse', rect: [0, 0, 9, 9] });
  });
  it('moves shapes without changing their size', () => {
    expect(translate(create('line', [0, 0], [10, 0], DEFAULT_STYLE), 5, 2)).toMatchObject({ start: [5, 2], end: [15, 2] });
    expect(translate(create('ellipse', [0, 0], [10, 8], DEFAULT_STYLE), -1, 1)).toMatchObject({ rect: [-1, 1, 10, 8] });
  });
  it('resizes with endpoint and box handles, flipping past the far edge', () => {
    const line = create('arrow', [0, 0], [10, 0], DEFAULT_STYLE);
    expect(handles(line).map(h => h.handle)).toEqual(['start', 'end']);
    expect(dragHandle(line, 'end', [20, 5])).toMatchObject({ start: [0, 0], end: [20, 5] });
    const box = create('rectangle', [0, 0], [10, 10], DEFAULT_STYLE);
    expect(handles(box)).toHaveLength(8);
    expect(dragHandle(box, 'se', [30, 20])).toMatchObject({ rect: [0, 0, 30, 20] });
    expect(dragHandle(box, 'e', [-5, 99])).toMatchObject({ rect: [-5, 0, 5, 10] });
    expect(dragHandle(box, 'n', [99, 4])).toMatchObject({ rect: [0, 4, 10, 6] });
  });
  it('hits outlines within tolerance, but not the empty middle of unfilled shapes', () => {
    const line = create('line', [0, 0], [100, 0], DEFAULT_STYLE);
    expect(hitTest(line, [50, 6], 3)).toBe(true);
    expect(hitTest(line, [50, 7], 3)).toBe(false);
    const box = create('rectangle', [0, 0], [100, 100], DEFAULT_STYLE);
    expect(hitTest(box, [0, 50], 2)).toBe(true);
    expect(hitTest(box, [50, 50], 2)).toBe(false);
    expect(hitTest({ ...box, fill: '#ffffff' } as Shape, [50, 50], 2)).toBe(true);
    const ellipse = create('ellipse', [0, 0], [100, 50], DEFAULT_STYLE);
    expect(hitTest(ellipse, [50, 1], 2)).toBe(true);
    expect(hitTest(ellipse, [50, 25], 2)).toBe(false);
    expect(hitTest(ellipse, [1, 1], 2)).toBe(false);
  });
  it('finds the topmost element under a point', () => {
    const elements = [
      { id: 'a', shape: create('rectangle', [0, 0], [100, 100], DEFAULT_STYLE) },
      { id: 'b', shape: create('line', [0, 50], [100, 50], DEFAULT_STYLE) },
    ];
    expect(topmostAt(elements, [0, 50], 2)).toBe('b');
    expect(topmostAt(elements, [0, 20], 2)).toBe('a');
    expect(topmostAt(elements, [50, 20], 2)).toBeNull();
  });
});

describe('text shapes', () => {
  const text = createText([10, 20], { color: '#007aff', width: 6 }, 'plain');
  const box: [number, number, number, number] = [10, 20, 50, 30];
  it('creates empty text at the point with the font size from the base width', () => {
    expect(text).toEqual({ kind: 'text', origin: [10, 20], text: '', style: 'plain', color: '#007aff', fontSize: 24 });
    expect(createText([0, 0], DEFAULT_STYLE, 'label', 'el-1')).toMatchObject({ style: 'label', attachedTo: 'el-1' });
    expect(TOOL_KEYS.t).toBe('text');
  });
  it('hit tests the core-measured box and sets the wrap width with its handle', () => {
    expect(hitTest(text, [30, 30], 2, box)).toBe(true);
    expect(hitTest(text, [70, 30], 2, box)).toBe(false);
    expect(hitTest(text, [30, 30], 2)).toBe(false);
    expect(handles(text, box)).toEqual([{ handle: 'e', at: [60, 35] }]);
    expect(dragHandle(text, 'e', [110, 0])).toMatchObject({ wrapWidth: 100 });
    expect(dragHandle(text, 'e', [0, 0])).toMatchObject({ wrapWidth: 24 });
    expect(translate(text, 5, -5)).toMatchObject({ origin: [15, 15] });
    expect(restyle(text, { color: '#000000', width: 10 })).toMatchObject({ color: '#000000', fontSize: 40 });
    expect(resizeShape(text, 200, 1)).toMatchObject({ wrapWidth: 200 });
  });
});
