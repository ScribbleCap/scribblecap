import { describe, expect, it } from 'vitest';
import type { Box } from './core';
import { cropBetween, cropCursor, cropGrabAt, cropHandles, cropRequest, dragCrop, moveCrop, resizeCrop, toScreen, turnCrop, turnRequest } from './crop';

const image = { width: 400, height: 200 };
const rect: Box = [100, 50, 80, 60];

describe('drawing a crop rectangle', () => {
  it('covers every pixel touched, in any drag direction', () => {
    expect(cropBetween([10.4, 20.6], [30.2, 40.1], image)).toEqual([10, 20, 21, 21]);
    expect(cropBetween([30.2, 40.1], [10.4, 20.6], image)).toEqual([10, 20, 21, 21]);
  });
  it('is clamped to the image and never empty', () => {
    expect(cropBetween([-50, -50], [900, 900], image)).toEqual([0, 0, 400, 200]);
    expect(cropBetween([500, 300], [600, 400], image)).toEqual([399, 199, 1, 1]);
    expect(cropBetween([-9, -9], [-1, -1], image)).toEqual([0, 0, 1, 1]);
    expect(cropBetween([5, 5], [5, 5], image)).toEqual([5, 5, 1, 1]);
  });
});

describe('moving', () => {
  it('keeps the size and stops at every edge', () => {
    expect(moveCrop(rect, 3.4, -2.6, image)).toEqual([103, 47, 80, 60]);
    expect(moveCrop(rect, 1000, 1000, image)).toEqual([320, 140, 80, 60]);
    expect(moveCrop(rect, -1000, -1000, image)).toEqual([0, 0, 80, 60]);
  });
});

describe('resizing by handle', () => {
  it.each([
    ['nw', [110, 55, 70, 55]], ['n', [100, 55, 80, 55]], ['ne', [100, 55, 90, 55]], ['e', [100, 50, 90, 60]],
    ['se', [100, 50, 90, 65]], ['s', [100, 50, 80, 65]], ['sw', [110, 50, 70, 65]], ['w', [110, 50, 70, 60]],
  ] as const)('%s moves only its own sides', (handle, expected) => {
    expect(resizeCrop(rect, handle, 10, 5, image)).toEqual(expected);
  });
  it('stops at the image, flips past the opposite side and keeps one pixel', () => {
    expect(resizeCrop(rect, 'se', 999, 999, image)).toEqual([100, 50, 300, 150]);
    expect(resizeCrop(rect, 'e', -100, 0, image)).toEqual([80, 50, 20, 60]);
    expect(resizeCrop(rect, 'e', -80, 0, image)).toEqual([100, 50, 1, 60]);
  });
  it('does not move the opposite side for part-pixel drags', () => {
    expect(resizeCrop(rect, 'w', 0.4, 0, image)).toEqual(rect);
    expect(resizeCrop(rect, 'w', -3.3, 0, image)).toEqual([97, 50, 83, 60]);
  });
});

describe('grabbing', () => {
  it('finds each handle, the inside and the outside', () => {
    for (const { handle, at } of cropHandles(rect)) expect(cropGrabAt(rect, at, 8)).toBe(handle);
    expect(cropGrabAt(rect, [130, 70], 8)).toBe('move');
    expect(cropGrabAt(rect, [10, 10], 8)).toBe('new');
    expect(cropGrabAt(null, [130, 70], 8)).toBe('new');
  });
  it('leaves the middle of a tiny rectangle draggable', () => {
    expect(cropGrabAt([10, 10, 6, 6], [13, 13], 8)).toBe('move');
    expect(cropGrabAt([10, 10, 6, 6], [18, 18], 8)).toBe('se');
  });
  it('routes a drag and picks a cursor', () => {
    expect(dragCrop('new', rect, [0, 0], [10, 10], image)).toEqual([0, 0, 10, 10]);
    expect(dragCrop('move', rect, [0, 0], [10, 10], image)).toEqual([110, 60, 80, 60]);
    expect(dragCrop('se', rect, [0, 0], [10, 10], image)).toEqual([100, 50, 90, 70]);
    expect([cropCursor('nw'), cropCursor('move'), cropCursor('new')]).toEqual(['nwse-resize', 'move', 'crosshair']);
  });
});

it('projects to the screen at any zoom', () => {
  expect(toScreen(rect, { scale: 0.5, x: 20, y: 10 })).toEqual([70, 35, 40, 30]);
});
it('follows the picture through quarter turns', () => {
  const turned = turnCrop(rect, true, image);
  expect(turned).toEqual([90, 100, 60, 80]);
  expect(turnCrop(turned, false, { width: 200, height: 400 })).toEqual(rect);
});
it('builds requests for the shared canvas engine', () => {
  expect(cropRequest(rect)).toEqual({ operation: 'crop', outputWidth: 80, outputHeight: 60, x: 100, y: 50, deleteHidden: false });
  expect(turnRequest('clockwise', image)).toEqual({ operation: 'clockwise', outputWidth: 400, outputHeight: 200, x: 0, y: 0, deleteHidden: false });
});
