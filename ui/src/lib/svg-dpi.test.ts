import { beforeEach, expect, it } from 'vitest';
import { DEFAULT_SVG_DPI, setSvgDpi, svgDpi } from './svg-dpi';

beforeEach(() => localStorage.clear());

it('defaults to 2x and remembers a valid choice', () => {
  expect(svgDpi()).toBe(DEFAULT_SVG_DPI);
  setSvgDpi(288);
  expect(svgDpi()).toBe(288);
  expect(localStorage.getItem('scribblecap.svgDpi')).toBe('288');
});

it('ignores stored values outside the offered choices and rejects invalid ones', () => {
  localStorage.setItem('scribblecap.svgDpi', '5000');
  expect(svgDpi()).toBe(DEFAULT_SVG_DPI);
  localStorage.setItem('scribblecap.svgDpi', 'nonsense');
  expect(svgDpi()).toBe(DEFAULT_SVG_DPI);
  expect(() => setSvgDpi(100)).toThrow(RangeError);
  expect(svgDpi()).toBe(DEFAULT_SVG_DPI);
});
