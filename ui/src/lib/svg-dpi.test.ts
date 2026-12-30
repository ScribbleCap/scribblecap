import { beforeEach, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { DEFAULT_SVG_DPI, SVG_DPI_CHOICES, setSvgDpi, svgDpi } from './svg-dpi';
import SvgDpiControl from './SvgDpiControl.svelte';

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

it('offers each scale with its DPI and stores the chosen one', async () => {
  setSvgDpi(144);
  render(SvgDpiControl, { disabled: false });
  const select = screen.getByLabelText<HTMLSelectElement>('SVG open resolution');
  expect(Array.from(select.options, option => Number(option.value))).toEqual(SVG_DPI_CHOICES.map(choice => choice.dpi));
  expect(select.value).toBe('144');
  await fireEvent.change(select, { target: { value: '384' } });
  expect(svgDpi()).toBe(384);
});

it('can be disabled while an image is loading', () => {
  render(SvgDpiControl, { disabled: true });
  expect(screen.getByLabelText<HTMLSelectElement>('SVG open resolution').disabled).toBe(true);
});
