import { describe, expect, it } from 'vitest';
import type { Pt } from './core';
import { constrainCreate, constrainHandle, dominantAxis, proportionalCorner, snapDirection, squareCorner } from './constrain';
import { create, createText, dragHandle, DEFAULT_STYLE, type Handle } from './shapes';

const near = (actual: Pt, expected: Pt) => { expect(actual[0]).toBeCloseTo(expected[0], 9); expect(actual[1]).toBeCloseTo(expected[1], 9); };
const polar = (degrees: number, length = 100): Pt => [length * Math.cos(degrees * Math.PI / 180), length * Math.sin(degrees * Math.PI / 180)];

describe('snapDirection', () => {
  it('snaps to all eight directions, away from the origin too', () => {
    for (let degrees = 0; degrees < 360; degrees += 45) for (const off of [-20, 0, 20]) {
      const [dx, dy] = polar(degrees + off);
      // Projection: the length is the pointer's distance along the snapped direction.
      const [ex, ey] = polar(degrees, 100 * Math.cos(off * Math.PI / 180));
      near(snapDirection([30, -40], [30 + dx, -40 + dy]), [30 + ex, -40 + ey]);
    }
  });
  it('switches direction halfway between two of them', () => {
    for (let degrees = 0; degrees < 360; degrees += 45) {
      near(snapDirection([0, 0], polar(degrees + 22.4)), polar(degrees, 100 * Math.cos(22.4 * Math.PI / 180)));
      near(snapDirection([0, 0], polar(degrees + 22.6)), polar(degrees + 45, 100 * Math.cos(22.4 * Math.PI / 180)));
    }
  });
  it('makes horizontal, vertical and diagonal lines exact', () => {
    expect(snapDirection([10, 20], [110, 27])).toEqual([110, 20]);
    expect(snapDirection([10, 20], [3, -80])).toEqual([10, -80]);
    expect(snapDirection([0, 0], [100, 80])).toEqual([90, 90]);
    expect(snapDirection([0, 0], [-100, 80])).toEqual([-90, 90]);
  });
  it('keeps a zero-length line where it is', () => {
    expect(snapDirection([5, 6], [5, 6])).toEqual([5, 6]);
  });
});

describe('squareCorner', () => {
  it('grows in the drag direction by the longer side, in every quadrant', () => {
    expect(squareCorner([10, 10], [40, 20])).toEqual([40, 40]);
    expect(squareCorner([10, 10], [-20, 20])).toEqual([-20, 40]);
    expect(squareCorner([10, 10], [0, -20])).toEqual([-20, -20]);
    expect(squareCorner([10, 10], [20, -20])).toEqual([40, -20]);
  });
  it('handles drags along one axis and no drag', () => {
    expect(squareCorner([0, 0], [30, 0])).toEqual([30, 30]);
    expect(squareCorner([0, 0], [0, -30])).toEqual([30, -30]);
    expect(squareCorner([5, 5], [5, 5])).toEqual([5, 5]);
  });
});

