import { act, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, expect, it, vi } from 'vitest';
import { listen } from '@tauri-apps/api/event';
import StartScreen from './StartScreen.svelte';
import { backgroundStatus, type BackgroundStatus } from './background';

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('./background', () => ({ backgroundStatus: vi.fn() }));
const registered: BackgroundStatus = { trayAvailable: true, hotkeyAvailable: true, hotkeyError: null, hotkeyDescription: 'CmdOrCtrl+Shift+Digit2', trayNote: null, platform: 'macos' };
let handlers: Record<string, (event: { payload: unknown }) => void>;
const stop = vi.fn();
const send = (name: string, payload: unknown) => act(() => handlers[name]({ payload }));
const actions = () => ({ capture: vi.fn(), open: vi.fn(), paste: vi.fn() });
const names = () => screen.getAllByRole('button').map(button => button.textContent!.trim().replace(/\s+/g, ' '));
beforeEach(() => {
  handlers = {}; stop.mockReset();
  vi.mocked(listen).mockReset().mockImplementation(async (name, handler) => { handlers[name] = handler as never; return stop; });
  vi.mocked(backgroundStatus).mockReset().mockResolvedValue(registered);
});

it('offers Capture first in the desktop app, then Open and Paste, with their shortcuts', async () => {
  const props = actions();
  render(StartScreen, { desktop: true, busy: false, mod: '⌘', ...props });
  expect(names()).toEqual(['Capture a region', 'Open an image ⌘O', 'Paste ⌘V']);
  await fireEvent.click(screen.getByRole('button', { name: 'Capture a region' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Paste' }));
  for (const action of Object.values(props)) expect(action).toHaveBeenCalledOnce();
  expect(await screen.findByText('⇧⌘2')).toBeTruthy();
});
it('follows a shortcut changed in Settings and hides one that stops working', async () => {
  render(StartScreen, { desktop: true, busy: false, mod: 'Ctrl+', ...actions() });
  await screen.findByText('⇧⌘2');
  await send('background-status', { ...registered, platform: 'windows', hotkeyDescription: 'Ctrl+Alt+KeyC' });
  expect(screen.getByText('Ctrl+Alt+C')).toBeTruthy();
  await send('background-status', { ...registered, hotkeyAvailable: false });
  expect(screen.queryByText(/Shortcut from any app/)).toBeNull();
});
it('keeps a newer status when the first reading arrives late', async () => {
  let resolve!: (status: BackgroundStatus) => void;
  vi.mocked(backgroundStatus).mockReturnValue(new Promise(done => resolve = done));
  render(StartScreen, { desktop: true, busy: false, mod: '⌘', ...actions() });
  await waitFor(() => expect(backgroundStatus).toHaveBeenCalled());
  await send('background-status', { ...registered, hotkeyDescription: 'Cmd+KeyK' });
  await act(() => resolve(registered));
  expect(screen.getByText('⌘K')).toBeTruthy();
});
it('names no shortcut when none is registered or the status cannot be read', async () => {
  vi.mocked(backgroundStatus).mockRejectedValue(new Error('unavailable'));
  render(StartScreen, { desktop: true, busy: false, mod: '⌘', ...actions() });
  await waitFor(() => expect(backgroundStatus).toHaveBeenCalled());
  await act();
  expect(screen.queryByText(/Shortcut from any app/)).toBeNull();
  await send('background-status', { ...registered, hotkeyDescription: null, hotkeyError: 'Already in use' });
  expect(screen.queryByText(/Shortcut from any app/)).toBeNull();
});
it('outlines the drop area only while files are over the window, and stops listening when closed', async () => {
  const { container, unmount } = render(StartScreen, { desktop: true, busy: false, mod: '⌘', ...actions() });
  const area = container.querySelector('.start')!;
  await waitFor(() => expect(handlers['tauri://drag-drop']).toBeTruthy());
  await send('tauri://drag-enter', { paths: [] });
  expect(area.classList.contains('dropping')).toBe(false);
  for (const end of ['tauri://drag-leave', 'tauri://drag-drop']) {
    await send('tauri://drag-enter', { paths: ['/a.png'] });
    expect(area.classList.contains('dropping')).toBe(true);
    await send(end, null);
    expect(area.classList.contains('dropping')).toBe(false);
  }
  unmount();
  expect(stop).toHaveBeenCalledTimes(4);
});
it('makes Open the main button in the browser and never mentions a capture button or shortcut', () => {
  render(StartScreen, { desktop: false, busy: false, mod: 'Ctrl+', ...actions() });
  expect(names()).toEqual(['Open an image Ctrl+O', 'Paste Ctrl+V']);
  expect(screen.getByRole('button', { name: 'Open an image' }).classList.contains('main')).toBe(true);
  expect(listen).not.toHaveBeenCalled();
  expect(backgroundStatus).not.toHaveBeenCalled();
});
it('disables every button while an image is loading', () => {
  render(StartScreen, { desktop: true, busy: true, mod: '⌘', ...actions() });
  for (const button of screen.getAllByRole<HTMLButtonElement>('button')) expect(button.disabled).toBe(true);
});
