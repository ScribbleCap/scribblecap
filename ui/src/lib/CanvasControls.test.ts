import { fireEvent, render, screen } from '@testing-library/svelte';
import { expect, it, vi } from 'vitest';
import CanvasControls from './CanvasControls.svelte';
const image = { name: 'test.png', width: 4, height: 3, pixels: new Uint8ClampedArray(48) };
const clear = { hidden: [], partial: [], attachedLabels: [], visibleLabels: [] };
it('applies numeric crop bounds through the history callback', async () => {
  const apply = vi.fn().mockResolvedValue(undefined);
  render(CanvasControls, { image, busy: false, preview: () => clear, apply });
  await fireEvent.input(screen.getByLabelText('Width'), { target: { value: '2' } });
  await fireEvent.input(screen.getByLabelText('Crop left'), { target: { value: '1' } });
  await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
  expect(apply).toHaveBeenCalledWith({ operation: 'crop', outputWidth: 2, outputHeight: 3, x: 1, y: 0, deleteHidden: false });
});
it('resets dimensions and blocks imported editable images', async () => {
  const props = { image, busy: false, preview: () => clear, apply: vi.fn() };
  const view = render(CanvasControls, props);
  await view.rerender({ ...props, image: { ...image, width: 2, height: 1, editable: true } });
  expect((screen.getByLabelText('Width') as HTMLInputElement).value).toBe('2');
  expect((screen.getByRole('button', { name: 'Apply' }) as HTMLButtonElement).disabled).toBe(true);
});
it.each([false, true])('discloses clipping and requires explicit crop confirmation (delete=%s)', async deleteHidden => {
  const apply = vi.fn().mockResolvedValue(undefined);
  render(CanvasControls, { image, busy: false, preview: () => ({ hidden: ['a'], partial: ['b'], attachedLabels: ['label'], visibleLabels: ['label'] }), apply });
  await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
  expect(screen.getByRole('alertdialog')).toBeTruthy();
  const checkbox = screen.getByLabelText('Delete hidden annotations') as HTMLInputElement;
  expect(checkbox.checked).toBe(false);
  expect(apply).not.toHaveBeenCalled();
  if (deleteHidden) { await fireEvent.click(checkbox); expect(screen.getByText(/1 additional attached labels/)).toBeTruthy(); }
  await fireEvent.click(screen.getByRole('button', { name: 'Crop' }));
  expect(apply).toHaveBeenCalledWith(expect.objectContaining({ deleteHidden }));
});
it('cancels clipping with Escape without changing the document', async () => {
  const apply = vi.fn();
  render(CanvasControls, { image, busy: false, preview: () => ({ ...clear, hidden: ['a'] }), apply });
  await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
  await fireEvent.keyDown(screen.getByRole('alertdialog'), { key: 'Escape' });
  expect(screen.queryByRole('alertdialog')).toBeNull();
  expect(apply).not.toHaveBeenCalled();
});
it('rotates with one click, and says why it cannot for a PDF', async () => {
  const apply = vi.fn().mockResolvedValue(undefined);
  const props = { image, busy: false, preview: () => clear, apply };
  const view = render(CanvasControls, props);
  await fireEvent.click(screen.getByRole('button', { name: 'Rotate left' }));
  expect(apply).toHaveBeenCalledWith(expect.objectContaining({ operation: 'counterclockwise' }));
  await view.rerender({ ...props, image: null, pdf: true });
  expect(screen.getByText(/not available for PDFs yet/)).toBeTruthy();
  expect((screen.getByRole('button', { name: 'Rotate left' }) as HTMLButtonElement).matches(':disabled')).toBe(true);
});