describe('proportionalCorner', () => {
  const box: [number, number, number, number] = [100, 100, 80, 40];
  const corners = { nw: [100, 100], ne: [180, 100], se: [180, 140], sw: [100, 140] } as const;
  const opposite = { nw: 'se', ne: 'sw', se: 'nw', sw: 'ne' } as const;
  const names = ['nw', 'ne', 'se', 'sw'] as const;

  it('leaves a corner in place and scales it from the opposite one', () => {
    for (const name of names) {
      const at = corners[name], anchor = corners[opposite[name]];
      near(proportionalCorner(box, name, [...at]), [...at]);
      const doubled: Pt = [2 * at[0] - anchor[0], 2 * at[1] - anchor[1]];
      near(proportionalCorner(box, name, doubled), doubled);
    }
  });
  it('keeps the proportions and the anchor wherever the pointer goes', () => {
    for (const name of names) for (const to of [[300, 120], [90, 300], [-50, -70], [181, 20]] as Pt[]) {
      const [x, y] = proportionalCorner(box, name, to), anchor = corners[opposite[name]];
      expect(Math.abs(x - anchor[0])).toBeCloseTo(2 * Math.abs(y - anchor[1]), 9);
    }
  });
  it('flips past the opposite corner without a jump', () => {
    near(proportionalCorner(box, 'se', [100, 100]), [100, 100]);
    near(proportionalCorner(box, 'se', [20, 60]), [20, 60]);
    // Small pointer steps give small corner steps all the way across.
    let last = proportionalCorner(box, 'se', [180, 130]);
    for (let i = 1; i <= 160; i++) {
      const next = proportionalCorner(box, 'se', [180 - i, 130 - i / 2]);
      expect(Math.hypot(next[0] - last[0], next[1] - last[1])).toBeLessThan(1.2);
      last = next;
    }
  });
  it('copes with flat and empty boxes', () => {
    expect(proportionalCorner([0, 0, 50, 0], 'se', [80, 30])).toEqual([80, 0]);
    expect(proportionalCorner([0, 0, 0, 50], 'se', [30, 80])).toEqual([0, 80]);
    expect(proportionalCorner([5, 5, 0, 0], 'nw', [1, 2])).toEqual([1, 2]);
  });
});

describe('dominantAxis', () => {
  it('keeps the larger part, horizontal on a tie', () => {
    expect(dominantAxis(-30, 20)).toEqual([-30, 0]);
    expect(dominantAxis(10, -20)).toEqual([0, -20]);
    expect(dominantAxis(20, -20)).toEqual([20, 0]);
    expect(dominantAxis(0, 0)).toEqual([0, 0]);
  });
});

describe('constraining a drag', () => {
  it('straightens lines, squares boxes and leaves other tools alone', () => {
    for (const tool of ['line', 'arrow'] as const) expect(constrainCreate(tool, [0, 0], [50, 4])).toEqual([50, 0]);
    for (const tool of ['rectangle', 'roundedRectangle', 'ellipse'] as const) expect(constrainCreate(tool, [0, 0], [50, 4])).toEqual([50, 50]);
    for (const tool of ['marker', 'highlighter', 'text', 'stamp', 'step'] as const) expect(constrainCreate(tool, [0, 0], [50, 4])).toEqual([50, 4]);
  });
  it('snaps either endpoint around the other one', () => {
    const line = create('line', [10, 10], [60, 30], DEFAULT_STYLE);
    expect(dragHandle(line, 'end', constrainHandle(line, 'end', [90, 15]))).toMatchObject({ start: [10, 10], end: [90, 10] });
    expect(dragHandle(line, 'start', constrainHandle(line, 'start', [55, -40]))).toMatchObject({ start: [60, -40], end: [60, 30] });
  });
  it('keeps proportions from corners only', () => {
    for (const tool of ['rectangle', 'ellipse'] as const) {
      const box = create(tool, [0, 0], [80, 40], DEFAULT_STYLE);
      expect(dragHandle(box, 'se', constrainHandle(box, 'se', [160, 80]))).toMatchObject({ rect: [0, 0, 160, 80] });
      expect(dragHandle(box, 'se', constrainHandle(box, 'se', [-80, -40]))).toMatchObject({ rect: [-80, -40, 80, 40] });
      for (const edge of ['n', 'e', 's', 'w'] as Handle[]) expect(constrainHandle(box, edge, [33, 77])).toEqual([33, 77]);
    }
  });
  it('leaves the size handles of text, stamps and steps alone', () => {
    for (const shape of [createText([0, 0], DEFAULT_STYLE, 'plain'), create('stamp', [0, 0], [5, 5], DEFAULT_STYLE), create('step', [0, 0], [5, 5], DEFAULT_STYLE)]) {
      expect(constrainHandle(shape, 'e', [33, 77])).toEqual([33, 77]);
    }
  });
});
