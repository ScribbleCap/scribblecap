import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

/** Contrast ratio as defined by WCAG 2.2 (https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio). */
function contrast(a: string, b: string): number {
  const luminance = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map(at => parseInt(hex.slice(at, at + 2), 16) / 255)
      .map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}
const css = new TextDecoder().decode(readFileSync('src/style.css'));
/** One entry per theme block: light, system dark and forced dark. */
const values = (token: string) => [...css.matchAll(new RegExp(`${token}: (#[0-9a-f]{6})`, 'g'))].map(match => match[1]);

it.each(['--chrome', '--surface', '--stage', '--hover'])('secondary text is readable on %s in every theme', (background) => {
  const text = values('--ink-2'), behind = values(background);
  expect(text).toHaveLength(3); expect(behind).toHaveLength(3);
  text.forEach((color, theme) => expect(contrast(color, behind[theme])).toBeGreaterThanOrEqual(4.5));
});
