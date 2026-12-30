/**
 * Resolution used to rasterise an SVG when it is opened, dropped or pasted
 * (M6-2, docs/svg.md). 96 DPI maps one SVG unit to one pixel. The choice is
 * remembered on this device; Rust validates the range again.
 */
export const SVG_DPI_CHOICES = [
  { dpi: 72, label: '0.75× (72 DPI)' },
  { dpi: 96, label: '1× (96 DPI)' },
  { dpi: 144, label: '1.5× (144 DPI)' },
  { dpi: 192, label: '2× (192 DPI)' },
  { dpi: 288, label: '3× (288 DPI)' },
  { dpi: 384, label: '4× (384 DPI)' },
] as const;
export const DEFAULT_SVG_DPI = 192;
const KEY = 'scribblecap.svgDpi';

function storage(): Storage | null {
  try { return globalThis.localStorage ?? null; } catch { return null; }
}
function valid(dpi: number): boolean {
  return SVG_DPI_CHOICES.some(choice => choice.dpi === dpi);
}
export function svgDpi(): number {
  const stored = Number(storage()?.getItem(KEY));
  return valid(stored) ? stored : DEFAULT_SVG_DPI;
}
export function setSvgDpi(dpi: number): void {
  if (!valid(dpi)) throw new RangeError(`Unsupported SVG resolution: ${dpi} DPI`);
  try { storage()?.setItem(KEY, String(dpi)); } catch { /* not persisted; still used below */ }
}
