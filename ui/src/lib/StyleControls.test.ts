import { fireEvent, render, screen } from '@testing-library/svelte';
import { expect, it, vi } from 'vitest';
import StyleControls from './StyleControls.svelte';
it('finishes after a colour or size, keeping a custom colour input open until committed', async () => {
  const change = vi.fn(), done = vi.fn();
  render(StyleControls, { style: { color: '#e5194a', width: 6 }, disabled: false, change, done });
  await fireEvent.click(screen.getByRole('button', { name: 'Blue' }));
  expect(change).toHaveBeenLastCalledWith({ color: '#007aff', width: 6 }); expect(done).toHaveBeenCalledTimes(1);
  await fireEvent.click(screen.getByRole('button', { name: 'Size 10 px' }));
  expect(change).toHaveBeenLastCalledWith({ color: '#e5194a', width: 10 }); expect(done).toHaveBeenCalledTimes(2);
  await fireEvent.input(screen.getByLabelText('Custom colour'), { target: { value: '#123456' } });
  expect(change).toHaveBeenLastCalledWith({ color: '#123456', width: 6 }); expect(done).toHaveBeenCalledTimes(2);
  await fireEvent.change(screen.getByLabelText('Custom colour')); expect(done).toHaveBeenCalledTimes(3);
});
